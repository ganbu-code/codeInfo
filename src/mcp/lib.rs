//! 只读 MCP stdio 服务。
//!
//! MCP 宿主（Claude Code / Cursor / DSH 等）启动 `codeinfo mcp` 后，通过
//! JSON-RPC 行协议调用工具。工具直接复用 codeInfo 的数据库和 ChainEngine，
//! 不要求 HTTP 服务常驻，也不修改仓库。

use crate::api::AppState;
use crate::core::config::Config;
use crate::core::db;
use crate::core::model::{Change, Repo};
use crate::frontend::{impact, jvm_exec};
use rusqlite::params;
use serde_json::{Value, json};
use std::io::{BufRead, BufWriter, Write};
use std::path::Path;
use std::sync::Arc;

const PROTOCOL_VERSIONS: &[&str] = &["2024-11-05", "2025-03-26", "2025-06-18"];

/// 运行 MCP stdio 事件循环。stdout 只允许 JSON-RPC，诊断信息写 stderr。
pub fn run_stdio(config: Arc<Config>) -> anyhow::Result<()> {
    let state = AppState::from_config(config)?;
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut output = BufWriter::new(stdout.lock());
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(response) = handle_message(&state, &line) {
            serde_json::to_writer(&mut output, &response)?;
            output.write_all(b"\n")?;
            output.flush()?;
        }
    }
    Ok(())
}

fn handle_message(state: &AppState, raw: &str) -> Option<Value> {
    let request: Value = match serde_json::from_str(raw) {
        Ok(request) => request,
        Err(error) => {
            return Some(rpc_error(
                Value::Null,
                -32700,
                &format!("JSON 解析失败: {error}"),
            ));
        }
    };
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    let method = request
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default();

    if method == "notifications/initialized" {
        return None;
    }

    let result = match method {
        "initialize" => Ok(initialize_result(request.get("params"))),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tool_definitions() })),
        "tools/call" => {
            let params = request.get("params").cloned().unwrap_or_else(|| json!({}));
            let name = params
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let arguments = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            Ok(call_tool(state, name, &arguments))
        }
        "resources/list" => Ok(json!({ "resources": [] })),
        "prompts/list" => Ok(json!({ "prompts": [] })),
        "" => Err((-32600, "缺少 method".to_string())),
        _ => Err((-32601, format!("不支持的方法: {method}"))),
    };

    if request.get("id").is_none() {
        return None;
    }
    Some(match result {
        Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
        Err((code, message)) => rpc_error(id, code, &message),
    })
}

fn initialize_result(params: Option<&Value>) -> Value {
    let requested = params
        .and_then(|params| params.get("protocolVersion"))
        .and_then(Value::as_str)
        .unwrap_or("2024-11-05");
    let version = if PROTOCOL_VERSIONS.contains(&requested) {
        requested
    } else {
        "2024-11-05"
    };
    json!({
        "protocolVersion": version,
        "capabilities": {
            "tools": { "listChanged": false }
        },
        "serverInfo": {
            "name": "codeinfo",
            "version": env!("CARGO_PKG_VERSION")
        },
        "instructions": "只读代码影响分析。先用 list_repositories 和 list_entrypoints 取得 repo_id 与 entry，再调用 get_impact、get_chain 或 get_jvm_trace。结果包含置信度、证据和未解析项。"
    })
}

fn rpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message }
    })
}

fn call_tool(state: &AppState, name: &str, arguments: &Value) -> Value {
    let result = match name {
        "list_repositories" => list_repositories(state),
        "list_entrypoints" => list_entrypoints(state, arguments),
        "get_impact" => get_impact(state, arguments),
        "get_chain" => get_chain(state, arguments),
        "get_jvm_trace" => get_jvm_trace(state, arguments),
        _ => Err(format!("未知工具: {name}")),
    };
    match result {
        Ok(value) => json!({
            "content": [{ "type": "text", "text": serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".to_string()) }],
            "structuredContent": value,
            "isError": false
        }),
        Err(message) => json!({
            "content": [{ "type": "text", "text": format!("错误: {message}") }],
            "isError": true
        }),
    }
}

fn list_repositories(state: &AppState) -> Result<Value, String> {
    let conn = state.db.read();
    let repos = db::all_repos(&conn).map_err(|error| error.to_string())?;
    let items = repos
        .into_iter()
        .map(|repo| {
            json!({
                "id": repo.id,
                "name": repo.name,
                "path": repo.path,
                "last_indexed_at": repo.last_indexed_at,
            })
        })
        .collect::<Vec<_>>();
    Ok(json!({ "repositories": items }))
}

fn list_entrypoints(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = load_repo(state, integer_arg(arguments, "repo_id")?)?;
    let entries = state
        .chains
        .entries(&state.db, &repo)
        .map_err(|error| error.to_string())?;
    let query = arguments
        .get("query")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let filtered = entries
        .into_iter()
        .filter(|entry| {
            query.is_empty()
                || format!(
                    "{} {} {} {} {}",
                    entry.path,
                    entry.http_method,
                    entry.controller,
                    entry.feature,
                    entry.business_goal
                )
                .to_lowercase()
                .contains(&query)
        })
        .collect::<Vec<_>>();
    let total = filtered.len();
    let limit = limit_arg(arguments, "limit", 40, 100);
    let truncated = total > limit;
    let entries = filtered.into_iter().take(limit).collect::<Vec<_>>();
    Ok(json!({
        "repo_id": repo.id,
        "entries": entries,
        "total": total,
        "truncated": truncated
    }))
}

fn get_impact(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = load_repo(state, integer_arg(arguments, "repo_id")?)?;
    let entry = string_arg(arguments, "entry")?;
    let project = state
        .chains
        .project(&state.db, &repo)
        .map_err(|error| error.to_string())?;
    let chain = project
        .chain(&entry)
        .ok_or_else(|| format!("入口不存在或已失效: {entry}"))?;
    let changes = recent_changes(state, repo.id, 300)?;
    let impact = impact::build(&project, &chain, &changes);
    let changed_files = impact
        .changed_files
        .into_iter()
        .take(20)
        .collect::<Vec<_>>();
    let tests = impact.tests.into_iter().take(20).collect::<Vec<_>>();
    Ok(json!({
        "entry": impact.entry,
        "summary": impact.summary,
        "changed_files": changed_files,
        "tests": tests,
        "tables": impact.tables
    }))
}

fn get_chain(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = load_repo(state, integer_arg(arguments, "repo_id")?)?;
    let entry = string_arg(arguments, "entry")?;
    let project = state
        .chains
        .project(&state.db, &repo)
        .map_err(|error| error.to_string())?;
    let chain = project
        .chain(&entry)
        .ok_or_else(|| format!("入口不存在或已失效: {entry}"))?;
    let max_nodes = limit_arg(arguments, "max_nodes", 80, 200);
    let max_edges = limit_arg(arguments, "max_edges", 120, 300);
    let total_nodes = chain.nodes.len();
    let total_edges = chain.edges.len();
    let nodes = chain
        .nodes
        .iter()
        .take(max_nodes)
        .map(|node| {
            json!({
                "id": node.id,
                "kind": node.kind,
                "label": node.label,
                "detail": clip(&node.detail, 600),
                "file": node.file,
                "line": node.line,
                "confidence": node.confidence,
                "status": node.status
            })
        })
        .collect::<Vec<_>>();
    let edges = chain
        .edges
        .iter()
        .take(max_edges)
        .map(|edge| {
            json!({
                "from": edge.from,
                "to": edge.to,
                "kind": edge.kind,
                "evidence": clip(&edge.evidence, 500),
                "confidence": edge.confidence
            })
        })
        .collect::<Vec<_>>();
    Ok(json!({
        "entry": chain.entry,
        "summary": {
            "nodes": total_nodes,
            "edges": total_edges,
            "jvm_classes": chain.jvm_classes,
            "tables": chain.tables,
            "side_effects": chain.side_effects
        },
        "nodes": nodes,
        "edges": edges,
        "unresolved": chain.unresolved,
        "truncated": total_nodes > max_nodes || total_edges > max_edges
    }))
}

fn get_jvm_trace(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = load_repo(state, integer_arg(arguments, "repo_id")?)?;
    let entry = string_arg(arguments, "entry")?;
    let project = state
        .chains
        .project(&state.db, &repo)
        .map_err(|error| error.to_string())?;
    let chain = project
        .chain(&entry)
        .ok_or_else(|| format!("入口不存在或已失效: {entry}"))?;
    let trace = jvm_exec::build(&chain, &project.jvm, Path::new(&repo.path));
    let max_steps = limit_arg(arguments, "max_steps", 80, 200);
    let total_steps = trace.steps.len();
    let steps = trace
        .steps
        .into_iter()
        .take(max_steps)
        .map(|step| {
            json!({
                "seq": step.seq,
                "kind": step.kind,
                "depth": step.depth,
                "method": step.method,
                "class_name": step.class_name,
                "detail": clip(&step.detail, 500),
                "line": step.line,
                "stack_depth": step.stack_depth,
                "heap_count": step.heap_count,
                "metaspace_count": step.metaspace_count
            })
        })
        .collect::<Vec<_>>();
    Ok(json!({
        "entry": trace.entry,
        "summary": trace.summary,
        "notes": trace.notes,
        "steps": steps,
        "total_steps": total_steps,
        "truncated": trace.truncated || total_steps > max_steps
    }))
}

fn recent_changes(
    state: &AppState,
    repository_id: i64,
    limit: usize,
) -> Result<Vec<Change>, String> {
    let conn = state.db.read();
    let mut stmt = conn
        .prepare(
            "SELECT id,path,module,kind,symbols_added,symbols_removed,symbols_changed,created_at
             FROM changes WHERE repository_id=?1 ORDER BY id DESC LIMIT ?2",
        )
        .map_err(|error| error.to_string())?;
    let rows = stmt
        .query_map(params![repository_id, limit as i64], |row| {
            let added: String = row.get(4)?;
            let removed: String = row.get(5)?;
            let changed: String = row.get(6)?;
            Ok(Change {
                id: row.get(0)?,
                path: row.get(1)?,
                module: row.get(2)?,
                kind: row.get(3)?,
                symbols_added: serde_json::from_str(&added).unwrap_or_default(),
                symbols_removed: serde_json::from_str(&removed).unwrap_or_default(),
                symbols_changed: serde_json::from_str(&changed).unwrap_or_default(),
                created_at: row.get(7)?,
            })
        })
        .map_err(|error| error.to_string())?;
    let mut changes = Vec::new();
    for row in rows {
        changes.push(row.map_err(|error| error.to_string())?);
    }
    Ok(changes)
}

fn load_repo(state: &AppState, id: i64) -> Result<Repo, String> {
    let conn = state.db.read();
    db::get_repo(&conn, id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("仓库不存在: {id}"))
}

fn integer_arg(arguments: &Value, name: &str) -> Result<i64, String> {
    arguments
        .get(name)
        .and_then(|value| {
            value
                .as_i64()
                .or_else(|| value.as_str().and_then(|value| value.parse().ok()))
        })
        .ok_or_else(|| format!("缺少整数参数 {name}"))
}

fn string_arg(arguments: &Value, name: &str) -> Result<String, String> {
    arguments
        .get(name)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
        .ok_or_else(|| format!("缺少字符串参数 {name}"))
}

fn limit_arg(arguments: &Value, name: &str, default: usize, max: usize) -> usize {
    arguments
        .get(name)
        .and_then(Value::as_u64)
        .map(|value| value as usize)
        .unwrap_or(default)
        .clamp(1, max)
}

fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut clipped = text.chars().take(max).collect::<String>();
    clipped.push('…');
    clipped
}

fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "name": "list_repositories",
            "description": "列出 codeInfo 已登记的仓库，返回 repo_id、名称、路径和最近索引时间。",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        }),
        json!({
            "name": "list_entrypoints",
            "description": "列出仓库的 HTTP 入口，返回可用于 get_impact/get_chain/get_jvm_trace 的 entry ID。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer", "description": "list_repositories 返回的仓库 ID" },
                    "query": { "type": "string", "description": "按路径、控制器、功能过滤，可选" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 100, "default": 40 }
                },
                "required": ["repo_id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "get_impact",
            "description": "按入口汇总影响：变更文件、候选测试、表，以及未解析项。只返回最近 20 条明细。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer" },
                    "entry": { "type": "string", "description": "list_entrypoints 返回的入口 ID" }
                },
                "required": ["repo_id", "entry"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "get_chain",
            "description": "读取入口调用链。节点和边默认截断，返回置信度和未解析项，适合 Agent 继续追踪调用。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer" },
                    "entry": { "type": "string" },
                    "max_nodes": { "type": "integer", "minimum": 1, "maximum": 200, "default": 80 },
                    "max_edges": { "type": "integer", "minimum": 1, "maximum": 300, "default": 120 }
                },
                "required": ["repo_id", "entry"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "get_jvm_trace",
            "description": "读取入口的 JVM 栈帧/对象/类加载静态推演。注意：不执行方法，不解析反射目标。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer" },
                    "entry": { "type": "string" },
                    "max_steps": { "type": "integer", "minimum": 1, "maximum": 200, "default": 80 }
                },
                "required": ["repo_id", "entry"],
                "additionalProperties": false
            }
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_read_only_tools() {
        let tools = tool_definitions();
        let names = tools
            .iter()
            .filter_map(|tool| tool.get("name").and_then(Value::as_str))
            .collect::<Vec<_>>();
        assert_eq!(
            names,
            vec![
                "list_repositories",
                "list_entrypoints",
                "get_impact",
                "get_chain",
                "get_jvm_trace"
            ]
        );
        for tool in tools {
            assert!(tool.get("inputSchema").is_some());
        }
    }

    #[test]
    fn clips_long_text_without_breaking_utf8() {
        assert_eq!(clip("你好世界", 2), "你好…");
        assert_eq!(clip("short", 10), "short");
    }
}
