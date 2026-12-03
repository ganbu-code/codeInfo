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

pub(crate) mod coverage;
mod tools;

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
        "instructions": "只读代码分析。先用 list_repositories 取 repo_id，再用 get_repository_overview / search_symbols / list_entrypoints 定位，read_source 看原文，get_chain / get_flow / get_cfg / get_jvm_trace 追流程，get_impact / get_review 看影响。所有成功结果带 coverage 声明，说明哪些分析层没覆盖；先看 coverage，再下结论。"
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
        _ => match tools::dispatch(state, name, arguments) {
            Some(result) => result,
            None => Err(format!("未知工具: {name}")),
        },
    };
    match result {
        Ok(mut value) => {
            let repo = coverage::repo_from_arguments(state, arguments);
            coverage::attach(state, &mut value, repo.as_ref());
            json!({
                "content": [{ "type": "text", "text": serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".to_string()) }],
                "structuredContent": value,
                "isError": false
            })
        }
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
    let policy_risks = tools::policy_risk_for_chain(&chain)
        .into_iter()
        .collect::<Vec<_>>();
    Ok(json!({
        "entry": impact.entry,
        "summary": impact.summary,
        "policy_risks": policy_risks,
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
        "policy_risks": tools::policy_risk_for_chain(&chain).into_iter().collect::<Vec<_>>(),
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
        json!({
            "name": "get_repository_overview",
            "description": "仓库导读：文件/符号/语言/模块，加上业务域、数据表、启动类和阅读入口。Agent 第一次接触仓库时先调用。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer" },
                    "max_domains": { "type": "integer", "minimum": 1, "maximum": 100, "default": 20 },
                    "max_tables": { "type": "integer", "minimum": 1, "maximum": 200, "default": 50 },
                    "max_reading": { "type": "integer", "minimum": 1, "maximum": 100, "default": 30 }
                },
                "required": ["repo_id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "get_repository_runtime",
            "description": "运行时装配：启动类、@Bean、定时任务、MQ 监听、Feign、中间件和配置键名；不返回值。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer" }
                },
                "required": ["repo_id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "list_modules",
            "description": "列出仓库的功能模块及文件/符号数量，返回 module_id 供 get_module 使用。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 500, "default": 50 }
                },
                "required": ["repo_id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "get_module",
            "description": "读取功能模块的文件、符号、出入依赖、调用边、机制和最近变更。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer" },
                    "module_id": { "type": "integer", "description": "list_modules 返回的 id" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200, "default": 50 },
                    "offset": { "type": "integer", "minimum": 0, "default": 0 }
                },
                "required": ["repo_id", "module_id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "search_symbols",
            "description": "按名称、签名或文件路径搜索符号，返回文件/行号/签名，可直接接 read_source。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer" },
                    "query": { "type": "string", "description": "符号名、签名或路径片段，可为空" },
                    "kind": { "type": "string", "description": "可选符号类型，如 method / class / function" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200, "default": 50 },
                    "offset": { "type": "integer", "minimum": 0, "default": 0 }
                },
                "required": ["repo_id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "read_source",
            "description": "读取仓库内文本文件的源码片段，带行号。路径必须来自符号/入口结果。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer" },
                    "path": { "type": "string", "description": "仓库相对路径" },
                    "line": { "type": "integer", "minimum": 1, "description": "以该行为中心读取" },
                    "start_line": { "type": "integer", "minimum": 1 },
                    "end_line": { "type": "integer", "minimum": 1 },
                    "max_lines": { "type": "integer", "minimum": 1, "maximum": 400, "default": 160 }
                },
                "required": ["repo_id", "path"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "list_tables",
            "description": "列出源码推断的表结构：表名、实体、列、主键、逻辑删除和关系；不连接数据库。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer" },
                    "query": { "type": "string", "description": "按表名/实体过滤，可选" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200, "default": 50 }
                },
                "required": ["repo_id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "get_flow",
            "description": "读取入口的业务流程图 IR（节点、边、证据、置信度），可附加 Python 消费端。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer" },
                    "entry": { "type": "string" },
                    "python_repo_id": { "type": "integer", "description": "可选 Python 仓库 ID" },
                    "max_nodes": { "type": "integer", "minimum": 1, "maximum": 300, "default": 120 },
                    "max_edges": { "type": "integer", "minimum": 1, "maximum": 400, "default": 180 }
                },
                "required": ["repo_id", "entry"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "get_cfg",
            "description": "读取单个方法内部的控制流图：分支、循环、跨方法展开和确定性。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer" },
                    "class": { "type": "string", "description": "类全限定名" },
                    "method": { "type": "string" },
                    "max_nodes": { "type": "integer", "minimum": 1, "maximum": 300, "default": 120 }
                },
                "required": ["repo_id", "class", "method"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "list_jvm_classes",
            "description": "列出编译产物中的 JVM class，支持按类名/父类/文件过滤。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer" },
                    "query": { "type": "string", "description": "类名、父类或 class 文件片段" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200, "default": 80 },
                    "offset": { "type": "integer", "minimum": 0, "default": 0 }
                },
                "required": ["repo_id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "get_jvm_class",
            "description": "读取 JVM class 的字段、方法、调用点和实现类；比源码多编译后注解/调用证据。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer" },
                    "class": { "type": "string", "description": "类全限定名" },
                    "max_methods": { "type": "integer", "minimum": 1, "maximum": 200, "default": 80 },
                    "max_calls": { "type": "integer", "minimum": 1, "maximum": 100, "default": 30 }
                },
                "required": ["repo_id", "class"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "list_changes",
            "description": "列出最近索引到的文件变更符号，用于判断改动面和调用 get_impact。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200, "default": 50 }
                },
                "required": ["repo_id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "list_features",
            "description": "按业务功能聚合 HTTP 入口，返回功能模块、入口数、表/topic/缓存等产物。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200, "default": 50 }
                },
                "required": ["repo_id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "get_feature",
            "description": "读取业务功能的入口、请求/响应契约、主流程、流程图和实现步骤。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer" },
                    "name": { "type": "string", "description": "list_features 返回的功能名" },
                    "max_entries": { "type": "integer", "minimum": 1, "maximum": 100, "default": 20 }
                },
                "required": ["repo_id", "name"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "get_review",
            "description": "读取最近一次 Agent/工作区变更审阅：文件 diff、受影响入口、流程变化、风险和测试。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer" },
                    "light": { "type": "boolean", "default": false, "description": "只刷新文件差异，跳过完整影响分析" }
                },
                "required": ["repo_id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "get_commit_review",
            "description": "读取指定 commit 的审阅：真实 diff、受影响入口、流程变化和风险。可能较慢。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer" },
                    "sha": { "type": "string", "description": "4-40 位 commit SHA" }
                },
                "required": ["repo_id", "sha"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "get_review_file",
            "description": "读取最近一次审阅中单个文件的 before/after 文本和 diff。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer" },
                    "path": { "type": "string", "description": "审阅文件列表中的仓库相对路径" }
                },
                "required": ["repo_id", "path"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "get_commit_review_file",
            "description": "读取指定 commit 审阅中单个文件的 before/after 文本和 diff。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer" },
                    "sha": { "type": "string" },
                    "path": { "type": "string" }
                },
                "required": ["repo_id", "sha", "path"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "get_python_flow",
            "description": "读取 Python 仓库的跨文件业务流：函数节点、调用边和证据。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer" },
                    "max_nodes": { "type": "integer", "minimum": 1, "maximum": 300, "default": 120 },
                    "max_edges": { "type": "integer", "minimum": 1, "maximum": 400, "default": 180 }
                },
                "required": ["repo_id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "get_git_map",
            "description": "读取仓库的 Git 分支/提交拓扑，可选限定分支，适合判断变更来自哪条线。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer" },
                    "branches": { "type": "string", "description": "逗号分隔的分支名，可选；最多 24 个" }
                },
                "required": ["repo_id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "get_capabilities",
            "description": "说明 codeInfo 实际覆盖了哪些分析层、没覆盖什么。开始分析前或对结论有疑问时先调用。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo_id": { "type": "integer", "description": "可选；提供后按该仓库的 class 产物细化注解覆盖" }
                },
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
                "get_jvm_trace",
                "get_repository_overview",
                "get_repository_runtime",
                "list_modules",
                "get_module",
                "search_symbols",
                "read_source",
                "list_tables",
                "get_flow",
                "get_cfg",
                "list_jvm_classes",
                "get_jvm_class",
                "list_changes",
                "list_features",
                "get_feature",
                "get_review",
                "get_commit_review",
                "get_review_file",
                "get_commit_review_file",
                "get_python_flow",
                "get_git_map",
                "get_capabilities"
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
