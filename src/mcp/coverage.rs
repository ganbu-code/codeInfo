//! MCP 结果的覆盖声明。
//!
//! `unresolved` 只说明当前链路里有哪些符号/调用没解析出来，不说明某个
//! 分析层根本没做。这里把后者显式写进每个成功响应，避免 Agent 把
//! “工具没报错”误读成“已经全覆盖”。

use super::{AppState, integer_arg, load_repo};
use crate::core::model::Repo;
use rusqlite::params;
use serde_json::{Value, json};

pub(super) const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct SymbolStats {
    pub files: i64,
    pub with_symbols: i64,
}

/// 生成一次调用的覆盖矩阵。`jvm_classes` 为 None 表示调用方没有加载
/// JVM 项目，此时只能声明“有 class 文件时可用”，不能假装已验证。
pub(crate) fn matrix(
    repo: Option<&Repo>,
    jvm_classes: Option<usize>,
    symbols: Option<SymbolStats>,
) -> Value {
    let annotations = match jvm_classes {
        Some(0) => "source-only",
        Some(_) => "source+bytecode",
        None => "source+bytecode-if-built",
    };
    let symbols_level = match symbols {
        None => "unknown",
        Some(stats) if stats.files == 0 => "unknown",
        Some(stats) if stats.with_symbols >= stats.files => "full",
        Some(_) => "partial",
    };
    let mut not_covered = vec![
        "字符串/日志/常量字面量的引用方".to_string(),
        "列级字段血缘（当前只知道表，不知道列被谁读）".to_string(),
        "网关/Nacos/外部配置的实际生效值".to_string(),
        "运行时反射、动态代理、条件装配和真实流量".to_string(),
        "未索引的工作区改动".to_string(),
    ];
    match symbols {
        Some(stats) if stats.with_symbols < stats.files => not_covered.push(format!(
            "{} 个索引文件没有符号（Other/Config/SQL/Markdown 或解析失败文件），不能按 full 推断全覆盖",
            stats.files - stats.with_symbols
        )),
        None => not_covered.push("本次结果未读取索引统计，符号覆盖未校验".to_string()),
        _ => {}
    }
    json!({
        "schema_version": SCHEMA_VERSION,
        "analysis_version": env!("CARGO_PKG_VERSION"),
        "scope": if repo.is_some() { "repository" } else { "server" },
        "indexed_at": repo.and_then(|repo| repo.last_indexed_at.clone()),
        "levels": {
            "symbols": symbols_level,
            "call_graph": "static-inferred",
            "annotations": annotations,
            "parameter_bindings": "controller-only",
            "literals": "none",
            "column_usage": "none",
            "config": "repo-keys-only",
            "worktree": "not-checked",
            "runtime": "none"
        },
        "symbols_files": symbols.map(|stats| stats.files),
        "symbols_with_symbols": symbols.map(|stats| stats.with_symbols),
        "not_covered": not_covered,
        "unresolved_meaning": "unresolved 只表示当前调用链内有符号或边未解析；不代表未列出的分析层已经覆盖。",
        "notes": [
            "coverage 描述本次结果依赖的证据层，不代表代码正确性。",
            "worktree 未与索引比对，未索引改动可能不在结果中。"
        ]
    })
}

/// 读取索引里的符号覆盖率。查询失败时 attach 退回 unknown，
/// 不让 metadata 查询把业务工具本身打挂。
pub(crate) fn symbol_stats(state: &AppState, repo: &Repo) -> rusqlite::Result<SymbolStats> {
    let conn = state.db.read();
    let (files, with_symbols) = conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(EXISTS(
             SELECT 1 FROM symbols s
             WHERE s.file_id = f.id AND s.deleted = 0
         )), 0)
         FROM files f
         WHERE f.repository_id = ?1 AND f.deleted = 0",
        params![repo.id],
        |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
    )?;
    Ok(SymbolStats {
        files,
        with_symbols,
    })
}

/// 给工具结果补上 coverage；调用方已带 coverage 时不覆盖。
pub(super) fn attach(state: &AppState, value: &mut Value, repo: Option<&Repo>) {
    if value.get("coverage").is_some() {
        return;
    }
    let symbols = repo.and_then(|repo| symbol_stats(state, repo).ok());
    if let Some(object) = value.as_object_mut() {
        object.insert("coverage".to_string(), matrix(repo, None, symbols));
    }
}

/// `get_capabilities`：把矩阵、工具清单和已知边界一次说清。
pub(super) fn capabilities(state: &AppState, arguments: &Value) -> Result<Value, String> {
    let repo = arguments
        .get("repo_id")
        .and_then(|value| {
            value
                .as_i64()
                .or_else(|| value.as_str().and_then(|value| value.parse().ok()))
        })
        .map(|id| load_repo(state, id))
        .transpose()?;
    let jvm_classes = match &repo {
        Some(repo) => {
            let project = state
                .chains
                .project(&state.db, repo)
                .map_err(|error| error.to_string())?;
            Some(project.jvm.len())
        }
        None => None,
    };
    let symbols = match &repo {
        Some(repo) => Some(symbol_stats(state, repo).map_err(|error| error.to_string())?),
        None => None,
    };
    let tools = super::tool_definitions()
        .iter()
        .filter_map(|tool| tool.get("name").and_then(Value::as_str))
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    Ok(json!({
        "coverage": matrix(repo.as_ref(), jvm_classes, symbols),
        "tool_count": tools.len(),
        "tools": tools,
        "read_only": true,
        "known_limits": [
            "不执行被分析代码，不读取运行时",
            "不连接数据库，表结构由源码推断",
            "注解来自源码并在有 class 文件时用字节码补全",
            "参数契约覆盖 Controller 形参，不覆盖网关转发规则",
            "commit review 需要生成快照，通常比当前工作区 review 慢"
        ]
    }))
}

/// 从工具参数里取 repo_id；取不到就对整个 server 生成声明。
pub(super) fn repo_from_arguments(state: &AppState, arguments: &Value) -> Option<Repo> {
    integer_arg(arguments, "repo_id")
        .ok()
        .and_then(|id| load_repo(state, id).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matrix_is_honest_about_uncovered_layers() {
        let value = matrix(None, None, None);
        assert_eq!(value["levels"]["symbols"], "unknown");
        assert_eq!(value["levels"]["annotations"], "source+bytecode-if-built");
        assert_eq!(value["levels"]["literals"], "none");
        assert_eq!(value["levels"]["runtime"], "none");
        assert!(
            value["not_covered"]
                .as_array()
                .is_some_and(|items| !items.is_empty())
        );
        assert!(
            value["unresolved_meaning"]
                .as_str()
                .is_some_and(|text| text.contains("不代表"))
        );
    }

    #[test]
    fn matrix_reports_source_only_without_bytecode() {
        let value = matrix(None, Some(0), None);
        assert_eq!(value["levels"]["annotations"], "source-only");
    }

    #[test]
    fn matrix_reports_partial_symbols_from_index_stats() {
        let value = matrix(
            None,
            Some(1),
            Some(SymbolStats {
                files: 10,
                with_symbols: 7,
            }),
        );
        assert_eq!(value["levels"]["symbols"], "partial");
        assert_eq!(value["symbols_files"], 10);
        assert_eq!(value["symbols_with_symbols"], 7);
        assert!(
            value["not_covered"]
                .as_array()
                .is_some_and(|items| items.iter().any(|item| item
                    .as_str()
                    .is_some_and(|text| text.contains("3 个索引文件"))))
        );
    }
}
