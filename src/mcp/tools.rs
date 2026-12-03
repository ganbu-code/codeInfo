//! Agent 侧只读工具：把 Web 已提供的分析能力压成可组合的 MCP 调用。
//!
//! 这些工具不启动 HTTP、不执行被分析代码，也不做注册/删除/扫描等写操作。
//! 入口级工具保留证据和置信度；仓库级工具只返回定位所需的事实。

use super::{AppState, clip, integer_arg, limit_arg, load_repo, recent_changes, string_arg};
use crate::frontend::activity::TurnEntrypoint;
use crate::frontend::flow::FlowGraph;
use crate::frontend::java::{ChainView, EntryPolicy};
use crate::frontend::jvm::JvmClass;
use crate::frontend::python::{PythonProject, attach_consumers};
use crate::frontend::{brief, catalog, commit_review, review, runtime, schema};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

pub(super) fn dispatch(
    state: &AppState,
    name: &str,
    arguments: &Value,
) -> Option<Result<Value, String>> {
    let result = match name {
        "get_repository_overview" => get_repository_overview(state, arguments),
        "get_repository_runtime" => get_repository_runtime(state, arguments),
        "list_modules" => list_modules(state, arguments),
        "get_module" => get_module(state, arguments),
        "search_symbols" => search_symbols(state, arguments),
        "read_source" => read_source(state, arguments),
        "list_tables" => list_tables(state, arguments),
        "get_flow" => get_flow(state, arguments),
        "get_cfg" => get_cfg(state, arguments),
        "list_jvm_classes" => list_jvm_classes(state, arguments),
        "get_jvm_class" => get_jvm_class(state, arguments),
        "list_changes" => list_changes(state, arguments),
        "list_features" => list_features(state, arguments),
        "get_feature" => get_feature(state, arguments),
        "get_review" => get_review(state, arguments),
        "get_review_file" => get_review_file(state, arguments),
        "get_commit_review" => get_commit_review(state, arguments),
        "get_commit_review_file" => get_commit_review_file(state, arguments),
        "get_python_flow" => get_python_flow(state, arguments),
        "get_git_map" => get_git_map(state, arguments),
        "get_capabilities" => super::coverage::capabilities(state, arguments),
        _ => return None,
    };
    Some(result)
}

fn to_json<T: Serialize>(value: T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|error| error.to_string())
}

/// 免登录入口的高风险提示。只使用 Controller 注解 + 写操作证据；
/// 网关/Nacos 是否放行不在仓库内，必须在 detail 里明确说未知。
pub(super) fn policy_risk_for_chain(
    chain: &ChainView,
) -> Option<crate::frontend::review::ReviewRisk> {
    let has_writes = !chain.side_effects.is_empty();
    policy_risk(
        &chain.entry.id,
        &chain.entry.path,
        &chain.entry.http_method,
        &chain.entry.policy,
        has_writes,
    )
}

fn policy_risk(
    entry_id: &str,
    route: &str,
    http_method: &str,
    policy: &EntryPolicy,
    has_writes: bool,
) -> Option<crate::frontend::review::ReviewRisk> {
    if policy.auth != "permit_all" || !has_writes {
        return None;
    }
    Some(crate::frontend::review::ReviewRisk {
        level: "high".to_string(),
        title: "免登录入口存在写操作".to_string(),
        detail: format!(
            "{http_method} {route}（{entry_id}）带 @PermitAll，静态分析命中写表/外部副作用；这是代码层结论，网关/Nacos 是否真正放行仍需确认。"
        ),
    })
}

pub(super) fn policy_risks(
    entries: &[TurnEntrypoint],
    flows: &[crate::frontend::review::ReviewFlow],
) -> Vec<crate::frontend::review::ReviewRisk> {
    let mut risks = Vec::new();
    for entry in entries {
        let flow = flows.iter().find(|flow| flow.entry_id == entry.id);
        let has_writes = flow.is_some_and(|flow| {
            flow.steps.iter().any(|step| {
                step.risk
                    || matches!(
                        step.kind.as_str(),
                        "db" | "mq" | "redis" | "external" | "table"
                    )
            })
        }) || matches!(
            entry.http_method.as_str(),
            "POST" | "PUT" | "PATCH" | "DELETE"
        );
        if let Some(risk) = policy_risk(
            &entry.id,
            &entry.route,
            &entry.http_method,
            &entry.policy,
            has_writes,
        ) {
            risks.push(risk);
        }
    }
    risks.sort_by(|left, right| left.title.cmp(&right.title));
    risks.dedup_by(|left, right| left.title == right.title);
    risks.truncate(8);
    risks
}

pub(super) fn append_policy_risks(report: &mut crate::frontend::review::ReviewReport) {
    let risks = policy_risks(&report.entrypoints, &report.flows);
    if risks.is_empty() {
        return;
    }
    report.risks.retain(|risk| {
        !risks
            .iter()
            .any(|added| added.title == risk.title && added.detail == risk.detail)
    });
    report.risks.extend(risks);
    report.risks.truncate(10);
}

fn optional_usize(arguments: &Value, name: &str) -> Option<usize> {
    arguments
        .get(name)
        .and_then(Value::as_u64)
        .map(|value| value as usize)
}

fn get_repository_overview(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = load_repo(state, integer_arg(arguments, "repo_id")?)?;
    let project = state
        .chains
        .project(&state.db, &repo)
        .map_err(|error| error.to_string())?;
    let mut brief = brief::build(&project);
    let max_domains = limit_arg(arguments, "max_domains", 20, 100);
    let max_tables = limit_arg(arguments, "max_tables", 50, 200);
    let max_reading = limit_arg(arguments, "max_reading", 30, 100);
    let total_domains = brief.domains.len();
    let total_tables = brief.tables.len();
    let total_reading = brief.reading.len();
    brief.domains.truncate(max_domains);
    brief.tables.truncate(max_tables);
    brief.reading.truncate(max_reading);
    let (files, lines, symbols, languages, modules) = {
        let conn = state.db.read();
        let files = scalar(
            &conn,
            "SELECT COUNT(*) FROM files WHERE repository_id=?1 AND deleted=0",
            repo.id,
        )?;
        let lines = scalar(
            &conn,
            "SELECT COALESCE(SUM(lines),0) FROM files WHERE repository_id=?1 AND deleted=0",
            repo.id,
        )?;
        let symbols = scalar(
            &conn,
            "SELECT COUNT(*) FROM symbols WHERE repository_id=?1 AND deleted=0",
            repo.id,
        )?;
        let mut languages = BTreeMap::new();
        let mut stmt = conn
            .prepare(
                "SELECT language,COUNT(*) FROM files
                 WHERE repository_id=?1 AND deleted=0 GROUP BY language ORDER BY 2 DESC",
            )
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map([repo.id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(|error| error.to_string())?;
        for row in rows {
            let (language, count) = row.map_err(|error| error.to_string())?;
            languages.insert(language, count);
        }
        let modules = module_summaries(&conn, repo.id, 20)?.1;
        (files, lines, symbols, languages, modules)
    };
    Ok(json!({
        "repo": {
            "id": repo.id,
            "name": repo.name,
            "path": repo.path,
            "last_indexed_at": repo.last_indexed_at,
        },
        "files": files,
        "lines": lines,
        "symbols": symbols,
        "languages": languages,
        "modules": modules,
        "brief": to_json(brief)?,
        "brief_truncated": {
            "domains": total_domains > max_domains,
            "tables": total_tables > max_tables,
            "reading": total_reading > max_reading,
            "total_domains": total_domains,
            "total_tables": total_tables,
            "total_reading": total_reading,
        },
    }))
}

fn scalar(conn: &Connection, sql: &str, repository_id: i64) -> Result<i64, String> {
    conn.query_row(sql, [repository_id], |row| row.get(0))
        .map_err(|error| error.to_string())
}

fn get_repository_runtime(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = load_repo(state, integer_arg(arguments, "repo_id")?)?;
    let project = state
        .chains
        .project(&state.db, &repo)
        .map_err(|error| error.to_string())?;
    let view = runtime::build(&project, Path::new(&repo.path));
    Ok(json!({
        "repo_id": repo.id,
        "runtime": to_json(view)?,
    }))
}

fn module_summaries(
    conn: &Connection,
    repository_id: i64,
    limit: usize,
) -> Result<(usize, Vec<Value>), String> {
    let total: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM modules WHERE repository_id=?1",
            [repository_id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    let mut stmt = conn
        .prepare(
            "SELECT m.id,m.name,m.evidence,
               (SELECT COUNT(*) FROM files f WHERE f.module_id=m.id AND f.deleted=0),
               (SELECT COUNT(*) FROM symbols s JOIN files f ON s.file_id=f.id
                WHERE f.module_id=m.id AND s.deleted=0 AND f.deleted=0)
             FROM modules m WHERE m.repository_id=?1 ORDER BY m.id LIMIT ?2",
        )
        .map_err(|error| error.to_string())?;
    let rows = stmt
        .query_map(params![repository_id, limit as i64], |row| {
            Ok(json!({
                "id": row.get::<_, i64>(0)?,
                "name": row.get::<_, String>(1)?,
                "evidence": clip(&row.get::<_, String>(2)?, 300),
                "files": row.get::<_, i64>(3)?,
                "symbols": row.get::<_, i64>(4)?,
            }))
        })
        .map_err(|error| error.to_string())?;
    let mut modules = Vec::new();
    for row in rows {
        modules.push(row.map_err(|error| error.to_string())?);
    }
    Ok((total as usize, modules))
}

fn list_modules(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = load_repo(state, integer_arg(arguments, "repo_id")?)?;
    let limit = limit_arg(arguments, "limit", 50, 500);
    let conn = state.db.read();
    let (total, modules) = module_summaries(&conn, repo.id, limit)?;
    Ok(json!({
        "repo_id": repo.id,
        "total": total,
        "modules": modules,
        "truncated": total > limit,
    }))
}

fn get_module(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = load_repo(state, integer_arg(arguments, "repo_id")?)?;
    let module_id = integer_arg(arguments, "module_id")?;
    let page_size = limit_arg(arguments, "limit", 50, 200);
    let offset = optional_usize(arguments, "offset").unwrap_or(0);
    let conn = state.db.read();
    let module = conn
        .query_row(
            "SELECT m.id,m.name,m.evidence,
               (SELECT COUNT(*) FROM files f WHERE f.module_id=m.id AND f.deleted=0),
               (SELECT COUNT(*) FROM symbols s JOIN files f ON s.file_id=f.id
                WHERE f.module_id=m.id AND s.deleted=0 AND f.deleted=0)
             FROM modules m WHERE m.id=?1 AND m.repository_id=?2",
            params![module_id, repo.id],
            |row| {
                Ok(json!({
                    "id": row.get::<_, i64>(0)?,
                    "name": row.get::<_, String>(1)?,
                    "evidence": clip(&row.get::<_, String>(2)?, 500),
                    "files": row.get::<_, i64>(3)?,
                    "symbols": row.get::<_, i64>(4)?,
                }))
            },
        )
        .optional()
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("功能模块不存在: {module_id}"))?;
    let module_name = module["name"].as_str().unwrap_or_default().to_string();

    let mut files = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT path,language,lines FROM files
                 WHERE module_id=?1 AND deleted=0 ORDER BY path LIMIT 200",
            )
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map([module_id], |row| {
                Ok(json!({
                    "path": row.get::<_, String>(0)?,
                    "language": row.get::<_, String>(1)?,
                    "lines": row.get::<_, i64>(2)?,
                }))
            })
            .map_err(|error| error.to_string())?;
        for row in rows {
            files.push(row.map_err(|error| error.to_string())?);
        }
    }

    let symbol_total: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM symbols s JOIN files f ON s.file_id=f.id
             WHERE f.module_id=?1 AND s.deleted=0 AND f.deleted=0",
            [module_id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    let mut symbols = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT s.id,s.kind,s.name,COALESCE(s.parent,''),s.line,s.end_line,s.signature,s.snippet,f.path
                 FROM symbols s JOIN files f ON s.file_id=f.id
                 WHERE f.module_id=?1 AND s.deleted=0 AND f.deleted=0
                 ORDER BY f.path,s.line LIMIT ?2 OFFSET ?3",
            )
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map(params![module_id, page_size as i64, offset as i64], |row| {
                Ok(json!({
                    "id": row.get::<_, i64>(0)?,
                    "kind": row.get::<_, String>(1)?,
                    "name": row.get::<_, String>(2)?,
                    "parent": row.get::<_, String>(3)?,
                    "line": row.get::<_, i64>(4)?,
                    "end_line": row.get::<_, i64>(5)?,
                    "signature": row.get::<_, String>(6)?,
                    "snippet": clip(&row.get::<_, String>(7)?, 500),
                    "file": row.get::<_, String>(8)?,
                }))
            })
            .map_err(|error| error.to_string())?;
        for row in rows {
            symbols.push(row.map_err(|error| error.to_string())?);
        }
    }

    let mut dependencies_out = Vec::new();
    let mut dependencies_in = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT from_module,to_module,file,line,evidence,confidence,cyclic,internal
                 FROM dependencies
                 WHERE repository_id=?1 AND (from_module=?2 OR to_module=?2)
                 ORDER BY id LIMIT 200",
            )
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map(params![repo.id, &module_name], |row| {
                Ok(json!({
                    "from": row.get::<_, String>(0)?,
                    "to": row.get::<_, String>(1)?,
                    "file": row.get::<_, String>(2)?,
                    "line": row.get::<_, i64>(3)?,
                    "evidence": clip(&row.get::<_, String>(4)?, 300),
                    "confidence": row.get::<_, f64>(5)?,
                    "cyclic": row.get::<_, i64>(6)? != 0,
                    "internal": row.get::<_, i64>(7)? != 0,
                }))
            })
            .map_err(|error| error.to_string())?;
        for row in rows {
            let value = row.map_err(|error| error.to_string())?;
            if value["from"] == module_name {
                dependencies_out.push(value);
            } else {
                dependencies_in.push(value);
            }
        }
    }

    let mut calls = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT c.caller,c.callee,c.file,c.line,c.certainty
                 FROM calls c JOIN files f ON c.file_id=f.id
                 WHERE f.module_id=?1 AND f.deleted=0 ORDER BY c.id LIMIT 200",
            )
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map([module_id], |row| {
                Ok(json!({
                    "caller": row.get::<_, String>(0)?,
                    "callee": row.get::<_, String>(1)?,
                    "file": row.get::<_, String>(2)?,
                    "line": row.get::<_, i64>(3)?,
                    "certainty": row.get::<_, String>(4)?,
                }))
            })
            .map_err(|error| error.to_string())?;
        for row in rows {
            calls.push(row.map_err(|error| error.to_string())?);
        }
    }

    let mut mechanisms = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT m.category,m.evidence,m.file,m.line,m.confidence
                 FROM mechanisms m JOIN files f ON m.file_id=f.id
                 WHERE f.module_id=?1 AND f.deleted=0 ORDER BY m.id LIMIT 200",
            )
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map([module_id], |row| {
                Ok(json!({
                    "category": row.get::<_, String>(0)?,
                    "evidence": clip(&row.get::<_, String>(1)?, 300),
                    "file": row.get::<_, String>(2)?,
                    "line": row.get::<_, i64>(3)?,
                    "confidence": row.get::<_, f64>(4)?,
                }))
            })
            .map_err(|error| error.to_string())?;
        for row in rows {
            mechanisms.push(row.map_err(|error| error.to_string())?);
        }
    }
    let changes = recent_changes(state, repo.id, 20)?;
    Ok(json!({
        "repo_id": repo.id,
        "module": module,
        "files": files,
        "symbols": {
            "items": symbols,
            "total": symbol_total,
            "limit": page_size,
            "offset": offset,
        },
        "dependencies_out": dependencies_out,
        "dependencies_in": dependencies_in,
        "calls": calls,
        "mechanisms": mechanisms,
        "changes": to_json(changes)?,
    }))
}

fn search_symbols(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = load_repo(state, integer_arg(arguments, "repo_id")?)?;
    let query = arguments
        .get("query")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    let kind = arguments
        .get("kind")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned);
    let limit = limit_arg(arguments, "limit", 50, 200);
    let offset = optional_usize(arguments, "offset").unwrap_or(0);
    let pattern = format!("%{}%", query.replace(['%', '_'], ""));
    let conn = state.db.read();
    let mut sql = String::from(
        "FROM symbols s JOIN files f ON s.file_id=f.id
         WHERE s.repository_id=?1 AND s.deleted=0 AND f.deleted=0
           AND (s.name LIKE ?2 OR s.signature LIKE ?2 OR f.path LIKE ?2)",
    );
    let mut values = vec![
        rusqlite::types::Value::Integer(repo.id),
        rusqlite::types::Value::Text(pattern),
    ];
    if let Some(kind) = &kind {
        sql.push_str(" AND s.kind=?3");
        values.push(rusqlite::types::Value::Text(kind.clone()));
    }
    let total: i64 = conn
        .query_row(
            &format!("SELECT COUNT(*) {sql}"),
            rusqlite::params_from_iter(values.iter()),
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    let mut item_values = values;
    item_values.push(rusqlite::types::Value::Integer(limit as i64));
    item_values.push(rusqlite::types::Value::Integer(offset as i64));
    let items_sql = format!(
        "SELECT s.id,s.kind,s.name,COALESCE(s.parent,''),s.line,s.end_line,s.signature,s.snippet,f.path
         {sql} ORDER BY f.path,s.line LIMIT ?{} OFFSET ?{}",
        item_values.len() - 1,
        item_values.len()
    );
    let mut stmt = conn
        .prepare(&items_sql)
        .map_err(|error| error.to_string())?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(item_values.iter()), |row| {
            Ok(json!({
                "id": row.get::<_, i64>(0)?,
                "kind": row.get::<_, String>(1)?,
                "name": row.get::<_, String>(2)?,
                "parent": row.get::<_, String>(3)?,
                "line": row.get::<_, i64>(4)?,
                "end_line": row.get::<_, i64>(5)?,
                "signature": row.get::<_, String>(6)?,
                "snippet": clip(&row.get::<_, String>(7)?, 500),
                "file": row.get::<_, String>(8)?,
            }))
        })
        .map_err(|error| error.to_string())?;
    let mut symbols = Vec::new();
    for row in rows {
        symbols.push(row.map_err(|error| error.to_string())?);
    }
    Ok(json!({
        "repo_id": repo.id,
        "query": query,
        "kind": kind,
        "total": total,
        "symbols": symbols,
        "limit": limit,
        "offset": offset,
        "truncated": offset + limit < total as usize,
    }))
}

fn read_source(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = load_repo(state, integer_arg(arguments, "repo_id")?)?;
    let path = string_arg(arguments, "path")?;
    let root = std::fs::canonicalize(&repo.path).map_err(|_| "仓库目录不可用".to_string())?;
    let candidate = std::fs::canonicalize(root.join(&path))
        .map_err(|_| format!("文件路径无效或不属于该仓库: {path}"))?;
    if !candidate.starts_with(&root) || !candidate.is_file() {
        return Err("文件路径无效或不属于该仓库".to_string());
    }
    let metadata = std::fs::metadata(&candidate).map_err(|error| error.to_string())?;
    if metadata.len() > 4_000_000 {
        return Err("文件过大，无法通过 MCP 读取".to_string());
    }
    let text =
        std::fs::read_to_string(&candidate).map_err(|_| "文件不是可读取的文本".to_string())?;
    let rows: Vec<&str> = text.lines().collect();
    let total = rows.len();
    if total == 0 {
        return Ok(json!({
            "path": path,
            "start_line": 1,
            "end_line": 0,
            "total_lines": 0,
            "text": "",
            "truncated": false,
        }));
    }
    let max_lines = limit_arg(arguments, "max_lines", 160, 400);
    let (start, mut end) = if let Some(line) = optional_usize(arguments, "line") {
        (
            line.clamp(1, total).saturating_sub(20).max(1),
            (line.clamp(1, total) + 40).min(total),
        )
    } else {
        (
            optional_usize(arguments, "start_line")
                .unwrap_or(1)
                .clamp(1, total),
            optional_usize(arguments, "end_line")
                .unwrap_or(total)
                .clamp(1, total),
        )
    };
    if end < start {
        end = start;
    }
    if end - start + 1 > max_lines {
        end = start + max_lines - 1;
    }
    let excerpt = rows[start - 1..end]
        .iter()
        .enumerate()
        .map(|(index, line)| format!("{:>5}  {line}", start + index))
        .collect::<Vec<_>>()
        .join("\n");
    Ok(json!({
        "path": path,
        "start_line": start,
        "end_line": end,
        "total_lines": total,
        "text": excerpt,
        "truncated": end < total,
    }))
}

fn list_tables(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = load_repo(state, integer_arg(arguments, "repo_id")?)?;
    let project = state
        .chains
        .project(&state.db, &repo)
        .map_err(|error| error.to_string())?;
    let mut catalog = schema::build(&project);
    if let Some(query) = arguments
        .get("query")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let query = query.to_lowercase();
        catalog.tables.retain(|table| {
            format!("{} {} {}", table.name, table.entity, table.entity_fqn)
                .to_lowercase()
                .contains(&query)
        });
    }
    let total = catalog.tables.len();
    let limit = limit_arg(arguments, "limit", 50, 200);
    catalog.tables.truncate(limit);
    Ok(json!({
        "repo_id": repo.id,
        "total": total,
        "tables": to_json(catalog.tables)?,
        "truncated": total > limit,
    }))
}

fn get_flow(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = load_repo(state, integer_arg(arguments, "repo_id")?)?;
    let entry = string_arg(arguments, "entry")?;
    let project = state
        .chains
        .project(&state.db, &repo)
        .map_err(|error| error.to_string())?;
    let chain = project
        .chain(&entry)
        .ok_or_else(|| format!("入口不存在或已失效: {entry}"))?;
    let mut flow = FlowGraph::from_chain(&chain);
    if let Some(python_repo_id) = optional_usize(arguments, "python_repo_id") {
        let python_repo = load_repo(state, python_repo_id as i64)?;
        let files = python_files(state, &python_repo)?;
        let python_project = PythonProject::from_paths(Path::new(&python_repo.path), &files);
        attach_consumers(&mut flow, &python_project);
        for node in &mut flow.nodes {
            if node.language == "python" {
                node.source_repo_id = Some(python_repo.id);
            }
        }
    }
    let total_nodes = flow.nodes.len();
    let total_edges = flow.edges.len();
    let max_nodes = limit_arg(arguments, "max_nodes", 120, 300);
    let max_edges = limit_arg(arguments, "max_edges", 180, 400);
    flow.nodes.truncate(max_nodes);
    flow.edges.truncate(max_edges);
    let mut value = to_json(flow)?;
    value["entry"] = to_json(chain.entry.clone())?;
    value["policy_risks"] = json!(
        policy_risk_for_chain(&chain)
            .into_iter()
            .collect::<Vec<_>>()
    );
    value["total_nodes"] = json!(total_nodes);
    value["total_edges"] = json!(total_edges);
    value["truncated"] = json!(total_nodes > max_nodes || total_edges > max_edges);
    Ok(value)
}

fn python_files(state: &AppState, repo: &crate::core::model::Repo) -> Result<Vec<String>, String> {
    let conn = state.db.read();
    let mut stmt = conn
        .prepare(
            "SELECT path FROM files
             WHERE repository_id=?1 AND deleted=0 AND language='Python' ORDER BY path",
        )
        .map_err(|error| error.to_string())?;
    let rows = stmt
        .query_map([repo.id], |row| row.get::<_, String>(0))
        .map_err(|error| error.to_string())?;
    let mut files = Vec::new();
    for row in rows {
        files.push(row.map_err(|error| error.to_string())?);
    }
    Ok(files)
}

fn get_cfg(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = load_repo(state, integer_arg(arguments, "repo_id")?)?;
    let class = string_arg(arguments, "class")?;
    let method = string_arg(arguments, "method")?;
    let project = state
        .chains
        .project(&state.db, &repo)
        .map_err(|error| error.to_string())?;
    let mut graph = project
        .method_cfg(&class, &method)
        .ok_or_else(|| format!("方法不存在或没有可绘制的控制流: {class}#{method}"))?;
    let total_nodes = graph.nodes.len();
    let total_edges = graph.edges.len();
    let max_nodes = limit_arg(arguments, "max_nodes", 120, 300);
    graph.nodes.truncate(max_nodes);
    graph.truncated = total_nodes > max_nodes;
    let mut value = to_json(graph)?;
    value["total_nodes"] = json!(total_nodes);
    value["total_edges"] = json!(total_edges);
    Ok(value)
}

fn list_jvm_classes(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = load_repo(state, integer_arg(arguments, "repo_id")?)?;
    let query = arguments
        .get("query")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let limit = limit_arg(arguments, "limit", 80, 200);
    let offset = optional_usize(arguments, "offset").unwrap_or(0);
    let project = state
        .chains
        .project(&state.db, &repo)
        .map_err(|error| error.to_string())?;
    let all: Vec<&JvmClass> = project.jvm.classes().collect();
    let mut items = all
        .iter()
        .filter(|class| {
            query.is_empty()
                || format!(
                    "{} {} {}",
                    class.name,
                    class.super_name.as_deref().unwrap_or_default(),
                    class.class_file
                )
                .to_lowercase()
                .contains(&query)
        })
        .map(|class| jvm_summary(class))
        .collect::<Vec<_>>();
    items.sort_by(|left, right| left["name"].as_str().cmp(&right["name"].as_str()));
    let total = items.len();
    let items = items
        .into_iter()
        .skip(offset)
        .take(limit)
        .collect::<Vec<_>>();
    Ok(json!({
        "repo_id": repo.id,
        "total": total,
        "classes": all.len(),
        "interfaces": all.iter().filter(|class| class.is_interface).count(),
        "methods": all.iter().map(|class| class.methods.len()).sum::<usize>(),
        "items": items,
        "limit": limit,
        "offset": offset,
        "truncated": offset + limit < total,
    }))
}

fn jvm_summary(class: &JvmClass) -> Value {
    json!({
        "name": class.name,
        "class_file": class.class_file,
        "is_interface": class.is_interface,
        "is_test": class.class_file.contains("test-classes"),
        "method_count": class.methods.len(),
        "field_count": class.fields.len(),
        "interfaces": class.interfaces,
        "super_name": class.super_name,
    })
}

fn get_jvm_class(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = load_repo(state, integer_arg(arguments, "repo_id")?)?;
    let name = string_arg(arguments, "class")?;
    let max_methods = limit_arg(arguments, "max_methods", 80, 200);
    let max_calls = limit_arg(arguments, "max_calls", 30, 100);
    let project = state
        .chains
        .project(&state.db, &repo)
        .map_err(|error| error.to_string())?;
    let class = project
        .jvm
        .class(&name)
        .ok_or_else(|| format!("JVM class 不存在或尚未编译: {name}"))?;
    let total_methods = class.methods.len();
    let methods = class
        .methods
        .iter()
        .take(max_methods)
        .map(|method| {
            let total_calls = method.calls.len();
            let calls = method
                .calls
                .iter()
                .take(max_calls)
                .map(|call| {
                    json!({
                        "owner": call.owner,
                        "name": call.name,
                        "descriptor": call.descriptor,
                        "line": call.line,
                        "opcode": call.opcode,
                    })
                })
                .collect::<Vec<_>>();
            json!({
                "name": method.name,
                "signature": method.signature,
                "descriptor": method.descriptor,
                "line": method.line,
                "annotations": method.annotations,
                "param_annotations": method.param_annotations,
                "calls": calls,
                "total_calls": total_calls,
                "calls_truncated": total_calls > max_calls,
            })
        })
        .collect::<Vec<_>>();
    let implementations = project
        .jvm
        .implementations(&class.name)
        .into_iter()
        .map(|class| class.name.clone())
        .collect::<Vec<_>>();
    Ok(json!({
        "repo_id": repo.id,
        "class": {
            "name": class.name,
            "class_file": class.class_file,
            "is_interface": class.is_interface,
            "is_test": class.class_file.contains("test-classes"),
            "modified": class.modified,
            "super_name": class.super_name,
            "interfaces": class.interfaces,
            "annotations": class.annotations,
            "fields": class.fields.iter().map(|field| json!({
                "name": field.name,
                "descriptor": field.descriptor,
                "signature": field.signature,
                "annotations": field.annotations,
            })).collect::<Vec<_>>(),
            "implementations": implementations,
        },
        "methods": methods,
        "total_methods": total_methods,
        "truncated": total_methods > max_methods,
    }))
}

fn list_changes(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = load_repo(state, integer_arg(arguments, "repo_id")?)?;
    let limit = limit_arg(arguments, "limit", 50, 200);
    let changes = recent_changes(state, repo.id, limit)?;
    Ok(json!({
        "repo_id": repo.id,
        "total": changes.len(),
        "changes": to_json(changes)?,
    }))
}

fn list_features(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = load_repo(state, integer_arg(arguments, "repo_id")?)?;
    let aliases = {
        let conn = state.db.read();
        crate::core::db::feature_aliases(&conn, repo.id).map_err(|error| error.to_string())?
    };
    let project = state
        .chains
        .project(&state.db, &repo)
        .map_err(|error| error.to_string())?;
    let catalog = catalog::catalog(&project, &aliases);
    let total = catalog.modules.len();
    let limit = limit_arg(arguments, "limit", 50, 200);
    let modules = catalog.modules.into_iter().take(limit).collect::<Vec<_>>();
    Ok(json!({
        "repo_id": repo.id,
        "entries": catalog.entries,
        "controllers": catalog.controllers,
        "total": total,
        "modules": to_json(modules)?,
        "truncated": total > limit,
    }))
}

fn get_feature(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = load_repo(state, integer_arg(arguments, "repo_id")?)?;
    let name = string_arg(arguments, "name")?;
    let limit = limit_arg(arguments, "max_entries", 20, 100);
    let aliases = {
        let conn = state.db.read();
        crate::core::db::feature_aliases(&conn, repo.id).map_err(|error| error.to_string())?
    };
    let project = state
        .chains
        .project(&state.db, &repo)
        .map_err(|error| error.to_string())?;
    let modules = catalog::catalog(&project, &aliases);
    let key = modules
        .modules
        .iter()
        .find(|module| module.id == name || module.name == name)
        .map(|module| module.id.clone())
        .unwrap_or_else(|| name.clone());
    let mut detail = catalog::detail(&project, &key, aliases.get(&key).map(String::as_str))
        .ok_or_else(|| format!("功能模块不存在: {name}"))?;
    let total = detail.entries.len();
    detail.entries.truncate(limit);
    Ok(json!({
        "repo_id": repo.id,
        "feature": to_json(detail)?,
        "total_entries": total,
        "truncated": total > limit,
    }))
}

fn get_review(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = load_repo(state, integer_arg(arguments, "repo_id")?)?;
    let light = arguments
        .get("light")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mut report = if light {
        review::report_light(&state.db, repo.id)
    } else {
        review::report(&state.db, repo.id)
    }
    .map_err(|error| error.to_string())?;
    append_policy_risks(&mut report);
    Ok(json!({
        "repo_id": repo.id,
        "light": light,
        "report": to_json(report)?,
    }))
}

fn get_commit_review(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = load_repo(state, integer_arg(arguments, "repo_id")?)?;
    let sha = string_arg(arguments, "sha")?;
    let mut report =
        commit_review::report(Path::new(&repo.path), &sha).map_err(|error| format!("{error:#}"))?;
    append_policy_risks(&mut report);
    Ok(json!({
        "repo_id": repo.id,
        "sha": sha,
        "report": to_json(report)?,
    }))
}

fn get_review_file(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = load_repo(state, integer_arg(arguments, "repo_id")?)?;
    let path = string_arg(arguments, "path")?;
    let detail = review::file_detail(&state.db, repo.id, &path)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("该文件不在最近一次审阅中: {path}"))?;
    Ok(json!({
        "repo_id": repo.id,
        "file": to_json(detail)?,
    }))
}

fn get_commit_review_file(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = load_repo(state, integer_arg(arguments, "repo_id")?)?;
    let sha = string_arg(arguments, "sha")?;
    let path = string_arg(arguments, "path")?;
    let detail = commit_review::file_detail(Path::new(&repo.path), &sha, &path)
        .map_err(|error| format!("{error:#}"))?
        .ok_or_else(|| format!("该文件不在这个提交的变更中: {path}"))?;
    Ok(json!({
        "repo_id": repo.id,
        "sha": sha,
        "file": to_json(detail)?,
    }))
}

fn get_python_flow(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = load_repo(state, integer_arg(arguments, "repo_id")?)?;
    let files = python_files(state, &repo)?;
    let project = PythonProject::from_paths(Path::new(&repo.path), &files);
    let mut flow = project.flow(&repo.name);
    for node in &mut flow.nodes {
        node.source_repo_id = Some(repo.id);
    }
    let total_nodes = flow.nodes.len();
    let total_edges = flow.edges.len();
    let max_nodes = limit_arg(arguments, "max_nodes", 120, 300);
    let max_edges = limit_arg(arguments, "max_edges", 180, 400);
    flow.nodes.truncate(max_nodes);
    flow.edges.truncate(max_edges);
    let mut value = to_json(flow)?;
    value["total_nodes"] = json!(total_nodes);
    value["total_edges"] = json!(total_edges);
    value["truncated"] = json!(total_nodes > max_nodes || total_edges > max_edges);
    Ok(value)
}

fn get_git_map(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = load_repo(state, integer_arg(arguments, "repo_id")?)?;
    let requested = arguments
        .get("branches")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|branch| !branch.is_empty())
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    if requested.len() > 24 {
        return Err("一次最多选择 24 个分支".to_string());
    }
    let known = crate::core::git_map::branch_names(Path::new(&repo.path));
    if let Some(missing) = requested
        .iter()
        .find(|branch| !known.iter().any(|item| item == *branch))
    {
        return Err(format!("分支不存在或已删除: {missing}"));
    }
    let map = crate::core::git_map::git_map_filtered(Path::new(&repo.path), &requested);
    Ok(json!({
        "repo_id": repo.id,
        "map": to_json(map)?,
    }))
}
