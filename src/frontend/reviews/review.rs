//! Agent 变更审阅：在回合开始时固化基线，在回合结束时冻结结果。
//!
//! 这里只把「任务开始 → 任务结束」之间可验证的文件差异和已索引的
//! 业务入口 / 测试汇总给人看；不执行 Git 写操作，不推测未观察到的改动。

use crate::core::db::{self, Db};
use crate::core::dsh;
use crate::core::model::Repo;
use crate::frontend::activity::{self, SymbolDelta, TurnEntrypoint, TurnTest};
use crate::frontend::java::{
    ChainEdge, ChainNode, ChainView, JavaCall, JavaClass, JavaMethod, JavaProject,
};
use crate::indexing::modules;
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use similar::{ChangeTag, TextDiff};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};
use std::process::Command;

const MAX_FILE_BYTES: usize = 2_000_000;
const MAX_FILES: usize = 200;
const MAX_PATCH_CHARS: usize = 160_000;
const MAX_BASELINE_FILES: usize = 1_000;
const WATCH_SESSION_ID: &str = "worktree-watch";
const WATCH_AGENT: &str = "文件监听";

#[derive(Debug, Clone, Serialize)]
pub struct ReviewReport {
    pub session: Option<ReviewSession>,
    #[serde(default)]
    pub commit: Option<ReviewCommit>,
    pub summary: ReviewSummary,
    pub files: Vec<ReviewFile>,
    pub entrypoints: Vec<TurnEntrypoint>,
    /// 同模块但没有调用证据的入口；不计入受影响入口。
    #[serde(default)]
    pub related_entrypoints: Vec<TurnEntrypoint>,
    /// 定时任务、MQ 消费者等非 HTTP 入口；没有完整 HTTP 流程时仍保留。
    #[serde(default)]
    pub other_entries: Vec<ReviewOtherEntry>,
    pub flows: Vec<ReviewFlow>,
    pub risks: Vec<ReviewRisk>,
    pub tests: Vec<TurnTest>,
    pub notes: Vec<String>,
    pub verified: bool,
    /// complete / partial / unresolved：HTTP 影响结论的覆盖状态。
    /// 只有 complete 时，“0 个入口”才是确定的没有影响。
    #[serde(default)]
    pub impact_coverage: String,
    #[serde(default)]
    pub impact_coverage_reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReviewSession {
    pub id: i64,
    pub session_id: String,
    pub turn: i64,
    pub agent: String,
    pub status: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub base_ref: String,
    pub baseline_complete: bool,
    pub error: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ReviewCommit {
    pub hash: String,
    pub short: String,
    pub subject: String,
    pub author: String,
    pub email: String,
    pub time: String,
    pub parents: Vec<String>,
    pub additions: i64,
    pub deletions: i64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ReviewSummary {
    pub files: usize,
    pub added: i64,
    pub deleted: i64,
    pub agent_files: usize,
    pub preexisting_files: usize,
    pub external_files: usize,
    pub entrypoints: usize,
    pub tests: usize,
    pub symbols: usize,
    #[serde(default)]
    pub unresolved_files: usize,
    #[serde(default)]
    pub related_entries: usize,
    #[serde(default)]
    pub other_entries: usize,
    pub verified: bool,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReviewFile {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_path: Option<String>,
    pub change_kind: String,
    pub attribution: String,
    pub preexisting: bool,
    pub added: i64,
    pub deleted: i64,
    pub binary: bool,
    pub truncated: bool,
    pub module: String,
    pub language: String,
    pub symbols: Vec<SymbolDelta>,
    /// Git hunk 映射到的符号；无法映射时为空，并保留 `unresolved_ranges`。
    #[serde(default)]
    pub change_symbols: Vec<ReviewChangeSymbol>,
    #[serde(default)]
    pub unresolved_ranges: Vec<ReviewLineRange>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReviewFileDetail {
    pub path: String,
    pub old_text: String,
    pub new_text: String,
    pub patch: String,
    pub binary: bool,
    pub truncated: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewFlow {
    pub entry_id: String,
    pub feature: String,
    pub http_method: String,
    pub route: String,
    pub summary: String,
    pub steps: Vec<ReviewFlowStep>,
    #[serde(default)]
    pub before_steps: Vec<ReviewFlowStep>,
    /// HTTP 生命周期 / Agent 恢复等独立分支；UI 优先用它，而不是线性 steps。
    #[serde(default)]
    pub branches: Vec<ReviewFlowBranch>,
    /// 分支之间的异步唤醒/交接关系。
    #[serde(default)]
    pub handoffs: Vec<ReviewFlowHandoff>,
    /// new_entry | missing_snapshot | removed_entry | ""，用于明确父提交没有流程。
    #[serde(default)]
    pub before_status: String,
    /// 本次提交的完整节点/边；包含节点状态（未变化/新增/删除/修改）。
    #[serde(default)]
    pub graph: ReviewGraph,
    /// 父提交的完整节点/边，用于同名节点和连线的前后对比。
    #[serde(default)]
    pub before_graph: ReviewGraph,
    /// Java AST 控制流生成的业务流程图的当前快照。
    #[serde(default)]
    pub chart: ReviewGraph,
    /// 父提交/任务开始时的业务流程图。
    #[serde(default)]
    pub before_chart: ReviewGraph,
    #[serde(default)]
    pub relation: String,
    #[serde(default)]
    pub impact_evidence: String,
    pub unresolved: usize,
    pub risk: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewCodeLine {
    pub line: usize,
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewSignal {
    /// async_wait / async_complete / lock / concurrency / redis_lock / redis_watchdog / thread。
    pub kind: String,
    pub label: String,
    pub detail: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewFlowStep {
    pub phase: String,
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub evidence: String,
    pub risk: bool,
    /// 1–2 行核心源码，路径不在这里重复。
    pub code: Vec<ReviewCodeLine>,
    /// 锁、并发、Redis 看门狗等机制标记。
    pub signals: Vec<ReviewSignal>,
    /// 对应流程图节点 ID；用于分支展示和稳定前后对比，不再依赖标题/位置。
    pub node_id: String,
}

/// 一条有独立起止的业务路径。HTTP 生命周期和 Agent 恢复不能混成线性步骤。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewFlowBranch {
    pub id: String,
    /// http | agent | other
    pub kind: String,
    pub title: String,
    pub summary: String,
    pub steps: Vec<ReviewFlowStep>,
}

/// 两条路径之间的异步唤醒/交接；它不是一条普通串行边。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewFlowHandoff {
    pub id: String,
    /// async_wake | async_return
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub from_branch: String,
    pub to_branch: String,
    pub from_node: String,
    pub to_node: String,
    pub certainty: String,
    /// unchanged / added / removed / modified，来自合并后的图连线。
    pub status: String,
    #[serde(default)]
    pub code_changed: bool,
    #[serde(default)]
    pub evidence_changed: bool,
    #[serde(default)]
    pub certainty_changed: bool,
    pub file: String,
    pub line: usize,
    pub evidence: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewChangeSymbol {
    /// `Class#method`、`Class#field`、`Class` 或配置键。
    pub name: String,
    /// method / field / class / config / file。
    pub kind: String,
    /// added / removed / changed。
    pub change: String,
    pub file: String,
    /// 符号在目标提交中的起始行；删除符号使用父提交行号。
    pub line: usize,
    pub start_line: usize,
    pub end_line: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_line: Option<usize>,
    /// 路由注解、方法声明、字段或配置键的源码位置。
    pub evidence: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewLineRange {
    pub old_start: usize,
    pub old_end: usize,
    pub new_start: usize,
    pub new_end: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewOtherEntry {
    /// mq_consumer / scheduled / internal。
    pub kind: String,
    pub title: String,
    pub file: String,
    pub line: usize,
    pub evidence: String,
    #[serde(default)]
    pub topic: String,
    #[serde(default)]
    pub relation: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewGraph {
    pub nodes: Vec<ReviewGraphNode>,
    pub edges: Vec<ReviewGraphEdge>,
    pub truncated: bool,
    /// 扫描预算或源码目标不足，流程只能部分恢复。
    #[serde(default)]
    pub incomplete: bool,
    /// 缺失的具体原因，UI 直接展示，不用“可能/大概”填空。
    #[serde(default)]
    pub missing: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewGraphNode {
    pub id: String,
    pub kind: String,
    /// 规则模板生成的短标题，例如 `POST /api/x · 创建任务`。
    pub title: String,
    pub detail: String,
    pub file: String,
    pub line: usize,
    pub evidence: String,
    pub confidence: f64,
    /// confirmed / inferred / unresolved。
    pub certainty: String,
    /// 只表示流程结构：unchanged / added / removed / modified / unresolved。
    /// 源码内容变化、证据位置变化和仅置信度变化不写入这里。
    pub status: String,
    /// 节点对应源码/业务标签发生变化，但拓扑未变。
    #[serde(default)]
    pub code_changed: bool,
    /// 文件、行号或证据文本发生变化，但拓扑未变。
    #[serde(default)]
    pub evidence_changed: bool,
    /// 置信度/确认状态发生变化，与结构变化分开统计。
    #[serde(default)]
    pub certainty_changed: bool,
    #[serde(default)]
    pub symbol: String,
    /// 业务动作；为空时前端退回 title。
    #[serde(default)]
    pub business: String,
    /// 为什么进入该节点；由上游连线与源码证据生成。
    #[serde(default)]
    pub reason: String,
    /// 该节点会产生什么结果；由下游连线与节点类型生成。
    #[serde(default)]
    pub outcome: String,
    #[serde(default)]
    pub code: Vec<ReviewCodeLine>,
    #[serde(default)]
    pub signals: Vec<ReviewSignal>,
    #[serde(default)]
    pub artifacts: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewGraphEdge {
    pub id: String,
    pub from: String,
    pub to: String,
    pub kind: String,
    pub title: String,
    pub file: String,
    pub line: usize,
    pub evidence: String,
    pub confidence: f64,
    pub certainty: String,
    /// 只表示流程结构：unchanged / added / removed / modified。
    /// 连线标题、证据、代码命中或置信度变化不写入这里。
    pub status: String,
    /// 连线证据对应的源码/关系说明发生变化，但两端和关系类型未变。
    #[serde(default)]
    pub code_changed: bool,
    /// 文件、行号或证据文本发生变化，但两端和关系类型未变。
    #[serde(default)]
    pub evidence_changed: bool,
    /// 置信度/确认状态发生变化，与结构变化分开统计。
    #[serde(default)]
    pub certainty_changed: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewRisk {
    pub level: String,
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewImpact {
    pub entrypoints: Vec<TurnEntrypoint>,
    pub tests: Vec<TurnTest>,
    pub notes: Vec<String>,
    pub symbols: BTreeMap<String, Vec<SymbolDelta>>,
    pub flows: Vec<ReviewFlow>,
    pub verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BaselineFile {
    exists: bool,
    #[serde(default)]
    hash: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Baseline {
    complete: bool,
    reason: String,
    base_ref: String,
    files: BTreeMap<String, BaselineFile>,
    #[serde(default)]
    flows: BTreeMap<String, ReviewFlow>,
}

type FileDetailRow = (Option<String>, Option<String>, String, i64, i64);

struct SessionRow {
    id: i64,
    session_id: String,
    turn: i64,
    agent: String,
    status: String,
    started_at: String,
    ended_at: Option<String>,
    base_ref: String,
    baseline_json: String,
    impact_json: String,
    error: String,
}

/// 为一个 DSH 回合建立（或复用）审阅会话。
///
/// 基线必须在第一次工具执行前捕获。`turn_start` 事件已经满足这个时序；
/// 对旧版 Hook 没有 `turn_start` 的情况，第一次收到事件时也会尽力补一份。
pub fn ensure_session(
    db: &Db,
    repo: &Repo,
    session_id: &str,
    turn: i64,
    agent: &str,
    project: Option<&JavaProject>,
) -> Result<i64> {
    let session_id = if session_id.trim().is_empty() {
        "unknown"
    } else {
        session_id
    };
    let agent = if agent.trim().is_empty() {
        "DSH"
    } else {
        agent
    };
    let mut conn = db.write();
    conn.execute(
        "INSERT OR IGNORE INTO agent_sessions(repository_id,session_id,turn,agent,status)
         VALUES(?1,?2,?3,?4,'active')",
        params![repo.id, session_id, turn, agent],
    )?;
    let (id, baseline): (i64, String) = conn.query_row(
        "SELECT id, COALESCE(baseline_json,'') FROM agent_sessions
         WHERE repository_id=?1 AND session_id=?2 AND turn=?3",
        params![repo.id, session_id, turn],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    if baseline.is_empty() || baseline == "{}" {
        let captured = capture_baseline(&mut conn, id, repo, project)?;
        conn.execute(
            "UPDATE agent_sessions SET base_ref=?2,baseline_json=?3,updated_at=CURRENT_TIMESTAMP
             WHERE id=?1",
            params![id, captured.base_ref, serde_json::to_string(&captured)?],
        )?;
    }
    Ok(id)
}

fn capture_baseline(
    conn: &mut Connection,
    session_pk: i64,
    repo: &Repo,
    project: Option<&JavaProject>,
) -> Result<Baseline> {
    let root = Path::new(&repo.path);
    // `.git` may be a directory (normal checkout), a gitfile (linked worktree
    // or submodule), or absent (bare repo). Ask git instead of guessing from
    // the filesystem, and require `root` itself to be the worktree top-level:
    // `git status` paths from a subdirectory are relative to that subdirectory,
    // while `git show HEAD:<path>` expects repository-relative paths.
    if git_text(root, &["rev-parse", "--is-inside-work-tree"]).as_deref() != Some("true") {
        return Ok(Baseline {
            complete: false,
            reason: "该路径不在 Git 工作树内，无法建立可靠的任务前基线".to_string(),
            base_ref: String::new(),
            files: BTreeMap::new(),
            flows: BTreeMap::new(),
        });
    }
    let Some(top_level) = git_text(root, &["rev-parse", "--show-toplevel"]) else {
        return Ok(Baseline {
            complete: false,
            reason: "无法解析 Git 工作树根目录".to_string(),
            base_ref: String::new(),
            files: BTreeMap::new(),
            flows: BTreeMap::new(),
        });
    };
    if !same_directory(root, Path::new(&top_level)) {
        return Ok(Baseline {
            complete: false,
            reason: format!("仓库路径不是 Git 工作树根目录（根目录为 {top_level}）"),
            base_ref: String::new(),
            files: BTreeMap::new(),
            flows: BTreeMap::new(),
        });
    }
    let base_ref = git_text(root, &["rev-parse", "HEAD"]).unwrap_or_default();
    if base_ref.is_empty() {
        return Ok(Baseline {
            complete: false,
            reason: "仓库还没有首个提交，无法建立可靠的任务前基线".to_string(),
            base_ref,
            files: BTreeMap::new(),
            flows: BTreeMap::new(),
        });
    }
    let paths = status_paths(root)?;
    let mut files = BTreeMap::new();
    for path in paths.into_iter().take(MAX_BASELINE_FILES) {
        if !safe_relative(&path) || modules::is_ignored_rel(&path) {
            continue;
        }
        let full = root.join(&path);
        if !full.exists() {
            files.insert(
                path,
                BaselineFile {
                    exists: false,
                    hash: String::new(),
                },
            );
            continue;
        }
        let Some(bytes) = read_limited(&full) else {
            continue;
        };
        let hash = store_blob(conn, session_pk, &bytes)?;
        files.insert(path, BaselineFile { exists: true, hash });
    }
    Ok(Baseline {
        complete: true,
        reason: String::new(),
        base_ref,
        files,
        flows: project.map(baseline_flows).unwrap_or_default(),
    })
}

/// 活动中的 DSH 回合可能只上报工具事件、没有 workspace_changes；
/// 审阅读取时按时间节流刷新一次真实工作区，避免页面一直显示 0 个文件。
pub fn refresh_active(db: &Db, repo: &Repo) -> Result<Option<i64>> {
    let id = {
        let conn = db.read();
        conn.query_row(
            "SELECT id FROM agent_sessions
             WHERE repository_id=?1 AND status='active' AND agent='DSH'
               AND baseline_json<>'' AND baseline_json<>'{}'
               AND (updated_at IS NULL OR updated_at <= datetime('now','-2 seconds'))
             ORDER BY id DESC LIMIT 1",
            [repo.id],
            |row| row.get::<_, i64>(0),
        )
        .optional()?
    };
    if let Some(session_pk) = id {
        refresh_files(db, repo, session_pk)?;
        return Ok(Some(session_pk));
    }
    Ok(None)
}

/// 在任务进行中刷新文件差异；只写当前会话的文件表，不生成影响分析。
pub fn refresh_files(db: &Db, repo: &Repo, session_pk: i64) -> Result<()> {
    let mut conn = db.write();
    let session: SessionRow =
        load_session(&conn, session_pk)?.ok_or_else(|| anyhow::anyhow!("审阅会话不存在"))?;
    if session.baseline_json.is_empty() {
        return Ok(());
    }
    let baseline: Baseline = serde_json::from_str(&session.baseline_json).unwrap_or_default();
    let root = Path::new(&repo.path);
    let paths = collect_paths(&conn, repo.id, &session, &baseline, root)?;
    let mut rows = Vec::new();
    for path in paths {
        if !safe_relative(&path) || modules::is_ignored_rel(&path) {
            continue;
        }
        let old = baseline_old(&conn, session.id, root, &baseline, &path)?;
        let (new_exists, new) = read_path(root, &path);
        let old_hash = old.as_deref().map(hash_bytes).unwrap_or_default();
        let new_hash = new.as_deref().map(hash_bytes).unwrap_or_default();
        if old_hash == new_hash {
            continue;
        }
        let old_is_binary = old.as_deref().map(is_binary).unwrap_or(false);
        let new_is_binary = new.as_deref().map(is_binary).unwrap_or(false);
        let binary = old_is_binary || new_is_binary;
        let unreadable = new_exists && new.is_none();
        let (patch, added, deleted, truncated) = if binary || unreadable {
            (String::new(), 0, 0, unreadable)
        } else {
            diff_patch(
                old.as_deref()
                    .and_then(|value| std::str::from_utf8(value).ok())
                    .unwrap_or(""),
                new.as_deref()
                    .and_then(|value| std::str::from_utf8(value).ok())
                    .unwrap_or(""),
            )
        };
        if !old_hash.is_empty()
            && let Some(bytes) = old.as_deref()
        {
            let _ = store_blob(&mut conn, session.id, bytes);
        }
        if !new_hash.is_empty()
            && let Some(bytes) = new.as_deref()
        {
            let _ = store_blob(&mut conn, session.id, bytes);
        }
        let change_kind = if old_hash.is_empty() {
            "added"
        } else if !new_exists {
            "deleted"
        } else {
            "modified"
        };
        let (module, language) = file_meta(&conn, repo.id, &path);
        rows.push((
            path,
            change_kind,
            old_hash,
            new_hash,
            added,
            deleted,
            binary,
            truncated,
            patch,
            module,
            language,
        ));
    }
    rows.sort_by(|left, right| {
        let rank = |kind: &str| if kind == "deleted" { 0 } else { 1 };
        rank(left.1).cmp(&rank(right.1)).then(left.0.cmp(&right.0))
    });
    rows.truncate(MAX_FILES);
    let tx = conn.transaction()?;
    tx.execute(
        "DELETE FROM agent_session_files WHERE session_pk=?1",
        [session.id],
    )?;
    for (
        path,
        kind,
        old_hash,
        new_hash,
        added,
        deleted,
        binary,
        truncated_file,
        patch,
        module,
        language,
    ) in rows
    {
        let preexisting = baseline.files.contains_key(&path);
        let attribution = if session.agent == WATCH_AGENT {
            "watch"
        } else if changed_by_agent(&tx, repo, &session, &path)? {
            "agent"
        } else if preexisting {
            "preexisting"
        } else {
            "external"
        };
        tx.execute(
            "INSERT INTO agent_session_files(
               session_pk,path,change_kind,attribution,preexisting,old_hash,new_hash,
               added,deleted,binary,truncated,patch,module,language)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
            params![
                session.id,
                path,
                kind,
                attribution,
                preexisting as i32,
                null_if_empty(&old_hash),
                null_if_empty(&new_hash),
                added,
                deleted,
                binary as i32,
                truncated_file as i32,
                patch,
                module,
                language
            ],
        )?;
    }
    tx.execute(
        "UPDATE agent_sessions SET updated_at=CURRENT_TIMESTAMP WHERE id=?1",
        [session.id],
    )?;
    tx.commit()?;
    Ok(())
}

/// 冻结会话并生成面向人的入口 / 测试摘要。
pub fn finalize(
    db: &Db,
    repo: &Repo,
    session_pk: i64,
    project: Option<&JavaProject>,
) -> Result<()> {
    {
        let conn = db.write();
        conn.execute(
            "UPDATE agent_sessions SET status='finalizing',updated_at=CURRENT_TIMESTAMP WHERE id=?1",
            [session_pk],
        )?;
    }
    refresh_files(db, repo, session_pk)?;
    let impact = {
        let conn = db.read();
        let session: SessionRow =
            load_session(&conn, session_pk)?.ok_or_else(|| anyhow::anyhow!("审阅会话不存在"))?;
        if let Some(project) = project {
            let mut events =
                dsh::session_events(&conn, repo.id, &session.session_id, session.turn)?;
            normalize_event_paths(Path::new(&repo.path), &mut events);
            let turns = activity::build(&conn, project, repo.id, events, 1)?;
            turns
                .turns
                .into_iter()
                .next()
                .map(|turn| {
                    let mut symbols = BTreeMap::new();
                    for file in turn.files {
                        let deltas =
                            session_symbols(&conn, repo.id, &file.path, &session.started_at)
                                .unwrap_or_default();
                        if !deltas.is_empty() {
                            symbols.insert(file.path, deltas);
                        }
                    }
                    let entrypoints: Vec<TurnEntrypoint> =
                        turn.entrypoints.into_iter().take(30).collect();
                    let baseline: Baseline =
                        serde_json::from_str(&session.baseline_json).unwrap_or_default();
                    let mut flows = review_flows(project, &entrypoints);
                    for flow in &mut flows {
                        if let Some(before) = baseline.flows.get(&flow.entry_id) {
                            flow.before_steps = before.steps.clone();
                            flow.before_graph = before.graph.clone();
                            flow.before_chart = before.chart.clone();
                        }
                    }
                    ReviewImpact {
                        entrypoints,
                        tests: turn.tests.into_iter().take(40).collect(),
                        notes: turn.notes,
                        symbols,
                        flows,
                        verified: turn.summary.verified,
                    }
                })
                .unwrap_or_default()
        } else {
            ReviewImpact {
                notes: vec!["Java 语义图尚未可用，本次只生成了文件差异。".to_string()],
                ..ReviewImpact::default()
            }
        }
    };
    let conn = db.write();
    conn.execute(
        "UPDATE agent_sessions SET status='completed',ended_at=CURRENT_TIMESTAMP,
         impact_json=?2,error='',updated_at=CURRENT_TIMESTAMP WHERE id=?1",
        params![session_pk, serde_json::to_string(&impact)?],
    )?;
    Ok(())
}

pub fn mark_failed(db: &Db, session_pk: i64, error: &str) {
    let conn = db.write();
    let _ = conn.execute(
        "UPDATE agent_sessions SET status='failed',ended_at=CURRENT_TIMESTAMP,
         error=?2,updated_at=CURRENT_TIMESTAMP WHERE id=?1",
        params![session_pk, error.chars().take(500).collect::<String>()],
    );
}

pub fn report(db: &Db, repository_id: i64) -> Result<ReviewReport> {
    report_mode(db, repository_id, true)
}

/// 读取某一历史轮次冻结的完整审阅快照。轮次文件和 baseline/impact 都来自
/// 同一个 `agent_sessions` 记录，避免把 DSH 事件摘要和最近一轮的 diff 混用。
pub fn report_for_turn(
    db: &Db,
    repository_id: i64,
    session_id: &str,
    turn: i64,
) -> Result<Option<ReviewReport>> {
    let conn = db.read();
    let session: Option<SessionRow> = conn
        .query_row(
            "SELECT id,session_id,turn,agent,status,started_at,ended_at,base_ref,
                    COALESCE(baseline_json,''),COALESCE(impact_json,''),COALESCE(error,'')
             FROM agent_sessions WHERE repository_id=?1 AND session_id=?2 AND turn=?3
             ORDER BY id DESC LIMIT 1",
            params![repository_id, session_id, turn],
            map_session,
        )
        .optional()?;
    let Some(session) = session else {
        return Ok(None);
    };
    Ok(Some(report_from_session(&conn, session)?))
}

/// 只刷新文件差异和摘要的轻量审阅；文件监听每次改动先走这里，
/// 避免为了更新一个 diff 等待完整的主流程分析。
pub fn report_light(db: &Db, repository_id: i64) -> Result<ReviewReport> {
    report_mode(db, repository_id, false)
}

fn report_mode(db: &Db, repository_id: i64, include_impact: bool) -> Result<ReviewReport> {
    let session = {
        let conn = db.read();
        latest_session(&conn, repository_id)?
    };
    let Some(session) = session else {
        let repo = {
            let conn = db.read();
            db::get_repo(&conn, repository_id)?.ok_or_else(|| anyhow::anyhow!("仓库记录不存在"))?
        };
        return watch_report(db, &repo, include_impact);
    };
    // 文件监听会话不是一次冻结的 Agent 回合：每次打开/刷新都重新读工作区，
    // 否则第一次生成的 diff 会一直缓存到下一次重启。
    if session.agent == WATCH_AGENT {
        let repo = {
            let conn = db.read();
            db::get_repo(&conn, repository_id)?.ok_or_else(|| anyhow::anyhow!("仓库记录不存在"))?
        };
        return watch_report(db, &repo, include_impact);
    }
    let conn = db.read();
    report_from_session(&conn, session)
}

/// 没有 DSH 回合时，用“首次发现改动前到工作区”的差异生成只读审阅。
///
/// 这不是 Agent 归因：文件监听只能证明“工作区变了”，不能证明是谁改的。
/// 页面会明确标注“文件监听”，Hook 恢复后新的 DSH 会话会覆盖它。
fn watch_report(db: &Db, repo: &Repo, include_impact: bool) -> Result<ReviewReport> {
    let root = Path::new(&repo.path);
    // 工作区干净时不要伪造一个“0 文件审阅”，保留等待 DSH 的空状态。
    if status_paths(root)?.is_empty() {
        clear_watch_session(db, repo.id)?;
        return Ok(empty_report());
    }
    let (started_at, stored_ref) = {
        let conn = db.read();
        conn.query_row(
            "SELECT started_at,base_ref FROM agent_sessions
             WHERE repository_id=?1 AND session_id=?2 AND turn=0",
            params![repo.id, WATCH_SESSION_ID],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )
        .optional()?
        .unwrap_or_default()
    };
    // 首次兜底时记住“发现改动之前”的提交；之后即使 Agent 把改动提交了，
    // 基线也不跟着 HEAD 前移，否则已提交的改动会从审阅里消失。
    let base_ref = if stored_ref.is_empty() {
        watch_base_ref(root, &started_at)
            .unwrap_or_else(|| git_text(root, &["rev-parse", "HEAD"]).unwrap_or_default())
    } else if started_at.is_empty() {
        stored_ref
    } else {
        // 兼容旧版本：旧兜底会话曾把 base_ref 更新到最新 HEAD，
        // 用首次发现时间回推真正的起点。
        watch_base_ref(root, &started_at).unwrap_or(stored_ref)
    };
    let mut baseline_files = BTreeMap::new();
    for path in diff_paths(root, &base_ref)? {
        if safe_relative(&path) && !modules::is_ignored_rel(&path) {
            baseline_files.insert(
                path,
                BaselineFile {
                    exists: true,
                    hash: String::new(),
                },
            );
        }
    }
    let baseline = Baseline {
        complete: !base_ref.is_empty(),
        reason: if base_ref.is_empty() {
            "仓库还没有 HEAD 提交，无法生成任务前基线".to_string()
        } else {
            String::new()
        },
        base_ref: base_ref.clone(),
        files: baseline_files,
        flows: BTreeMap::new(),
    };
    let session_pk = {
        let conn = db.write();
        conn.execute(
            "INSERT OR IGNORE INTO agent_sessions(
               repository_id,session_id,turn,agent,status,base_ref,baseline_json,started_at,ended_at)
             VALUES(?1,?2,0,?3,'completed',?4,?5,CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)",
            params![
                repo.id,
                WATCH_SESSION_ID,
                WATCH_AGENT,
                base_ref,
                serde_json::to_string(&baseline)?
            ],
        )?;
        let id: i64 = conn.query_row(
            "SELECT id FROM agent_sessions
             WHERE repository_id=?1 AND session_id=?2 AND turn=0",
            params![repo.id, WATCH_SESSION_ID],
            |row| row.get(0),
        )?;
        conn.execute(
            "UPDATE agent_sessions SET base_ref=?2,baseline_json=?3,status='completed',
             error='',updated_at=CURRENT_TIMESTAMP WHERE id=?1",
            params![id, baseline.base_ref, serde_json::to_string(&baseline)?],
        )?;
        id
    };
    refresh_files(db, repo, session_pk)?;
    if include_impact {
        let project = {
            let conn = db.read();
            project_from_index(&conn, repo)?
        };
        let impact = {
            let conn = db.read();
            let turns = activity::build_watch(&conn, &project, repo.id, 1)?;
            if let Some(turn) = turns.turns.into_iter().next() {
                let entrypoints: Vec<TurnEntrypoint> =
                    turn.entrypoints.into_iter().take(30).collect();
                let flows = review_flows(&project, &entrypoints);
                ReviewImpact {
                    entrypoints,
                    tests: turn.tests.into_iter().take(40).collect(),
                    notes: vec![
                        "文件监听实时同步：当前显示首次发现改动前到工作区的差异；本轮未收到 DSH 工具事件。".to_string(),
                        "这里的改动不能区分 Agent、人工或外部进程；Hook 恢复后会自动切回 DSH 回合归因。".to_string(),
                    ],
                    symbols: BTreeMap::new(),
                    flows,
                    verified: turn.summary.verified,
                }
            } else {
                ReviewImpact {
                    notes: vec![
                        "文件监听实时同步：没有可用的 DSH 回合，只生成了工作区文件差异。"
                            .to_string(),
                        "Hook 恢复后会自动切回 DSH 回合归因。".to_string(),
                    ],
                    ..ReviewImpact::default()
                }
            }
        };
        let conn = db.write();
        conn.execute(
            "UPDATE agent_sessions SET status='completed',ended_at=CURRENT_TIMESTAMP,
             impact_json=?2,updated_at=CURRENT_TIMESTAMP WHERE id=?1",
            params![session_pk, serde_json::to_string(&impact)?],
        )?;
    } else {
        let conn = db.write();
        conn.execute(
            "UPDATE agent_sessions SET status='completed',ended_at=CURRENT_TIMESTAMP,
             updated_at=CURRENT_TIMESTAMP WHERE id=?1",
            params![session_pk],
        )?;
    }
    let conn = db.read();
    let session =
        load_session(&conn, session_pk)?.ok_or_else(|| anyhow::anyhow!("审阅会话不存在"))?;
    let mut out = report_from_session(&conn, session)?;
    out.notes.insert(
        0,
        "当前是文件监听实时视图：工作区变更会随索引事件自动同步，但 DSH Hook 本轮未上报事件，改动未归因到 Agent。".to_string(),
    );
    Ok(out)
}

fn watch_base_ref(root: &Path, started_at: &str) -> Option<String> {
    let started = started_at.trim();
    if started.is_empty() {
        return None;
    }
    let stamp = format!("{}Z", started.replacen(' ', "T", 1));
    git_text(
        root,
        &["rev-list", "-1", &format!("--before={stamp}"), "HEAD"],
    )
}

fn diff_paths(root: &Path, base_ref: &str) -> Result<Vec<String>> {
    if base_ref.is_empty() {
        return Ok(Vec::new());
    }
    let Some(bytes) = git_bytes(root, &["diff", "--name-only", "-z", base_ref, "--"]) else {
        return Ok(Vec::new());
    };
    Ok(bytes
        .split(|byte| *byte == 0)
        .filter_map(|field| std::str::from_utf8(field).ok())
        .map(str::to_string)
        .filter(|path| !path.is_empty())
        .collect())
}

fn clear_watch_session(db: &Db, repository_id: i64) -> Result<()> {
    let conn = db.write();
    let ids: Vec<i64> = {
        let mut stmt = conn.prepare(
            "SELECT id FROM agent_sessions
             WHERE repository_id=?1 AND session_id=?2 AND turn=0",
        )?;
        let rows = stmt.query_map(params![repository_id, WATCH_SESSION_ID], |row| row.get(0))?;
        let mut ids = Vec::new();
        for row in rows {
            ids.push(row?);
        }
        ids
    };
    for id in ids {
        conn.execute("DELETE FROM agent_session_files WHERE session_pk=?1", [id])?;
        conn.execute("DELETE FROM agent_session_blobs WHERE session_pk=?1", [id])?;
        conn.execute("DELETE FROM agent_sessions WHERE id=?1", [id])?;
    }
    Ok(())
}

fn empty_report() -> ReviewReport {
    ReviewReport {
        session: None,
        commit: None,
        summary: ReviewSummary::default(),
        files: Vec::new(),
        entrypoints: Vec::new(),
        related_entrypoints: Vec::new(),
        other_entries: Vec::new(),
        flows: Vec::new(),
        risks: Vec::new(),
        tests: Vec::new(),
        notes: Vec::new(),
        verified: false,
        impact_coverage: "complete".to_string(),
        impact_coverage_reasons: Vec::new(),
    }
}

fn project_from_index(conn: &Connection, repo: &Repo) -> Result<JavaProject> {
    let mut stmt = conn.prepare(
        "SELECT path FROM files
         WHERE repository_id=?1 AND deleted=0 AND language='Java'
         ORDER BY path",
    )?;
    let rows = stmt.query_map([repo.id], |row| row.get::<_, String>(0))?;
    let mut files = Vec::new();
    for row in rows {
        files.push(row?);
    }
    Ok(JavaProject::from_paths(Path::new(&repo.path), &files))
}

fn report_from_session(conn: &Connection, session: SessionRow) -> Result<ReviewReport> {
    let mut files = query_files(conn, session.id)?;
    let impact: ReviewImpact = serde_json::from_str(&session.impact_json).unwrap_or_default();
    let baseline: Baseline = serde_json::from_str(&session.baseline_json).unwrap_or_default();
    let mut summary = ReviewSummary {
        files: files.len(),
        entrypoints: impact.entrypoints.len(),
        tests: impact.tests.len(),
        verified: impact.verified,
        ..ReviewSummary::default()
    };
    for file in &mut files {
        summary.added += file.added;
        summary.deleted += file.deleted;
        match file.attribution.as_str() {
            "agent" => summary.agent_files += 1,
            "preexisting" => summary.preexisting_files += 1,
            _ => summary.external_files += 1,
        }
        summary.truncated |= file.truncated;
        if let Some(symbols) = impact.symbols.get(&file.path) {
            file.symbols = symbols.clone();
            summary.symbols += file.symbols.len();
        }
    }
    let mut risks = review_risks(&session, &summary, &impact, &baseline);
    if session.agent == WATCH_AGENT {
        risks.push(ReviewRisk {
            level: "info".to_string(),
            title: "未归因到 Agent".to_string(),
            detail: "这些是首次发现改动前到工作区的差异；Hook 恢复后，新的 DSH 回合会替代本视图。"
                .to_string(),
        });
        risks.truncate(8);
    }
    Ok(ReviewReport {
        commit: None,
        summary,
        files,
        entrypoints: impact.entrypoints,
        related_entrypoints: Vec::new(),
        other_entries: Vec::new(),
        flows: impact.flows,
        risks,
        tests: impact.tests,
        notes: impact.notes,
        verified: impact.verified,
        impact_coverage: "complete".to_string(),
        impact_coverage_reasons: Vec::new(),
        session: Some(ReviewSession {
            id: session.id,
            session_id: session.session_id,
            turn: session.turn,
            agent: session.agent,
            status: session.status,
            started_at: session.started_at,
            ended_at: session.ended_at,
            base_ref: session.base_ref,
            baseline_complete: baseline.complete,
            error: session.error,
        }),
    })
}

fn session_symbols(
    conn: &Connection,
    repository_id: i64,
    path: &str,
    started_at: &str,
) -> Result<Vec<SymbolDelta>> {
    let row: Option<(String, String, String)> = conn
        .query_row(
            "SELECT symbols_added,symbols_removed,symbols_changed FROM changes
             WHERE repository_id=?1 AND path=?2 AND created_at>=?3
             ORDER BY id DESC LIMIT 1",
            params![repository_id, path, started_at],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    let Some((added, removed, changed)) = row else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for (json, label) in [(added, "added"), (removed, "removed"), (changed, "changed")] {
        let names: Vec<String> = serde_json::from_str(&json).unwrap_or_default();
        for name in names.into_iter().take(6) {
            out.push(SymbolDelta {
                name,
                change: label.to_string(),
            });
        }
    }
    out.truncate(12);
    Ok(out)
}

fn baseline_flows(project: &JavaProject) -> BTreeMap<String, ReviewFlow> {
    let entrypoints: Vec<TurnEntrypoint> = project
        .entries()
        .into_iter()
        .take(30)
        .map(|entry| TurnEntrypoint {
            id: entry.id.clone(),
            http_method: entry.http_method.clone(),
            route: entry.path.clone(),
            controller: entry.controller.clone(),
            method: entry.method.clone(),
            feature: entry.feature.clone(),
            business_goal: entry.business_goal.clone(),
            file: entry.file.clone(),
            policy: entry.policy.clone(),
            reason: "任务开始时的入口快照".to_string(),
            ..TurnEntrypoint::default()
        })
        .collect();
    review_flows(project, &entrypoints)
        .into_iter()
        .map(|flow| (flow.entry_id.clone(), flow))
        .collect()
}

pub(crate) fn review_flows(
    project: &JavaProject,
    entrypoints: &[TurnEntrypoint],
) -> Vec<ReviewFlow> {
    review_flows_with_focus(project, entrypoints, &BTreeSet::new())
}

pub(crate) fn review_flows_with_focus(
    project: &JavaProject,
    entrypoints: &[TurnEntrypoint],
    focus: &BTreeSet<String>,
) -> Vec<ReviewFlow> {
    entrypoints
        .iter()
        .map(|entry| {
            let Some(chain) = project.chain(&entry.id) else {
                return ReviewFlow {
                    entry_id: entry.id.clone(),
                    feature: entry.feature.clone(),
                    http_method: entry.http_method.clone(),
                    route: entry.route.clone(),
                    summary: "主流程未构建（入口索引可能已变化）".to_string(),
                    steps: Vec::new(),
                    before_steps: Vec::new(),
                    branches: Vec::new(),
                    handoffs: Vec::new(),
                    before_status: String::new(),
                    graph: ReviewGraph::default(),
                    before_graph: ReviewGraph::default(),
                    chart: ReviewGraph::default(),
                    before_chart: ReviewGraph::default(),
                    relation: String::new(),
                    impact_evidence: String::new(),
                    unresolved: 0,
                    risk: true,
                };
            };
            let story = &chain.story;
            let mut graph = graph_from_chain(&chain);
            enrich_review_graph(&mut graph, project, &chain);
            let chart = if focus.is_empty() {
                crate::frontend::flowchart::build(project, &chain.entry)
            } else {
                crate::frontend::flowchart::build_with_focus(project, &chain.entry, focus)
            };
            let mut steps: Vec<ReviewFlowStep> = story
                .stages
                .iter()
                .take(32)
                .map(|stage| ReviewFlowStep {
                    phase: stage.phase.clone(),
                    kind: stage.kind.clone(),
                    title: stage.title.clone(),
                    detail: stage.detail.clone(),
                    evidence: stage.evidence.clone(),
                    risk: stage.risk,
                    code: Vec::new(),
                    signals: Vec::new(),
                    node_id: String::new(),
                })
                .collect();
            enrich_flow_steps(&mut steps, &graph);
            let (branches, handoffs) = build_flow_branches(&steps, &graph);
            let http_count = branches
                .iter()
                .find(|branch| branch.kind == "http")
                .map(|branch| branch.steps.len())
                .unwrap_or(0);
            let agent_count = branches
                .iter()
                .find(|branch| branch.kind == "agent")
                .map(|branch| branch.steps.len())
                .unwrap_or(0);
            let summary = if branches.is_empty() {
                format!(
                    "{} 步 · 读 {} 表 · 写 {} 表 · {} 未解析 · 异步关系未确认",
                    steps.len(),
                    story.summary.read_tables,
                    story.summary.write_tables,
                    story.summary.unresolved
                )
            } else if branches
                .first()
                .is_some_and(|branch| branch.kind == "other")
            {
                format!(
                    "{} 步 · 异步关系未确认 · 读 {} 表 · 写 {} 表",
                    branches[0].steps.len(),
                    story.summary.read_tables,
                    story.summary.write_tables
                )
            } else if agent_count > 0 {
                format!(
                    "HTTP {} 步 · Agent 恢复 {} 步 · {} 条异步交接 · 读 {} 表 · 写 {} 表",
                    http_count,
                    agent_count,
                    handoffs.len(),
                    story.summary.read_tables,
                    story.summary.write_tables
                )
            } else {
                format!(
                    "HTTP {} 步 · 读 {} 表 · 写 {} 表 · {} 未解析",
                    http_count,
                    story.summary.read_tables,
                    story.summary.write_tables,
                    story.summary.unresolved
                )
            };
            ReviewFlow {
                entry_id: entry.id.clone(),
                feature: entry.feature.clone(),
                http_method: entry.http_method.clone(),
                route: entry.route.clone(),
                summary,
                steps,
                before_steps: Vec::new(),
                branches,
                handoffs,
                before_status: String::new(),
                graph,
                before_graph: ReviewGraph::default(),
                chart,
                before_chart: ReviewGraph::default(),
                relation: String::new(),
                impact_evidence: String::new(),
                unresolved: story.summary.unresolved,
                risk: story.summary.unresolved > 0 || story.stages.iter().any(|stage| stage.risk),
            }
        })
        .collect()
}

fn review_risks(
    session: &SessionRow,
    summary: &ReviewSummary,
    impact: &ReviewImpact,
    baseline: &Baseline,
) -> Vec<ReviewRisk> {
    let mut risks = Vec::new();
    let mut push = |level: &str, title: &str, detail: String| {
        risks.push(ReviewRisk {
            level: level.to_string(),
            title: title.to_string(),
            detail,
        });
    };
    if session.status == "failed" {
        push(
            "high",
            "本轮审阅失败",
            if session.error.is_empty() {
                "冻结报告未完成，请检查服务日志。".to_string()
            } else {
                session.error.clone()
            },
        );
    }
    if summary.files == 0 {
        push(
            "info",
            "没有检测到代码变更",
            "本轮没有文件差异，暂不生成影响分析和风险评估；这不代表已经验证通过。".to_string(),
        );
        if session.status != "failed" && baseline.complete {
            risks.truncate(8);
            return risks;
        }
    }
    if !baseline.complete {
        push(
            "high",
            "基线不完整",
            if baseline.reason.is_empty() {
                "无法可靠区分任务前已有改动和本轮改动。".to_string()
            } else {
                baseline.reason.clone()
            },
        );
    }
    if summary.external_files > 0 {
        push(
            "medium",
            "检测到非 Agent 改动",
            format!(
                "{} 个文件无法归因到本轮 Agent 事件，可能由编辑器、构建或其他进程产生。",
                summary.external_files
            ),
        );
    }
    if summary.preexisting_files > 0 {
        push(
            "low",
            "包含任务前已有改动",
            format!(
                "{} 个文件在任务开始前已经修改；报告中仍按基线计算差异。",
                summary.preexisting_files
            ),
        );
    }
    if summary.files > 0 && summary.agent_files == 0 {
        push(
            "medium",
            "没有识别到 Agent 改动",
            "检出了文件差异，但没有匹配到本轮 DSH 事件；请核对 Hook 是否上报了路径。".to_string(),
        );
    }
    if summary.files > 0 && impact.tests.is_empty() {
        push(
            "medium",
            "静态分析未匹配到测试",
            "只表示没有找到测试类或测试方法，不代表已有测试覆盖，也不代表无需测试。".to_string(),
        );
    }
    let failed_tests = impact
        .tests
        .iter()
        .filter(|test| test.result == "command_failed")
        .count();
    if failed_tests > 0 {
        push(
            "high",
            "测试命令失败",
            format!(
                "{failed_tests} 个静态匹配测试所在轮次的测试命令失败；请查看命令输出并修复后重跑。"
            ),
        );
    }
    let observed_tests = impact
        .tests
        .iter()
        .filter(|test| test.result == "command_passed" || test.result == "command_failed")
        .count();
    if summary.files > 0 && !impact.tests.is_empty() && observed_tests == 0 && failed_tests == 0 {
        push(
            "medium",
            "关联测试未执行",
            "找到了测试类和断言，但没有观察到测试命令结果；静态匹配不能视为已验证。".to_string(),
        );
    }
    if summary.files > 0 && !summary.verified {
        push(
            "medium",
            "本轮没有验证记录",
            "没有观察到测试或构建命令；这不等于测试通过，请人工执行或补充验证。".to_string(),
        );
    }
    let unresolved: usize = impact.flows.iter().map(|flow| flow.unresolved).sum();
    if unresolved > 0 {
        push(
            "medium",
            "主流程存在未解析调用",
            format!("受影响入口的主流程共有 {unresolved} 处未解析节点，实际影响范围可能更大。"),
        );
    }
    if summary.truncated {
        push(
            "low",
            "部分 diff 被截断",
            "文件过大或差异过长，界面只展示了截断后的内容。".to_string(),
        );
    }
    if risks.is_empty() {
        risks.push(ReviewRisk {
            level: "low".to_string(),
            title: "未发现明显风险".to_string(),
            detail: "已生成文件差异和静态影响分析；这不等于风险已关闭，也不代表测试通过。"
                .to_string(),
        });
    }
    risks.truncate(8);
    risks
}

pub fn file_detail(db: &Db, repository_id: i64, path: &str) -> Result<Option<ReviewFileDetail>> {
    let conn = db.read();
    let Some(session) = latest_session(&conn, repository_id)? else {
        return Ok(None);
    };
    file_detail_in_session(&conn, session.id, path)
}

pub fn file_detail_for_turn(
    db: &Db,
    repository_id: i64,
    session_id: &str,
    turn: i64,
    path: &str,
) -> Result<Option<ReviewFileDetail>> {
    let conn = db.read();
    let session: Option<SessionRow> = conn
        .query_row(
            "SELECT id,session_id,turn,agent,status,started_at,ended_at,base_ref,
                    COALESCE(baseline_json,''),COALESCE(impact_json,''),COALESCE(error,'')
             FROM agent_sessions WHERE repository_id=?1 AND session_id=?2 AND turn=?3
             ORDER BY id DESC LIMIT 1",
            params![repository_id, session_id, turn],
            map_session,
        )
        .optional()?;
    let Some(session) = session else {
        return Ok(None);
    };
    file_detail_in_session(&conn, session.id, path)
}

fn file_detail_in_session(
    conn: &Connection,
    session_pk: i64,
    path: &str,
) -> Result<Option<ReviewFileDetail>> {
    let row: Option<FileDetailRow> = conn
        .query_row(
            "SELECT old_hash,new_hash,patch,binary,truncated FROM agent_session_files
             WHERE session_pk=?1 AND path=?2",
            params![session_pk, path],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )
        .optional()?;
    let Some((old_hash, new_hash, patch, binary, truncated)) = row else {
        return Ok(None);
    };
    Ok(Some(ReviewFileDetail {
        path: path.to_string(),
        old_text: blob_text(conn, session_pk, old_hash.as_deref())?,
        new_text: blob_text(conn, session_pk, new_hash.as_deref())?,
        patch,
        binary: binary != 0,
        truncated: truncated != 0,
    }))
}

fn collect_paths(
    conn: &Connection,
    repository_id: i64,
    session: &SessionRow,
    baseline: &Baseline,
    root: &Path,
) -> Result<BTreeSet<String>> {
    let mut paths: BTreeSet<String> = baseline.files.keys().cloned().collect();
    for path in status_paths(root)? {
        paths.insert(path);
    }
    let mut stmt = conn.prepare(
        "SELECT path FROM dsh_events
         WHERE repository_id=?1 AND session_id=?2 AND turn=?3 AND path<>''",
    )?;
    let rows = stmt.query_map(
        params![repository_id, session.session_id, session.turn],
        |row| row.get::<_, String>(0),
    )?;
    for row in rows {
        if let Some(path) = normalize_path(root, &row?) {
            paths.insert(path);
        }
    }
    let mut stmt =
        conn.prepare("SELECT path FROM changes WHERE repository_id=?1 AND created_at>=?2")?;
    let rows = stmt.query_map(params![repository_id, session.started_at], |row| {
        row.get::<_, String>(0)
    })?;
    for row in rows {
        paths.insert(row?);
    }
    Ok(paths)
}

fn changed_by_agent(
    conn: &Connection,
    repo: &Repo,
    session: &SessionRow,
    path: &str,
) -> Result<bool> {
    let root = Path::new(&repo.path);
    let mut stmt = conn.prepare(
        "SELECT path FROM dsh_events
         WHERE repository_id=?1 AND session_id=?2 AND turn=?3 AND path<>''",
    )?;
    let rows = stmt.query_map(params![repo.id, session.session_id, session.turn], |row| {
        row.get::<_, String>(0)
    })?;
    for row in rows {
        if normalize_path(root, &row?).as_deref() == Some(path) {
            return Ok(true);
        }
    }
    let repository_id = repo.id;
    let change: i64 = conn.query_row(
        "SELECT COUNT(*) FROM changes WHERE repository_id=?1 AND path=?2 AND created_at>=?3",
        params![repository_id, path, session.started_at],
        |row| row.get(0),
    )?;
    Ok(change > 0)
}

fn latest_session(conn: &Connection, repository_id: i64) -> Result<Option<SessionRow>> {
    Ok(conn
        .query_row(
            "SELECT id,session_id,turn,agent,status,started_at,ended_at,base_ref,
                    COALESCE(baseline_json,''),COALESCE(impact_json,''),COALESCE(error,'')
             FROM agent_sessions WHERE repository_id=?1 ORDER BY id DESC LIMIT 1",
            [repository_id],
            map_session,
        )
        .optional()?)
}

fn load_session(conn: &Connection, id: i64) -> Result<Option<SessionRow>> {
    Ok(conn
        .query_row(
            "SELECT id,session_id,turn,agent,status,started_at,ended_at,base_ref,
                    COALESCE(baseline_json,''),COALESCE(impact_json,''),COALESCE(error,'')
             FROM agent_sessions WHERE id=?1",
            [id],
            map_session,
        )
        .optional()?)
}

fn map_session(row: &rusqlite::Row<'_>) -> rusqlite::Result<SessionRow> {
    Ok(SessionRow {
        id: row.get(0)?,
        session_id: row.get(1)?,
        turn: row.get(2)?,
        agent: row.get(3)?,
        status: row.get(4)?,
        started_at: row.get(5)?,
        ended_at: row.get(6)?,
        base_ref: row.get(7)?,
        baseline_json: row.get(8)?,
        impact_json: row.get(9)?,
        error: row.get(10)?,
    })
}

fn query_files(conn: &Connection, session_pk: i64) -> Result<Vec<ReviewFile>> {
    let mut stmt = conn.prepare(
        "SELECT path,change_kind,attribution,preexisting,added,deleted,binary,truncated,module,language
         FROM agent_session_files WHERE session_pk=?1 ORDER BY id",
    )?;
    let rows = stmt.query_map([session_pk], |row| {
        Ok(ReviewFile {
            path: row.get(0)?,
            old_path: None,
            change_kind: row.get(1)?,
            attribution: row.get(2)?,
            preexisting: row.get::<_, i64>(3)? != 0,
            added: row.get(4)?,
            deleted: row.get(5)?,
            binary: row.get::<_, i64>(6)? != 0,
            truncated: row.get::<_, i64>(7)? != 0,
            module: row.get(8)?,
            language: row.get(9)?,
            symbols: Vec::new(),
            change_symbols: Vec::new(),
            unresolved_ranges: Vec::new(),
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

fn file_meta(conn: &Connection, repository_id: i64, path: &str) -> (String, String) {
    conn.query_row(
        "SELECT COALESCE(m.name,''),f.language FROM files f
         LEFT JOIN modules m ON m.id=f.module_id
         WHERE f.repository_id=?1 AND f.path=?2 AND f.deleted=0",
        params![repository_id, path],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .optional()
    .ok()
    .flatten()
    .unwrap_or_default()
}

fn baseline_old(
    conn: &Connection,
    session_pk: i64,
    root: &Path,
    baseline: &Baseline,
    path: &str,
) -> Result<Option<Vec<u8>>> {
    if let Some(file) = baseline.files.get(path) {
        if !file.exists {
            return Ok(None);
        }
        if !file.hash.is_empty() {
            return blob_bytes(conn, session_pk, Some(&file.hash));
        }
    }
    if baseline.base_ref.is_empty() {
        return Ok(None);
    }
    Ok(git_bytes(
        root,
        &["show", &format!("{}:{}", baseline.base_ref, path)],
    ))
}

fn blob_bytes(conn: &Connection, session_pk: i64, hash: Option<&str>) -> Result<Option<Vec<u8>>> {
    let Some(hash) = hash else {
        return Ok(None);
    };
    Ok(conn
        .query_row(
            "SELECT content FROM agent_session_blobs WHERE session_pk=?1 AND hash=?2",
            params![session_pk, hash],
            |row| row.get(0),
        )
        .optional()?)
}

fn read_path(root: &Path, path: &str) -> (bool, Option<Vec<u8>>) {
    let full = root.join(path);
    let exists = full.is_file();
    (exists, read_limited(&full))
}

fn read_limited(path: &Path) -> Option<Vec<u8>> {
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_FILE_BYTES as u64 {
        return None;
    }
    std::fs::read(path).ok()
}

fn store_blob(conn: &mut Connection, session_pk: i64, bytes: &[u8]) -> Result<String> {
    let hash = hash_bytes(bytes);
    conn.execute(
        "INSERT OR IGNORE INTO agent_session_blobs(session_pk,hash,content) VALUES(?1,?2,?3)",
        params![session_pk, hash, bytes],
    )?;
    Ok(hash)
}

fn blob_text(conn: &Connection, session_pk: i64, hash: Option<&str>) -> Result<String> {
    let Some(hash) = hash else {
        return Ok(String::new());
    };
    let content: Option<Vec<u8>> = conn
        .query_row(
            "SELECT content FROM agent_session_blobs WHERE session_pk=?1 AND hash=?2",
            params![session_pk, hash],
            |row| row.get(0),
        )
        .optional()?;
    Ok(content
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_default())
}

fn hash_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(8_192).any(|byte| *byte == 0) || std::str::from_utf8(bytes).is_err()
}

fn diff_patch(old: &str, new: &str) -> (String, i64, i64, bool) {
    let diff = TextDiff::from_lines(old, new);
    let mut added = 0i64;
    let mut deleted = 0i64;
    for change in diff.iter_all_changes() {
        match change.tag() {
            ChangeTag::Insert => added += 1,
            ChangeTag::Delete => deleted += 1,
            ChangeTag::Equal => {}
        }
    }
    let unified = diff
        .unified_diff()
        .context_radius(3)
        .header("before", "after")
        .to_string();
    let truncated = unified.chars().count() > MAX_PATCH_CHARS;
    let patch = if truncated {
        unified.chars().take(MAX_PATCH_CHARS).collect()
    } else {
        unified
    };
    (patch, added, deleted, truncated)
}

fn null_if_empty(value: &str) -> Option<&str> {
    if value.is_empty() { None } else { Some(value) }
}

pub(crate) fn normalize_event_paths(root: &Path, events: &mut [crate::core::model::DshEvent]) {
    for event in events {
        if event.path.is_empty() {
            continue;
        }
        if let Some(path) = normalize_path(root, &event.path) {
            event.path = path;
        }
    }
}

fn normalize_path(root: &Path, path: &str) -> Option<String> {
    let normalized = path.replace('\\', "/");
    let candidate = Path::new(&normalized);
    let relative = if candidate.is_absolute() {
        candidate
            .strip_prefix(root)
            .ok()?
            .to_string_lossy()
            .to_string()
    } else {
        normalized.trim_start_matches("./").to_string()
    };
    if safe_relative(&relative) {
        Some(relative)
    } else {
        None
    }
}

fn same_directory(left: &Path, right: &Path) -> bool {
    match (std::fs::canonicalize(left), std::fs::canonicalize(right)) {
        (Ok(left), Ok(right)) => left == right,
        _ => left == right,
    }
}

fn safe_relative(path: &str) -> bool {
    if path.is_empty() || path.starts_with('/') || path.contains('\\') {
        return false;
    }
    Path::new(path)
        .components()
        .all(|component| matches!(component, Component::Normal(_) | Component::CurDir))
}

fn git_text(root: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .args(["--no-pager", "-C"])
        .arg(root)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn git_bytes(root: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let output = Command::new("git")
        .args(["--no-pager", "-C"])
        .arg(root)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(output.stdout)
}

fn status_paths(root: &Path) -> Result<Vec<String>> {
    let mut command = Command::new("git");
    command
        .args(["--no-pager", "-C"])
        .arg(root)
        .args(["status", "--porcelain=v1", "-z", "--untracked-files=all"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0");
    let output = command.output();
    let Ok(output) = output else {
        return Ok(Vec::new());
    };
    if !output.status.success() {
        return Ok(Vec::new());
    }
    let mut paths = Vec::new();
    let fields: Vec<&[u8]> = output.stdout.split(|byte| *byte == 0).collect();
    let mut index = 0;
    while index < fields.len() {
        let field = fields[index];
        index += 1;
        if field.len() < 4 {
            continue;
        }
        let status = &field[..2];
        let path = String::from_utf8_lossy(&field[3..]).to_string();
        if path.is_empty() {
            continue;
        }
        paths.push(path);
        if status.starts_with(b"R") || status.starts_with(b"C") {
            // rename/copy 的原路径在下一个 NUL 字段。
            index += 1;
        }
    }
    paths.sort();
    paths.dedup();
    Ok(paths)
}

/// 把已有 Java ChainView 归一化成审阅用节点/边，不重新扫描仓库。
/// 节点标题只使用路由、方法名、Topic、表名等静态字段。
pub(crate) fn graph_from_chain(chain: &ChainView) -> ReviewGraph {
    let mut id_map: BTreeMap<String, String> = BTreeMap::new();
    for node in &chain.nodes {
        id_map.insert(node.id.clone(), graph_node_id(node));
    }
    let mut incoming: BTreeMap<&str, Vec<&ChainEdge>> = BTreeMap::new();
    for edge in &chain.edges {
        incoming.entry(edge.to.as_str()).or_default().push(edge);
    }
    let mut nodes = Vec::new();
    let mut seen = BTreeMap::new();
    for node in &chain.nodes {
        let id = id_map
            .get(&node.id)
            .cloned()
            .unwrap_or_else(|| node.id.clone());
        if seen.contains_key(&id) {
            continue;
        }
        let input = incoming
            .get(node.id.as_str())
            .and_then(|edges| edges.first())
            .map(|edge| edge.kind.as_str())
            .unwrap_or_default();
        let (title, artifacts) = graph_node_title(node, chain, input);
        let file = node.file.clone();
        let evidence = if file.is_empty() || node.line == 0 {
            if node.detail.is_empty() {
                node.status.clone()
            } else {
                node.detail.clone()
            }
        } else {
            format!("{}:{} · {}", file, node.line, node.detail)
        };
        seen.insert(id.clone(), true);
        nodes.push(ReviewGraphNode {
            id,
            kind: node.kind.clone(),
            title,
            detail: node.detail.clone(),
            file,
            line: node.line,
            evidence,
            confidence: node.confidence,
            certainty: certainty(node.confidence, &node.status),
            status: if node.status == "unresolved" {
                "unresolved".to_string()
            } else {
                "unchanged".to_string()
            },
            code_changed: false,
            evidence_changed: false,
            certainty_changed: false,
            symbol: node_symbol(node),
            business: String::new(),
            reason: String::new(),
            outcome: String::new(),
            code: Vec::new(),
            signals: Vec::new(),
            artifacts,
        });
    }
    let mut edges = Vec::new();
    let mut edge_seen = BTreeMap::new();
    for edge in &chain.edges {
        let from = id_map
            .get(&edge.from)
            .cloned()
            .unwrap_or_else(|| edge.from.clone());
        let to = id_map
            .get(&edge.to)
            .cloned()
            .unwrap_or_else(|| edge.to.clone());
        let id = format!("{from}->{to}:{}", edge.kind);
        if edge_seen.contains_key(&id) {
            continue;
        }
        edge_seen.insert(id.clone(), true);
        let (file, line) = evidence_location(&edge.evidence);
        edges.push(ReviewGraphEdge {
            id,
            from,
            to,
            kind: edge.kind.clone(),
            title: edge_title(&edge.kind).to_string(),
            file,
            line,
            evidence: edge.evidence.clone(),
            confidence: edge.confidence,
            certainty: if matches!(edge.kind.as_str(), "CALL_INTERFACE" | "CALL_IMPL") {
                "inferred".to_string()
            } else {
                certainty(edge.confidence, "resolved")
            },
            status: "unchanged".to_string(),
            code_changed: false,
            evidence_changed: false,
            certainty_changed: false,
        });
    }
    ReviewGraph {
        nodes,
        edges,
        truncated: false,
        incomplete: false,
        missing: Vec::new(),
    }
}

/// 审阅层在原始调用图之上补充业务动作与异步交接。
///
/// 这里只使用本地源码：方法声明附近的 Javadoc、实际调用行、字段/局部变量
/// 类型和静态调用关系。无法从源码确认的关系不会补边。
fn enrich_review_graph(graph: &mut ReviewGraph, project: &JavaProject, chain: &ChainView) {
    let mut methods: Vec<(String, String)> = Vec::new();
    for node in &mut graph.nodes {
        let Some((class, method)) = method_for_graph_node(project, chain, node) else {
            continue;
        };
        let doc = method_doc(project, class, method);
        let business = if node.kind == "entry" {
            entry_business(class, method, &doc, chain)
        } else {
            business_for_method(class, method, &doc)
        };
        if !business.is_empty() {
            methods.push((node.id.clone(), business));
        }
        node.code = core_code(project, class, method);
        node.signals = detect_signals(project, class, method);
        if method.name == "require"
            && let Some(branch) = method.branches.iter().find(|branch| {
                branch.line > 0 && (branch.text.contains("account") || branch.text.contains("=="))
            })
        {
            node.evidence = format!(
                "{} · {}:{} · {}",
                node.evidence, class.file, branch.line, branch.text
            );
        }
        if node.kind == "entry" {
            node.artifacts.insert(
                "route".to_string(),
                format!("{} {}", chain.entry.http_method, chain.entry.path),
            );
            node.artifacts
                .insert("http_method".to_string(), chain.entry.http_method.clone());
        }
    }
    for (id, business) in methods {
        if let Some(node) = graph.nodes.iter_mut().find(|node| node.id == id) {
            node.business = business.clone();
            node.title = business;
            if node.kind == "method" {
                node.detail = node.symbol.clone();
            }
        }
    }
    for node in &mut graph.nodes {
        if node.kind == "table" {
            let table = node
                .artifacts
                .get("table")
                .cloned()
                .unwrap_or_else(|| node.title.clone());
            node.business = table_business(&table);
            node.title = node.business.clone();
        }
        if node.kind == "mapper" || node.kind == "repository" {
            if let Some(table) = node
                .detail
                .split('→')
                .nth(1)
                .map(str::trim)
                .filter(|table| !table.is_empty())
            {
                node.artifacts
                    .entry("table".to_string())
                    .or_insert_with(|| table.to_string());
            }
            let business = data_business(project, node);
            if !business.is_empty() {
                node.business = business;
                node.title = node.business.clone();
            }
        }
    }

    attach_async_handoffs(graph, project);
    attach_response(graph, project, chain);
    attach_reasons(graph);
}

fn method_for_graph_node<'a>(
    project: &'a JavaProject,
    chain: &'a ChainView,
    node: &ReviewGraphNode,
) -> Option<(&'a JavaClass, &'a JavaMethod)> {
    if node.kind == "entry" {
        let class = project.class(&chain.entry.controller_fqn)?;
        let method = class
            .methods
            .iter()
            .find(|method| method.name == chain.entry.method)?;
        return Some((class, method));
    }
    if node.kind != "method" {
        return None;
    }
    let class = project.class(&node.detail)?;
    let method_name = node.symbol.rsplit('.').next().unwrap_or(&node.symbol);
    let method = class
        .methods
        .iter()
        .find(|method| method.name == method_name)?;
    Some((class, method))
}

fn entry_business(
    _class: &JavaClass,
    method: &JavaMethod,
    doc: &str,
    _chain: &ChainView,
) -> String {
    match method.name.as_str() {
        "answerQuestion" => "接收用户答案".to_string(),
        _ => business_for_method(_class, method, doc),
    }
}

fn business_for_method(class: &JavaClass, method: &JavaMethod, doc: &str) -> String {
    let name = method.name.as_str();
    let has_account = method
        .params
        .iter()
        .any(|param| param.name.to_ascii_lowercase().contains("account"));
    let business = match name {
        "answer" => "提交答案并唤醒等待方",
        "answerQuestion" => "解析答案参数",
        "ask" => "发起提问并等待回答",
        "askUserQuestion" => "提交工具提问",
        "require" => {
            if has_account {
                "校验对话轮次归属"
            } else {
                "校验对话轮次"
            }
        }
        "markStatus" => "更新对话轮次状态",
        "cancelRun" => "取消本轮执行",
        "resume" => "恢复本轮执行",
        "watchdog" => "检查超时轮次",
        "sessionUsage" => "读取会话用量",
        "selectOne" => "查询一条记录",
        "selectList" | "selectBatchIds" => "查询记录列表",
        "selectCount" => "统计记录数量",
        "insert" | "save" => "保存记录",
        "update" => "更新记录",
        "delete" | "remove" => "删除记录",
        "complete" => "完成等待信号",
        "completeExceptionally" => "终止等待信号",
        "get" | "join" => "等待异步结果",
        "invoke" => "执行工具调用",
        "cancel" => "取消操作",
        _ => "",
    };
    if !business.is_empty() {
        return business.to_string();
    }
    if !doc.is_empty() {
        return doc.to_string();
    }
    // 兜底只描述动作，不把方法名当成业务名。
    let verb = if name.starts_with("get") || name.starts_with("load") || name.starts_with("find") {
        "读取"
    } else if name.starts_with("is") || name.starts_with("has") || name.starts_with("check") {
        "判断"
    } else if name.starts_with("create") || name.starts_with("build") {
        "准备"
    } else if name.starts_with("send") || name.starts_with("publish") {
        "发送"
    } else if name.starts_with("handle") || name.starts_with("process") {
        "处理"
    } else {
        "执行"
    };
    format!("{verb} {}", class.simple)
}

fn table_business(table: &str) -> String {
    match table {
        "geo_chat_run" => "对话轮次记录".to_string(),
        "geo_chat_message" => "对话消息记录".to_string(),
        "geo_chat_question" => "待回答提问记录".to_string(),
        _ => format!("数据表 {table}"),
    }
}

fn data_business(project: &JavaProject, node: &ReviewGraphNode) -> String {
    let mapper = node.symbol.split('.').next().unwrap_or("");
    if project
        .classes()
        .find(|class| class.simple == mapper)
        .is_none()
    {
        return String::new();
    }
    let table = node
        .artifacts
        .get("table")
        .map(String::as_str)
        .unwrap_or("");
    let table_name = if table.is_empty() {
        String::new()
    } else {
        table_business(table)
    };
    match node.symbol.rsplit('.').next().unwrap_or("") {
        "selectOne" => {
            if table_name.is_empty() {
                "查询一条记录".to_string()
            } else {
                format!("查询{table_name}")
            }
        }
        "selectList" | "selectBatchIds" => {
            if table_name.is_empty() {
                "查询记录列表".to_string()
            } else {
                format!("查询{table_name}列表")
            }
        }
        "insert" | "save" => {
            if table_name.is_empty() {
                "保存记录".to_string()
            } else {
                format!("保存{table_name}")
            }
        }
        "update" => {
            if table_name.is_empty() {
                "更新记录".to_string()
            } else {
                format!("更新{table_name}")
            }
        }
        _ => String::new(),
    }
}

fn method_doc(project: &JavaProject, class: &JavaClass, method: &JavaMethod) -> String {
    let Some(lines) = source_lines(project, &class.file) else {
        return String::new();
    };
    doc_before(&lines, method.line).unwrap_or_default()
}

fn class_doc(project: &JavaProject, class: &JavaClass) -> String {
    let Some(lines) = source_lines(project, &class.file) else {
        return String::new();
    };
    doc_before(&lines, class.line).unwrap_or_default()
}

fn source_lines(project: &JavaProject, file: &str) -> Option<Vec<String>> {
    if project.root.as_os_str().is_empty() || file.is_empty() {
        return None;
    }
    std::fs::read_to_string(project.root.join(file))
        .ok()
        .map(|source| source.lines().map(str::to_string).collect())
}

fn doc_before(lines: &[String], declaration_line: usize) -> Option<String> {
    if declaration_line < 2 || declaration_line > lines.len() + 1 {
        return None;
    }
    let mut index = declaration_line.saturating_sub(2);
    loop {
        let line = lines.get(index)?.trim();
        if line.is_empty() || line.starts_with('@') {
            if index == 0 {
                return None;
            }
            index -= 1;
            continue;
        }
        if !line.ends_with("*/") {
            return None;
        }
        let end = index;
        let mut start = end;
        while start > 0 && !lines[start].trim_start().starts_with("/**") {
            start -= 1;
        }
        if !lines[start].trim_start().starts_with("/**") {
            return None;
        }
        // 中间隔了另一个方法/字段的结束括号，说明这段注释不属于当前声明。
        if lines[end + 1..declaration_line.saturating_sub(1)]
            .iter()
            .any(|line| line.trim() == "}")
        {
            return None;
        }
        let raw = lines[start..=end]
            .iter()
            .map(|line| {
                line.trim()
                    .trim_start_matches("/**")
                    .trim_start_matches("*/")
                    .trim_start_matches('*')
                    .trim()
            })
            .filter(|line| !line.is_empty() && !line.starts_with('@'))
            .collect::<Vec<_>>()
            .join(" ");
        let clean = raw
            .split(['。', '；'])
            .next()
            .unwrap_or(&raw)
            .split('：')
            .next()
            .unwrap_or(&raw)
            .trim()
            .chars()
            .take(48)
            .collect::<String>();
        return (!clean.is_empty()).then_some(clean);
    }
}

fn nearby_source_line(
    project: &JavaProject,
    file: &str,
    declaration_line: usize,
    needle: &str,
) -> Option<(usize, String)> {
    let lines = source_lines(project, file)?;
    let start = declaration_line.saturating_sub(14);
    let end = declaration_line.min(lines.len());
    (start..=end).rev().find_map(|line| {
        let text = lines.get(line.saturating_sub(1))?.trim();
        text.contains(needle).then(|| (line, text.to_string()))
    })
}

fn source_line(project: &JavaProject, file: &str, line: usize) -> String {
    source_lines(project, file)
        .and_then(|lines| lines.get(line.saturating_sub(1)).cloned())
        .map(|line| line.trim().to_string())
        .unwrap_or_default()
}

fn code_line(line: usize, text: String) -> ReviewCodeLine {
    ReviewCodeLine { line, text }
}

fn method_source_lines(
    project: &JavaProject,
    class: &JavaClass,
    method: &JavaMethod,
) -> Vec<(usize, String)> {
    let Some(lines) = source_lines(project, &class.file) else {
        return Vec::new();
    };
    let end = method.end_line.min(lines.len());
    (method.line..=end)
        .filter_map(|line| {
            lines
                .get(line.saturating_sub(1))
                .map(|text| (line, text.trim().to_string()))
        })
        .collect()
}

fn choose_code_line(
    lines: &[(usize, String)],
    selected: &mut Vec<usize>,
    needle: &str,
    skip: Option<usize>,
) {
    if selected.len() >= 2 {
        return;
    }
    if let Some((line, _)) = lines.iter().find(|(line, text)| {
        Some(*line) != skip
            && !selected.contains(line)
            && text.to_ascii_lowercase().contains(needle)
    }) {
        selected.push(*line);
    }
}

fn core_code(project: &JavaProject, class: &JavaClass, method: &JavaMethod) -> Vec<ReviewCodeLine> {
    let lines = method_source_lines(project, class, method);
    if lines.is_empty() {
        return Vec::new();
    }
    let mut selected: Vec<usize> = Vec::new();
    match method.name.as_str() {
        "ask" => choose_code_line(&lines, &mut selected, ".get(", None),
        "answer" => choose_code_line(&lines, &mut selected, ".complete(", None),
        "require" => {
            if let Some((line, _)) = lines.iter().find(|(line, text)| {
                *line != method.line
                    && text.starts_with("if ")
                    && text.to_ascii_lowercase().contains("accountid")
            }) {
                selected.push(*line);
            }
            choose_code_line(&lines, &mut selected, "throw ", None);
        }
        "cancelRun" => {
            choose_code_line(&lines, &mut selected, "completeexceptionally", None);
            choose_code_line(&lines, &mut selected, "cancel", None);
        }
        _ => {
            for needle in [
                ".setifabsent(",
                ".complete(",
                ".get(",
                "synchronized",
                "return ",
            ] {
                choose_code_line(&lines, &mut selected, needle, None);
            }
        }
    }
    if selected.is_empty() {
        selected.push(method.line);
    }
    selected
        .into_iter()
        .filter_map(|line| {
            lines
                .iter()
                .find(|(candidate, _)| *candidate == line)
                .map(|(_, text)| code_line(line, text.clone()))
        })
        .collect()
}

fn add_signal(signals: &mut Vec<ReviewSignal>, kind: &str, label: &str, detail: String) {
    if signals
        .iter()
        .any(|signal| signal.kind == kind && signal.label == label)
    {
        return;
    }
    signals.push(ReviewSignal {
        kind: kind.to_string(),
        label: label.to_string(),
        detail,
    });
}

fn source_matching<'a>(lines: &'a [(usize, String)], needle: &str) -> Option<&'a str> {
    let lower = needle.to_ascii_lowercase();
    lines
        .iter()
        .find(|(_, text)| text.to_ascii_lowercase().contains(&lower))
        .map(|(_, text)| text.as_str())
}

fn detect_signals(
    project: &JavaProject,
    class: &JavaClass,
    method: &JavaMethod,
) -> Vec<ReviewSignal> {
    let lines = method_source_lines(project, class, method);
    let source = lines
        .iter()
        .map(|(_, text)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n")
        .to_ascii_lowercase();
    let mut signals = Vec::new();
    let future_local = method.locals.iter().any(|local| is_future_type(&local.ty));
    let future_source =
        future_local || source.contains("completablefuture") || source.contains("future");
    if future_source {
        if method
            .calls
            .iter()
            .any(|call| matches!(call.method.as_str(), "get" | "join") && future_receiver(call))
            || (future_local && source.contains("future.get("))
        {
            add_signal(
                &mut signals,
                "async_wait",
                "异步等待",
                source_matching(&lines, ".get(")
                    .unwrap_or("CompletableFuture.get 阻塞等待")
                    .to_string(),
            );
        }
        if method.calls.iter().any(|call| call.method == "complete")
            || source.contains(".complete(")
        {
            add_signal(
                &mut signals,
                "async_complete",
                "异步唤醒",
                source_matching(&lines, ".complete(")
                    .unwrap_or("CompletableFuture.complete 唤醒等待方")
                    .to_string(),
            );
        }
    }
    let concurrent_field = class.fields.iter().find(|field| {
        let ty = field.ty.to_ascii_lowercase();
        ty.contains("concurrenthashmap") || ty.contains("linkedblockingqueue")
    });
    if source.contains("concurrenthashmap") || concurrent_field.is_some() {
        let detail = concurrent_field
            .map(|field| format!("字段 {}: {}", field.name, field.ty))
            .unwrap_or_else(|| "ConcurrentHashMap".to_string());
        add_signal(&mut signals, "concurrency", "并发容器", detail);
    }
    if source.contains("synchronized")
        || source.contains("reentrantlock")
        || source.contains("stampedlock")
        || source.contains("readwritelock")
        || source.contains(".lock(")
        || source.contains("trylock(")
    {
        add_signal(
            &mut signals,
            "lock",
            "锁",
            source_matching(&lines, "synchronized")
                .or_else(|| source_matching(&lines, ".lock("))
                .or_else(|| source_matching(&lines, "trylock("))
                .unwrap_or("方法内存在显式锁")
                .to_string(),
        );
    }
    if source.contains("executorservice")
        || source.contains("threadpoolexecutor")
        || source.contains("new thread")
        || source.contains("thread.currentthread")
    {
        add_signal(
            &mut signals,
            "thread",
            "多线程 / 线程中断",
            source_matching(&lines, "thread")
                .unwrap_or("方法直接操作线程")
                .to_string(),
        );
    }
    if source.contains("volatile") || source.contains("atomic") {
        add_signal(
            &mut signals,
            "memory",
            "原子 / 可见性",
            source_matching(&lines, "volatile")
                .or_else(|| source_matching(&lines, "atomic"))
                .unwrap_or("方法使用原子/可见性原语")
                .to_string(),
        );
    }
    let redis = source.contains("redistemplate")
        || source.contains("stringredistemplate")
        || source.contains("redis.call(");
    let watchdog = class.simple.to_ascii_lowercase().contains("watchdog")
        || method.name.to_ascii_lowercase().contains("watchdog")
        || source.contains("watchdog")
        || source.contains("看门狗");
    if redis && watchdog {
        add_signal(
            &mut signals,
            "redis_watchdog",
            "Redis 看门狗",
            source_matching(&lines, "@scheduled")
                .or_else(|| source_matching(&lines, "watchdog"))
                .or_else(|| source_matching(&lines, "setifabsent"))
                .unwrap_or("定时巡检 + Redis 锁")
                .to_string(),
        );
        if source.contains("setifabsent") || source.contains("lock_key") {
            add_signal(
                &mut signals,
                "redis_lock",
                "Redis 锁",
                source_matching(&lines, "setifabsent")
                    .or_else(|| source_matching(&lines, "lock_key"))
                    .unwrap_or("Redis 锁")
                    .to_string(),
            );
        }
    } else if redis {
        add_signal(
            &mut signals,
            "redis_lock",
            "Redis 锁",
            source_matching(&lines, "setifabsent")
                .or_else(|| source_matching(&lines, "unlock_script"))
                .unwrap_or("方法使用 Redis 锁")
                .to_string(),
        );
    }
    signals
}

fn is_future_type(ty: &str) -> bool {
    let lower = ty.to_ascii_lowercase();
    lower.contains("completablefuture") || lower.ends_with("future") || lower.contains("<future")
}

fn future_receiver(call: &JavaCall) -> bool {
    call.receiver
        .as_deref()
        .is_some_and(|receiver| receiver.to_ascii_lowercase().contains("future"))
}

#[derive(Debug, Clone)]
struct FutureStore {
    receiver: String,
    key: String,
    run_key: String,
}

#[derive(Debug, Clone)]
struct FutureLookup {
    receiver: String,
    key: String,
    /// `Pending item = pending.get(questionId)` 中真正接收返回值的局部变量。
    result_var: Option<String>,
    /// 是否已把该 lookup 的返回值追踪到 complete 的目标表达式。
    traced: bool,
    /// 供 UI 展示的源码语句。
    evidence: String,
}

#[derive(Debug, Clone)]
struct AsyncWaiter<'a> {
    class: &'a JavaClass,
    method: &'a JavaMethod,
    call: &'a JavaCall,
    future: String,
    store: Option<FutureStore>,
}

#[derive(Debug, Clone)]
struct AsyncCompleter<'a> {
    class: &'a JavaClass,
    method: &'a JavaMethod,
    call: &'a JavaCall,
    target: String,
    /// 完成方方法内所有可能的共享容器读取点；由 score 阶段选择匹配项。
    lookups: Vec<FutureLookup>,
    run_key: String,
}

#[derive(Debug, Clone)]
struct AsyncProof {
    score: f64,
    strong: bool,
    summary: String,
    store: Option<FutureStore>,
}

/// 从 `put(key, new Pending(runId, future))` 一类存储调用中，找到
/// 保存 Future 的容器、关联键和 runId，而不是只凭同类存在 get/complete。
fn future_store(method: &JavaMethod, future: &str) -> Option<FutureStore> {
    for call in &method.calls {
        if !matches!(
            call.method.as_str(),
            "put" | "putIfAbsent" | "computeIfAbsent" | "add"
        ) {
            continue;
        }
        let receiver = call.receiver.as_deref().unwrap_or("").trim();
        if receiver.is_empty() {
            continue;
        }
        let key = call.arg_values.first().cloned().unwrap_or_default();
        if key.is_empty()
            || !call
                .arg_values
                .iter()
                .any(|arg| argument_contains_identifier(arg, future))
        {
            continue;
        }
        let run_key = call
            .arg_values
            .iter()
            .skip(1)
            .find_map(|arg| find_identifier(arg, &["runid", "run_id", "run"]))
            .or_else(|| {
                method
                    .params
                    .iter()
                    .find(|param| is_run_key(&param.name))
                    .map(|param| param.name.clone())
            })
            .unwrap_or_default();
        return Some(FutureStore {
            receiver: receiver.to_string(),
            key,
            run_key,
        });
    }
    None
}

/// 找到完成方方法内所有从共享容器取回 Future 的 Lookup，并判断其中哪一个
/// 的返回值真的进入了 `complete` 的目标表达式。仅存在 `get`/共享容器/runId
/// 不足以确认配对，必须能追踪到同一个 Future。
fn future_lookups(
    project: &JavaProject,
    class: &JavaClass,
    method: &JavaMethod,
    complete_target: &str,
) -> Vec<FutureLookup> {
    let lines = method_source_lines(project, class, method);
    let target_base = expression_base(complete_target);
    let target_compact: String = complete_target
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .collect();
    let mut lookups = Vec::new();
    for call in &method.calls {
        if !matches!(call.method.as_str(), "get" | "getOrDefault" | "remove")
            || call.args != 1
            || future_receiver(call)
        {
            continue;
        }
        let receiver = call.receiver.as_deref().unwrap_or("").trim();
        let key = call.arg_values.first().cloned().unwrap_or_default();
        if receiver.is_empty() || key.is_empty() {
            continue;
        }
        let statement = source_statement(&lines, call.line);
        let result_var = assignment_variable(&statement);
        let receiver_compact = receiver.trim_start_matches("this.");
        let direct = target_compact.contains(&format!("{}.{}(", receiver_compact, call.method))
            && target_compact.contains(&key);
        let traced = direct
            || result_var
                .as_deref()
                .is_some_and(|variable| variable == target_base);
        lookups.push(FutureLookup {
            receiver: receiver.to_string(),
            key,
            result_var,
            traced,
            evidence: if statement.is_empty() {
                format!("{}:{} · {}", class.file, call.line, call.method)
            } else {
                format!("{}:{} · {}", class.file, call.line, statement)
            },
        });
    }
    lookups
}

fn source_statement(lines: &[(usize, String)], line: usize) -> String {
    let Some(index) = lines.iter().position(|(number, _)| *number == line) else {
        return String::new();
    };
    let current = lines[index].1.as_str();
    // 单行赋值直接保留 `Pending item = pending.get(...)`；只有跨行调用
    // （当前行以 `.` 开头或上一行以 `=` 结尾）才拼接上一条源码。
    let previous = index
        .checked_sub(1)
        .map(|previous| lines[previous].1.as_str());
    let multiline = current.starts_with('.')
        || previous.is_some_and(|previous| previous.trim_end().ends_with('='));
    if multiline && let Some(previous) = previous {
        return format!("{previous} {current}");
    }
    current.to_string()
}

fn assignment_variable(statement: &str) -> Option<String> {
    let eq = statement.find('=')?;
    if statement.as_bytes().get(eq + 1) == Some(&b'=') {
        return None;
    }
    let before = statement[..eq].trim_end();
    if before.ends_with('!') || before.ends_with('<') || before.ends_with('>') {
        return None;
    }
    let token = before.split_whitespace().last()?;
    let token = token
        .trim_matches(|ch: char| {
            !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '$' || ch == '.')
        })
        .trim_start_matches("this.");
    if token.is_empty()
        || !token
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '$' || ch == '.')
    {
        return None;
    }
    Some(token.to_string())
}

fn expression_base(expression: &str) -> String {
    let expression = expression.trim().trim_start_matches("this.");
    let end = expression
        .find(|ch: char| matches!(ch, '.' | '(' | '[' | ')'))
        .unwrap_or(expression.len());
    expression[..end].trim().to_string()
}

fn argument_contains_identifier(argument: &str, identifier: &str) -> bool {
    argument
        .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '$'))
        .any(|token| token == identifier)
}

fn find_identifier(argument: &str, names: &[&str]) -> Option<String> {
    argument
        .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '$'))
        .find(|token| names.iter().any(|name| token.eq_ignore_ascii_case(name)))
        .map(ToString::to_string)
}

fn is_run_key(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == "runid" || lower == "run_id" || lower == "run"
}

fn score_async_pair(wait: &AsyncWaiter<'_>, complete: &AsyncCompleter<'_>) -> AsyncProof {
    let same_class = wait.class.fqn == complete.class.fqn;
    let target_future = complete.target.to_ascii_lowercase().contains("future");
    let store = wait.store.as_ref();
    let matching: Vec<&FutureLookup> = store
        .map(|store| {
            complete
                .lookups
                .iter()
                .filter(|lookup| {
                    lookup.receiver.trim().trim_start_matches("this.")
                        == store.receiver.trim().trim_start_matches("this.")
                        && lookup.key == store.key
                })
                .collect()
        })
        .unwrap_or_default();
    let traced: Vec<&FutureLookup> = matching
        .iter()
        .copied()
        .filter(|lookup| lookup.traced)
        .collect();
    let receiver_match = !matching.is_empty();
    let key_match = receiver_match;
    // 必须唯一匹配且唯一追踪到 complete 的目标；多个候选一律不能确认。
    let future_traced = matching.len() == 1 && traced.len() == 1;
    let run_match =
        store.is_some_and(|store| !store.run_key.is_empty() && store.run_key == complete.run_key);
    let run_compatible = store.is_some_and(|store| {
        store.run_key.is_empty() || complete.run_key.is_empty() || store.run_key == complete.run_key
    });
    let strong = receiver_match && key_match && future_traced && target_future && run_compatible;
    let lookup = traced
        .first()
        .copied()
        .or_else(|| matching.first().copied());
    let mut score = 0.0;
    if same_class {
        score += 0.5;
    }
    if receiver_match {
        score += 2.0;
    }
    if key_match {
        score += 1.5;
    }
    if future_traced {
        score += 1.5;
    }
    if run_match {
        score += 0.5;
    }
    if target_future {
        score += 0.25;
    }
    let summary = if strong {
        let mut parts = vec![
            format!(
                "共享容器 {}",
                store
                    .map(|store| store.receiver.as_str())
                    .unwrap_or("unknown")
            ),
            format!(
                "关联键 {}",
                store.map(|store| store.key.as_str()).unwrap_or("unknown")
            ),
        ];
        if let Some(lookup) = lookup {
            parts.push(format!(
                "追踪 {} 的 get 返回值 → {}",
                lookup.result_var.as_deref().unwrap_or("目标表达式"),
                complete.target
            ));
            parts.push(lookup.evidence.clone());
        }
        if run_match {
            parts.push(format!(
                "{} 校验",
                store.map(|store| store.run_key.as_str()).unwrap_or("runId")
            ));
        }
        parts.join(" + ")
    } else if !target_future {
        format!(
            "complete 目标 {} 不是可识别的 Future，不能确认异步配对",
            complete.target
        )
    } else if store.is_none() {
        format!(
            "没有找到保存 Future 的共享容器；只有 {} 的 get 与 {} 的 complete，不能确认",
            wait.future, complete.target
        )
    } else if matching.is_empty() {
        format!(
            "找到 {} 个 get，但没有与共享容器 {} / 关联键 {} 同时匹配；不能确认配对",
            complete.lookups.len(),
            store
                .map(|store| store.receiver.as_str())
                .unwrap_or("unknown"),
            store.map(|store| store.key.as_str()).unwrap_or("unknown")
        )
    } else if matching.len() > 1 {
        format!(
            "存在多个候选 get 可匹配共享容器 {} / 关联键 {}，无法确定 {} 对应哪一个；按推断连接",
            store
                .map(|store| store.receiver.as_str())
                .unwrap_or("unknown"),
            store.map(|store| store.key.as_str()).unwrap_or("unknown"),
            complete.target
        )
    } else if !matching[0].traced {
        format!(
            "找到 {}.get({})，但无法追踪该 get 的返回值进入 {}；按推断连接",
            matching[0].receiver, matching[0].key, complete.target
        )
    } else if !run_compatible {
        format!(
            "容器/关联键匹配且已追踪，但 runId 不一致（存储 {} / 完成方 {}）；按推断连接",
            store
                .map(|store| store.run_key.as_str())
                .unwrap_or("unknown"),
            complete.run_key
        )
    } else {
        format!(
            "容器/关联键匹配，但无法确认；按推断连接 {} 与 {}",
            wait.future, complete.target
        )
    };
    AsyncProof {
        score,
        strong,
        summary,
        store: wait.store.clone(),
    }
}

fn class_uses_concurrent_store(project: &JavaProject, class: &JavaClass, receiver: &str) -> bool {
    let receiver = receiver.trim().trim_start_matches("this.");
    class
        .fields
        .iter()
        .find(|field| field.name == receiver)
        .is_some_and(|field| {
            let line = source_line(project, &class.file, field.line);
            field.ty.contains("Concurrent")
                || field
                    .value
                    .as_deref()
                    .is_some_and(|value| value.contains("Concurrent"))
                || line.contains("Concurrent")
        })
}

fn attach_async_handoffs(graph: &mut ReviewGraph, project: &JavaProject) {
    let mut classes: Vec<&JavaClass> = project.classes().collect();
    classes.sort_by(|left, right| left.file.cmp(&right.file).then(left.fqn.cmp(&right.fqn)));

    let mut waiters: Vec<AsyncWaiter<'_>> = Vec::new();
    let mut completers: Vec<AsyncCompleter<'_>> = Vec::new();
    for class in &classes {
        for method in &class.methods {
            if let Some(local) = method.locals.iter().find(|local| is_future_type(&local.ty)) {
                if let Some(call) = method.calls.iter().find(|call| {
                    matches!(call.method.as_str(), "get" | "join")
                        && call
                            .receiver
                            .as_deref()
                            .is_some_and(|receiver| receiver.trim() == local.name)
                }) {
                    waiters.push(AsyncWaiter {
                        class,
                        method,
                        call,
                        future: local.name.clone(),
                        store: future_store(method, &local.name),
                    });
                }
            }
            for call in method
                .calls
                .iter()
                .filter(|call| call.method == "complete" && future_receiver(call))
            {
                let target = call.receiver.clone().unwrap_or_default();
                let run_key = method
                    .params
                    .iter()
                    .find(|param| is_run_key(&param.name))
                    .map(|param| param.name.clone())
                    .unwrap_or_default();
                completers.push(AsyncCompleter {
                    class,
                    method,
                    call,
                    target: target.clone(),
                    lookups: future_lookups(project, class, method, &target),
                    run_key,
                });
            }
        }
    }
    if waiters.is_empty() || completers.is_empty() {
        return;
    }

    let complete_node_for = |candidate: &AsyncCompleter<'_>| {
        graph.nodes.iter().find(|node| {
            node.kind == "method"
                && node.file == candidate.class.file
                && node
                    .symbol
                    .ends_with(&format!(".{}", candidate.method.name))
        })
    };
    let mut best: Option<(usize, usize, AsyncProof)> = None;
    for (wait_index, waiter) in waiters.iter().enumerate() {
        for (complete_index, completer) in completers.iter().enumerate() {
            if waiter.method.name == completer.method.name || complete_node_for(completer).is_none()
            {
                continue;
            }
            let proof = score_async_pair(waiter, completer);
            if best
                .as_ref()
                .is_none_or(|(_, _, current)| proof.score > current.score)
            {
                best = Some((wait_index, complete_index, proof));
            }
        }
    }
    let Some((wait_index, complete_index, proof)) = best else {
        return;
    };
    let waiter = &waiters[wait_index];
    let completer = &completers[complete_index];
    let Some(complete_node) = complete_node_for(completer) else {
        return;
    };
    let complete_class = completer.class;
    let wait_class = waiter.class;
    let attach_pair_edge = proof.score >= 0.5;

    let complete_node_id = complete_node.id.clone();
    let complete_line = completer.call.line;
    let complete_source = source_line(project, &complete_class.file, complete_line);
    let complete_evidence = format!(
        "{}:{} · {}",
        complete_class.file, complete_line, complete_source
    );
    let complete_code = vec![code_line(complete_line, complete_source.clone())];
    let complete_signals = vec![ReviewSignal {
        kind: "async_complete".to_string(),
        label: "异步唤醒".to_string(),
        detail: "CompletableFuture.complete 唤醒等待方".to_string(),
    }];
    let complete_id = format!(
        "async:complete:{}:{}",
        complete_class.fqn, completer.method.name
    );
    add_graph_node(
        graph,
        ReviewGraphNode {
            id: complete_id.clone(),
            kind: "async_complete".to_string(),
            title: "完成等待信号".to_string(),
            detail: format!(
                "{}.{} · CompletableFuture.complete",
                complete_class.simple, completer.method.name
            ),
            file: complete_class.file.clone(),
            line: complete_line,
            evidence: complete_evidence,
            confidence: 0.95,
            certainty: "confirmed".to_string(),
            status: "unchanged".to_string(),
            code_changed: false,
            evidence_changed: false,
            certainty_changed: false,
            symbol: format!("{}#{}", complete_class.simple, completer.method.name),
            business: "完成等待信号".to_string(),
            reason: String::new(),
            outcome: String::new(),
            code: complete_code,
            signals: complete_signals,
            artifacts: BTreeMap::from([
                ("future".to_string(), "CompletableFuture".to_string()),
                ("operation".to_string(), "complete".to_string()),
                ("pairing".to_string(), proof.summary.clone()),
            ]),
        },
    );
    add_graph_edge(
        graph,
        complete_node_id,
        complete_id.clone(),
        "SIGNAL",
        "完成等待信号",
        complete_class.file.clone(),
        complete_line,
        format!(
            "{}:{} · {}",
            complete_class.file,
            complete_line,
            source_line(project, &complete_class.file, complete_line)
        ),
        0.95,
        "confirmed",
    );

    let wait_line = waiter.call.line;
    let wait_source = source_line(project, &wait_class.file, wait_line);
    let wait_id = format!("async:wait:{}:{}", wait_class.fqn, waiter.method.name);
    let waiter_doc = method_doc(project, wait_class, waiter.method);
    let wait_code = vec![code_line(wait_line, wait_source.clone())];
    let mut wait_signals = vec![ReviewSignal {
        kind: "async_wait".to_string(),
        label: "异步等待".to_string(),
        detail: format!("{}.get 阻塞等待；超时与中断由方法处理", waiter.future),
    }];
    if let Some(store) = &proof.store {
        if class_uses_concurrent_store(project, wait_class, &store.receiver) {
            wait_signals.push(ReviewSignal {
                kind: "concurrency".to_string(),
                label: "并发容器".to_string(),
                detail: format!("{} 保存等待中的 Future", store.receiver),
            });
        }
    }
    add_graph_node(
        graph,
        ReviewGraphNode {
            id: wait_id.clone(),
            kind: "async_wait".to_string(),
            title: "等待答案返回".to_string(),
            detail: format!(
                "{}.{} · CompletableFuture.get 返回",
                wait_class.simple, waiter.method.name
            ),
            file: wait_class.file.clone(),
            line: wait_line,
            evidence: format!(
                "{}:{} · {}{}",
                wait_class.file,
                wait_line,
                wait_source,
                if waiter_doc.is_empty() {
                    String::new()
                } else {
                    format!(" · {}", waiter_doc)
                }
            ),
            confidence: if proof.strong { 0.9 } else { 0.55 },
            certainty: if proof.strong {
                "confirmed".to_string()
            } else {
                "inferred".to_string()
            },
            status: "unchanged".to_string(),
            code_changed: false,
            evidence_changed: false,
            certainty_changed: false,
            symbol: format!("{}#{}", wait_class.simple, waiter.method.name),
            business: "等待答案返回".to_string(),
            reason: String::new(),
            outcome: String::new(),
            code: wait_code,
            signals: wait_signals,
            artifacts: BTreeMap::from([
                ("future".to_string(), "CompletableFuture".to_string()),
                ("operation".to_string(), "get".to_string()),
                ("pairing".to_string(), proof.summary.clone()),
            ]),
        },
    );
    if attach_pair_edge {
        add_graph_edge(
            graph,
            complete_id.clone(),
            wait_id.clone(),
            "SIGNAL",
            if proof.strong {
                "异步唤醒"
            } else {
                "可能异步唤醒"
            },
            wait_class.file.clone(),
            wait_line,
            format!(
                "{}；{}:{} get 返回，{}:{} complete",
                proof.summary, wait_class.file, wait_line, complete_class.file, complete_line
            ),
            if proof.strong { 0.9 } else { 0.35 },
            if proof.strong {
                "confirmed"
            } else {
                "inferred"
            },
        );
    }

    let caller = find_caller(project, wait_class, waiter.method);
    let mut tail = wait_id.clone();
    if let Some((caller_class, caller_method, caller_call)) = caller {
        let tool_id = format!("async:tool:{}:{}", caller_class.fqn, caller_method.name);
        let tool_source = source_line(project, &caller_class.file, caller_call.line);
        let tool_code = vec![code_line(caller_call.line, tool_source.clone())];
        let tool_signals = vec![ReviewSignal {
            kind: "async_tool".to_string(),
            label: "工具结果回填".to_string(),
            detail: "等待方返回后，工具链继续".to_string(),
        }];
        add_graph_node(
            graph,
            ReviewGraphNode {
                id: tool_id.clone(),
                kind: "async_tool".to_string(),
                title: "回填工具结果".to_string(),
                detail: format!("{}.{}", caller_class.simple, caller_method.name),
                file: caller_class.file.clone(),
                line: caller_call.line,
                evidence: format!(
                    "{}:{} · {}",
                    caller_class.file, caller_call.line, tool_source
                ),
                confidence: 0.85,
                certainty: "inferred".to_string(),
                status: "unchanged".to_string(),
                code_changed: false,
                evidence_changed: false,
                certainty_changed: false,
                symbol: format!("{}#{}", caller_class.simple, caller_method.name),
                business: "回填工具结果".to_string(),
                reason: String::new(),
                outcome: String::new(),
                code: tool_code,
                signals: tool_signals,
                artifacts: BTreeMap::new(),
            },
        );
        add_graph_edge(
            graph,
            wait_id,
            tool_id.clone(),
            "RESUME",
            "工具调用返回",
            caller_class.file.clone(),
            caller_call.line,
            format!(
                "{}:{} · {}",
                caller_class.file,
                caller_call.line,
                source_line(project, &caller_class.file, caller_call.line)
            ),
            0.85,
            "confirmed",
        );
        tail = tool_id;
    }

    let class_doc = class_doc(project, wait_class);
    let (agent_line, agent_source) =
        nearby_source_line(project, &wait_class.file, wait_class.line, "继续推理")
            .unwrap_or((wait_class.line, class_doc));
    let agent_source = agent_source.trim_start_matches('*').trim().to_string();
    let agent_id = format!("async:agent:{}", wait_class.fqn);
    let agent_code = vec![code_line(agent_line, agent_source.clone())];
    let agent_signals = vec![ReviewSignal {
        kind: "comment".to_string(),
        label: "注释推断".to_string(),
        detail: "没有直接方法调用；依据等待方注释和 Future 交接".to_string(),
    }];
    add_graph_node(
        graph,
        ReviewGraphNode {
            id: agent_id.clone(),
            kind: "agent".to_string(),
            title: "本轮 Agent 继续执行".to_string(),
            detail: "答案作为工具结果回填后，同一轮继续推理".to_string(),
            file: wait_class.file.clone(),
            line: agent_line,
            evidence: format!("{}:{} · {}", wait_class.file, agent_line, agent_source),
            confidence: 0.8,
            certainty: "inferred".to_string(),
            status: "unchanged".to_string(),
            code_changed: false,
            evidence_changed: false,
            certainty_changed: false,
            symbol: String::new(),
            business: "本轮 Agent 继续执行".to_string(),
            reason: String::new(),
            outcome: String::new(),
            code: agent_code,
            signals: agent_signals,
            artifacts: BTreeMap::new(),
        },
    );
    add_graph_edge(
        graph,
        tail,
        agent_id,
        "RESUME",
        "继续本轮推理",
        wait_class.file.clone(),
        wait_class.line,
        format!(
            "{}:{} · 等待方返回后，调用方工具链继续；异步交接由源码注释和等待/完成调用共同确认",
            wait_class.file, wait_class.line
        ),
        0.8,
        "inferred",
    );
}

fn find_caller<'a>(
    project: &'a JavaProject,
    target: &JavaClass,
    method: &JavaMethod,
) -> Option<(&'a JavaClass, &'a JavaMethod, &'a JavaCall)> {
    let mut classes: Vec<&JavaClass> = project.classes().collect();
    classes.sort_by(|left, right| left.file.cmp(&right.file).then(left.fqn.cmp(&right.fqn)));
    for class in classes {
        if class.file.contains("/src/test/") || class.file == target.file {
            continue;
        }
        for caller in &class.methods {
            for call in &caller.calls {
                if call.method != method.name || call.args != method.params.len() {
                    continue;
                }
                let receiver = call.receiver.as_deref().unwrap_or("").trim();
                let receiver_ok = receiver.is_empty()
                    || receiver == target.simple
                    || class
                        .fields
                        .iter()
                        .any(|field| field.name == receiver && field.ty.contains(&target.simple));
                if receiver_ok {
                    return Some((class, caller, call));
                }
            }
        }
    }
    None
}

fn add_graph_node(graph: &mut ReviewGraph, node: ReviewGraphNode) {
    if graph.nodes.iter().any(|candidate| candidate.id == node.id) {
        return;
    }
    graph.nodes.push(node);
}

fn add_graph_edge(
    graph: &mut ReviewGraph,
    from: String,
    to: String,
    kind: &str,
    title: &str,
    file: String,
    line: usize,
    evidence: String,
    confidence: f64,
    certainty: &str,
) {
    let id = format!("{from}->{to}:{kind}");
    if graph.edges.iter().any(|edge| edge.id == id) {
        return;
    }
    graph.edges.push(ReviewGraphEdge {
        id,
        from,
        to,
        kind: kind.to_string(),
        title: title.to_string(),
        file,
        line,
        evidence,
        confidence,
        certainty: certainty.to_string(),
        status: "unchanged".to_string(),
        code_changed: false,
        evidence_changed: false,
        certainty_changed: false,
    });
}

fn attach_response(graph: &mut ReviewGraph, project: &JavaProject, chain: &ChainView) {
    if graph.nodes.iter().any(|node| node.kind == "response") {
        return;
    }
    let Some(class) = project.class(&chain.entry.controller_fqn) else {
        return;
    };
    let Some(method) = class
        .methods
        .iter()
        .find(|method| method.name == chain.entry.method)
    else {
        return;
    };
    let controller_id = graph
        .nodes
        .iter()
        .find(|node| {
            node.kind == "method"
                && node.file == class.file
                && node.symbol.ends_with(&format!(".{}", method.name))
        })
        .or_else(|| graph.nodes.iter().find(|node| node.kind == "entry"))
        .map(|node| node.id.clone());
    let Some(controller_id) = controller_id else {
        return;
    };
    let line = method_return_line(project, class, method).unwrap_or(method.line);
    let source = source_line(project, &class.file, line);
    let response_code = vec![code_line(line, source.clone())];
    let response_id = format!("async:response:{}:{}", class.fqn, method.name);
    add_graph_node(
        graph,
        ReviewGraphNode {
            id: response_id.clone(),
            kind: "response".to_string(),
            title: "返回接口响应".to_string(),
            detail: format!("{}.{} · HTTP 响应", class.simple, method.name),
            file: class.file.clone(),
            line,
            evidence: format!("{}:{} · {}", class.file, line, source),
            confidence: 0.95,
            certainty: "confirmed".to_string(),
            status: "unchanged".to_string(),
            code_changed: false,
            evidence_changed: false,
            certainty_changed: false,
            symbol: format!("{}#{}", class.simple, method.name),
            business: "返回接口响应".to_string(),
            reason: String::new(),
            outcome: String::new(),
            code: response_code,
            signals: Vec::new(),
            artifacts: BTreeMap::from([
                (
                    "route".to_string(),
                    format!("{} {}", chain.entry.http_method, chain.entry.path),
                ),
                ("http_method".to_string(), chain.entry.http_method.clone()),
            ]),
        },
    );
    add_graph_edge(
        graph,
        controller_id,
        response_id,
        "RETURN",
        "返回接口响应",
        class.file.clone(),
        line,
        format!("{}:{} · {}", class.file, line, source),
        0.95,
        "confirmed",
    );
}

fn method_return_line(
    project: &JavaProject,
    class: &JavaClass,
    method: &JavaMethod,
) -> Option<usize> {
    let lines = source_lines(project, &class.file)?;
    (method.line..=method.end_line.min(lines.len()))
        .rev()
        .find(|line| {
            lines
                .get(line.saturating_sub(1))
                .is_some_and(|text| text.trim().starts_with("return "))
        })
}

fn enrich_flow_steps(steps: &mut Vec<ReviewFlowStep>, graph: &ReviewGraph) {
    for step in steps.iter_mut() {
        if step.phase == "response" && !graph.nodes.iter().any(|node| node.kind == "response") {
            step.title = "返回接口响应".to_string();
            continue;
        }
        let node = if step.phase == "response" {
            graph.nodes.iter().find(|node| node.kind == "response")
        } else if step.phase == "request" {
            graph.nodes.iter().find(|node| node.kind == "entry")
        } else {
            graph
                .nodes
                .iter()
                .filter(|node| node.kind != "entry" && !node.file.is_empty())
                .filter(|node| step.evidence.contains(&node.file))
                .max_by_key(|node| {
                    if !node.symbol.is_empty() && step.detail.contains(&node.symbol) {
                        if node.kind == "method" { 3 } else { 2 }
                    } else if node.kind == "method" {
                        1
                    } else {
                        0
                    }
                })
        };
        let Some(node) = node else {
            continue;
        };
        if !node.business.is_empty() {
            step.title = node.business.clone();
        }
        if !node.symbol.is_empty() {
            step.detail = node.symbol.clone();
        }
        step.code = node.code.clone();
        step.signals = node.signals.clone();
        step.node_id = node.id.clone();
    }
    let async_nodes: Vec<&ReviewGraphNode> = graph
        .nodes
        .iter()
        .filter(|node| {
            matches!(
                node.kind.as_str(),
                "async_complete" | "async_wait" | "async_tool" | "agent"
            )
        })
        .collect();
    if async_nodes.is_empty() {
        return;
    }
    let insert_at = steps
        .iter()
        .position(|step| {
            step.evidence.contains("ChatQuestionService") && step.detail.contains("answer")
        })
        .map(|index| index + 1)
        .or_else(|| {
            steps
                .iter()
                .position(|step| step.title.contains("提交答案"))
                .map(|index| index + 1)
        })
        .unwrap_or_else(|| steps.len().saturating_sub(1));
    let mut index = insert_at;
    for node in async_nodes {
        if steps.iter().any(|step| step.evidence == node.evidence) {
            continue;
        }
        steps.insert(
            index,
            ReviewFlowStep {
                phase: "process".to_string(),
                kind: node.kind.clone(),
                title: node.business.clone(),
                detail: if node.symbol.is_empty() {
                    node.detail.clone()
                } else {
                    node.symbol.clone()
                },
                evidence: node.evidence.clone(),
                risk: node.status != "unchanged",
                code: node.code.clone(),
                signals: node.signals.clone(),
                node_id: node.id.clone(),
            },
        );
        index += 1;
    }
}

/// 把线性步骤重新分成有独立起止的分支。HTTP 请求线程在返回响应时结束；
/// Agent 恢复从 Future.get 返回开始，两者只通过明确的异步交接相连。
fn build_flow_branches(
    steps: &[ReviewFlowStep],
    graph: &ReviewGraph,
) -> (Vec<ReviewFlowBranch>, Vec<ReviewFlowHandoff>) {
    let node_by_id: BTreeMap<&str, &ReviewGraphNode> = graph
        .nodes
        .iter()
        .map(|node| (node.id.as_str(), node))
        .collect();
    // 没有 complete -> wait 的关系证据时，不拆 Agent 分支：
    // 仅凭一个 Future.get 不能证明存在跨线程恢复，也不能把 HTTP 响应放到它前面。
    let has_signal = graph.edges.iter().any(|edge| {
        edge.kind == "SIGNAL"
            && node_by_id
                .get(edge.from.as_str())
                .is_some_and(|node| node.kind == "async_complete")
            && node_by_id
                .get(edge.to.as_str())
                .is_some_and(|node| node.kind == "async_wait")
    });
    if !has_signal {
        // 有异步节点但没有任何 complete -> wait 关系证据：这正是不能猜 Agent 分支的场景，
        // 退回单条流程由前端展示“异步关系未确认”，不要为了分支而补造顺序。
        if graph.nodes.iter().any(|node| {
            matches!(
                node.kind.as_str(),
                "async_wait" | "async_complete" | "async_tool" | "agent"
            )
        }) {
            return (
                vec![ReviewFlowBranch {
                    id: "unclassified".to_string(),
                    kind: "other".to_string(),
                    title: "未归类异步路径".to_string(),
                    summary: "检测到 Future 等待/完成节点，但未证明属于同一等待对象；不能拆成 HTTP/Agent 两条路径".to_string(),
                    steps: steps.to_vec(),
                }],
                Vec::new(),
            );
        }
        // 普通同步入口也保留一条 HTTP 分支，避免退回旧的线性摘要结构。
        return (
            vec![ReviewFlowBranch {
                id: "http".to_string(),
                kind: "http".to_string(),
                title: "HTTP 请求生命周期".to_string(),
                summary: "请求线程按源码顺序执行到响应；未识别到独立异步分支".to_string(),
                steps: steps.to_vec(),
            }],
            Vec::new(),
        );
    }
    let mut http = Vec::new();
    let mut agent = Vec::new();
    for step in steps {
        let kind = node_by_id
            .get(step.node_id.as_str())
            .map(|node| node.kind.as_str())
            .unwrap_or(step.kind.as_str());
        if matches!(kind, "async_wait" | "async_tool" | "agent") {
            agent.push(step.clone());
        } else {
            http.push(step.clone());
        }
    }
    // HTTP 生命周期必须以响应收尾；即使图里 response 是 controller 的旁支。
    if let Some(index) = http
        .iter()
        .position(|step| step.kind == "response" || step.title.contains("返回接口响应"))
    {
        let response = http.remove(index);
        http.push(response);
    }
    let mut branches = Vec::new();
    if !http.is_empty() {
        branches.push(ReviewFlowBranch {
            id: "http".to_string(),
            kind: "http".to_string(),
            title: "HTTP 请求生命周期".to_string(),
            summary: if agent.is_empty() {
                "请求线程同步执行到响应".to_string()
            } else {
                "请求线程校验并提交答案，完成等待信号后返回响应；不等待 Agent 恢复".to_string()
            },
            steps: http,
        });
    }
    if !agent.is_empty() {
        branches.push(ReviewFlowBranch {
            id: "agent".to_string(),
            kind: "agent".to_string(),
            title: "原 Agent 执行路径".to_string(),
            summary: "从 Future.get 返回开始；工具回填答案后，在原 Agent 轮次继续执行".to_string(),
            steps: agent,
        });
    }

    let mut handoffs = Vec::new();
    for edge in &graph.edges {
        if edge.kind != "SIGNAL" {
            continue;
        }
        let (Some(from), Some(to)) = (
            node_by_id.get(edge.from.as_str()),
            node_by_id.get(edge.to.as_str()),
        ) else {
            continue;
        };
        if from.kind != "async_complete" || to.kind != "async_wait" {
            continue;
        }
        let confirmed = edge.certainty == "confirmed";
        let pairing = edge
            .evidence
            .split('；')
            .next()
            .unwrap_or(edge.evidence.as_str());
        handoffs.push(ReviewFlowHandoff {
            id: edge.id.clone(),
            kind: "async_wake".to_string(),
            title: if confirmed {
                "跨线程异步唤醒".to_string()
            } else {
                "可能异步唤醒（推断）".to_string()
            },
            detail: if confirmed {
                "完成等待信号通过共享 Future 唤醒 Future.get；HTTP 响应与 Agent 恢复是两条路径"
                    .to_string()
            } else {
                format!("未确认同一 Future：{pairing}")
            },
            from_branch: "http".to_string(),
            to_branch: "agent".to_string(),
            from_node: from.id.clone(),
            to_node: to.id.clone(),
            certainty: edge.certainty.clone(),
            status: edge.status.clone(),
            code_changed: edge.code_changed,
            evidence_changed: edge.evidence_changed,
            certainty_changed: edge.certainty_changed,
            file: edge.file.clone(),
            line: edge.line,
            evidence: edge.evidence.clone(),
        });
    }
    (branches, handoffs)
}

fn attach_reasons(graph: &mut ReviewGraph) {
    let titles: BTreeMap<String, String> = graph
        .nodes
        .iter()
        .map(|node| {
            (
                node.id.clone(),
                if node.business.is_empty() {
                    node.title.clone()
                } else {
                    node.business.clone()
                },
            )
        })
        .collect();
    let mut incoming: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    let mut outgoing: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for edge in &graph.edges {
        if let Some(parent) = titles.get(&edge.from) {
            incoming
                .entry(edge.to.clone())
                .or_default()
                .push((parent.clone(), edge.title.clone()));
        }
        if let Some(child) = titles.get(&edge.to) {
            outgoing
                .entry(edge.from.clone())
                .or_default()
                .push((child.clone(), edge.title.clone()));
        }
    }
    for node in &mut graph.nodes {
        if let Some(edges) = incoming.get(&node.id) {
            node.reason = edges
                .iter()
                .take(2)
                .map(|(parent, kind)| format!("来自「{parent}」（{kind}）"))
                .collect::<Vec<_>>()
                .join("；");
        }
        if node.reason.is_empty() {
            node.reason = if node.kind == "entry" {
                "HTTP 请求进入".to_string()
            } else {
                "上游关系未解析".to_string()
            };
        }
        if let Some(edges) = outgoing.get(&node.id) {
            node.outcome = edges
                .iter()
                .take(2)
                .map(|(child, kind)| format!("进入「{child}」（{kind}）"))
                .collect::<Vec<_>>()
                .join("；");
        }
        if node.outcome.is_empty() {
            node.outcome = match node.kind.as_str() {
                "table" => "提供查询结果",
                "response" => "结束本次请求",
                "async_wait" => "返回等待中的工具结果",
                _ => "返回结果给调用方",
            }
            .to_string();
        }
    }
}

fn graph_node_id(node: &ChainNode) -> String {
    if node.kind == "mq" {
        let topic = detail_field(&node.detail, "topic");
        if !topic.is_empty() && topic != "未解析" {
            return format!("mq:{}:{}:{}", node.file, node.label, topic);
        }
    }
    node.id.clone()
}

fn certainty(confidence: f64, status: &str) -> String {
    if status == "unresolved" || confidence < 0.55 {
        "unresolved".to_string()
    } else if confidence >= 0.85 {
        "confirmed".to_string()
    } else {
        "inferred".to_string()
    }
}

fn graph_node_title(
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

fn node_symbol(node: &ChainNode) -> String {
    match node.kind.as_str() {
        "entry" => node.detail.clone(),
        "method" | "mapper" | "repository" => node.label.clone(),
        "table" => node.label.clone(),
        "mq" | "consumer" | "consumer_gap" => detail_field(&node.detail, "topic"),
        _ => String::new(),
    }
}

fn detail_field(detail: &str, key: &str) -> String {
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

fn evidence_location(evidence: &str) -> (String, usize) {
    let head = evidence.split(" · ").next().unwrap_or(evidence);
    if let Some((file, line)) = head.rsplit_once(':')
        && !file.is_empty()
        && let Ok(line) = line.parse::<usize>()
    {
        return (file.to_string(), line);
    }
    (String::new(), 0)
}

fn edge_title(kind: &str) -> &'static str {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::java::ChainEntry;

    fn project_with_sources(sources: &[(&str, &str)]) -> (tempfile::TempDir, JavaProject) {
        let root = tempfile::tempdir().unwrap();
        for (file, source) in sources {
            let path = root.path().join(file);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(&path, source).unwrap();
        }
        let files = sources
            .iter()
            .map(|(file, _)| (*file).to_string())
            .collect::<Vec<_>>();
        let project = JavaProject::from_paths(root.path(), &files);
        (root, project)
    }

    #[test]
    fn adds_async_answer_handoff_from_future_calls() {
        let (_root, project) = project_with_sources(&[
            (
                "src/DemoController.java",
                r#"
package com.acme.demo;
@RestController
public class DemoController {
    private final DemoService service;
    public DemoController(DemoService service) { this.service = service; }
    @PostMapping("/answers")
    public Boolean answerQuestion() {
        service.require("run", 1L);
        return service.answer("run", "q", java.util.List.of(), null);
    }
}
"#,
            ),
            (
                "src/DemoService.java",
                r#"
package com.acme.demo;
@Service
public class DemoService {
    private final Map<String, Pending> pending = new ConcurrentHashMap<>();
    private record Pending(String runId, CompletableFuture<Map<String, Object>> future) {}
    public Object require(String runId, Long accountId) { return null; }
    public Map<String, Object> ask(String runId, String questionId) {
        CompletableFuture<Map<String, Object>> future = new CompletableFuture<>();
        pending.put(questionId, new Pending(runId, future));
        try { return future.get(1, java.util.concurrent.TimeUnit.SECONDS); }
        catch (Exception ex) { return null; }
    }
    public boolean answer(String runId, String questionId, List<String> selected, String custom) {
        Pending item = pending.get(questionId);
        Map<String, Object> payload = new HashMap<>();
        item.future().complete(payload);
        return true;
    }
}
"#,
            ),
        ]);
        let entry = project
            .entries()
            .into_iter()
            .find(|entry| entry.path == "/answers")
            .unwrap();
        let chain = project.chain(&entry.id).unwrap();
        let mut graph = graph_from_chain(&chain);
        enrich_review_graph(&mut graph, &project, &chain);
        let by_kind = |kind: &str| graph.nodes.iter().find(|node| node.kind == kind);
        assert!(
            by_kind("async_complete").is_some(),
            "missing complete node: {:?}",
            graph.nodes.iter().map(|n| &n.title).collect::<Vec<_>>()
        );
        assert!(by_kind("async_wait").is_some());
        assert!(by_kind("agent").is_some());
        assert!(graph.edges.iter().any(|edge| {
            edge.kind == "SIGNAL"
                && edge.title == "异步唤醒"
                && edge.certainty == "confirmed"
                && edge.evidence.contains("共享容器 pending")
        }));
        let require = graph
            .nodes
            .iter()
            .find(|node| node.symbol.ends_with(".require"))
            .unwrap();
        assert_eq!(require.business, "校验对话轮次归属");
        assert!(!require.code.is_empty());
        let answer = graph
            .nodes
            .iter()
            .find(|node| node.kind == "method" && node.symbol.ends_with(".answer"))
            .unwrap();
        assert!(
            answer
                .signals
                .iter()
                .any(|signal| signal.label == "异步唤醒")
        );
        assert!(
            !answer
                .signals
                .iter()
                .any(|signal| signal.label == "异步等待")
        );
        let wait = by_kind("async_wait").unwrap();
        assert!(wait.signals.iter().any(|signal| signal.label == "异步等待"));
        assert!(wait.signals.iter().any(|signal| signal.label == "并发容器"));
        let mut steps: Vec<ReviewFlowStep> = Vec::new();
        enrich_flow_steps(&mut steps, &graph);
        assert!(steps.iter().any(|step| !step.code.is_empty()));
    }

    #[test]
    fn separates_http_lifecycle_from_agent_resume() {
        let mut graph = ReviewGraph::default();
        for (id, kind, title) in [
            ("entry", "entry", "接收答案"),
            ("require", "method", "校验 run"),
            ("answer", "method", "提交答案"),
            ("complete", "async_complete", "完成等待信号"),
            ("wait", "async_wait", "等待答案返回"),
            ("tool", "async_tool", "回填工具结果"),
            ("agent", "agent", "Agent 继续执行"),
            ("response", "response", "返回接口响应"),
        ] {
            graph.nodes.push(ReviewGraphNode {
                id: id.to_string(),
                kind: kind.to_string(),
                title: title.to_string(),
                business: title.to_string(),
                ..ReviewGraphNode::default()
            });
        }
        graph.edges.push(ReviewGraphEdge {
            id: "e-signal".to_string(),
            from: "complete".to_string(),
            to: "wait".to_string(),
            kind: "SIGNAL".to_string(),
            title: "异步唤醒".to_string(),
            certainty: "confirmed".to_string(),
            evidence: "共享容器 pending + 关联键 questionId".to_string(),
            ..ReviewGraphEdge::default()
        });
        let steps = graph
            .nodes
            .iter()
            .map(|node| ReviewFlowStep {
                phase: node.kind.clone(),
                kind: node.kind.clone(),
                title: node.title.clone(),
                detail: String::new(),
                evidence: String::new(),
                risk: false,
                code: Vec::new(),
                signals: Vec::new(),
                node_id: node.id.clone(),
            })
            .collect::<Vec<_>>();
        let (branches, handoffs) = build_flow_branches(&steps, &graph);
        let http = branches
            .iter()
            .find(|branch| branch.kind == "http")
            .unwrap();
        let agent = branches
            .iter()
            .find(|branch| branch.kind == "agent")
            .unwrap();
        assert_eq!(
            http.steps
                .iter()
                .map(|step| step.title.as_str())
                .collect::<Vec<_>>(),
            vec![
                "接收答案",
                "校验 run",
                "提交答案",
                "完成等待信号",
                "返回接口响应"
            ]
        );
        assert_eq!(
            agent
                .steps
                .iter()
                .map(|step| step.title.as_str())
                .collect::<Vec<_>>(),
            vec!["等待答案返回", "回填工具结果", "Agent 继续执行"]
        );
        assert_eq!(handoffs.len(), 1);
        assert_eq!(handoffs[0].from_node, "complete");
        assert_eq!(handoffs[0].to_node, "wait");
        assert_eq!(handoffs[0].certainty, "confirmed");
    }

    #[test]
    fn no_signal_does_not_invent_agent_branch() {
        let mut graph = ReviewGraph::default();
        for (id, kind, title) in [
            ("entry", "entry", "接收答案"),
            ("wait", "async_wait", "等待答案返回"),
            ("agent", "agent", "Agent 继续执行"),
            ("response", "response", "返回接口响应"),
        ] {
            graph.nodes.push(ReviewGraphNode {
                id: id.to_string(),
                kind: kind.to_string(),
                title: title.to_string(),
                business: title.to_string(),
                ..ReviewGraphNode::default()
            });
        }
        let steps = graph
            .nodes
            .iter()
            .map(|node| ReviewFlowStep {
                phase: node.kind.clone(),
                kind: node.kind.clone(),
                title: node.title.clone(),
                detail: String::new(),
                evidence: String::new(),
                risk: false,
                code: Vec::new(),
                signals: Vec::new(),
                node_id: node.id.clone(),
            })
            .collect::<Vec<_>>();
        let (branches, handoffs) = build_flow_branches(&steps, &graph);
        assert_eq!(branches.len(), 1);
        assert_eq!(branches[0].kind, "other");
        assert!(!branches.iter().any(|branch| branch.kind == "agent"));
        assert!(handoffs.is_empty());
    }

    #[test]
    fn weak_future_pair_is_marked_inferred() {
        let (_root, project) = project_with_sources(&[
            (
                "src/WeakController.java",
                r#"
package com.acme.weak;
@RestController
public class WeakController {
    private final WeakService service;
    public WeakController(WeakService service) { this.service = service; }
    @PostMapping("/weak")
    public Object weak() {
        service.waitForAnswer();
        service.finish();
        return null;
    }
}
"#,
            ),
            (
                "src/WeakService.java",
                r#"
package com.acme.weak;
@Service
public class WeakService {
    public Object waitForAnswer() {
        CompletableFuture<Object> future = new CompletableFuture<>();
        try { return future.get(); } catch (Exception ex) { return null; }
    }
    public void finish() {
        CompletableFuture<Object> future = new CompletableFuture<>();
        future.complete("ok");
    }
}
"#,
            ),
        ]);
        let entry = project
            .entries()
            .into_iter()
            .find(|entry| entry.path == "/weak")
            .unwrap();
        let chain = project.chain(&entry.id).unwrap();
        let mut graph = graph_from_chain(&chain);
        enrich_review_graph(&mut graph, &project, &chain);
        let edge = graph
            .edges
            .iter()
            .find(|edge| edge.kind == "SIGNAL" && edge.to.contains("async:wait"))
            .expect("weak wait edge");
        assert_eq!(edge.title, "可能异步唤醒");
        assert_eq!(edge.certainty, "inferred");
        assert!(!edge.evidence.contains("共享容器 pending"));
    }

    #[test]
    fn marks_local_lock_and_redis_watchdog_from_source() {
        let (_root, project) = project_with_sources(&[(
            "src/TaskTimeoutWatchdogJob.java",
            r#"
package com.acme;
@Component
public class TaskTimeoutWatchdogJob {
    private final StringRedisTemplate redisTemplate;
    @Scheduled(fixedDelay = 1000)
    public synchronized void scan() {
        Boolean acquired = redisTemplate.opsForValue().setIfAbsent("geo:task:watchdog:lock", "1");
        if (Boolean.TRUE.equals(acquired)) {
            return;
        }
    }
}
"#,
        )]);
        let class = project.class("com.acme.TaskTimeoutWatchdogJob").unwrap();
        let method = class
            .methods
            .iter()
            .find(|method| method.name == "scan")
            .unwrap();
        let signals = detect_signals(&project, class, method);
        let labels = signals
            .iter()
            .map(|signal| signal.label.as_str())
            .collect::<Vec<_>>();
        assert!(labels.contains(&"锁"), "{labels:?}");
        assert!(labels.contains(&"Redis 看门狗"), "{labels:?}");
        assert!(labels.contains(&"Redis 锁"), "{labels:?}");
    }

    #[test]
    fn graph_titles_cover_http_table_mq_consumer_and_redis() {
        let chain = ChainView {
            entry: ChainEntry {
                id: "entry".to_string(),
                http_method: "POST".to_string(),
                path: "/api/jiance".to_string(),
                controller: "JianceController".to_string(),
                controller_fqn: "com.acme.JianceController".to_string(),
                method: "create".to_string(),
                file: "src/JianceController.java".to_string(),
                line: 42,
                feature: "监测任务".to_string(),
                business_goal: "创建监测任务".to_string(),
                policy: Default::default(),
            },
            nodes: vec![
                ChainNode {
                    id: "entry".to_string(),
                    kind: "entry".to_string(),
                    label: "POST /api/jiance".to_string(),
                    detail: "JianceController#create".to_string(),
                    file: "src/JianceController.java".to_string(),
                    line: 42,
                    confidence: 0.99,
                    status: "resolved".to_string(),
                },
                ChainNode {
                    id: "method".to_string(),
                    kind: "method".to_string(),
                    label: "JianceService#create".to_string(),
                    detail: "JianceService#create".to_string(),
                    file: "src/JianceService.java".to_string(),
                    line: 18,
                    confidence: 0.9,
                    status: "resolved".to_string(),
                },
                ChainNode {
                    id: "table".to_string(),
                    kind: "table".to_string(),
                    label: "brand_monitor_result".to_string(),
                    detail: "insert".to_string(),
                    file: "src/JianceMapper.java".to_string(),
                    line: 9,
                    confidence: 0.9,
                    status: "resolved".to_string(),
                },
                ChainNode {
                    id: "mq".to_string(),
                    kind: "mq".to_string(),
                    label: "发送监测结果".to_string(),
                    detail: "topic: brand.monitor · 消息体: MonitorResult".to_string(),
                    file: "src/JianceService.java".to_string(),
                    line: 31,
                    confidence: 0.9,
                    status: "resolved".to_string(),
                },
                ChainNode {
                    id: "consumer".to_string(),
                    kind: "consumer".to_string(),
                    label: "消费 BrandMonitorConsumer".to_string(),
                    detail: "BrandMonitorConsumer#onMessage · topic: brand.monitor".to_string(),
                    file: "src/BrandMonitorConsumer.java".to_string(),
                    line: 12,
                    confidence: 0.9,
                    status: "resolved".to_string(),
                },
                ChainNode {
                    id: "cache".to_string(),
                    kind: "cache".to_string(),
                    label: "Redis GET".to_string(),
                    detail: "brand:monitor:1".to_string(),
                    file: "src/JianceService.java".to_string(),
                    line: 40,
                    confidence: 0.9,
                    status: "resolved".to_string(),
                },
            ],
            edges: vec![
                ChainEdge {
                    from: "entry".to_string(),
                    to: "method".to_string(),
                    kind: "CALL".to_string(),
                    evidence: "src/JianceController.java:45 · service.create".to_string(),
                    confidence: 0.9,
                },
                ChainEdge {
                    from: "method".to_string(),
                    to: "table".to_string(),
                    kind: "WRITES".to_string(),
                    evidence: "src/JianceService.java:27 · mapper.insert".to_string(),
                    confidence: 0.9,
                },
                ChainEdge {
                    from: "method".to_string(),
                    to: "mq".to_string(),
                    kind: "PUBLISHES".to_string(),
                    evidence: "src/JianceService.java:31 · mq.send".to_string(),
                    confidence: 0.9,
                },
                ChainEdge {
                    from: "method".to_string(),
                    to: "cache".to_string(),
                    kind: "CACHES".to_string(),
                    evidence: "src/JianceService.java:40 · redis.get".to_string(),
                    confidence: 0.9,
                },
            ],
            tables: vec!["brand_monitor_result".to_string()],
            side_effects: vec!["MQ brand.monitor".to_string()],
            unresolved: Vec::new(),
            jvm: BTreeMap::new(),
            jvm_classes: 0,
            method_info: BTreeMap::new(),
            story: crate::frontend::story::Story::default(),
        };
        let graph = graph_from_chain(&chain);
        let titles = graph
            .nodes
            .iter()
            .map(|node| node.title.as_str())
            .collect::<Vec<_>>();
        assert!(titles.contains(&"POST /api/jiance · 创建监测任务"));
        assert!(titles.contains(&"写入 MySQL · brand_monitor_result"));
        assert!(titles.contains(&"发送 MQ · topic: brand.monitor"));
        assert!(titles.contains(&"消费者 · BrandMonitorConsumer"));
        assert!(titles.contains(&"Redis GET · brand:monitor:1"));
        let mq = graph.nodes.iter().find(|node| node.kind == "mq").unwrap();
        assert_eq!(
            mq.artifacts.get("topic").map(String::as_str),
            Some("brand.monitor")
        );
        assert_eq!(
            mq.id,
            "mq:src/JianceService.java:发送监测结果:brand.monitor"
        );
        assert!(graph.edges.iter().any(|edge| edge.title == "发送消息"));
        assert!(graph.edges.iter().any(|edge| edge.title == "写入数据"));
    }

    #[test]
    fn diff_counts_and_marks_changes() {
        let (patch, added, deleted, truncated) = diff_patch("a\nb\n", "a\nc\n");
        assert_eq!(added, 1);
        assert_eq!(deleted, 1);
        assert!(!truncated);
        assert!(patch.contains("+c"));
        assert!(patch.contains("-b"));
    }

    #[test]
    fn rejects_escaping_paths() {
        assert!(!safe_relative("../secret"));
        assert!(!safe_relative("/etc/passwd"));
        assert!(!safe_relative("a/../../b"));
        assert!(safe_relative("src/main/java/A.java"));
    }

    #[test]
    fn binary_detection_handles_utf8() {
        assert!(!is_binary(b"hello\n"));
        assert!(is_binary(b"a\0b"));
    }
}

#[cfg(test)]
mod session_tests {
    use super::*;
    use crate::core::db;
    use std::fs;
    use std::process::Command;

    fn git(root: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?} failed");
    }

    fn fixture() -> (tempfile::TempDir, tempfile::TempDir, Repo, Db) {
        let root = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("src/main/java/demo")).unwrap();
        fs::write(
            root.path().join("pom.xml"),
            "<project><modelVersion>4.0.0</modelVersion></project>",
        )
        .unwrap();
        fs::write(
            root.path().join("src/main/java/demo/Demo.java"),
            "package demo;\npublic class Demo { public int value() { return 1; } }\n",
        )
        .unwrap();
        git(root.path(), &["init", "-q"]);
        git(root.path(), &["config", "user.email", "test@example.com"]);
        git(root.path(), &["config", "user.name", "Test"]);
        git(root.path(), &["add", "."]);
        git(root.path(), &["commit", "-qm", "init"]);

        let db = Db::open(&data.path().join("test.sqlite3")).unwrap();
        let repo = {
            let conn = db.write();
            db::upsert_repo(&conn, root.path().to_str().unwrap(), "review-fixture").unwrap()
        };
        (root, data, repo, db)
    }

    #[test]
    fn records_agent_diff_from_baseline() {
        let (root, _data, repo, db) = fixture();
        let session = ensure_session(&db, &repo, "session-1", 1, "test", None).unwrap();
        let path = root.path().join("src/main/java/demo/Demo.java");
        fs::write(
            &path,
            "package demo;\npublic class Demo { public int value() { return 2; } }\n",
        )
        .unwrap();
        {
            let conn = db.write();
            crate::core::dsh::insert(
                &conn,
                &crate::core::dsh::NewDshEvent {
                    repository_id: repo.id,
                    session_id: "session-1",
                    turn: 1,
                    kind: "tool_start",
                    tool: "edit",
                    path: path.to_str().unwrap(),
                    added: 0,
                    deleted: 0,
                    summary: "edit Demo.java",
                },
            )
            .unwrap();
        }
        refresh_files(&db, &repo, session).unwrap();
        let report = report(&db, repo.id).unwrap();
        assert_eq!(report.summary.files, 1);
        assert_eq!(report.files[0].attribution, "agent");
        assert_eq!(report.files[0].added, 1);
        assert_eq!(report.files[0].deleted, 1);
        let detail = file_detail(&db, repo.id, "src/main/java/demo/Demo.java")
            .unwrap()
            .unwrap();
        assert!(detail.patch.contains("-"));
        assert!(detail.patch.contains("+"));
    }

    #[test]
    fn accepts_linked_worktree_baseline() {
        let (root, data, _repo, _db) = fixture();
        let worktree_parent = tempfile::tempdir().unwrap();
        let worktree = worktree_parent.path().join("linked");
        git(
            root.path(),
            &[
                "worktree",
                "add",
                "-q",
                worktree.to_str().unwrap(),
                "-b",
                "review-linked",
            ],
        );
        let db = Db::open(&data.path().join("worktree.sqlite3")).unwrap();
        let repo = {
            let conn = db.write();
            db::upsert_repo(&conn, worktree.to_str().unwrap(), "linked-worktree").unwrap()
        };
        let report_session = {
            let _session = ensure_session(&db, &repo, "session-wt", 1, "test", None).unwrap();
            report(&db, repo.id).unwrap()
        };
        assert!(report_session.session.is_some());
        assert!(report_session.session.unwrap().baseline_complete);
        assert_eq!(report_session.summary.files, 0);
        let _ = report_session;
    }

    #[test]
    fn refreshes_active_dsh_without_workspace_event() {
        let (root, _data, repo, db) = fixture();
        let session = ensure_session(&db, &repo, "session-active", 1, "DSH", None).unwrap();
        fs::write(
            root.path().join("src/main/java/demo/Demo.java"),
            "package demo;\npublic class Demo { public int value() { return 3; } }\n",
        )
        .unwrap();
        {
            let conn = db.write();
            conn.execute(
                "UPDATE agent_sessions SET updated_at=datetime('now','-5 seconds') WHERE id=?1",
                [session],
            )
            .unwrap();
        }
        assert_eq!(refresh_active(&db, &repo).unwrap(), Some(session));
        let report = report(&db, repo.id).unwrap();
        assert_eq!(report.summary.files, 1);
        assert_eq!(report.files[0].path, "src/main/java/demo/Demo.java");
    }

    #[test]
    fn records_deleted_file_and_external_attribution() {
        let (root, _data, repo, db) = fixture();
        let session = ensure_session(&db, &repo, "session-delete", 1, "test", None).unwrap();
        fs::remove_file(root.path().join("src/main/java/demo/Demo.java")).unwrap();
        refresh_files(&db, &repo, session).unwrap();
        let report = report(&db, repo.id).unwrap();
        assert_eq!(report.summary.files, 1);
        assert_eq!(report.files[0].change_kind, "deleted");
        assert_eq!(report.files[0].attribution, "external");
        assert!(report.files[0].deleted > 0);
        assert!(report.files[0].added == 0);
        let detail = file_detail(&db, repo.id, "src/main/java/demo/Demo.java")
            .unwrap()
            .unwrap();
        assert!(detail.new_text.is_empty());
        assert!(detail.old_text.contains("class Demo"));
    }

    #[test]
    fn flags_incomplete_baseline_and_missing_validation() {
        let session = SessionRow {
            id: 1,
            session_id: "s".to_string(),
            turn: 1,
            agent: "test".to_string(),
            status: "completed".to_string(),
            started_at: "2026-01-01 00:00:00".to_string(),
            ended_at: None,
            base_ref: String::new(),
            baseline_json: String::new(),
            impact_json: String::new(),
            error: String::new(),
        };
        let summary = ReviewSummary {
            files: 1,
            agent_files: 1,
            ..ReviewSummary::default()
        };
        let impact = ReviewImpact::default();
        let baseline = Baseline {
            complete: false,
            reason: "没有 .git".to_string(),
            ..Baseline::default()
        };
        let risks = review_risks(&session, &summary, &impact, &baseline);
        assert!(
            risks
                .iter()
                .any(|risk| risk.title == "基线不完整" && risk.level == "high")
        );
        assert!(risks.iter().any(|risk| risk.title == "本轮没有验证记录"));
    }

    #[test]
    fn normalizes_absolute_event_paths() {
        let root = Path::new("/tmp/repo");
        assert_eq!(
            normalize_path(root, "/tmp/repo/src/Demo.java").as_deref(),
            Some("src/Demo.java")
        );
        assert_eq!(normalize_path(root, "/tmp/repo/src/../Demo.java"), None);
        assert_eq!(normalize_path(root, "/tmp/other/Demo.java"), None);
    }

    #[test]
    fn marks_file_dirty_at_start_as_preexisting() {
        let (root, _data, repo, db) = fixture();
        let path = root.path().join("src/main/java/demo/Demo.java");
        fs::write(
            &path,
            "package demo;\npublic class Demo { public int value() { return 2; } }\n",
        )
        .unwrap();
        let session = ensure_session(&db, &repo, "session-2", 1, "test", None).unwrap();
        fs::write(
            &path,
            "package demo;\npublic class Demo { public int value() { return 3; } }\n",
        )
        .unwrap();
        refresh_files(&db, &repo, session).unwrap();
        let report = report(&db, repo.id).unwrap();
        assert_eq!(report.summary.files, 1);
        assert!(report.files[0].preexisting);
        assert_eq!(report.files[0].attribution, "preexisting");
    }

    #[test]
    fn no_change_has_no_risk_assessment_claim() {
        let session = SessionRow {
            id: 1,
            session_id: "s".to_string(),
            turn: 68,
            agent: "DSH".to_string(),
            status: "completed".to_string(),
            started_at: "2026-01-01 00:00:00".to_string(),
            ended_at: None,
            base_ref: "abc".to_string(),
            baseline_json: String::new(),
            impact_json: String::new(),
            error: String::new(),
        };
        let summary = ReviewSummary::default();
        let impact = ReviewImpact::default();
        let baseline = Baseline {
            complete: true,
            ..Baseline::default()
        };
        let risks = review_risks(&session, &summary, &impact, &baseline);
        assert_eq!(risks.len(), 1);
        assert_eq!(risks[0].title, "没有检测到代码变更");
        assert_eq!(risks[0].level, "info");
        assert!(risks[0].detail.contains("暂不生成影响分析"));
        assert!(risks.iter().all(|risk| risk.title != "未发现明显风险"));
    }
}
