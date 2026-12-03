//! 业务故事：把方法级调用树压成可读阶段。
//! 标题由方法名做规则化动词/对象拆分，不调用 LLM，也不生成不存在的业务语义。

use crate::frontend::java::{ChainEdge, ChainEntry, ChainNode, JavaBranch, MethodInfo};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[derive(Clone, Debug, Default, Serialize)]
pub struct Story {
    pub summary: StorySummary,
    pub stages: Vec<StoryStage>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct StorySummary {
    pub steps: usize,
    pub read_tables: usize,
    pub write_tables: usize,
    pub caches: usize,
    pub externals: usize,
    pub unresolved: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct StoryStage {
    pub index: usize,
    pub params: Vec<String>,
    pub returns: String,
    pub branches: Vec<JavaBranch>,
    pub phase: String,
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub evidence: String,
    pub confidence: f64,
    pub risk: bool,
}

pub fn build(
    entry: &ChainEntry,
    nodes: &[ChainNode],
    edges: &[ChainEdge],
    method_info: &BTreeMap<String, MethodInfo>,
) -> Story {
    let by_id: HashMap<&str, &ChainNode> =
        nodes.iter().map(|node| (node.id.as_str(), node)).collect();
    let mut children: HashMap<&str, Vec<&ChainEdge>> = HashMap::new();
    for edge in edges {
        children.entry(edge.from.as_str()).or_default().push(edge);
    }
    let mut stages: Vec<StoryStage> = Vec::new();
    let mut visited = HashSet::new();
    let mut read_tables = BTreeSet::new();
    let mut write_tables = BTreeSet::new();
    let mut caches = 0;
    let mut externals = 0;
    let mut unresolved = 0;

    if let Some(node) = by_id.get("entry") {
        push_stage(
            &mut stages,
            "request",
            "entry",
            format!("接收 {} {}", entry.http_method, entry.path),
            format!("{} · {}.{}", entry.feature, entry.controller, entry.method),
            evidence(node),
            node.confidence,
            false,
        );
        visited.insert("entry".to_string());
        walk(
            "entry",
            0,
            &by_id,
            &children,
            method_info,
            &mut visited,
            &mut stages,
            &mut read_tables,
            &mut write_tables,
            &mut caches,
            &mut externals,
            &mut unresolved,
        );
    }
    push_stage(
        &mut stages,
        "response",
        "response",
        "返回响应".to_string(),
        format!(
            "{} {} · 读取 {} 张表，写入 {} 张表",
            entry.http_method,
            entry.path,
            read_tables.len(),
            write_tables.len()
        ),
        format!("{}:{}", entry.file, entry.line),
        1.0,
        false,
    );
    let controller_method = format!("{}.{}", entry.controller, entry.method);
    stages.retain(|stage| !(stage.kind == "method" && stage.detail == controller_method));
    stages = merge_data_into_step(stages);
    for (index, stage) in stages.iter_mut().enumerate() {
        stage.index = index + 1;
    }
    Story {
        summary: StorySummary {
            steps: stages.len(),
            read_tables: read_tables.len(),
            write_tables: write_tables.len(),
            caches,
            externals,
            unresolved,
        },
        stages,
    }
}

#[allow(clippy::too_many_arguments)]
fn walk(
    id: &str,
    depth: usize,
    by_id: &HashMap<&str, &ChainNode>,
    children: &HashMap<&str, Vec<&ChainEdge>>,
    method_info: &BTreeMap<String, MethodInfo>,
    visited: &mut HashSet<String>,
    stages: &mut Vec<StoryStage>,
    read_tables: &mut BTreeSet<String>,
    write_tables: &mut BTreeSet<String>,
    caches: &mut usize,
    externals: &mut usize,
    unresolved: &mut usize,
) {
    if depth > 12 {
        return;
    }
    for edge in children.get(id).into_iter().flatten() {
        let Some(node) = by_id.get(edge.to.as_str()) else {
            continue;
        };
        if node.kind == "table" || !visited.insert(node.id.clone()) {
            continue;
        }
        match node.kind.as_str() {
            "method" => {
                if depth <= 1 || has_effect(&node.id, by_id, children, depth) {
                    let (title, detail) = method_title(node);
                    push_stage(
                        stages,
                        "process",
                        "method",
                        title,
                        detail,
                        evidence(node),
                        node.confidence,
                        false,
                    );
                    if let Some(last) = stages.last_mut()
                        && let Some(info) = method_info.get(&node.id)
                    {
                        last.params = info.params.clone();
                        last.returns = info.returns.clone();
                        last.branches = info.branches.clone();
                    }
                }
                walk(
                    &node.id,
                    depth + 1,
                    by_id,
                    children,
                    method_info,
                    visited,
                    stages,
                    read_tables,
                    write_tables,
                    caches,
                    externals,
                    unresolved,
                );
            }
            "mapper" | "repository" => {
                let mut tables = Vec::new();
                let mut write = false;
                for child in children.get(node.id.as_str()).into_iter().flatten() {
                    if let Some(table) = by_id.get(child.to.as_str())
                        && table.kind == "table"
                    {
                        if child.kind == "WRITES" {
                            write = true;
                            write_tables.insert(table.label.clone());
                        } else {
                            read_tables.insert(table.label.clone());
                        }
                        tables.push(table.label.clone());
                        visited.insert(table.id.clone());
                    }
                }
                let action = if write { "写入表" } else { "读取表" };
                let target = if tables.is_empty() {
                    "表名未解析".to_string()
                } else {
                    tables.join("、")
                };
                let title = format!("{action} {target}");
                if !stages
                    .iter()
                    .any(|stage| stage.kind == "data" && stage.title == title)
                {
                    push_stage(
                        stages,
                        "data",
                        "data",
                        title,
                        format!("{} · {}", node.label, node.detail),
                        evidence(node),
                        node.confidence,
                        false,
                    );
                }
            }
            "mq" => {
                push_stage(
                    stages,
                    "message",
                    "mq",
                    node.label.clone(),
                    node.detail.clone(),
                    evidence(node),
                    node.confidence,
                    false,
                );
                walk(
                    &node.id,
                    depth + 1,
                    by_id,
                    children,
                    method_info,
                    visited,
                    stages,
                    read_tables,
                    write_tables,
                    caches,
                    externals,
                    unresolved,
                );
            }
            "consumer" => {
                push_stage(
                    stages,
                    "message",
                    "consumer",
                    node.label.clone(),
                    node.detail.clone(),
                    evidence(node),
                    node.confidence,
                    false,
                );
            }
            "consumer_gap" => {
                *unresolved += 1;
                push_stage(
                    stages,
                    "risk",
                    "unresolved",
                    "消费者未解析".to_string(),
                    node.detail.clone(),
                    evidence(node),
                    0.0,
                    true,
                );
            }
            "cache" => {
                *caches += 1;
                push_stage(
                    stages,
                    "effect",
                    "cache",
                    "缓存操作".to_string(),
                    format!("{} · {}", node.label, node.detail),
                    evidence(node),
                    node.confidence,
                    false,
                );
            }
            "external" => {
                *externals += 1;
                push_stage(
                    stages,
                    "effect",
                    "external",
                    "调用外部服务".to_string(),
                    format!("{} · {}", node.label, node.detail),
                    evidence(node),
                    node.confidence,
                    false,
                );
            }
            "unresolved" => {
                *unresolved += 1;
                push_stage(
                    stages,
                    "risk",
                    "unresolved",
                    "未解析目标".to_string(),
                    format!("{} · 工具不会猜测这条边", node.label),
                    evidence(node),
                    0.0,
                    true,
                );
            }
            _ => {}
        }
    }
}

fn method_title(node: &ChainNode) -> (String, String) {
    let method = node.label.rsplit('.').next().unwrap_or(&node.label);
    (goal_for_method(method), node.label.clone())
}

pub fn goal_for_method(method: &str) -> String {
    let nouns = [
        ("context", "读取当前上下文"),
        ("me", "读取当前用户"),
        ("profile", "读取个人资料"),
        ("info", "读取概要信息"),
        ("detail", "查看详情"),
        ("overview", "查看总览"),
    ];
    if let Some((_, label)) = nouns
        .iter()
        .find(|(name, _)| method.eq_ignore_ascii_case(name))
    {
        return (*label).to_string();
    }
    let verbs = [
        ("resolve", "解析"),
        ("require", "准备"),
        ("latest", "读取"),
        ("analyze", "分析"),
        ("execute", "执行"),
        ("run", "执行"),
        ("refresh", "刷新"),
        ("parse", "解析"),
        ("load", "加载"),
        ("find", "查找"),
        ("query", "查询"),
        ("search", "搜索"),
        ("select", "查询"),
        ("list", "列出"),
        ("get", "读取"),
        ("read", "读取"),
        ("count", "统计"),
        ("save", "保存"),
        ("insert", "新增"),
        ("create", "创建"),
        ("update", "更新"),
        ("delete", "删除"),
        ("remove", "删除"),
        ("build", "构建"),
        ("convert", "转换"),
        ("calculate", "计算"),
        ("compute", "计算"),
        ("aggregate", "聚合"),
        ("check", "校验"),
        ("validate", "校验"),
        ("handle", "处理"),
        ("process", "处理"),
        ("send", "发送"),
        ("publish", "发布"),
        ("record", "记录"),
        ("stats", "统计"),
        ("stat", "统计"),
    ];
    for (prefix, verb) in verbs {
        if let Some(head) = method.get(..prefix.len())
            && head.eq_ignore_ascii_case(prefix)
            && method
                .get(prefix.len()..)
                .and_then(|tail| tail.chars().next())
                .is_none_or(|character| character.is_uppercase())
        {
            let object = humanize(method.get(prefix.len()..).unwrap_or(""));
            let title = if object.is_empty() {
                verb.to_string()
            } else {
                format!("{verb} {object}")
            };
            return title;
        }
    }
    format!("处理 {}", humanize(method))
}

fn merge_data_into_step(stages: Vec<StoryStage>) -> Vec<StoryStage> {
    let mut merged: Vec<StoryStage> = Vec::new();
    for stage in stages {
        if stage.kind == "data"
            && let Some(previous) = merged.last_mut()
            && previous.kind == "method"
            && previous.phase == "process"
        {
            let table = stage
                .title
                .trim_start_matches("读取表 ")
                .trim_start_matches("写入表 ");
            previous.title = format!("{} · {}", previous.title, table);
            previous.detail = format!("{}；{}", previous.detail, stage.detail);
            previous.evidence = format!("{}；{}", previous.evidence, stage.evidence);
            previous.confidence = previous.confidence.min(stage.confidence);
            continue;
        }
        merged.push(stage);
    }
    merged
}

fn has_effect(
    id: &str,
    by_id: &HashMap<&str, &ChainNode>,
    children: &HashMap<&str, Vec<&ChainEdge>>,
    depth: usize,
) -> bool {
    if depth > 10 {
        return false;
    }
    children.get(id).into_iter().flatten().any(|edge| {
        let Some(node) = by_id.get(edge.to.as_str()) else {
            return false;
        };
        matches!(
            node.kind.as_str(),
            "mapper" | "repository" | "cache" | "external" | "unresolved" | "table"
        ) || (node.kind == "method" && has_effect(&node.id, by_id, children, depth + 1))
    })
}

fn humanize(name: &str) -> String {
    let mut out = String::new();
    let mut previous_lower = false;
    for character in name.chars() {
        if character == '_' || character == '-' {
            out.push(' ');
            previous_lower = false;
            continue;
        }
        if character.is_uppercase() && previous_lower {
            out.push(' ');
        }
        out.push(character);
        previous_lower = character.is_lowercase() || character.is_ascii_digit();
    }
    out.trim().to_string()
}

fn evidence(node: &ChainNode) -> String {
    format!("{}:{} · {}", node.file, node.line, node.detail)
}

#[allow(clippy::too_many_arguments)]
fn push_stage(
    stages: &mut Vec<StoryStage>,
    phase: &str,
    kind: &str,
    title: String,
    detail: String,
    evidence: String,
    confidence: f64,
    risk: bool,
) {
    stages.push(StoryStage {
        index: 0,
        params: Vec::new(),
        returns: String::new(),
        branches: Vec::new(),
        phase: phase.to_string(),
        kind: kind.to_string(),
        title,
        detail,
        evidence,
        confidence,
        risk,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str, kind: &str, label: &str, detail: &str) -> ChainNode {
        ChainNode {
            id: id.to_string(),
            kind: kind.to_string(),
            label: label.to_string(),
            detail: detail.to_string(),
            file: "src/Demo.java".to_string(),
            line: 10,
            confidence: 0.9,
            status: "resolved".to_string(),
        }
    }

    fn edge(from: &str, to: &str, kind: &str) -> ChainEdge {
        ChainEdge {
            from: from.to_string(),
            to: to.to_string(),
            kind: kind.to_string(),
            evidence: "src/Demo.java:10".to_string(),
            confidence: 0.9,
        }
    }

    #[test]
    fn derives_business_goals_from_method_names() {
        assert_eq!(goal_for_method("analyze"), "分析");
        assert_eq!(goal_for_method("getContext"), "读取 Context");
        assert_eq!(goal_for_method("context"), "读取当前上下文");
        assert_eq!(goal_for_method("resolveTenant"), "解析 Tenant");
    }

    #[test]
    fn compresses_helpers_and_merges_table_into_step() {
        let entry = ChainEntry {
            id: "POST /demo".to_string(),
            http_method: "POST".to_string(),
            path: "/demo".to_string(),
            controller: "DemoController".to_string(),
            controller_fqn: "com.acme.DemoController".to_string(),
            method: "run".to_string(),
            file: "src/DemoController.java".to_string(),
            line: 8,
            feature: "Demo".to_string(),
            business_goal: "执行 Demo".to_string(),
            policy: Default::default(),
        };
        let nodes = vec![
            node("entry", "entry", "POST /demo", "Demo · DemoController.run"),
            node(
                "method:controller",
                "method",
                "DemoController.run",
                "com.acme.DemoController",
            ),
            node(
                "method:service",
                "method",
                "DemoService.requireTenant",
                "com.acme.DemoService",
            ),
            node(
                "mapper:tenant",
                "mapper",
                "TenantMapper.selectOne",
                "Mapper → demo_tenant",
            ),
            node("table:demo_tenant", "table", "demo_tenant", "数据库表"),
            node(
                "method:helper",
                "method",
                "DemoService.firstNonBlank",
                "com.acme.DemoService",
            ),
        ];
        let edges = vec![
            edge("entry", "method:controller", "ENTRY"),
            edge("method:controller", "method:service", "CALL"),
            edge("method:service", "mapper:tenant", "CALL"),
            edge("mapper:tenant", "table:demo_tenant", "READS"),
            edge("method:service", "method:helper", "CALL"),
        ];
        let story = build(&entry, &nodes, &edges, &BTreeMap::new());
        assert_eq!(story.stages.len(), 3);
        assert_eq!(story.summary.read_tables, 1);
        assert_eq!(story.summary.steps, 3);
        assert!(
            story
                .stages
                .iter()
                .any(|stage| stage.title == "准备 Tenant · demo_tenant")
        );
        assert!(
            !story
                .stages
                .iter()
                .any(|stage| stage.title.contains("firstNonBlank"))
        );
    }
}
