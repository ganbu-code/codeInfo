//! Python 语义适配器（MVP）。
//!
//! 只做两件对跨语言流程图最关键的事：
//! 1. FastAPI 路由：`router = APIRouter(prefix=...)` + `@router.get/post/...`
//! 2. RocketMQ / Kafka 消费者：`SimpleConsumer(..., {TOPIC: ...})`、`KafkaConsumer`、
//!    `@kafka_listener(topic=...)`
//!
//! 输出统一 FlowGraph，和 Java chain 的 IR 完全同构；不在这里做模糊猜测。

use std::collections::BTreeMap;
use std::path::Path;

use tree_sitter::{Node, Parser};

use crate::frontend::flow::{FlowEdge, FlowGraph, FlowNode};

#[derive(Clone, Debug, Default)]
pub struct PythonProject {
    pub routes: Vec<PythonRoute>,
    pub consumers: Vec<PythonConsumer>,
}

#[derive(Clone, Debug)]
pub struct PythonRoute {
    pub method: String,
    pub path: String,
    pub function: String,
    pub module: String,
    pub file: String,
    pub line: usize,
    pub prefix: String,
}

#[derive(Clone, Debug)]
pub struct PythonConsumer {
    pub topic: String,
    pub group: String,
    pub class: String,
    pub function: String,
    pub file: String,
    pub line: usize,
    pub framework: String,
}

impl PythonProject {
    pub fn from_paths(root: &Path, files: &[String]) -> Self {
        let mut project = Self::default();
        for file in files {
            if !file.ends_with(".py") || ignored_python_path(file) {
                continue;
            }
            let Ok(source) = std::fs::read_to_string(root.join(file)) else {
                continue;
            };
            let Some(parsed) = parse_python(file, &source) else {
                continue;
            };
            project.routes.extend(parsed.routes);
            project.consumers.extend(parsed.consumers);
        }
        project.routes.sort_by(|left, right| {
            left.path
                .cmp(&right.path)
                .then(left.method.cmp(&right.method))
                .then(left.file.cmp(&right.file))
        });
        project.routes.dedup_by(|left, right| {
            left.method == right.method && left.path == right.path && left.line == right.line
        });
        project.consumers.sort_by(|left, right| {
            left.topic
                .cmp(&right.topic)
                .then(left.file.cmp(&right.file))
                .then(left.line.cmp(&right.line))
        });
        project.consumers.dedup_by(|left, right| {
            left.topic == right.topic && left.file == right.file && left.line == right.line
        });
        project
    }

    pub fn flow(&self, service: &str) -> FlowGraph {
        let mut nodes = Vec::new();
        let mut edges = Vec::new();
        for route in &self.routes {
            let entry_id = format!("py:entry:{}:{}:{}", route.method, route.path, route.file);
            let method_id = format!("py:fn:{}:{}", route.file, route.line);
            let mut artifacts = BTreeMap::new();
            artifacts.insert("framework".to_string(), "FastAPI".to_string());
            artifacts.insert("path".to_string(), route.path.clone());
            nodes.push(FlowNode {
                id: entry_id.clone(),
                kind: "http_entry".to_string(),
                label: format!("{} {}", route.method, route.path),
                detail: format!(
                    "FastAPI · {}.{} · prefix {}",
                    route.module,
                    route.function,
                    if route.prefix.is_empty() {
                        "—"
                    } else {
                        &route.prefix
                    }
                ),
                file: route.file.clone(),
                line: route.line,
                language: "python".to_string(),
                status: "resolved".to_string(),
                confidence: 0.9,
                source_repo_id: None,
                artifacts: artifacts.clone(),
            });
            nodes.push(FlowNode {
                id: method_id.clone(),
                kind: "business".to_string(),
                label: format!("处理 {}", route.function),
                detail: format!("FastAPI handler · {}:{}", route.file, route.line),
                file: route.file.clone(),
                line: route.line,
                language: "python".to_string(),
                status: "resolved".to_string(),
                confidence: 0.9,
                source_repo_id: None,
                artifacts: BTreeMap::new(),
            });
            edges.push(FlowEdge {
                from: entry_id.clone(),
                to: method_id,
                kind: "entry".to_string(),
                evidence: format!("{}:{}", route.file, route.line),
                confidence: 0.9,
            });
        }
        for consumer in &self.consumers {
            let mut artifacts = BTreeMap::new();
            artifacts.insert("topic".to_string(), consumer.topic.clone());
            artifacts.insert("consumer_group".to_string(), consumer.group.clone());
            artifacts.insert("framework".to_string(), consumer.framework.clone());
            nodes.push(FlowNode {
                id: format!("py:consumer:{}:{}", consumer.file, consumer.line),
                kind: "mq_consumer".to_string(),
                label: format!("消费 {}", consumer.topic),
                detail: format!(
                    "{} · {}.{} · 消费组 {}",
                    consumer.framework, consumer.class, consumer.function, consumer.group
                ),
                file: consumer.file.clone(),
                line: consumer.line,
                language: "python".to_string(),
                status: "resolved".to_string(),
                confidence: 0.9,
                source_repo_id: None,
                artifacts,
            });
        }
        let entry_id = nodes
            .iter()
            .find(|node| node.kind == "http_entry")
            .map(|node| node.id.clone())
            .unwrap_or_default();
        FlowGraph {
            version: 1,
            entry_id,
            language: format!("python · {service}"),
            nodes,
            edges,
        }
    }
}

/// 用 Java 生产端已解析出的 topic，替换 Python 消费者缺口。
pub fn attach_consumers(graph: &mut FlowGraph, project: &PythonProject) -> usize {
    let mut linked = 0;
    for node in &mut graph.nodes {
        if node.kind != "consumer_gap" {
            continue;
        }
        let Some(topic) = node.artifacts.get("topic").cloned() else {
            continue;
        };
        let Some(consumer) = project
            .consumers
            .iter()
            .find(|consumer| consumer.topic == topic)
        else {
            continue;
        };
        node.kind = "mq_consumer".to_string();
        node.label = format!("消费 {topic}（Python）");
        node.detail = format!(
            "{} · Python {}.{} · 消费组 {}",
            consumer.framework, consumer.class, consumer.function, consumer.group
        );
        node.file = consumer.file.clone();
        node.line = consumer.line;
        node.language = "python".to_string();
        node.status = "resolved".to_string();
        node.confidence = 0.9;
        node.artifacts.insert("topic".to_string(), topic.clone());
        node.artifacts
            .insert("consumer_group".to_string(), consumer.group.clone());
        node.artifacts
            .insert("framework".to_string(), consumer.framework.clone());
        linked += 1;
    }
    linked
}

fn ignored_python_path(file: &str) -> bool {
    file.split('/').any(|part| {
        matches!(
            part,
            ".venv" | "venv" | "__pycache__" | "site-packages" | ".tox" | "node_modules"
        )
    })
}

fn parse_python(file: &str, source: &str) -> Option<PythonProject> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_python::LANGUAGE.into())
        .ok()?;
    let tree = parser.parse(source, None)?;
    let mut project = PythonProject::default();
    let mut constants = BTreeMap::new();
    let mut prefixes = BTreeMap::new();
    collect_constants(tree.root_node(), source, &mut constants);
    collect_prefixes(tree.root_node(), source, &mut constants, &mut prefixes);
    collect_routes(
        tree.root_node(),
        source,
        file,
        &constants,
        &prefixes,
        &mut project.routes,
    );
    collect_consumers(
        tree.root_node(),
        source,
        file,
        &constants,
        &mut project.consumers,
    );
    Some(project)
}

fn walk<'a>(node: Node<'a>, mut visit: impl FnMut(Node<'a>)) {
    fn inner<'a>(node: Node<'a>, visit: &mut dyn FnMut(Node<'a>)) {
        visit(node);
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            inner(child, visit);
        }
    }
    inner(node, &mut visit);
}

fn text<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    node.utf8_text(source.as_bytes()).unwrap_or("")
}

fn collect_constants(node: Node, source: &str, out: &mut BTreeMap<String, String>) {
    walk(node, |current| {
        if current.kind() != "assignment" {
            return;
        }
        let Some(left) = current.child_by_field_name("left") else {
            return;
        };
        let Some(right) = current.child_by_field_name("right") else {
            return;
        };
        let name = text(left, source).trim();
        if !is_identifier(name) {
            return;
        }
        if let Some(value) = string_literal(text(right, source)) {
            out.entry(name.to_string()).or_insert(value);
        }
    });
}

fn collect_prefixes(
    node: Node,
    source: &str,
    constants: &BTreeMap<String, String>,
    out: &mut BTreeMap<String, String>,
) {
    walk(node, |current| {
        if current.kind() != "assignment" {
            return;
        }
        let Some(left) = current.child_by_field_name("left") else {
            return;
        };
        let Some(right) = current.child_by_field_name("right") else {
            return;
        };
        let name = text(left, source).trim();
        let value = text(right, source);
        if !value.contains("APIRouter") {
            return;
        }
        let args = value
            .find('(')
            .and_then(|open| value.rfind(')').map(|close| &value[open + 1..close]))
            .unwrap_or(value);
        let Some(prefix) = keyword_string(args, "prefix", constants) else {
            return;
        };
        if is_identifier(name) {
            out.insert(name.to_string(), prefix);
        }
    });
}

fn collect_routes(
    node: Node,
    source: &str,
    file: &str,
    constants: &BTreeMap<String, String>,
    prefixes: &BTreeMap<String, String>,
    out: &mut Vec<PythonRoute>,
) {
    walk(node, |current| {
        if current.kind() != "decorated_definition" {
            return;
        }
        let Some(definition) = current.child_by_field_name("definition") else {
            return;
        };
        if definition.kind() != "function_definition" {
            return;
        }
        let function = definition
            .child_by_field_name("name")
            .map(|name| text(name, source).to_string())
            .unwrap_or_else(|| "<anonymous>".to_string());
        let line = definition.start_position().row + 1;
        let mut cursor = current.walk();
        for decorator in current.children(&mut cursor) {
            if decorator.kind() != "decorator" {
                continue;
            }
            let raw = text(decorator, source).trim_start_matches('@').trim();
            let Some((object, method, args)) = decorator_call(raw) else {
                continue;
            };
            let method = if method == "route" {
                keyword_string(args, "methods", constants)
                    .and_then(|value| first_uppercase_method(&value))
                    .unwrap_or_else(|| "GET".to_string())
            } else {
                method.to_uppercase()
            };
            let Some(route_path) = first_string(args, constants) else {
                continue;
            };
            let prefix = prefixes.get(&object).cloned().unwrap_or_default();
            let path = join_route(&prefix, &route_path);
            out.push(PythonRoute {
                method,
                path,
                function: function.clone(),
                module: file.trim_end_matches(".py").replace('/', "."),
                file: file.to_string(),
                line,
                prefix,
            });
        }
    });
}

fn collect_consumers(
    node: Node,
    source: &str,
    file: &str,
    constants: &BTreeMap<String, String>,
    out: &mut Vec<PythonConsumer>,
) {
    walk(node, |current| {
        if current.kind() == "decorated_definition" {
            let Some(definition) = current.child_by_field_name("definition") else {
                return;
            };
            let function = definition
                .child_by_field_name("name")
                .map(|name| text(name, source).to_string())
                .unwrap_or_default();
            let line = definition.start_position().row + 1;
            let mut cursor = current.walk();
            for decorator in current.children(&mut cursor) {
                if decorator.kind() != "decorator" {
                    continue;
                }
                let raw = text(decorator, source).trim_start_matches('@').trim();
                if !(raw.starts_with("kafka_listener")
                    || raw.starts_with("consumer")
                    || raw.starts_with("rabbit_listener"))
                {
                    continue;
                }
                let Some(topic) = keyword_string(raw, "topic", constants)
                    .or_else(|| keyword_string(raw, "topics", constants))
                else {
                    continue;
                };
                let group = keyword_string(raw, "group_id", constants)
                    .or_else(|| keyword_string(raw, "group", constants))
                    .unwrap_or_else(|| "未解析".to_string());
                let framework = if raw.starts_with("kafka") {
                    "Kafka"
                } else {
                    "RabbitMQ"
                };
                out.push(PythonConsumer {
                    topic,
                    group,
                    class: String::new(),
                    function: function.clone(),
                    file: file.to_string(),
                    line,
                    framework: framework.to_string(),
                });
            }
            return;
        }
        if current.kind() != "call" {
            return;
        }
        let raw = text(current, source);
        let framework = if raw.contains("SimpleConsumer") || raw.contains("PushConsumer") {
            "RocketMQ"
        } else if raw.contains("KafkaConsumer") {
            "Kafka"
        } else {
            return;
        };
        let Some(arguments) = current.child_by_field_name("arguments") else {
            return;
        };
        let args = split_top_level(strip_outer_parens(text(arguments, source)), ',');
        let (topic_expr, group_expr): (String, String) = if framework == "RocketMQ" {
            (
                args.get(2).cloned().unwrap_or_default(),
                args.get(1).cloned().unwrap_or_default(),
            )
        } else {
            (
                args.first().cloned().unwrap_or_default(),
                keyword_string(raw, "group_id", constants).unwrap_or_default(),
            )
        };
        let Some(topic) = dictionary_key_topic(&topic_expr, constants)
            .or_else(|| resolve_value(&topic_expr, constants))
        else {
            return;
        };
        if topic.is_empty() {
            return;
        }
        let group =
            resolve_value(&group_expr, constants).unwrap_or_else(|| group_expr.trim().to_string());
        let (class, function) = enclosing_names(current, source);
        out.push(PythonConsumer {
            topic,
            group,
            class,
            function,
            file: file.to_string(),
            line: current.start_position().row + 1,
            framework: framework.to_string(),
        });
    });
}

fn enclosing_names(node: Node, source: &str) -> (String, String) {
    let mut class = String::new();
    let mut function = String::new();
    let mut current = node.parent();
    while let Some(parent) = current {
        match parent.kind() {
            "class_definition" if class.is_empty() => {
                class = parent
                    .child_by_field_name("name")
                    .map(|name| text(name, source).to_string())
                    .unwrap_or_default();
            }
            "function_definition" if function.is_empty() => {
                function = parent
                    .child_by_field_name("name")
                    .map(|name| text(name, source).to_string())
                    .unwrap_or_default();
            }
            _ => {}
        }
        current = parent.parent();
    }
    (class, function)
}

fn decorator_call(raw: &str) -> Option<(String, String, &str)> {
    let open = raw.find('(')?;
    let close = raw.rfind(')')?;
    if close <= open {
        return None;
    }
    let target = raw[..open].trim();
    let (object, method) = target.rsplit_once('.')?;
    let method = method.trim();
    if !matches!(
        method,
        "get" | "post" | "put" | "delete" | "patch" | "route"
    ) {
        return None;
    }
    Some((
        object.trim().to_string(),
        method.to_string(),
        &raw[open + 1..close],
    ))
}

fn first_string(args: &str, constants: &BTreeMap<String, String>) -> Option<String> {
    let parts = split_top_level(args, ',');
    for part in parts {
        let part = part.trim();
        if part.is_empty() || part.contains('=') {
            continue;
        }
        if let Some(value) = resolve_value(part, constants) {
            return Some(value);
        }
    }
    None
}

fn keyword_string(args: &str, key: &str, constants: &BTreeMap<String, String>) -> Option<String> {
    for part in split_top_level(args, ',') {
        let Some((name, value)) = part.split_once('=') else {
            continue;
        };
        if name.trim() != key {
            continue;
        }
        if let Some(value) = resolve_value(value.trim(), constants) {
            return Some(value);
        }
        if key == "methods" {
            if let Some(value) = first_string(value, constants) {
                return Some(value);
            }
        }
    }
    // methods=["POST"] 不是 keyword=字符串，单独抽。
    if key == "methods" {
        let marker = "methods";
        if let Some(index) = args.find(marker) {
            let rest = &args[index + marker.len()..];
            if let Some(open) = rest.find('[') {
                if let Some(close) = rest[open..].find(']') {
                    return first_string(&rest[open + 1..open + close], constants);
                }
            }
        }
    }
    None
}

fn resolve_value(raw: &str, constants: &BTreeMap<String, String>) -> Option<String> {
    let raw = raw.trim();
    if let Some(value) = string_literal(raw) {
        return Some(value);
    }
    if is_identifier(raw) {
        return constants.get(raw).cloned();
    }
    None
}

fn dictionary_key_topic(raw: &str, constants: &BTreeMap<String, String>) -> Option<String> {
    let raw = raw.trim().trim_start_matches('{').trim_end_matches('}');
    let (key, _) = raw.split_once(':')?;
    resolve_value(key.trim(), constants)
}

fn join_route(prefix: &str, path: &str) -> String {
    let prefix = prefix.trim_end_matches('/');
    let path = if path.starts_with('/') {
        path.to_string()
    } else {
        format!("/{path}")
    };
    if prefix.is_empty() {
        path
    } else {
        format!("{prefix}{path}")
    }
}

fn first_uppercase_method(value: &str) -> Option<String> {
    for method in ["GET", "POST", "PUT", "DELETE", "PATCH"] {
        if value.to_uppercase().contains(method) {
            return Some(method.to_string());
        }
    }
    None
}

fn is_identifier(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_alphabetic() || first == '_')
        && chars.all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '.')
}

fn string_literal(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let raw = raw
        .strip_prefix('r')
        .or_else(|| raw.strip_prefix('R'))
        .or_else(|| raw.strip_prefix('f'))
        .or_else(|| raw.strip_prefix('F'))
        .unwrap_or(raw)
        .trim();
    let quote = raw.chars().next()?;
    if quote != '\'' && quote != '"' {
        return None;
    }
    let triple = raw.starts_with(&quote.to_string().repeat(3));
    let (start, end) = if triple { (3, 3) } else { (1, 1) };
    if raw.len() < start + end {
        return None;
    }
    let body = &raw[start..raw.len() - end];
    if triple && !raw.ends_with(&quote.to_string().repeat(3)) {
        return None;
    }
    if body.contains('{') && body.contains('}') && (raw.starts_with('f') || raw.starts_with('F')) {
        return None;
    }
    Some(
        body.replace("\\\"", "\"")
            .replace("\\'", "'")
            .replace("\\\\", "\\"),
    )
}

fn strip_outer_parens(raw: &str) -> &str {
    let raw = raw.trim();
    if raw.starts_with('(') && raw.ends_with(')') && raw.len() >= 2 {
        &raw[1..raw.len() - 1]
    } else {
        raw
    }
}

fn split_top_level(raw: &str, separator: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (index, ch) in raw.char_indices() {
        if let Some(current) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == current {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ if ch == separator && depth == 0 => {
                out.push(raw[start..index].trim().to_string());
                start = index + ch.len_utf8();
            }
            _ => {}
        }
    }
    out.push(raw[start..].trim().to_string());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
from fastapi import APIRouter
from rocketmq import FilterExpression, SimpleConsumer

router = APIRouter(prefix="/internal/v1/monitor-pool")
SETTING_CHANGED_TOPIC = "geo_setting_changed"

@router.post("/collect")
async def collect():
    return {}

class SettingChangeConsumer:
    def start(self):
        self._consumer = SimpleConsumer(
            config,
            "geo_py_setting_service",
            {SETTING_CHANGED_TOPIC: FilterExpression()},
        )
"#;

    #[test]
    fn extracts_fastapi_routes_and_rocketmq_consumer() {
        let parsed = parse_python("monitor_pool/api.py", SAMPLE).unwrap();
        assert!(parsed.routes.iter().any(|route| route.method == "POST"
            && route.path == "/internal/v1/monitor-pool/collect"
            && route.function == "collect"));
        assert!(
            parsed
                .consumers
                .iter()
                .any(|consumer| consumer.topic == "geo_setting_changed"
                    && consumer.class == "SettingChangeConsumer"
                    && consumer.function == "start"
                    && consumer.framework == "RocketMQ")
        );
    }

    #[test]
    fn links_python_consumer_to_java_gap() {
        let project = parse_python("mq/setting_consumer.py", SAMPLE).unwrap();
        let mut graph = FlowGraph {
            version: 1,
            entry_id: "entry".to_string(),
            language: "java".to_string(),
            nodes: vec![FlowNode {
                id: "gap".to_string(),
                kind: "consumer_gap".to_string(),
                label: "消费者未解析".to_string(),
                detail: "topic: geo_setting_changed".to_string(),
                file: "SettingService.java".to_string(),
                line: 1053,
                language: "java".to_string(),
                status: "unresolved".to_string(),
                confidence: 0.5,
                source_repo_id: None,
                artifacts: BTreeMap::from([(
                    "topic".to_string(),
                    "geo_setting_changed".to_string(),
                )]),
            }],
            edges: Vec::new(),
        };
        assert_eq!(attach_consumers(&mut graph, &project), 1);
        assert_eq!(graph.nodes[0].kind, "mq_consumer");
        assert_eq!(graph.nodes[0].language, "python");
        assert!(graph.nodes[0].label.contains("Python"));
    }
}
