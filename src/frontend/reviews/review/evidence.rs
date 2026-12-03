//! 图节点/边的证据格式化。
//!
//! 这些函数只把 ChainNode 的 detail 拆成可展示的标题和 artifacts，
//! 不参与构建；放在独立模块避免 review.rs 继续膨胀。

use super::*;

pub(super) fn certainty(confidence: f64, status: &str) -> String {
    if status == "unresolved" || confidence < 0.55 {
        "unresolved".to_string()
    } else if confidence >= 0.85 {
        "confirmed".to_string()
    } else {
        "inferred".to_string()
    }
}

pub(super) fn graph_node_title(
    node: &ChainNode,
    chain: &ChainView,
    incoming: &str,
) -> (String, BTreeMap<String, String>) {
    let mut artifacts = BTreeMap::new();
    let title = match node.kind.as_str() {
        "entry" => {
            let goal = if chain.entry.business_goal.is_empty() {
                chain.entry.feature.clone()
            } else {
                chain.entry.business_goal.clone()
            };
            artifacts.insert("http_method".to_string(), chain.entry.http_method.clone());
            artifacts.insert("route".to_string(), chain.entry.path.clone());
            format!(
                "{} {} · {}",
                chain.entry.http_method, chain.entry.path, goal
            )
        }
        "table" => {
            let action = if incoming == "WRITES" {
                "写入 MySQL"
            } else {
                "读取 MySQL"
            };
            artifacts.insert("table".to_string(), node.label.clone());
            artifacts.insert(
                "operation".to_string(),
                if incoming == "WRITES" {
                    "write"
                } else {
                    "read"
                }
                .to_string(),
            );
            format!("{action} · {}", node.label)
        }
        "mq" => {
            let topic = detail_field(&node.detail, "topic");
            let message = detail_field(&node.detail, "消息体");
            if !topic.is_empty() {
                artifacts.insert("topic".to_string(), topic.clone());
            }
            if !message.is_empty() {
                artifacts.insert("message".to_string(), message.clone());
            }
            if topic.is_empty() || topic == "未解析" {
                format!("发送 MQ · topic 未解析 · {}", node.label)
            } else {
                format!("发送 MQ · topic: {topic}")
            }
        }
        "consumer" => {
            let topic = detail_field(&node.detail, "topic");
            let group = detail_field(&node.detail, "group");
            let class = detail_field(&node.detail, "class");
            if !topic.is_empty() {
                artifacts.insert("topic".to_string(), topic.clone());
            }
            if !group.is_empty() {
                artifacts.insert("group".to_string(), group.clone());
            }
            let class = if class.is_empty() {
                node.label
                    .strip_prefix("消费 ")
                    .unwrap_or(&node.label)
                    .to_string()
            } else {
                class
            };
            if !class.is_empty() {
                artifacts.insert("class".to_string(), class.clone());
            }
            format!("消费者 · {class}")
        }
        "consumer_gap" => {
            let topic = detail_field(&node.detail, "topic");
            if !topic.is_empty() {
                artifacts.insert("topic".to_string(), topic.clone());
            }
            format!("消费者未解析 · topic: {topic}")
        }
        "mapper" | "repository" => {
            artifacts.insert("method".to_string(), node.label.clone());
            node.label.clone()
        }
        "cache" => {
            let operation = node
                .label
                .strip_prefix("Redis ")
                .unwrap_or(&node.label)
                .to_string();
            artifacts.insert("operation".to_string(), operation.clone());
            format!("Redis {operation} · {}", node.detail)
        }
        "external" => format!("外部调用 · {}", node.label),
        "method" => {
            artifacts.insert("method".to_string(), node.label.clone());
            node.label.clone()
        }
        _ => node.label.clone(),
    };
    (title, artifacts)
}

pub(super) fn node_symbol(node: &ChainNode) -> String {
    match node.kind.as_str() {
        "entry" => node.detail.clone(),
        "method" | "mapper" | "repository" => node.label.clone(),
        "table" => node.label.clone(),
        "mq" | "consumer" | "consumer_gap" => detail_field(&node.detail, "topic"),
        _ => String::new(),
    }
}

pub(super) fn detail_field(detail: &str, key: &str) -> String {
    let marker = format!("{key}:");
    for part in detail.split(" · ") {
        let part = part.trim();
        if let Some(value) = part.strip_prefix(&marker) {
            return value.trim().to_string();
        }
        // 消费者 detail 里的 `Class#method` 没有 `class:` 前缀。
        if key == "class" && part.contains('#') && !part.starts_with('@') {
            return part.split('#').next().unwrap_or(part).trim().to_string();
        }
    }
    String::new()
}

pub(super) fn evidence_location(evidence: &str) -> (String, usize) {
    let head = evidence.split(" · ").next().unwrap_or(evidence);
    if let Some((file, line)) = head.rsplit_once(':')
        && !file.is_empty()
        && let Ok(line) = line.parse::<usize>()
    {
        return (file.to_string(), line);
    }
    (String::new(), 0)
}

pub(super) fn edge_title(kind: &str) -> &'static str {
    match kind {
        "ENTRY" => "HTTP 请求进入",
        "CALL" => "方法调用",
        "CALL_INTERFACE" => "接口调用",
        "CALL_IMPL" => "接口实现",
        "PUBLISHES" => "发送消息",
        "CONSUMES" => "消费消息",
        "READS" => "查询数据",
        "WRITES" => "写入数据",
        "CACHES" => "缓存操作",
        "EXTERNAL" => "外部调用",
        _ => "关系",
    }
}
