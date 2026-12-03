//! 统一流程图 IR。
//!
//! Java 的 ChainView 先映射成 FlowGraph；后续 Python adapter 也输出同一套
//! FlowNode/FlowEdge，前端只认识这套结构，不再依赖某种语言的调用链细节。

use serde::Serialize;
use std::collections::BTreeMap;

use crate::frontend::java::{ChainEdge, ChainNode, ChainView};

#[derive(Clone, Debug, Default, Serialize)]
pub struct FlowGraph {
    pub version: u32,
    pub entry_id: String,
    pub language: String,
    pub nodes: Vec<FlowNode>,
    pub edges: Vec<FlowEdge>,
}

#[derive(Clone, Debug, Serialize)]
pub struct FlowNode {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub detail: String,
    pub file: String,
    pub line: usize,
    pub language: String,
    pub status: String,
    pub confidence: f64,
    /// 节点源码所属仓库；跨语言链接后 Python 节点不能再用 Java 仓库打开。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_repo_id: Option<i64>,
    /// topic、消息体、事件类型、消费组等结构化语义。
    pub artifacts: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct FlowEdge {
    pub from: String,
    pub to: String,
    pub kind: String,
    pub evidence: String,
    pub confidence: f64,
}

impl FlowGraph {
    pub fn from_chain(chain: &ChainView) -> Self {
        Self {
            version: 1,
            entry_id: chain.entry.id.clone(),
            language: "java".to_string(),
            nodes: chain
                .nodes
                .iter()
                .map(flow_node_from_chain)
                .collect::<Vec<_>>(),
            edges: chain
                .edges
                .iter()
                .map(flow_edge_from_chain)
                .collect::<Vec<_>>(),
        }
    }
}

fn flow_node_from_chain(node: &ChainNode) -> FlowNode {
    let artifacts = artifacts(&node.detail);
    FlowNode {
        id: node.id.clone(),
        kind: node_kind(&node.kind),
        label: node.label.clone(),
        detail: node.detail.clone(),
        file: node.file.clone(),
        line: node.line,
        language: "java".to_string(),
        status: node.status.clone(),
        confidence: node.confidence,
        source_repo_id: None,
        artifacts,
    }
}

fn flow_edge_from_chain(edge: &ChainEdge) -> FlowEdge {
    FlowEdge {
        from: edge.from.clone(),
        to: edge.to.clone(),
        kind: edge_kind(&edge.kind),
        evidence: edge.evidence.clone(),
        confidence: edge.confidence,
    }
}

fn node_kind(kind: &str) -> String {
    match kind {
        "entry" => "http_entry",
        "method" => "business",
        "mapper" | "repository" => "data_access",
        "table" => "table",
        "cache" => "cache",
        "external" => "external",
        "mq" => "mq_producer",
        "consumer" => "mq_consumer",
        "consumer_gap" => "consumer_gap",
        "unresolved" => "unresolved",
        other => other,
    }
    .to_string()
}

fn edge_kind(kind: &str) -> String {
    match kind {
        "ENTRY" => "entry",
        "CALL" | "CALL_IMPL" | "CALL_INTERFACE" => "call",
        "READS" => "read",
        "WRITES" => "write",
        "CACHES" => "cache",
        "EXTERNAL" => "external",
        "PUBLISHES" => "publish",
        "CONSUMES" => "consume",
        "UNRESOLVED" => "unresolved",
        other => other,
    }
    .to_string()
}

fn artifacts(detail: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for part in detail.split('·') {
        let Some((key, value)) = part.split_once(':') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        if key.is_empty() || value.is_empty() {
            continue;
        }
        let normalized = match key {
            "topic" | "Topic" => "topic",
            "消息体" | "载荷" => "message_type",
            "事件类型" => "event_type",
            "聚合" => "aggregate",
            "group" | "consumerGroup" | "消费组" => "consumer_group",
            _ => continue,
        };
        out.entry(normalized.to_string())
            .or_insert_with(|| value.to_string());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::java::ChainView;

    fn chain(nodes: Vec<ChainNode>, edges: Vec<ChainEdge>) -> ChainView {
        ChainView {
            entry: crate::frontend::java::ChainEntry {
                id: "GET /demo::DemoController".to_string(),
                http_method: "GET".to_string(),
                path: "/demo".to_string(),
                controller: "DemoController".to_string(),
                controller_fqn: "com.acme.DemoController".to_string(),
                method: "demo".to_string(),
                file: "DemoController.java".to_string(),
                line: 1,
                feature: "Demo".to_string(),
                business_goal: "演示".to_string(),
                policy: Default::default(),
            },
            nodes,
            edges,
            tables: Vec::new(),
            side_effects: Vec::new(),
            unresolved: Vec::new(),
            jvm: BTreeMap::new(),
            jvm_classes: 0,
            method_info: BTreeMap::new(),
            story: Default::default(),
        }
    }

    #[test]
    fn maps_chain_to_unified_flow_graph() {
        let graph = FlowGraph::from_chain(&chain(
            vec![
                ChainNode {
                    id: "entry".to_string(),
                    kind: "entry".to_string(),
                    label: "GET /demo".to_string(),
                    detail: "Demo".to_string(),
                    file: "DemoController.java".to_string(),
                    line: 1,
                    confidence: 1.0,
                    status: "resolved".to_string(),
                },
                ChainNode {
                    id: "mq:1".to_string(),
                    kind: "mq".to_string(),
                    label: "发送 demo".to_string(),
                    detail: "topic: geo_demo · 消息体: Map".to_string(),
                    file: "DemoService.java".to_string(),
                    line: 2,
                    confidence: 0.8,
                    status: "resolved".to_string(),
                },
            ],
            vec![ChainEdge {
                from: "entry".to_string(),
                to: "mq:1".to_string(),
                kind: "PUBLISHES".to_string(),
                evidence: "DemoController.java:2".to_string(),
                confidence: 0.8,
            }],
        ));
        assert_eq!(graph.language, "java");
        assert_eq!(graph.nodes[0].kind, "http_entry");
        assert_eq!(graph.nodes[1].kind, "mq_producer");
        assert_eq!(graph.nodes[1].artifacts.get("topic").unwrap(), "geo_demo");
        assert_eq!(graph.nodes[1].artifacts.get("message_type").unwrap(), "Map");
        assert_eq!(graph.edges[0].kind, "publish");
    }
}
