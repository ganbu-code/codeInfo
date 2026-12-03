//! 提交审阅的业务流程图：把 Java AST 生成的 CFG 转成可比较、可点击的结构化节点/边。
//!
//! 这里不把 Java 源码翻译成 Mermaid，也不依赖前端文本 diff。CFG 提供真实的
//! if/switch/loop/try/return/throw 拓扑；本模块只负责给节点补业务标题、源码证据、
//! 中间件语义和置信度。无法确认的目标保留为 inferred/unresolved，不补造节点。

use crate::frontend::cfg::{CfgGraph, CfgNode};
use crate::frontend::interflow;
use crate::frontend::java::{ChainEntry, JavaProject};
use crate::frontend::review::{ReviewCodeLine, ReviewGraph, ReviewGraphEdge, ReviewGraphNode};
use crate::frontend::story;
use std::collections::{BTreeMap, BTreeSet};

const UNRESOLVED_CALL: &str = "调用目标未解析（可能为 JDK、第三方库或接口实现）";

pub fn build(project: &JavaProject, entry: &ChainEntry) -> ReviewGraph {
    build_with_focus(project, entry, &BTreeSet::new())
}

/// 提交审阅使用：命中本次提交方法时定向展开，确保非 Controller 文件里的
/// 条件、循环和中间件操作进入图表，而不是只留一个未展开调用节点。
pub fn build_with_focus(
    project: &JavaProject,
    entry: &ChainEntry,
    focus: &BTreeSet<String>,
) -> ReviewGraph {
    let cfg = if focus.is_empty() {
        interflow::build_business_flow(project, &entry.controller_fqn, &entry.method)
    } else {
        interflow::build_business_flow_focus(project, &entry.controller_fqn, &entry.method, focus)
    };
    if cfg.nodes.is_empty() {
        return ReviewGraph {
            truncated: true,
            incomplete: true,
            missing: vec!["入口方法的 Java AST/控制流未生成".to_string()],
            ..ReviewGraph::default()
        };
    }
    let mut chart = map_graph(project, entry, &cfg);
    let chart_budget = if focus.is_empty() { 110 } else { 280 };
    if cfg.nodes.len() > chart_budget {
        chart.missing.push(format!(
            "控制流节点 {} 个，超过画布预算 {chart_budget}；已保留结构，请用缩放/滚动查看",
            cfg.nodes.len()
        ));
    }
    chart.incomplete = cfg.truncated || !chart.missing.is_empty();
    chart
}

fn map_graph(project: &JavaProject, entry: &ChainEntry, cfg: &CfgGraph) -> ReviewGraph {
    let mut cfg = cfg.clone();
    flatten_boundaries(&mut cfg, &entry.controller_fqn, &entry.method);
    let cfg = &cfg;
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let table_by_node = table_map(cfg);
    let mut missing = BTreeSet::new();
    let mut mapped = BTreeMap::new();
    let stable = stable_ids(cfg);
    for node in &cfg.nodes {
        let Some(mut mapped_node) =
            map_node(project, entry, cfg, node, &table_by_node, &mut missing)
        else {
            continue;
        };
        mapped_node.id = stable
            .get(&node.id)
            .cloned()
            .unwrap_or_else(|| format!("chart:{}", node.id));
        mapped.insert(node.id.clone(), mapped_node.id.clone());
        nodes.push(mapped_node);
    }
    for edge in &cfg.edges {
        let Some(from) = mapped.get(&edge.from) else {
            continue;
        };
        let Some(to) = mapped.get(&edge.to) else {
            continue;
        };
        if from == to {
            continue;
        }
        let (kind, title) = edge_kind(edge.kind.as_str(), edge.label.as_str());
        let source = cfg
            .nodes
            .iter()
            .find(|node| node.id == edge.from)
            .map(source_evidence)
            .unwrap_or_default();
        let inferred_edge = edge.kind.ends_with("_inferred") || edge.kind == "dispatch";
        let certainty = if edge.kind == "exception" || inferred_edge {
            "inferred"
        } else {
            "confirmed"
        };
        edges.push(ReviewGraphEdge {
            id: format!("{from}->{to}:{kind}"),
            from: from.clone(),
            to: to.clone(),
            kind: kind.to_string(),
            title,
            file: String::new(),
            line: 0,
            evidence: source,
            confidence: if certainty == "confirmed" { 0.9 } else { 0.6 },
            certainty: certainty.to_string(),
            status: "unchanged".to_string(),
            ..ReviewGraphEdge::default()
        });
    }
    // CFG 节点被预算截断时，明确告诉页面缺什么，而不是静默少画。
    if cfg.truncated {
        missing.insert("深层调用被节点预算截断，保留为未展开调用".to_string());
    }
    ReviewGraph {
        nodes,
        edges,
        truncated: cfg.truncated,
        incomplete: !missing.is_empty(),
        missing: missing.into_iter().collect(),
    }
}

/// 跨方法展开会保留每个被调方法的 start/end 哨兵；这些不是业务步骤，
/// 在画布上会造成多个“开始/结束”。把内部哨兵折叠掉，边直接接到实际
/// 后继/异常出口，只保留入口方法自己的开始、结束和异常结束。
fn flatten_boundaries(cfg: &mut CfgGraph, class_fqn: &str, method: &str) {
    let root_owner = format!("{class_fqn}#{method}");
    let root_start = cfg
        .nodes
        .iter()
        .find(|node| node.kind == "start" && node.owner == root_owner)
        .map(|node| node.id.clone())
        .or_else(|| {
            cfg.nodes
                .iter()
                .find(|node| node.kind == "start")
                .map(|node| node.id.clone())
        });
    let root_end = cfg
        .nodes
        .iter()
        .find(|node| node.kind == "end" && node.owner == root_owner)
        .map(|node| node.id.clone())
        .or_else(|| {
            cfg.nodes
                .iter()
                .find(|node| node.kind == "end")
                .map(|node| node.id.clone())
        });
    let root_throw = cfg
        .nodes
        .iter()
        .find(|node| node.kind == "throw_end" && node.owner == root_owner)
        .map(|node| node.id.clone())
        .or_else(|| {
            cfg.nodes
                .iter()
                .find(|node| node.kind == "throw_end")
                .map(|node| node.id.clone())
        });
    let mut remove = BTreeSet::new();
    for node in &cfg.nodes {
        if root_start.as_deref() == Some(node.id.as_str())
            || root_end.as_deref() == Some(node.id.as_str())
            || root_throw.as_deref() == Some(node.id.as_str())
        {
            continue;
        }
        if matches!(node.kind.as_str(), "start" | "end" | "throw_end") {
            remove.insert(node.id.clone());
        }
    }
    if remove.is_empty() {
        return;
    }
    let mut edges = Vec::new();
    let old_edges = cfg.edges.clone();
    for edge in old_edges.iter().cloned() {
        if remove.contains(&edge.from) {
            continue;
        }
        if remove.contains(&edge.to) {
            // 被折叠节点的后继；开始节点只有后继，结束节点通常没有后继。
            let successors: Vec<_> = old_edges
                .iter()
                .filter(|next| next.from == edge.to)
                .cloned()
                .collect();
            if successors.is_empty() {
                if let Some(root_throw) = &root_throw
                    && edge.kind == "exception"
                    && edge.to != *root_throw
                {
                    let mut next = edge.clone();
                    next.to = root_throw.clone();
                    edges.push(next);
                }
            } else {
                for next in successors {
                    let mut bridged = next;
                    bridged.from = edge.from.clone();
                    if bridged.kind == "next" {
                        bridged.kind = edge.kind.clone();
                    }
                    edges.push(bridged);
                }
            }
            continue;
        }
        edges.push(edge);
    }
    cfg.edges = edges;
    cfg.nodes.retain(|node| !remove.contains(&node.id));
    // 去重，避免折叠多条路径后出现重复边。
    let mut seen = BTreeSet::new();
    cfg.edges.retain(|edge| {
        seen.insert(format!(
            "{}->{}:{}:{}",
            edge.from, edge.to, edge.kind, edge.label
        ))
    });
}

fn stable_ids(cfg: &CfgGraph) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for node in &cfg.nodes {
        let owner = if node.owner.is_empty() {
            format!("{}#{}", cfg.class, cfg.method)
        } else {
            node.owner.clone()
        };
        // 决策/循环/分支用“条件文本”作为稳定身份：条件不变时，前面插入
        // 新分支不会让后续所有判断都变成 modified；条件本身被改写时会先
        // 表现为 removed+added，由提交审阅合并阶段配对成 modified。
        // 行号移动完全不影响 ID。
        let semantic = match node.kind.as_str() {
            "decision" | "loop" | "switch" => format!(
                "{}:{}",
                node.kind,
                clean_condition(&node.label)
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
            "mapper" | "repository" | "external" => node.label.clone(),
            "return" | "throw" => node.kind.clone(),
            "start" | "end" | "throw_end" | "join" => node.kind.clone(),
            _ => node
                .calls
                .first()
                .map(|call| format!("{}.{}", call.receiver.as_deref().unwrap_or(""), call.method))
                .filter(|value| value != ".")
                .unwrap_or_else(|| process_business(&node.label)),
        };
        let key = format!("{owner}|{}|{semantic}", node.kind);
        let count = counts.entry(key.clone()).or_default();
        *count += 1;
        let id = if *count == 1 {
            format!("chart:{}", short_hash(&key))
        } else {
            format!("chart:{}#{}", short_hash(&key), count)
        };
        out.insert(node.id.clone(), id);
    }
    out
}

fn short_hash(value: &str) -> String {
    // FNV-1a：只为生成稳定、短的可读 ID，不承担加密职责。
    let mut hash = 0xcbf29ce484222325u64;
    for byte in value.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

fn map_node(
    project: &JavaProject,
    entry: &ChainEntry,
    cfg: &CfgGraph,
    node: &CfgNode,
    tables: &BTreeMap<String, String>,
    missing: &mut BTreeSet<String>,
) -> Option<ReviewGraphNode> {
    let source = source_evidence(node);
    let (kind, title, detail, business, certainty, artifacts) =
        classify(project, entry, cfg, node, tables, missing);
    let code = source_lines(project, node_file(cfg, node), node.line, 1);
    // table 节点从属于 Mapper 节点，避免在画布上出现“调用 → 表”两个业务步骤。
    if node.kind == "table" {
        return None;
    }
    Some(ReviewGraphNode {
        id: format!("chart:{}", node.id),
        kind: kind.to_string(),
        title,
        detail,
        file: node_file(cfg, node).to_string(),
        line: node.line,
        evidence: source,
        confidence: confidence(&certainty),
        certainty,
        status: "unchanged".to_string(),
        symbol: node.owner.clone(),
        business,
        code,
        artifacts,
        ..ReviewGraphNode::default()
    })
}

#[allow(clippy::type_complexity)]
fn classify(
    project: &JavaProject,
    entry: &ChainEntry,
    cfg: &CfgGraph,
    node: &CfgNode,
    tables: &BTreeMap<String, String>,
    missing: &mut BTreeSet<String>,
) -> (
    &'static str,
    String,
    String,
    String,
    String,
    BTreeMap<String, String>,
) {
    let source = node_text(node);
    let mut artifacts = BTreeMap::new();
    artifacts.insert("owner".to_string(), node.owner.clone());
    for (key, value) in &node.artifacts {
        artifacts.insert(key.clone(), value.clone());
    }
    if !node.file.is_empty() {
        artifacts.insert(
            "source".to_string(),
            format!("{}:{}", node_file(cfg, node), node.line),
        );
    }
    match node.kind.as_str() {
        "start" => (
            "start",
            format!("开始 · {} {}", entry.http_method, entry.path),
            node.detail.clone(),
            "接收请求".to_string(),
            "confirmed".to_string(),
            artifacts,
        ),
        "end" | "throw_end" => {
            let exception = node.kind == "throw_end";
            (
                if exception { "throw_end" } else { "end" },
                if exception {
                    "异常结束".to_string()
                } else {
                    "结束".to_string()
                },
                node.detail.clone(),
                if exception {
                    "异常退出".to_string()
                } else {
                    "流程结束".to_string()
                },
                "confirmed".to_string(),
                artifacts,
            )
        }
        "decision" => {
            let condition = clean_condition(&node.label);
            (
                "decision",
                condition.clone(),
                format!("条件判断 · {}", node.detail),
                "判断条件".to_string(),
                "confirmed".to_string(),
                artifacts,
            )
        }
        "loop" => {
            let condition = clean_condition(&node.label);
            (
                "loop",
                condition.clone(),
                format!("循环条件 · {}", node.detail),
                "循环/重试".to_string(),
                "confirmed".to_string(),
                artifacts,
            )
        }
        "switch" => (
            "switch",
            clean_condition(&node.label),
            format!("多分支选择 · {}", node.detail),
            "按值分支".to_string(),
            "confirmed".to_string(),
            artifacts,
        ),
        "join" => (
            "join",
            "汇合".to_string(),
            node.detail.clone(),
            "路径汇合".to_string(),
            "confirmed".to_string(),
            artifacts,
        ),
        "return" => (
            "return",
            "返回结果".to_string(),
            source,
            "结束当前方法".to_string(),
            "confirmed".to_string(),
            artifacts,
        ),
        "throw" => (
            "throw",
            "异常退出".to_string(),
            source,
            "抛出异常".to_string(),
            "confirmed".to_string(),
            artifacts,
        ),
        "try" => (
            "process",
            "进入 try".to_string(),
            source,
            "执行受保护逻辑".to_string(),
            "confirmed".to_string(),
            artifacts,
        ),
        "mapper" | "repository" => {
            let table = tables.get(&node.id).cloned().or_else(|| {
                node.detail
                    .split("→")
                    .nth(1)
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(ToString::to_string)
            });
            if let Some(table) = &table {
                artifacts.insert("table".to_string(), table.clone());
            } else {
                missing.insert("数据库表名未解析".to_string());
            }
            let write = is_write_method(&node.label);
            (
                "db",
                format!(
                    "{} {}",
                    if write { "写入" } else { "读取" },
                    table.as_deref().unwrap_or("数据库")
                ),
                node.detail.clone(),
                if write {
                    "保存数据"
                } else {
                    "查询数据"
                }
                .to_string(),
                if table.is_some() {
                    "confirmed"
                } else {
                    "inferred"
                }
                .to_string(),
                artifacts,
            )
        }
        "external" => (
            "external",
            format!("调用外部服务 {}", short_class(&node.label)),
            node.detail.clone(),
            "外部依赖调用".to_string(),
            "inferred".to_string(),
            artifacts,
        ),
        _ if node
            .calls
            .iter()
            .any(|call| middleware_kind(call).is_some()) =>
        {
            let Some((call, middleware)) = node
                .calls
                .iter()
                .find_map(|call| middleware_kind(call).map(|kind| (call, kind)))
            else {
                return process_facts(node, cfg, missing, artifacts);
            };
            let value = call.arg_values.first().cloned().unwrap_or_default();
            let resolved = resolve_value(project, &node.owner, &value);
            match middleware {
                "mq" => {
                    let topic = resolved.clone().unwrap_or_else(|| value.clone());
                    if topic.is_empty() {
                        missing.insert("MQ topic 未解析".to_string());
                    } else {
                        artifacts.insert("topic".to_string(), topic.clone());
                    }
                    (
                        "mq",
                        if topic.is_empty() {
                            "发送 MQ 消息".to_string()
                        } else {
                            format!("发送 MQ · {topic}")
                        },
                        format!("{} · {}", call.method, UNRESOLVED_CALL),
                        "异步发送消息".to_string(),
                        if topic.is_empty() {
                            "inferred"
                        } else {
                            "confirmed"
                        }
                        .to_string(),
                        artifacts,
                    )
                }
                "redis" => {
                    let key = resolved.clone().unwrap_or_else(|| value.clone());
                    if key.is_empty() {
                        missing.insert("Redis 键名未解析".to_string());
                    } else {
                        artifacts.insert("key".to_string(), key.clone());
                    }
                    (
                        "redis",
                        if is_write_call(&call.method) {
                            "写入 Redis 缓存".to_string()
                        } else {
                            "读取 Redis 缓存".to_string()
                        },
                        source,
                        "缓存操作".to_string(),
                        if key.is_empty() {
                            "inferred"
                        } else {
                            "confirmed"
                        }
                        .to_string(),
                        artifacts,
                    )
                }
                _ => (
                    "external",
                    format!("调用 {}", call.method),
                    format!("外部调用 {}", call.method),
                    "外部调用".to_string(),
                    "inferred".to_string(),
                    artifacts,
                ),
            }
        }
        _ => process_facts(node, cfg, missing, artifacts),
    }
}

fn process_facts(
    node: &CfgNode,
    cfg: &CfgGraph,
    missing: &mut BTreeSet<String>,
    artifacts: BTreeMap<String, String>,
) -> (
    &'static str,
    String,
    String,
    String,
    String,
    BTreeMap<String, String>,
) {
    let (business, mut certainty) = call_business(node);
    if node.certainty == "unresolved" {
        certainty = "unresolved".to_string();
    } else if node.certainty == "inferred" {
        certainty = "inferred".to_string();
    }
    if node.kind == "call" && certainty == "unresolved" {
        missing.insert(format!(
            "{}:{} {UNRESOLVED_CALL} · {}",
            node_file(cfg, node),
            node.line,
            if node.detail.is_empty() {
                "实现目标未解析"
            } else {
                node.detail.as_str()
            }
        ));
    }
    (
        "process",
        business.clone(),
        business.clone(),
        business,
        certainty,
        artifacts,
    )
}

fn call_business(node: &CfgNode) -> (String, String) {
    let Some(call) = node.calls.first() else {
        return (process_business(&node.label), "confirmed".to_string());
    };
    let method = call.method.as_str();
    let receiver = call.receiver.as_deref().unwrap_or("");
    let business = if method == "complete" && receiver.to_ascii_lowercase().contains("future") {
        "完成异步等待".to_string()
    } else if method == "get" && receiver.to_ascii_lowercase().contains("future") {
        "等待异步结果".to_string()
    } else if method == "publish"
        || method == "send"
        || method == "convertAndSend"
        || method == "syncSend"
    {
        "发送消息".to_string()
    } else if method.eq_ignore_ascii_case("put")
        || method.eq_ignore_ascii_case("add")
        || method.eq_ignore_ascii_case("append")
        || method.eq_ignore_ascii_case("addAll")
    {
        if receiver.is_empty() {
            "写入集合".to_string()
        } else {
            format!("写入 {receiver}")
        }
    } else if method.eq_ignore_ascii_case("get")
        || method.eq_ignore_ascii_case("find")
        || method.eq_ignore_ascii_case("query")
        || method.eq_ignore_ascii_case("load")
        || method.eq_ignore_ascii_case("read")
    {
        if receiver.is_empty() {
            "读取数据".to_string()
        } else {
            format!("读取 {receiver}")
        }
    } else if method.eq_ignore_ascii_case("set")
        || method.eq_ignore_ascii_case("setId")
        || method.starts_with("set")
    {
        if receiver.is_empty() {
            "设置字段".to_string()
        } else {
            format!("设置 {receiver}")
        }
    } else if method.eq_ignore_ascii_case("valueOf")
        || method.eq_ignore_ascii_case("parse")
        || method.eq_ignore_ascii_case("toString")
        || method.eq_ignore_ascii_case("toJsonString")
        || method.eq_ignore_ascii_case("format")
    {
        "转换数据格式".to_string()
    } else if method.eq_ignore_ascii_case("require")
        || method.eq_ignore_ascii_case("validate")
        || method.eq_ignore_ascii_case("check")
    {
        "校验依赖".to_string()
    } else if let Some(action) = call_action(method) {
        action
    } else {
        story::goal_for_method(method)
    };
    let certainty = if receiver.is_empty() && method.is_empty() {
        "unresolved"
    } else {
        "confirmed"
    };
    (business, certainty.to_string())
}

fn call_action(method: &str) -> Option<String> {
    let verbs: [(&str, &str); 12] = [
        ("tryAcquire", "获取"),
        ("acquire", "获取"),
        ("release", "释放"),
        ("reopen", "重开"),
        ("resume", "恢复"),
        ("finish", "完成"),
        ("cancel", "取消"),
        ("settle", "结算"),
        ("forEach", "遍历"),
        ("max", "计算上限"),
        ("warn", "记录告警"),
        ("now", "读取当前时间"),
    ];
    for (prefix, verb) in verbs {
        if method.eq_ignore_ascii_case(prefix)
            || (method.len() > prefix.len()
                && method[..prefix.len()].eq_ignore_ascii_case(prefix)
                && method[prefix.len()..]
                    .chars()
                    .next()
                    .is_some_and(char::is_uppercase))
        {
            let object = method[prefix.len()..].trim_start_matches('_');
            if object.is_empty() {
                return Some(verb.to_string());
            }
            let mut words = String::new();
            for (index, ch) in object.chars().enumerate() {
                if index > 0 && ch.is_uppercase() {
                    words.push(' ');
                }
                words.push(ch);
            }
            return Some(format!("{verb} {words}"));
        }
    }
    if method.eq_ignore_ascii_case("of") {
        return Some("构建业务对象".to_string());
    }
    None
}

fn process_business(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    if lower.contains("new linkedhashmap") || lower.contains("new hashmap") {
        "组装请求参数".to_string()
    } else if lower.contains("string.valueof") || lower.contains("parse") {
        "转换参数".to_string()
    } else if lower.contains("new arraylist") || lower.contains("list<") {
        "整理列表".to_string()
    } else if lower.contains("new ") {
        "创建对象".to_string()
    } else {
        "处理数据".to_string()
    }
}

fn middleware_kind(call: &crate::frontend::cfg::CfgCall) -> Option<&'static str> {
    let receiver = call.receiver.as_deref().unwrap_or("").to_ascii_lowercase();
    let method = call.method.to_ascii_lowercase();
    if receiver.contains("kafka")
        || receiver.contains("rocket")
        || receiver.contains("rabbit")
        || receiver.contains("amqp")
        || receiver.contains("mq")
        || receiver.contains("template")
        || matches!(
            method.as_str(),
            "send" | "publish" | "convertandsend" | "syncsend"
        )
    {
        return Some("mq");
    }
    if receiver.contains("redis")
        || receiver.contains("cache")
        || receiver.contains("redistemplate")
    {
        return Some("redis");
    }
    if receiver.contains("client")
        || receiver.contains("feign")
        || receiver.contains("http")
        || receiver.contains("remote")
    {
        return Some("external");
    }
    None
}

fn edge_kind(kind: &str, label: &str) -> (&'static str, String) {
    match kind {
        "true" => (
            "condition",
            if label.is_empty() {
                "是".to_string()
            } else {
                label.to_string()
            },
        ),
        "false" => (
            "condition",
            if label.is_empty() {
                "否".to_string()
            } else {
                label.to_string()
            },
        ),
        "case" => (
            "case",
            if label.is_empty() {
                "case".to_string()
            } else {
                label.to_string()
            },
        ),
        "loop" | "continue" => (
            "loop",
            if label.is_empty() {
                "循环回边".to_string()
            } else {
                label.to_string()
            },
        ),
        "exception" => (
            "exception",
            if label.is_empty() {
                "异常".to_string()
            } else {
                label.to_string()
            },
        ),
        "call" | "call_inferred" | "dispatch_inferred" => ("call", label.to_string()),
        _ => ("sequence", label.to_string()),
    }
}

fn table_map(cfg: &CfgGraph) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for edge in &cfg.edges {
        if edge.kind != "read" && edge.kind != "write" {
            continue;
        }
        let Some(to) = cfg
            .nodes
            .iter()
            .find(|node| node.id == edge.to && node.kind == "table")
        else {
            continue;
        };
        out.insert(edge.from.clone(), to.label.clone());
    }
    out
}

fn node_text(node: &CfgNode) -> String {
    if node.detail.is_empty() {
        node.label.clone()
    } else {
        node.detail.clone()
    }
}

fn source_evidence(node: &CfgNode) -> String {
    format!("{}:{} · {}", node.file, node.line, node_text(node))
}

fn node_file<'a>(cfg: &'a CfgGraph, node: &'a CfgNode) -> &'a str {
    if node.file.is_empty() {
        &cfg.file
    } else {
        &node.file
    }
}

fn source_lines(
    project: &JavaProject,
    file: &str,
    line: usize,
    limit: usize,
) -> Vec<ReviewCodeLine> {
    if project.root.as_os_str().is_empty() || file.is_empty() || line == 0 {
        return Vec::new();
    }
    let Ok(text) = std::fs::read_to_string(project.root.join(file)) else {
        return Vec::new();
    };
    text.lines()
        .enumerate()
        .skip(line.saturating_sub(1))
        .take(limit)
        .map(|(index, text)| ReviewCodeLine {
            line: index + 1,
            text: text.trim().to_string(),
        })
        .collect()
}

fn clean_condition(value: &str) -> String {
    let value = value.trim();
    let cleaned = value
        .strip_prefix("if (")
        .or_else(|| value.strip_prefix("switch ("))
        .unwrap_or(value);
    let value = cleaned.trim_end_matches(')').trim();
    if value.is_empty() {
        "条件".to_string()
    } else {
        value.to_string()
    }
}

fn short_class(value: &str) -> String {
    value.rsplit('.').next().unwrap_or(value).to_string()
}

fn confidence(certainty: &str) -> f64 {
    match certainty {
        "confirmed" => 0.9,
        "inferred" => 0.6,
        _ => 0.3,
    }
}

fn is_write_method(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    [
        "save", "insert", "create", "update", "delete", "remove", "batch", "write",
    ]
    .iter()
    .any(|prefix| lower.contains(prefix))
}

fn is_write_call(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    [
        "set",
        "put",
        "delete",
        "remove",
        "increment",
        "expire",
        "save",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix))
}

fn resolve_value(project: &JavaProject, owner: &str, value: &str) -> Option<String> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    if value.starts_with('"') && value.ends_with('"') && value.len() >= 2 {
        return Some(value.trim_matches('"').to_string());
    }
    let (class_fqn, _) = owner.split_once('#')?;
    let class = project.class(class_fqn)?;
    project.resolve_constant(class, value)
}
