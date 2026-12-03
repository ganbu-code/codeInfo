//! Git Commit 审阅：从父提交与目标提交取出真实源码快照，再用现有 Java 静态
//! 前端构建入口和主流程，最后做步骤级对比。这里不读取工作区未提交修改。

use crate::frontend::activity::{TurnEntrypoint, TurnTest};
use crate::frontend::java::{JavaClass, JavaMethod, JavaProject};
use crate::frontend::review::{
    self, ReviewChangeSymbol, ReviewCommit, ReviewFile, ReviewFileDetail, ReviewFlow, ReviewGraph,
    ReviewGraphEdge, ReviewGraphNode, ReviewLineRange, ReviewOtherEntry, ReviewReport, ReviewRisk,
    ReviewSummary,
};
use anyhow::{Context, Result, bail};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
const MAX_FILES: usize = 200;
const MAX_ENTRIES: usize = 600;
const MAX_PATCH_CHARS: usize = 160_000;
const MAX_TEXT_BYTES: usize = 2_000_000;

pub fn report(root: &Path, requested_sha: &str) -> Result<ReviewReport> {
    let target = resolve_commit(root, requested_sha)?;
    let meta = commit_meta(root, &target)?;
    let base = meta
        .parents
        .first()
        .cloned()
        .unwrap_or_else(|| EMPTY_TREE.to_string());
    let mut files = changed_files(root, &base, &target)?;
    let changed_paths: BTreeSet<String> = files.iter().map(|file| file.path.clone()).collect();

    let after_snapshot = Snapshot::create(root, &target)?;
    let before_snapshot = if base == EMPTY_TREE {
        None
    } else {
        Some(Snapshot::create(root, &base)?)
    };

    let after_project = project_at(root, &after_snapshot.path, &target)?;
    let before_project = if let Some(snapshot) = &before_snapshot {
        Some(project_at(root, &snapshot.path, &base)?)
    } else {
        None
    };
    attach_change_symbols(
        root,
        &base,
        &target,
        &mut files,
        &after_project,
        before_project.as_ref(),
    )?;

    let after_all = entries(&after_project);
    let before_all = before_project.as_ref().map(entries).unwrap_or_default();
    let other_entries = other_entries(&after_project, &changed_paths);
    let after_entries = prioritize_entries(after_all, &changed_paths);
    let before_entries = prioritize_entries(before_all, &changed_paths);
    // 把本次提交真正修改的方法作为“定向展开”目标。普通业务流程图只展开
    // 两层，深层 Service/Agent 的变化会只剩一个调用节点；这里只对命中
    // 修改的方法越过深度限制，不扩大其他分支。
    let flow_focus = changed_method_focus(&files);
    let after_flows = review::review_flows_with_focus(&after_project, &after_entries, &flow_focus);
    let before_flows = before_project
        .as_ref()
        .map(|project| review::review_flows_with_focus(project, &before_entries, &flow_focus))
        .unwrap_or_default();
    let mut after_flow_by_id: BTreeMap<String, ReviewFlow> = after_flows
        .into_iter()
        .map(|flow| (flow.entry_id.clone(), flow))
        .collect();
    let before_flow_by_id: BTreeMap<String, ReviewFlow> = before_flows
        .into_iter()
        .map(|flow| (flow.entry_id.clone(), flow))
        .collect();

    let mut union: BTreeMap<String, TurnEntrypoint> = BTreeMap::new();
    for entry in &after_entries {
        union.insert(entry.id.clone(), entry.clone());
    }
    for entry in &before_entries {
        union
            .entry(entry.id.clone())
            .or_insert_with(|| entry.clone());
    }

    let mut impacted_entries = Vec::new();
    let mut impacted_flows = Vec::new();
    let mut related_entrypoints = Vec::new();
    let mut added_flows = 0usize;
    let mut removed_flows = 0usize;
    let mut changed_flows = 0usize;
    for (id, entry) in union {
        let mut after_flow = after_flow_by_id.remove(&id);
        let before_flow = before_flow_by_id.get(&id);
        let flow_changed = match (before_flow, after_flow.as_ref()) {
            (Some(before), Some(after)) => {
                flow_steps_changed(&before.steps, &after.steps)
                    || chart_structurally_changed(&before.chart, &after.chart)
            }
            (None, Some(after)) => !after.steps.is_empty(),
            (Some(before), None) => !before.steps.is_empty(),
            (None, None) => false,
        };
        let hit = impact_hit(
            &entry,
            before_flow,
            after_flow.as_ref(),
            &files,
            flow_changed,
        );
        if hit.is_none() {
            if let Some(module) = module_hit(&entry, &files) {
                let mut related = entry;
                related.relation = "module".to_string();
                related.impact_confidence = "module".to_string();
                related.impact_evidence = module;
                related.reason = "同模块相关但没有调用证据，未计入受影响入口".to_string();
                related_entrypoints.push(related);
            }
            continue;
        }
        let hit = hit.unwrap();
        let mut reason = hit.reason.clone();
        if after_flow.is_none() {
            reason = format!("本次提交移除了这个入口；{}", hit.reason);
            removed_flows += 1;
        } else if before_flow.is_none() {
            reason = format!("本次提交新增了这个入口；{}", hit.reason);
            added_flows += 1;
        } else if flow_changed {
            reason.push_str("，且主流程步骤发生变化");
            changed_flows += 1;
        }
        let Some(mut after) = after_flow.take() else {
            let before = before_flow.cloned().unwrap_or_default();
            let mut flow = before.clone();
            flow.steps.clear();
            flow.branches.clear();
            flow.handoffs.clear();
            flow.summary = "入口在本次提交中被移除".to_string();
            flow.before_status = "removed_entry".to_string();
            flow.risk = true;
            flow.before_steps = before.steps.clone();
            flow.before_graph = before.graph.clone();
            flow.before_chart = before.chart.clone();
            flow.graph = merge_flow_graph(Some(&before.graph), &ReviewGraph::default(), &files);
            flow.chart = merge_flow_graph(Some(&before.chart), &ReviewGraph::default(), &files);
            flow.relation = hit.relation.clone();
            flow.impact_evidence = hit.evidence.clone();
            impacted_flows.push(flow);
            let mut entry = entry;
            entry.reason = reason;
            entry.relation = hit.relation;
            entry.impact_confidence = hit.confidence;
            entry.impact_evidence = hit.evidence;
            entry.matched_steps = hit.steps;
            impacted_entries.push(entry);
            continue;
        };
        let before_steps = before_flow
            .map(|flow| flow.steps.clone())
            .unwrap_or_default();
        let before_graph = before_flow
            .map(|flow| flow.graph.clone())
            .unwrap_or_default();
        let before_chart = before_flow
            .map(|flow| flow.chart.clone())
            .unwrap_or_default();
        after.before_status = if before_flow.is_none() {
            "new_entry".to_string()
        } else if before_steps.is_empty() {
            "missing_snapshot".to_string()
        } else {
            String::new()
        };
        after.before_steps = before_steps;
        after.before_graph = before_graph;
        after.before_chart = before_chart;
        after.graph = merge_flow_graph(before_flow.map(|flow| &flow.graph), &after.graph, &files);
        if let Some(before) = before_flow {
            pair_condition_replacements(&before.chart, &mut after.chart);
        }
        after.chart = merge_flow_graph(before_flow.map(|flow| &flow.chart), &after.chart, &files);
        ensure_chart_change(&mut after, &hit);
        // 交接关系来自目标快照的边；合并后同步边的状态/置信度，
        // 否则新增入口会错误显示为 unchanged。
        for handoff in &mut after.handoffs {
            if let Some(edge) = after.graph.edges.iter().find(|edge| edge.id == handoff.id) {
                handoff.status = edge.status.clone();
                handoff.certainty = edge.certainty.clone();
                handoff.code_changed = edge.code_changed;
                handoff.evidence_changed = edge.evidence_changed;
                handoff.certainty_changed = edge.certainty_changed;
                handoff.file = edge.file.clone();
                handoff.line = edge.line;
                handoff.evidence = edge.evidence.clone();
            }
        }
        after.relation = hit.relation.clone();
        after.impact_evidence = hit.evidence.clone();
        after.risk = after.risk || (before_flow.is_some() && flow_changed);
        impacted_flows.push(after);
        let mut entry = entry;
        entry.reason = reason;
        entry.relation = hit.relation;
        entry.impact_confidence = hit.confidence;
        entry.impact_evidence = hit.evidence;
        entry.matched_steps = hit.steps;
        impacted_entries.push(entry);
    }

    related_entrypoints.sort_by(|left, right| {
        left.file
            .cmp(&right.file)
            .then(left.route.cmp(&right.route))
    });
    related_entrypoints.truncate(8);
    let tests = changed_tests(&files);
    let unresolved_files = files
        .iter()
        .filter(|file| file.change_symbols.is_empty() && !file.binary)
        .count();
    let summary = ReviewSummary {
        files: files.len(),
        added: files.iter().map(|file| file.added).sum(),
        deleted: files.iter().map(|file| file.deleted).sum(),
        entrypoints: impacted_entries.len(),
        related_entries: related_entrypoints.len(),
        other_entries: other_entries.len(),
        tests: tests.len(),
        symbols: files.iter().map(|file| file.change_symbols.len()).sum(),
        unresolved_files,
        truncated: files.len() >= MAX_FILES,
        ..ReviewSummary::default()
    };
    let unresolved: usize = impacted_flows.iter().map(|flow| flow.unresolved).sum();
    // 反向可达性不是“猜入口”，而是用同一套源码分派规则从变更方法向上
    // 找调用者。正向流程因接口/实现边界漏展开时，这里会发现覆盖缺口。
    let reverse = if flow_focus.is_empty() {
        crate::frontend::java::ReverseReachability {
            complete: true,
            ..Default::default()
        }
    } else {
        after_project.reverse_entrypoints(&flow_focus)
    };
    let has_runtime_symbol = files
        .iter()
        .flat_map(|file| file.change_symbols.iter())
        .any(|symbol| symbol.kind != "doc");
    let has_doc_symbol = files
        .iter()
        .flat_map(|file| file.change_symbols.iter())
        .any(|symbol| symbol.kind == "doc");
    let has_unresolved_range = files.iter().any(|file| !file.unresolved_ranges.is_empty());
    let mut impact_coverage = "complete".to_string();
    let mut impact_coverage_reasons = Vec::new();
    if impacted_entries.is_empty() && !reverse.complete {
        impact_coverage = "partial".to_string();
        impact_coverage_reasons.extend(
            reverse
                .unresolved
                .iter()
                .take(6)
                .cloned()
                .collect::<Vec<_>>(),
        );
    }
    if unresolved > 0 {
        impact_coverage = "partial".to_string();
        impact_coverage_reasons.push(format!(
            "正向流程仍有 {} 个未解析节点，不能判定影响范围完整",
            unresolved
        ));
    }
    if has_unresolved_range {
        impact_coverage = "partial".to_string();
        impact_coverage_reasons.push("存在未解析到符号的变更行段，无法排除入口影响".to_string());
    }
    if impacted_entries.is_empty() {
        if !reverse.entries.is_empty() {
            impact_coverage = "partial".to_string();
            impact_coverage_reasons.push(format!(
                "反向可达性找到 {} 个入口，但正向流程未展开到变更方法",
                reverse.entries.len()
            ));
        } else if has_runtime_symbol && flow_focus.is_empty() {
            impact_coverage = "partial".to_string();
            impact_coverage_reasons.push(
                "变更符号不是可执行方法（字段/类/配置），无法用方法调用链反查 HTTP 入口"
                    .to_string(),
            );
        }
    }
    impact_coverage_reasons.sort();
    impact_coverage_reasons.dedup();
    impact_coverage_reasons.truncate(8);
    let risks = build_risks(
        &files,
        &impacted_entries,
        &impacted_flows,
        &tests,
        changed_flows + added_flows + removed_flows,
        unresolved,
        &impact_coverage,
        &impact_coverage_reasons,
    );
    let mut notes = vec![
        "代码 diff 来自 Git 父提交与本次提交，不包含工作区未提交修改。".to_string(),
        "入口、主流程和影响范围由父提交/目标提交的源码快照静态构建；属于推断，不是运行时验证。"
            .to_string(),
    ];
    if base == EMPTY_TREE {
        notes.push("这是根提交，变更前按空项目处理。".to_string());
    }
    if files.len() >= MAX_FILES {
        notes.push(format!(
            "本次提交文件较多，只分析前 {MAX_FILES} 个变更文件。"
        ));
    }
    if impacted_entries.len() >= MAX_ENTRIES {
        notes.push(format!(
            "入口较多，只展示前 {MAX_ENTRIES} 个可能受影响入口。"
        ));
    }
    if !files.is_empty() && summary.symbols == 0 {
        notes.push(
            "已找到变更文件，但未把变更行映射到 Java 类、方法、字段或配置键；这些文件以“未解析变更”保留。"
                .to_string(),
        );
    }
    if !files.is_empty() && impacted_entries.is_empty() {
        notes.push(if impact_coverage == "complete" && has_doc_symbol && !has_runtime_symbol {
            "本次变更只有 Javadoc/注释变化，属于文档变化，不改变运行时行为，因此没有受影响 HTTP 入口。"
                .to_string()
        } else if impact_coverage == "complete" {
            "未发现受影响 HTTP 入口；调用链覆盖完整，但仍不排除运行时配置、跨仓库调用和外部依赖影响。"
                .to_string()
        } else {
            format!(
                "可能受影响但链路未解析：{}。这不代表 0 影响，需结合未解析边界人工确认。",
                impact_coverage_reasons
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "存在未解析的接口/实现或变更符号边界".to_string())
            )
        });
    }
    if summary.unresolved_files > 0 {
        notes.push(format!(
            "{} 个变更文件未解析到符号，无法判断其业务影响。",
            summary.unresolved_files
        ));
    }
    if summary.related_entries > 0 {
        notes.push(format!(
            "另有 {} 个入口与变更文件同模块，但没有流程节点或连线证据，未计入受影响入口。",
            summary.related_entries
        ));
    }

    Ok(ReviewReport {
        session: None,
        commit: Some(ReviewCommit {
            hash: target.clone(),
            short: meta.short,
            subject: meta.subject,
            author: meta.author,
            email: meta.email,
            time: meta.time,
            parents: meta.parents,
            additions: summary.added,
            deletions: summary.deleted,
        }),
        summary,
        files,
        entrypoints: impacted_entries,
        related_entrypoints,
        other_entries,
        flows: impacted_flows,
        risks,
        tests,
        notes,
        verified: false,
        impact_coverage,
        impact_coverage_reasons,
    })
}

pub fn file_detail(
    root: &Path,
    requested_sha: &str,
    path: &str,
) -> Result<Option<ReviewFileDetail>> {
    if path.is_empty() || path.starts_with('/') || path.contains("..") {
        return Ok(None);
    }
    let target = resolve_commit(root, requested_sha)?;
    let meta = commit_meta(root, &target)?;
    let base = meta
        .parents
        .first()
        .cloned()
        .unwrap_or_else(|| EMPTY_TREE.to_string());
    let files = changed_files(root, &base, &target)?;
    let Some(file) = files.iter().find(|file| file.path == path) else {
        return Ok(None);
    };
    let old_path = file.old_path.as_deref().unwrap_or(path);
    let old = if file.change_kind == "added" {
        Vec::new()
    } else {
        git_bytes(root, &["show", &format!("{base}:{old_path}")]).unwrap_or_default()
    };
    let new = if file.change_kind == "deleted" {
        Vec::new()
    } else {
        git_bytes(root, &["show", &format!("{target}:{path}")]).unwrap_or_default()
    };
    let binary = old.iter().chain(new.iter()).any(|byte| *byte == 0)
        || std::str::from_utf8(&old).is_err()
        || std::str::from_utf8(&new).is_err();
    let (old_text, new_text, truncated_text) = if binary {
        (String::new(), String::new(), false)
    } else {
        (
            limited_text(&old),
            limited_text(&new),
            old.len() > MAX_TEXT_BYTES || new.len() > MAX_TEXT_BYTES,
        )
    };
    let patch = if binary {
        String::new()
    } else if file.change_kind == "deleted" {
        git_text(
            root,
            &[
                "diff",
                "--no-color",
                "--unified=3",
                &base,
                &target,
                "--",
                old_path,
            ],
        )
        .unwrap_or_default()
    } else if old_path == path {
        git_text(
            root,
            &[
                "diff",
                "--no-color",
                "--unified=3",
                &base,
                &target,
                "--",
                path,
            ],
        )
        .unwrap_or_default()
    } else {
        git_text(
            root,
            &[
                "diff",
                "--no-color",
                "--unified=3",
                &base,
                &target,
                "--",
                old_path,
                path,
            ],
        )
        .unwrap_or_default()
    };
    let (patch, truncated_patch) = truncate_chars(&patch, MAX_PATCH_CHARS);
    Ok(Some(ReviewFileDetail {
        path: path.to_string(),
        old_text,
        new_text,
        patch,
        binary,
        truncated: truncated_text || truncated_patch || file.truncated,
    }))
}

struct Snapshot {
    path: PathBuf,
}

impl Snapshot {
    fn create(git_root: &Path, sha: &str) -> Result<Self> {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or_default();
        let short = &sha[..sha.len().min(8)];
        let path = std::env::temp_dir().join(format!(
            "codeinfo-commit-{}-{}-{}",
            std::process::id(),
            stamp,
            short
        ));
        let archive = std::env::temp_dir().join(format!(
            "codeinfo-commit-{}-{}-{}.tar",
            std::process::id(),
            stamp,
            short
        ));
        std::fs::create_dir_all(&path)
            .with_context(|| format!("无法创建临时目录 {}", path.display()))?;
        let archive_arg = archive.to_string_lossy().to_string();
        if let Err(error) = git_text(
            git_root,
            &["archive", "--format=tar", "--output", &archive_arg, sha],
        ) {
            let _ = std::fs::remove_dir_all(&path);
            let _ = std::fs::remove_file(&archive);
            return Err(error).with_context(|| format!("无法为提交 {short} 导出源码快照"));
        }
        let status = Command::new("tar")
            .arg("-xf")
            .arg(&archive)
            .arg("-C")
            .arg(&path)
            .status()
            .with_context(|| "无法解压 Git 源码快照")?;
        let _ = std::fs::remove_file(&archive);
        if !status.success() {
            let _ = std::fs::remove_dir_all(&path);
            bail!("解压 Git 源码快照失败");
        }
        Ok(Self { path })
    }
}

impl Drop for Snapshot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[derive(Default)]
struct CommitMeta {
    short: String,
    parents: Vec<String>,
    author: String,
    email: String,
    time: String,
    subject: String,
}

pub fn resolve_commit(root: &Path, requested: &str) -> Result<String> {
    let requested = requested.trim();
    if requested.len() < 4
        || requested.len() > 40
        || !requested.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        bail!("提交 ID 格式不正确");
    }
    let reference = format!("{requested}^{{commit}}");
    let full = git_text(root, &["rev-parse", "--verify", &reference])?;
    let full = full.trim();
    if full.is_empty() {
        bail!("提交不存在");
    }
    Ok(full.to_string())
}

fn commit_meta(root: &Path, sha: &str) -> Result<CommitMeta> {
    let text = git_text(
        root,
        &[
            "show",
            "-s",
            "--format=%H%x00%h%x00%P%x00%an%x00%ae%x00%aI%x00%s",
            sha,
        ],
    )?;
    let fields: Vec<&str> = text.split('\0').collect();
    if fields.len() < 7 {
        bail!("无法读取提交元数据");
    }
    Ok(CommitMeta {
        short: fields[1].to_string(),
        parents: fields[2]
            .split_whitespace()
            .map(ToString::to_string)
            .collect(),
        author: fields[3].to_string(),
        email: fields[4].to_string(),
        time: fields[5].to_string(),
        subject: fields[6].trim().to_string(),
    })
}

fn changed_files(root: &Path, base: &str, target: &str) -> Result<Vec<ReviewFile>> {
    let status_text = git_text(root, &["diff", "--name-status", "-M", "-z", base, target])?;
    let tokens: Vec<&str> = status_text.split('\0').collect();
    let mut statuses: Vec<(String, String, Option<String>)> = Vec::new();
    let mut index = 0;
    while index < tokens.len() {
        let status = tokens[index].trim();
        if status.is_empty() {
            index += 1;
            continue;
        }
        if status.starts_with('R') || status.starts_with('C') {
            if index + 2 >= tokens.len() {
                break;
            }
            statuses.push((
                tokens[index + 2].to_string(),
                status.to_string(),
                Some(tokens[index + 1].to_string()),
            ));
            index += 3;
        } else {
            if index + 1 >= tokens.len() {
                break;
            }
            statuses.push((tokens[index + 1].to_string(), status.to_string(), None));
            index += 2;
        }
    }

    let numstat = git_text(root, &["diff", "--numstat", "-M", base, target]).unwrap_or_default();
    let mut stats: HashMap<String, (i64, i64, bool)> = HashMap::new();
    for line in numstat.lines() {
        let mut columns = line.splitn(3, '\t');
        let added = columns.next().unwrap_or_default();
        let deleted = columns.next().unwrap_or_default();
        let path = columns.next().unwrap_or_default();
        if path.is_empty() {
            continue;
        }
        let binary = added == "-" || deleted == "-";
        let added = added.parse::<i64>().unwrap_or(0);
        let deleted = deleted.parse::<i64>().unwrap_or(0);
        let normalized = path.rsplit(" => ").next().unwrap_or(path).trim_matches('"');
        stats.insert(normalized.to_string(), (added, deleted, binary));
    }

    let mut files = Vec::new();
    for (path, status, old_path) in statuses.into_iter().take(MAX_FILES) {
        let (added, deleted, binary) = stats.get(&path).copied().unwrap_or((0, 0, false));
        let change_kind = if status.starts_with('A') {
            "added"
        } else if status.starts_with('D') {
            "deleted"
        } else if status.starts_with('R') {
            "renamed"
        } else {
            "modified"
        };
        files.push(ReviewFile {
            path: path.clone(),
            old_path,
            change_kind: change_kind.to_string(),
            attribution: "commit".to_string(),
            preexisting: false,
            added,
            deleted,
            binary,
            truncated: false,
            module: module_for(&path),
            language: language_for(&path),
            symbols: Vec::new(),
            change_symbols: Vec::new(),
            unresolved_ranges: Vec::new(),
        });
    }
    files.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(files)
}

fn module_for(path: &str) -> String {
    let mut parts = path.split('/');
    match (parts.next(), parts.next()) {
        (Some(first), Some(second)) if !first.is_empty() => format!("{first}/{second}"),
        (Some(first), _) => first.to_string(),
        _ => String::new(),
    }
}

fn language_for(path: &str) -> String {
    let extension = Path::new(path)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    crate::indexing::parser::language_name(extension).to_string()
}

fn project_at(git_root: &Path, snapshot: &Path, sha: &str) -> Result<JavaProject> {
    let text = git_text(git_root, &["ls-tree", "-r", "--name-only", sha])?;
    let files: Vec<String> = text
        .lines()
        .filter(|path| path.ends_with(".java"))
        .map(ToString::to_string)
        .collect();
    Ok(JavaProject::from_paths(snapshot, &files))
}

fn entries(project: &JavaProject) -> Vec<TurnEntrypoint> {
    project
        .entries()
        .into_iter()
        .map(|entry| TurnEntrypoint {
            id: entry.id,
            http_method: entry.http_method,
            route: entry.path,
            controller: entry.controller,
            method: entry.method,
            feature: entry.feature,
            business_goal: entry.business_goal,
            file: entry.file,
            policy: entry.policy,
            reason: String::new(),
            ..TurnEntrypoint::default()
        })
        .collect()
}

fn prioritize_entries(
    entries: Vec<TurnEntrypoint>,
    changed_paths: &BTreeSet<String>,
) -> Vec<TurnEntrypoint> {
    let (direct, rest): (Vec<_>, Vec<_>) = entries
        .into_iter()
        .partition(|entry| changed_paths.contains(&entry.file));
    if direct.len() >= MAX_ENTRIES {
        return direct.into_iter().take(MAX_ENTRIES).collect();
    }
    let remaining = MAX_ENTRIES - direct.len();
    direct
        .into_iter()
        .chain(rest.into_iter().take(remaining))
        .collect()
}

#[derive(Clone, Debug)]
struct MappedSymbol {
    name: String,
    kind: String,
    line: usize,
    start: usize,
    end: usize,
    evidence: String,
}

#[derive(Clone, Debug, Default)]
struct Hunk {
    old_start: usize,
    old_end: usize,
    new_start: usize,
    new_end: usize,
}

#[derive(Clone, Debug, Default)]
struct ChangedRef {
    file: String,
    line: usize,
    symbol: String,
    title: String,
    evidence: String,
}

#[derive(Clone, Debug, Default)]
struct ImpactHit {
    relation: String,
    confidence: String,
    reason: String,
    evidence: String,
    steps: Vec<usize>,
    changed: Option<ChangedRef>,
}

fn impact_hit(
    entry: &TurnEntrypoint,
    before: Option<&ReviewFlow>,
    after: Option<&ReviewFlow>,
    files: &[ReviewFile],
    flow_changed: bool,
) -> Option<ImpactHit> {
    if let Some(file) = files.iter().find(|file| file.path == entry.file) {
        let method_name = if entry.method.is_empty() {
            String::new()
        } else {
            format!("{}#{}", entry.controller, entry.method)
        };
        let symbol = if method_name.is_empty() {
            None
        } else {
            file.change_symbols
                .iter()
                .find(|symbol| symbol.name == method_name && symbol.kind != "doc")
        };
        if let Some(symbol) = symbol {
            return Some(ImpactHit {
                relation: "direct".to_string(),
                confidence: "symbol".to_string(),
                reason: "入口 Controller 方法的变更行被本次提交修改".to_string(),
                evidence: symbol.evidence.clone(),
                steps: matched_steps(after.or(before), &file.path),
                changed: Some(ChangedRef {
                    file: file.path.clone(),
                    line: symbol.start_line,
                    symbol: symbol.name.clone(),
                    title: format!("{}#{}", entry.controller, entry.method),
                    evidence: symbol.evidence.clone(),
                }),
            });
        }
    }
    if let Some(hit) = graph_hit(after, before, files) {
        return Some(hit);
    }
    // 只有流程图里真的有节点/分支变化时才保留为受影响入口。不能因为
    // “变更文件曾出现在调用链里”就列出接口，否则点进去会看不到任何流程修改。
    if flow_changed {
        if let Some(node) = after.or(before).and_then(|flow| {
            flow.chart
                .nodes
                .iter()
                .find(|node| node.status != "unchanged")
        }) {
            let flow = after.or(before);
            return Some(ImpactHit {
                relation: "indirect".to_string(),
                confidence: "graph".to_string(),
                reason: format!("业务流程发生变化：{}", node.title),
                evidence: node.evidence.clone(),
                steps: matched_steps(flow, &node.file),
                changed: Some(ChangedRef {
                    file: node.file.clone(),
                    line: node.line,
                    symbol: node.symbol.clone(),
                    title: node.title.clone(),
                    evidence: node.evidence.clone(),
                }),
            });
        }
    }
    None
}

fn symbol_names_match(left: &str, right: &str) -> bool {
    fn parts(value: &str) -> Option<(String, String)> {
        let value = value.trim();
        if value.is_empty() {
            return None;
        }
        let (class, method) = value.rsplit_once('#').or_else(|| value.rsplit_once('.'))?;
        let class = class.rsplit('.').next().unwrap_or(class);
        Some((class.to_string(), method.to_string()))
    }
    matches!((parts(left), parts(right)), (Some(a), Some(b)) if a == b)
}

fn changed_method_focus(files: &[ReviewFile]) -> BTreeSet<String> {
    files
        .iter()
        .flat_map(|file| file.change_symbols.iter())
        .filter(|symbol| symbol.kind == "method" || symbol.kind == "constructor")
        .map(|symbol| symbol.name.clone())
        .filter(|name| name.contains('#'))
        .collect()
}

/// 条件本身被改写时，稳定 ID 会从“旧文本”变成“新文本”，直接合并会
/// 显示成 removed+added。这里把同 owner、同类型、位置最近的旧/新条件
/// 配成同一个节点，保留 before/after 对照，并标记为 modified。
fn pair_condition_replacements(before: &ReviewGraph, after: &mut ReviewGraph) {
    let before_ids: BTreeSet<&str> = before.nodes.iter().map(|node| node.id.as_str()).collect();
    let after_ids: BTreeSet<&str> = after.nodes.iter().map(|node| node.id.as_str()).collect();
    let mut removed: Vec<&ReviewGraphNode> = before
        .nodes
        .iter()
        .filter(|node| {
            matches!(node.kind.as_str(), "decision" | "loop" | "switch")
                && !after_ids.contains(node.id.as_str())
        })
        .collect();
    removed.sort_by_key(|node| node.line);
    let mut used: BTreeSet<&str> = BTreeSet::new();
    let mut remap: BTreeMap<String, String> = BTreeMap::new();
    let mut added: Vec<usize> = after
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| {
            matches!(node.kind.as_str(), "decision" | "loop" | "switch")
                && !before_ids.contains(node.id.as_str())
        })
        .map(|(index, _)| index)
        .collect();
    added.sort_by_key(|index| after.nodes[*index].line);
    for index in added {
        let candidate = removed
            .iter()
            .filter(|node| {
                !used.contains(node.id.as_str())
                    && node.kind == after.nodes[index].kind
                    && node.symbol == after.nodes[index].symbol
            })
            .min_by_key(|node| node.line.abs_diff(after.nodes[index].line));
        let Some(candidate) = candidate else {
            continue;
        };
        let distance = candidate.line.abs_diff(after.nodes[index].line);
        if distance > 60 {
            continue;
        }
        used.insert(candidate.id.as_str());
        remap.insert(after.nodes[index].id.clone(), candidate.id.clone());
    }
    if remap.is_empty() {
        return;
    }
    for (new_id, old_id) in &remap {
        for edge in &mut after.edges {
            if edge.from == *new_id {
                edge.from = old_id.clone();
            }
            if edge.to == *new_id {
                edge.to = old_id.clone();
            }
            edge.id = format!("{}->{}:{}", edge.from, edge.to, edge.kind);
        }
        if let Some(node) = after.nodes.iter_mut().find(|node| node.id == *new_id) {
            node.id = old_id.clone();
        }
    }
    let mut seen = BTreeSet::new();
    after.edges.retain(|edge| seen.insert(edge.id.clone()));
}

/// 深层调用可能因为异步、反射或节点预算无法展开；不能让入口列出来却
/// 点进去“没有任何变化”。在图上补一个明确的“变更影响”标记，说明这是
/// 调用链证据而不是伪造的业务步骤。
fn ensure_chart_change(flow: &mut ReviewFlow, hit: &ImpactHit) {
    if flow
        .chart
        .nodes
        .iter()
        .any(|node| node.status != "unchanged" || node.code_changed || node.certainty_changed)
    {
        return;
    }
    let Some(change) = &hit.changed else {
        return;
    };
    if change.file.is_empty() && change.symbol.is_empty() {
        return;
    }
    let anchor = flow
        .chart
        .nodes
        .iter()
        .find(|node| !change.symbol.is_empty() && symbol_names_match(&node.symbol, &change.symbol))
        .or_else(|| {
            flow.chart
                .nodes
                .iter()
                .rev()
                .find(|node| !matches!(node.kind.as_str(), "start" | "end" | "throw_end"))
        })
        .or_else(|| flow.chart.nodes.first());
    let Some(anchor) = anchor else {
        return;
    };
    let anchor_id = anchor.id.clone();
    let label = if change.symbol.is_empty() {
        change.title.clone()
    } else {
        change.symbol.clone()
    };
    let id = format!(
        "chart:impact:{}:{}:{}",
        change.file, change.line, change.symbol
    );
    if flow.chart.nodes.iter().any(|node| node.id == id) {
        return;
    }
    flow.chart.nodes.push(ReviewGraphNode {
        id: id.clone(),
        kind: "process".to_string(),
        title: format!("变更影响 · {label}"),
        detail: format!(
            "该入口的调用链经过本次修改的方法；当前无法继续展开内部流程 · {}",
            change.evidence
        ),
        file: change.file.clone(),
        line: change.line,
        evidence: change.evidence.clone(),
        confidence: 0.75,
        certainty: "inferred".to_string(),
        status: "added".to_string(),
        symbol: change.symbol.clone(),
        business: "受变更影响".to_string(),
        reason: hit.reason.clone(),
        outcome: "需要人工确认该调用链分支".to_string(),
        ..ReviewGraphNode::default()
    });
    flow.chart.edges.push(ReviewGraphEdge {
        id: format!("{anchor_id}->{id}:impact"),
        from: anchor_id.clone(),
        to: id,
        kind: "sequence".to_string(),
        title: "变更影响".to_string(),
        file: change.file.clone(),
        line: change.line,
        evidence: change.evidence.clone(),
        confidence: 0.75,
        certainty: "inferred".to_string(),
        status: "added".to_string(),
        ..ReviewGraphEdge::default()
    });
    flow.chart.incomplete = true;
    flow.chart
        .missing
        .push("深层实现未能完整展开，已用“变更影响”标记调用链证据".to_string());
}

fn graph_hit(
    after: Option<&ReviewFlow>,
    before: Option<&ReviewFlow>,
    files: &[ReviewFile],
) -> Option<ImpactHit> {
    let flow = after.or(before)?;
    let graph = if after.is_some() {
        &flow.graph
    } else {
        &flow.graph
    };
    for node in &graph.nodes {
        if node.file.is_empty() {
            continue;
        }
        let Some(file) = files.iter().find(|file| file.path == node.file) else {
            continue;
        };
        // 同名重载在调用链里可能只保留了一个方法节点（例如 `run` 的
        // 2 参/3 参重载）。先按变更行匹配；行号对不上时再按
        // `Class#method` 匹配，避免深层非 Controller 修改漏掉入口。
        if let Some(symbol) = file
            .change_symbols
            .iter()
            .filter(|symbol| symbol.kind == "method")
            .find(|symbol| symbol_names_match(&node.symbol, &symbol.name))
        {
            return Some(ImpactHit {
                relation: "indirect".to_string(),
                confidence: "symbol".to_string(),
                reason: format!("变更方法出现在流程节点：{}", node.title),
                evidence: format!("{} · {}", node.evidence, symbol.evidence),
                steps: matched_steps(Some(flow), &node.file),
                changed: Some(ChangedRef {
                    file: file.path.clone(),
                    line: symbol.start_line,
                    symbol: symbol.name.clone(),
                    title: node.title.clone(),
                    evidence: format!("{} · {}", node.evidence, symbol.evidence),
                }),
            });
        }
        if let Some(symbol) = symbol_at(file, node.line) {
            return Some(ImpactHit {
                relation: "indirect".to_string(),
                confidence: "symbol".to_string(),
                reason: format!("变更符号出现在流程节点：{}", node.title),
                evidence: format!("{} · {}", node.evidence, symbol.evidence),
                steps: matched_steps(Some(flow), &node.file),
                changed: Some(ChangedRef {
                    file: file.path.clone(),
                    line: symbol.start_line,
                    symbol: symbol.name.clone(),
                    title: node.title.clone(),
                    evidence: format!("{} · {}", node.evidence, symbol.evidence),
                }),
            });
        }
        if file.change_symbols.is_empty()
            && matches!(node.kind.as_str(), "table" | "mq" | "consumer" | "external")
        {
            return Some(ImpactHit {
                relation: "indirect".to_string(),
                confidence: "file".to_string(),
                reason: format!("流程节点所在文件被修改：{}", node.title),
                evidence: format!("{} · 节点行号未解析，按文件级关联", node.evidence),
                steps: matched_steps(Some(flow), &node.file),
                changed: Some(ChangedRef {
                    file: file.path.clone(),
                    line: 0,
                    symbol: String::new(),
                    title: node.title.clone(),
                    evidence: node.evidence.clone(),
                }),
            });
        }
    }
    for edge in &graph.edges {
        if edge.file.is_empty() {
            continue;
        }
        let Some(file) = files.iter().find(|file| file.path == edge.file) else {
            continue;
        };
        if symbol_at(file, edge.line).is_some() {
            return Some(ImpactHit {
                relation: "indirect".to_string(),
                confidence: "symbol".to_string(),
                reason: format!("变更符号出现在流程连线：{}", edge.title),
                evidence: edge.evidence.clone(),
                steps: matched_steps(Some(flow), &edge.file),
                changed: Some(ChangedRef {
                    file: edge.file.clone(),
                    line: edge.line,
                    symbol: String::new(),
                    title: edge.title.clone(),
                    evidence: edge.evidence.clone(),
                }),
            });
        }
    }
    let changed_node = graph.nodes.iter().find(|node| {
        node.status == "added" || node.status == "removed" || node.status == "modified"
    });
    if let Some(node) = changed_node {
        return Some(ImpactHit {
            relation: "indirect".to_string(),
            confidence: "graph".to_string(),
            reason: format!("主流程节点发生变化：{}", node.title),
            evidence: node.evidence.clone(),
            steps: matched_steps(Some(flow), &node.file),
            changed: Some(ChangedRef {
                file: node.file.clone(),
                line: node.line,
                symbol: node.symbol.clone(),
                title: node.title.clone(),
                evidence: node.evidence.clone(),
            }),
        });
    }
    None
}

fn symbol_at<'a>(file: &'a ReviewFile, line: usize) -> Option<&'a ReviewChangeSymbol> {
    if line == 0 {
        return None;
    }
    file.change_symbols
        .iter()
        .filter(|symbol| symbol.kind != "doc")
        .find(|symbol| symbol.start_line <= line && line <= symbol.end_line)
}

fn matched_steps(flow: Option<&ReviewFlow>, file: &str) -> Vec<usize> {
    let Some(flow) = flow else {
        return Vec::new();
    };
    flow.steps
        .iter()
        .enumerate()
        .filter(|(_, step)| {
            step.evidence.contains(file)
                || step.evidence.starts_with(&format!("{file}:"))
                || step.detail.contains(file)
        })
        .map(|(index, _)| index)
        .collect()
}

fn module_hit(entry: &TurnEntrypoint, files: &[ReviewFile]) -> Option<String> {
    let module = leaf_module(&entry.file);
    if module.is_empty() {
        return None;
    }
    files
        .iter()
        .find(|file| leaf_module(&file.path) == module && file.path != entry.file)
        .map(|file| {
            format!(
                "{} 与入口同属 {}；没有流程节点/连线证据，不作为受影响流程",
                file.path, module
            )
        })
}

fn leaf_module(path: &str) -> String {
    path.rsplit_once('/')
        .map(|(directory, _)| directory.to_string())
        .unwrap_or_default()
}

fn parse_hunks(diff: &str) -> Vec<Hunk> {
    let mut hunks = Vec::new();
    for line in diff.lines() {
        let Some(body) = line.strip_prefix("@@ -") else {
            continue;
        };
        let Some((old, rest)) = body.split_once(" +") else {
            continue;
        };
        let Some((new, _)) = rest.split_once(" @@") else {
            continue;
        };
        let Some((old_start, old_count)) = parse_range(old) else {
            continue;
        };
        let Some((new_start, new_count)) = parse_range(new) else {
            continue;
        };
        hunks.push(Hunk {
            old_start,
            old_end: if old_count == 0 {
                old_start
            } else {
                old_start + old_count - 1
            },
            new_start,
            new_end: if new_count == 0 {
                new_start
            } else {
                new_start + new_count - 1
            },
        });
    }
    hunks
}

fn parse_range(value: &str) -> Option<(usize, usize)> {
    let (start, count) = value
        .split_once(',')
        .map(|(left, right)| (left, right))
        .unwrap_or((value, "1"));
    Some((start.parse().ok()?, count.parse().ok()?))
}

fn attach_change_symbols(
    root: &Path,
    base: &str,
    target: &str,
    files: &mut [ReviewFile],
    after: &JavaProject,
    before: Option<&JavaProject>,
) -> Result<()> {
    for file in files.iter_mut() {
        if file.binary {
            continue;
        }
        let old_path = file.old_path.as_deref().unwrap_or(&file.path);
        let mut args = vec![
            "diff",
            "-U0",
            "--no-color",
            "--no-ext-diff",
            base,
            target,
            "--",
            old_path,
        ];
        if old_path != file.path {
            args.push(&file.path);
        }
        let diff = git_text(root, &args).unwrap_or_default();
        let hunks = parse_hunks(&diff);
        if hunks.is_empty() {
            continue;
        }
        let after_text = std::fs::read_to_string(after.root.join(&file.path)).ok();
        let before_text =
            before.and_then(|project| std::fs::read_to_string(project.root.join(old_path)).ok());
        let mut symbols: Vec<ReviewChangeSymbol> = Vec::new();
        let mut unresolved: Vec<ReviewLineRange> = Vec::new();
        for hunk in hunks {
            if hunk_is_doc_only(&diff, &hunk) {
                if let Some(doc) =
                    doc_symbol_in_range(after, &file.path, hunk.new_start, hunk.new_end)
                {
                    symbols.push(change_symbol(&doc, "changed", &file.path, None));
                }
                continue;
            }
            let before_symbols = before
                .map(|project| {
                    symbols_in_range(project, old_path, hunk.old_start, hunk.old_end)
                        .into_iter()
                        .chain(config_in_range(
                            before_text.as_deref(),
                            old_path,
                            hunk.old_start,
                            hunk.old_end,
                        ))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let after_symbols = symbols_in_range(after, &file.path, hunk.new_start, hunk.new_end)
                .into_iter()
                .chain(config_in_range(
                    after_text.as_deref(),
                    &file.path,
                    hunk.new_start,
                    hunk.new_end,
                ))
                .collect::<Vec<_>>();
            let before_names: BTreeSet<String> = before_symbols
                .iter()
                .map(|symbol| symbol.name.clone())
                .collect();
            let after_names: BTreeSet<String> = after_symbols
                .iter()
                .map(|symbol| symbol.name.clone())
                .collect();
            let mut mapped = false;
            for symbol in &after_symbols {
                mapped = true;
                let change = if before_names.contains(&symbol.name) {
                    "changed"
                } else {
                    "added"
                };
                symbols.push(change_symbol(symbol, change, &file.path, None));
            }
            for symbol in &before_symbols {
                mapped = true;
                if !after_names.contains(&symbol.name) {
                    symbols.push(change_symbol(
                        symbol,
                        "removed",
                        &file.path,
                        Some(symbol.line),
                    ));
                }
            }
            if !mapped && (hunk.old_end >= hunk.old_start || hunk.new_end >= hunk.new_start) {
                unresolved.push(ReviewLineRange {
                    old_start: hunk.old_start,
                    old_end: hunk.old_end,
                    new_start: hunk.new_start,
                    new_end: hunk.new_end,
                });
            }
        }
        dedup_symbols(&mut symbols);
        file.change_symbols = symbols;
        file.unresolved_ranges = unresolved;
        file.symbols = file
            .change_symbols
            .iter()
            .map(|symbol| crate::frontend::activity::SymbolDelta {
                name: symbol.name.clone(),
                change: symbol.change.clone(),
            })
            .take(12)
            .collect();
    }
    Ok(())
}

fn change_symbol(
    symbol: &MappedSymbol,
    change: &str,
    file: &str,
    old_line: Option<usize>,
) -> ReviewChangeSymbol {
    ReviewChangeSymbol {
        name: symbol.name.clone(),
        kind: symbol.kind.clone(),
        change: change.to_string(),
        file: file.to_string(),
        line: symbol.line,
        start_line: symbol.start,
        end_line: symbol.end,
        old_line,
        evidence: symbol.evidence.clone(),
    }
}

fn dedup_symbols(symbols: &mut Vec<ReviewChangeSymbol>) {
    let mut merged: BTreeMap<(String, String), ReviewChangeSymbol> = BTreeMap::new();
    for symbol in symbols.drain(..) {
        let key = (
            symbol.name.clone(),
            format!("{}:{}", symbol.change, symbol.kind),
        );
        merged
            .entry(key)
            .and_modify(|existing| {
                existing.start_line = existing.start_line.min(symbol.start_line);
                existing.end_line = existing.end_line.max(symbol.end_line);
            })
            .or_insert(symbol);
    }
    *symbols = merged.into_values().collect();
}

/// 只判断本 hunk 的新增/删除行是否全部属于注释或 Javadoc。
/// 注释不会改变运行行为，不能因为行号落在方法范围内就当作方法变更。
fn hunk_is_doc_only(diff: &str, hunk: &Hunk) -> bool {
    let mut in_hunk = false;
    let mut saw_change = false;
    for line in diff.lines() {
        if line.starts_with("@@") {
            let Some((old_start, _)) = line
                .split_once("@@ -")
                .and_then(|(_, rest)| rest.split_once(' '))
            else {
                in_hunk = false;
                continue;
            };
            in_hunk = old_start
                .split(',')
                .next()
                .and_then(|value| value.parse::<usize>().ok())
                == Some(hunk.old_start);
            continue;
        }
        if !in_hunk {
            continue;
        }
        let Some(content) = line.strip_prefix('+').or_else(|| line.strip_prefix('-')) else {
            continue;
        };
        if line.starts_with("+++") || line.starts_with("---") {
            continue;
        }
        let content = content.trim();
        if content.is_empty() {
            continue;
        }
        saw_change = true;
        if !(content.starts_with("//")
            || content.starts_with("/*")
            || content.starts_with('*')
            || content.starts_with("@param")
            || content.starts_with("@return")
            || content.starts_with("@throws")
            || content.starts_with("@see")
            || content.starts_with("@since")
            || content.starts_with("@deprecated")
            || content.starts_with("<p>")
            || content.starts_with("<br"))
        {
            return false;
        }
    }
    saw_change
}

/// 把注释 hunk 映射到最近的相邻方法，标记为文档变化，而不是未解析区间。
fn doc_symbol_in_range(
    project: &JavaProject,
    path: &str,
    start: usize,
    end: usize,
) -> Option<MappedSymbol> {
    let mut best: Option<(&JavaClass, &JavaMethod, usize)> = None;
    for class in project.classes().filter(|class| class.file == path) {
        for method in &class.methods {
            let distance = if method.line <= start && method.end_line.max(method.line) >= end {
                0
            } else if method.line >= end {
                method.line - end
            } else {
                start.saturating_sub(method.end_line.max(method.line))
            };
            if distance > 8 {
                continue;
            }
            if best.is_none_or(|(_, _, current)| distance < current) {
                best = Some((class, method, distance));
            }
        }
    }
    if let Some((class, method, _)) = best {
        return Some(MappedSymbol {
            name: format!("{}#{}", class.simple, method.name),
            kind: "doc".to_string(),
            line: method.line,
            start: start.max(1),
            end: end.max(start).max(1),
            evidence: format!(
                "{}:{} · Javadoc/注释变化 → 邻近方法 {}#{}（{}:{}）",
                path,
                start.max(1),
                class.simple,
                method.name,
                class.file,
                method.line
            ),
        });
    }
    // 类级 Javadoc、文件头注释没有邻近方法；仍然显式标记为文档变化，
    // 避免整段差异落入“未解析符号”并造成虚假的覆盖缺口。
    let class = project
        .classes()
        .filter(|class| class.file == path)
        .min_by_key(|class| {
            if class.line >= end {
                class.line - end
            } else {
                start.saturating_sub(class.line)
            }
        });
    let (name, line, evidence) = if let Some(class) = class {
        (
            class.simple.clone(),
            class.line,
            format!(
                "{}:{} · Javadoc/注释变化 → 邻近类 {}（{}:{}）",
                path,
                start.max(1),
                class.simple,
                class.file,
                class.line
            ),
        )
    } else {
        (
            path.rsplit('/').next().unwrap_or(path).to_string(),
            start.max(1),
            format!("{}:{} · 文件级 Javadoc/注释变化", path, start.max(1)),
        )
    };
    Some(MappedSymbol {
        name,
        kind: "doc".to_string(),
        line,
        start: start.max(1),
        end: end.max(start).max(1),
        evidence,
    })
}

fn symbols_in_range(
    project: &JavaProject,
    path: &str,
    start: usize,
    end: usize,
) -> Vec<MappedSymbol> {
    if start == 0 || end < start {
        return Vec::new();
    }
    let mut out = Vec::new();
    for class in project.classes().filter(|class| class.file == path) {
        let mut class_hit = false;
        for method in &class.methods {
            let method_end = method.end_line.max(method.line);
            if method.line <= end && method_end >= start {
                class_hit = true;
                let params = method
                    .params
                    .iter()
                    .map(|param| param.ty.clone())
                    .collect::<Vec<_>>()
                    .join(", ");
                out.push(MappedSymbol {
                    name: format!("{}#{}", class.simple, method.name),
                    kind: "method".to_string(),
                    line: method.line,
                    start: method.line,
                    end: method_end,
                    evidence: format!("{}:{} · {}({})", path, method.line, method.name, params),
                });
            }
        }
        for field in &class.fields {
            if field.line >= start && field.line <= end {
                class_hit = true;
                out.push(MappedSymbol {
                    name: format!("{}#{}", class.simple, field.name),
                    kind: "field".to_string(),
                    line: field.line,
                    start: field.line,
                    end: field.line,
                    evidence: format!("{}:{} · 字段 {}", path, field.line, field.name),
                });
            }
        }
        if !class_hit && class.line >= start && class.line <= end {
            out.push(MappedSymbol {
                name: class.simple.clone(),
                kind: "class".to_string(),
                line: class.line,
                start: class.line,
                end: end.max(class.line),
                evidence: format!("{}:{} · 类 {}", path, class.line, class.simple),
            });
        }
    }
    out
}

fn config_in_range(text: Option<&str>, path: &str, start: usize, end: usize) -> Vec<MappedSymbol> {
    let Some(text) = text else {
        return Vec::new();
    };
    if !matches!(
        Path::new(path)
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str(),
        "yml" | "yaml" | "properties" | "xml" | "conf" | "toml" | "json"
    ) {
        return Vec::new();
    }
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    let from = start.max(1);
    let to = end.min(lines.len()).min(from.saturating_add(500));
    for line_no in from..=to {
        let line = lines[line_no - 1].trim();
        if line.is_empty()
            || line.starts_with('#')
            || line.starts_with("//")
            || line.starts_with("--")
            || line == "}"
        {
            continue;
        }
        let key = if let Some((key, _)) = line.split_once('=') {
            key.trim()
        } else if let Some((key, _)) = line.split_once(':') {
            key.trim()
        } else if let Some(name) = line.split("name=\"").nth(1) {
            name.split('"').next().unwrap_or(name).trim()
        } else {
            line
        };
        if key.is_empty() {
            continue;
        }
        out.push(MappedSymbol {
            name: key.chars().take(120).collect(),
            kind: "config".to_string(),
            line: line_no,
            start: line_no,
            end: line_no,
            evidence: format!(
                "{}:{} · {}",
                path,
                line_no,
                line.chars().take(120).collect::<String>()
            ),
        });
    }
    out
}

fn other_entries(project: &JavaProject, changed: &BTreeSet<String>) -> Vec<ReviewOtherEntry> {
    let mut out = Vec::new();
    for class in project
        .classes()
        .filter(|class| changed.contains(&class.file))
    {
        for method in &class.methods {
            for annotation in &method.annotations {
                let lower = annotation.name.to_ascii_lowercase();
                let (kind, title) = if lower.contains("scheduled")
                    || lower.contains("xxljob")
                    || lower.contains("jobhandler")
                {
                    (
                        "scheduled",
                        format!("定时任务 · {}#{}", class.simple, method.name),
                    )
                } else if lower.contains("listener")
                    || lower.contains("consumer")
                    || lower.contains("rabbit")
                {
                    (
                        "mq_consumer",
                        format!("消息消费者 · {}#{}", class.simple, method.name),
                    )
                } else {
                    continue;
                };
                let raw = annotation.raw.trim();
                out.push(ReviewOtherEntry {
                    kind: kind.to_string(),
                    title,
                    file: class.file.clone(),
                    line: method.line,
                    evidence: format!("{}:{} · {}", class.file, method.line, raw),
                    topic: annotation_topic(raw),
                    relation: "direct".to_string(),
                });
            }
        }
        for annotation in &class.annotations {
            let lower = annotation.name.to_ascii_lowercase();
            if lower.contains("scheduled")
                || lower.contains("xxljob")
                || lower.contains("jobhandler")
            {
                out.push(ReviewOtherEntry {
                    kind: "scheduled".to_string(),
                    title: format!("定时任务 · {}", class.simple),
                    file: class.file.clone(),
                    line: class.line,
                    evidence: format!("{}:{} · {}", class.file, class.line, annotation.raw.trim()),
                    topic: String::new(),
                    relation: "direct".to_string(),
                });
            }
        }
    }
    out.sort_by(|left, right| {
        left.file
            .cmp(&right.file)
            .then(left.line.cmp(&right.line))
            .then(left.title.cmp(&right.title))
    });
    out.dedup_by(|left, right| {
        left.file == right.file && left.line == right.line && left.kind == right.kind
    });
    out.truncate(20);
    out
}

fn annotation_topic(raw: &str) -> String {
    for key in ["topic", "topics", "value"] {
        if let Some(index) = raw.find(key) {
            let tail = &raw[index + key.len()..];
            if let Some(start) = tail.find('"')
                && let Some(rest) = tail.get(start + 1..)
                && let Some(end) = rest.find('"')
            {
                return rest[..end].to_string();
            }
        }
    }
    String::new()
}

fn merge_flow_graph(
    before: Option<&ReviewGraph>,
    after: &ReviewGraph,
    _files: &[ReviewFile],
) -> ReviewGraph {
    let incomplete = after.incomplete || before.is_some_and(|graph| graph.incomplete);
    let mut missing = after.missing.clone();
    if let Some(before) = before {
        for reason in &before.missing {
            if !missing.contains(reason) {
                missing.push(reason.clone());
            }
        }
    }
    let before_nodes: BTreeMap<&str, &ReviewGraphNode> = before
        .map(|graph| {
            graph
                .nodes
                .iter()
                .map(|node| (node.id.as_str(), node))
                .collect()
        })
        .unwrap_or_default();
    let mut nodes = Vec::new();
    let mut seen = BTreeSet::new();
    for node in &after.nodes {
        seen.insert(node.id.clone());
        let mut node = node.clone();
        if let Some(old) = before_nodes.get(node.id.as_str()) {
            // status 只表示拓扑/流程类型变化；源码、证据位置和置信度分别记录，
            // 避免方法内部任意一行变化把整条流程算成“结构变化”。
            node.status = if graph_node_flow_changed(old, &node) {
                "modified".to_string()
            } else {
                "unchanged".to_string()
            };
            node.code_changed = graph_node_code_changed(old, &node);
            node.evidence_changed =
                old.file != node.file || old.line != node.line || old.evidence != node.evidence;
            node.certainty_changed = old.certainty != node.certainty;
        } else {
            node.status = "added".to_string();
            node.code_changed = false;
            node.evidence_changed = false;
            node.certainty_changed = false;
        }
        nodes.push(node);
    }
    if let Some(before) = before {
        for node in &before.nodes {
            if seen.contains(&node.id) {
                continue;
            }
            let mut node = node.clone();
            node.status = "removed".to_string();
            node.code_changed = false;
            node.evidence_changed = false;
            node.certainty_changed = false;
            nodes.push(node);
        }
    }
    let before_edges: BTreeMap<&str, &ReviewGraphEdge> = before
        .map(|graph| {
            graph
                .edges
                .iter()
                .map(|edge| (edge.id.as_str(), edge))
                .collect()
        })
        .unwrap_or_default();
    let mut edges = Vec::new();
    let mut edge_seen = BTreeSet::new();
    for edge in &after.edges {
        edge_seen.insert(edge.id.clone());
        let mut edge = edge.clone();
        if let Some(old) = before_edges.get(edge.id.as_str()) {
            // id 已包含 from/to/kind；只有这些结构字段真的不一致才算结构变化。
            // title/evidence/symbol 命中属于代码或证据变化，分开统计。
            edge.status = if old.from != edge.from
                || old.to != edge.to
                || old.kind != edge.kind
                || graph_edge_flow_changed(old, &edge)
            {
                "modified".to_string()
            } else {
                "unchanged".to_string()
            };
            edge.code_changed = old.title != edge.title;
            edge.evidence_changed =
                old.file != edge.file || old.line != edge.line || old.evidence != edge.evidence;
            edge.certainty_changed = old.certainty != edge.certainty;
        } else {
            edge.status = "added".to_string();
            edge.code_changed = false;
            edge.evidence_changed = false;
            edge.certainty_changed = false;
        }
        edges.push(edge);
    }
    if let Some(before) = before {
        for edge in &before.edges {
            if edge_seen.contains(&edge.id) {
                continue;
            }
            let mut edge = edge.clone();
            edge.status = "removed".to_string();
            edge.code_changed = false;
            edge.evidence_changed = false;
            edge.certainty_changed = false;
            edges.push(edge);
        }
    }
    ReviewGraph {
        nodes,
        edges,
        truncated: false,
        incomplete,
        missing,
    }
}

fn graph_node_flow_changed(before: &ReviewGraphNode, after: &ReviewGraphNode) -> bool {
    if before.kind != after.kind {
        return true;
    }
    match after.kind.as_str() {
        // 条件/循环/分支只看条件骨架；字符串常量、日志文案变化不算结构变化。
        "decision" | "loop" | "switch" => {
            normalize_flow_text(&before.title) != normalize_flow_text(&after.title)
        }
        // 数据库/中间件节点只看操作目标（标题已包含读写/表/topic/缓存键），
        // 不比较 detail 里的 SQL、参数或日志文案。
        "db" | "mq" | "redis" | "external" => before.title != after.title,
        // 异常出口忽略异常消息，只比较异常类型/源码骨架。
        "throw" | "throw_end" => {
            normalize_flow_text(&before.detail) != normalize_flow_text(&after.detail)
        }
        _ => false,
    }
}

fn graph_edge_flow_changed(before: &ReviewGraphEdge, after: &ReviewGraphEdge) -> bool {
    matches!(
        after.kind.as_str(),
        "condition" | "case" | "loop" | "exception"
    ) && normalize_flow_text(&before.title) != normalize_flow_text(&after.title)
}

/// 结构比较只保留变量、运算符和控制流骨架；引号里的内容替换成空字符串。
/// 这样 `"旧文案"` → `"新文案"` 不会被误判成条件或异常结构变化。
fn normalize_flow_text(text: &str) -> String {
    let mut out = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for character in text.chars() {
        match quote {
            Some(end) => {
                if escaped {
                    escaped = false;
                } else if character == '\\' {
                    escaped = true;
                } else if character == end {
                    quote = None;
                    out.push('"');
                    out.push('"');
                }
            }
            None => {
                if character == '"' || character == '\'' {
                    quote = Some(character);
                } else {
                    out.push(character);
                }
            }
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn chart_structurally_changed(before: &ReviewGraph, after: &ReviewGraph) -> bool {
    if before.nodes.len() != after.nodes.len() || before.edges.len() != after.edges.len() {
        return true;
    }
    // 不能按 id 去重后比较 map 长度：同一对节点可能产生多条相同 id 的
    // 连线（例如同一方法的多个返回路径）。用排序后的结构签名比较多重集，
    // 既保留重复连线，也不把顺序变化误报成结构变化。
    let mut before_nodes = before
        .nodes
        .iter()
        .map(node_structure_signature)
        .collect::<Vec<_>>();
    let mut after_nodes = after
        .nodes
        .iter()
        .map(node_structure_signature)
        .collect::<Vec<_>>();
    before_nodes.sort();
    after_nodes.sort();
    if before_nodes != after_nodes {
        return true;
    }

    let mut before_edges = before
        .edges
        .iter()
        .map(edge_structure_signature)
        .collect::<Vec<_>>();
    let mut after_edges = after
        .edges
        .iter()
        .map(edge_structure_signature)
        .collect::<Vec<_>>();
    before_edges.sort();
    after_edges.sort();
    before_edges != after_edges
}

fn node_structure_signature(node: &ReviewGraphNode) -> (String, String, String) {
    let text = match node.kind.as_str() {
        "decision" | "loop" | "switch" => normalize_flow_text(&node.title),
        "db" | "mq" | "redis" | "external" => node.title.clone(),
        "throw" | "throw_end" => normalize_flow_text(&node.detail),
        _ => String::new(),
    };
    (node.id.clone(), node.kind.clone(), text)
}

fn edge_structure_signature(edge: &ReviewGraphEdge) -> (String, String, String, String) {
    let text = if matches!(
        edge.kind.as_str(),
        "condition" | "case" | "loop" | "exception"
    ) {
        normalize_flow_text(&edge.title)
    } else {
        String::new()
    };
    (edge.from.clone(), edge.to.clone(), edge.kind.clone(), text)
}

fn graph_node_code_changed(before: &ReviewGraphNode, after: &ReviewGraphNode) -> bool {
    // 只比较节点承载的业务/代码内容。symbol_at 命中只说明变更 hunk 落在
    // 这个符号范围内，属于“源码位置命中”，不能冒充代码内容变化；否则一次
    // 提交会把文件内所有节点都标成代码变化。
    before.title != after.title
        || before.detail != after.detail
        || before.symbol != after.symbol
        || before.business != after.business
        // 行号移动时 source_lines 取到的片段可能换行；这种情况已经在
        // evidence_changed 里统计，不能再算代码内容变化。只有同一行内
        // 文本真的变了，才是代码变化。
        || (before.line == after.line
            && before.code.iter().map(|line| line.text.as_str()).ne(
                after.code.iter().map(|line| line.text.as_str()),
            ))
}

fn flow_steps_changed(before: &[review::ReviewFlowStep], after: &[review::ReviewFlowStep]) -> bool {
    if before.len() != after.len() {
        return true;
    }
    if before.iter().all(|step| !step.node_id.is_empty())
        && after.iter().all(|step| !step.node_id.is_empty())
    {
        let before_by: BTreeMap<&str, &review::ReviewFlowStep> = before
            .iter()
            .map(|step| (step.node_id.as_str(), step))
            .collect();
        let after_by: BTreeMap<&str, &review::ReviewFlowStep> = after
            .iter()
            .map(|step| (step.node_id.as_str(), step))
            .collect();
        if before_by.keys().ne(after_by.keys()) {
            return true;
        }
        // 结构变化只看节点身份/阶段是否变化；标题、说明、源码和风险标记
        // 属于代码或证据变化，不能把整个入口标成主流程结构变化。
        return before_by.iter().any(|(id, left)| {
            after_by
                .get(id)
                .is_some_and(|right| left.phase != right.phase || left.kind != right.kind)
        });
    }
    // 旧缓存没有 node_id 时只能按阶段序列判断；标题/说明/风险不参与结构判定。
    before
        .iter()
        .zip(after)
        .any(|(left, right)| left.phase != right.phase || left.kind != right.kind)
}

fn changed_tests(files: &[ReviewFile]) -> Vec<TurnTest> {
    files
        .iter()
        .filter(|file| {
            let path = file.path.as_str();
            path.ends_with(".java")
                && (path.contains("/src/test/")
                    || path.contains("/test/")
                    || path
                        .rsplit('/')
                        .next()
                        .is_some_and(|name| name.ends_with("Test.java")))
        })
        .map(|file| TurnTest {
            class: Path::new(&file.path)
                .file_stem()
                .and_then(|value| value.to_str())
                .unwrap_or_default()
                .to_string(),
            method: String::new(),
            file: file.path.clone(),
            line: 0,
            result: "not_run".to_string(),
            result_detail: "提交修改了测试文件；未执行测试，不能视为已验证。".to_string(),
            reason: "本次提交修改的测试文件".to_string(),
            ..TurnTest::default()
        })
        .collect()
}

fn build_risks(
    files: &[ReviewFile],
    entries: &[TurnEntrypoint],
    flows: &[ReviewFlow],
    tests: &[TurnTest],
    flow_changes: usize,
    unresolved: usize,
    impact_coverage: &str,
    impact_coverage_reasons: &[String],
) -> Vec<ReviewRisk> {
    let mut risks = Vec::new();
    let mut push = |level: &str, title: &str, detail: String| {
        risks.push(ReviewRisk {
            level: level.to_string(),
            title: title.to_string(),
            detail,
        });
    };
    if entries.is_empty() && !files.is_empty() {
        if impact_coverage == "complete" {
            push(
                "low",
                "未发现受影响 HTTP 入口",
                format!(
                    "本次提交修改了 {} 个文件，正向流程和反向调用可达性均未发现 HTTP 入口；这仍不等于运行时无影响，配置、跨仓库调用和外部依赖不在静态调用链内。",
                    files.len()
                ),
            );
        } else {
            push(
                "medium",
                "可能受影响但链路未解析",
                format!(
                    "本次提交修改了 {} 个文件，但调用链存在未解析边界（{}）；不能据此判定为 0 影响，请按文件 diff 和证据人工确认。",
                    files.len(),
                    impact_coverage_reasons
                        .first()
                        .cloned()
                        .unwrap_or_else(|| "接口/实现或变更符号未解析".to_string())
                ),
            );
        }
    }
    if files.iter().any(|file| {
        let path = file.path.to_ascii_lowercase();
        path.ends_with(".sql") || path.contains("/migration/") || path.contains("/db/migration/")
    }) {
        push(
            "high",
            "包含数据库/SQL 变更",
            "需要确认字段兼容、索引、回滚和上线顺序；静态流程图不能替代数据库变更评审。"
                .to_string(),
        );
    }
    if files.iter().any(|file| {
        let path = file.path.to_ascii_lowercase();
        path.ends_with(".yml")
            || path.ends_with(".yaml")
            || path.ends_with(".properties")
            || path.ends_with(".toml")
            || path.ends_with(".json")
    }) {
        push(
            "medium",
            "包含配置变更",
            "配置项可能影响启动、路由、超时或外部依赖；请确认各环境的值和默认行为。".to_string(),
        );
    }
    if files.iter().any(|file| file.change_kind == "deleted")
        || flows.iter().any(|flow| flow.steps.is_empty())
    {
        push(
            "high",
            "存在删除或入口移除",
            "被删除的文件/入口可能仍被调用方、配置或外部客户端使用；请检查引用和兼容性。"
                .to_string(),
        );
    }
    if flow_changes > 0 {
        push(
            "medium",
            "主流程结构发生变化",
            format!(
                "有 {flow_changes} 个入口的主流程步骤发生新增、删除或变化；请重点检查调用顺序、异常分支和数据读写。"
            ),
        );
    }
    if unresolved > 0 {
        push(
            "medium",
            "主流程存在未解析调用",
            format!("受影响主流程共有 {unresolved} 处未解析节点，实际影响范围可能更大。"),
        );
    }
    if files.iter().any(|file| file.binary) {
        push(
            "low",
            "包含二进制文件",
            "二进制文件的语义无法通过文本 diff 判断，需要人工确认。".to_string(),
        );
    }
    if !files.is_empty() && tests.is_empty() {
        push(
            "medium",
            "没有检测到相关测试",
            "只表示本次提交没有修改测试文件，不代表不需要回归；建议补充或执行相关测试。"
                .to_string(),
        );
    }
    if files.len() > 50 {
        push(
            "low",
            "改动范围较大",
            format!(
                "本次提交涉及 {} 个文件，建议拆分审阅或增加回归范围。",
                files.len()
            ),
        );
    }
    if risks.is_empty() {
        risks.push(ReviewRisk {
            level: "low".to_string(),
            title: "未发现明显静态风险".to_string(),
            detail: "提交 diff 和入口关联已生成；仍建议结合业务语义和测试人工确认。".to_string(),
        });
    }
    risks.truncate(8);
    risks
}

fn limited_text(bytes: &[u8]) -> String {
    if bytes.len() > MAX_TEXT_BYTES {
        return String::new();
    }
    String::from_utf8_lossy(bytes).to_string()
}

fn truncate_chars(text: &str, limit: usize) -> (String, bool) {
    if text.chars().count() <= limit {
        return (text.to_string(), false);
    }
    let truncated: String = text.chars().take(limit).collect();
    (truncated, true)
}

fn git_text(root: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .arg("--no-pager")
        .arg("-C")
        .arg(root)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .with_context(|| format!("无法运行 git {}", args.join(" ")))?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
        bail!(if detail.is_empty() {
            format!("git {} 失败", args.join(" "))
        } else {
            detail
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_end()
        .to_string())
}

fn git_bytes(root: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let output = Command::new("git")
        .arg("--no-pager")
        .arg("-C")
        .arg(root)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .with_context(|| format!("无法运行 git {}", args.join(" ")))?;
    if !output.status.success() {
        bail!("git {} 失败", args.join(" "));
    }
    Ok(output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_hex_commit() {
        assert!(resolve_commit(Path::new("."), "HEAD").is_err());
        assert!(resolve_commit(Path::new("."), "--help").is_err());
    }

    #[test]
    fn derives_module_and_language() {
        assert_eq!(module_for("server/src/main/java/A.java"), "server/src");
        assert_eq!(language_for("a/b/C.java"), "Java");
        assert_eq!(language_for("README"), "Other");
    }

    #[test]
    fn parses_hunks_and_zero_line_counts() {
        let diff =
            "@@ -1,2 +1,3 @@\n context\n@@ -9,0 +10,2 @@\n+added\n@@ -20 +22 @@\n-old\n+new\n";
        let hunks = parse_hunks(diff);
        assert_eq!(hunks.len(), 3);
        assert_eq!((hunks[0].old_start, hunks[0].old_end), (1, 2));
        assert_eq!((hunks[0].new_start, hunks[0].new_end), (1, 3));
        // 旧侧 0 行表示纯新增，不能把 old_end 算到 old_start + count - 1。
        assert_eq!((hunks[1].old_start, hunks[1].old_end), (9, 9));
        assert_eq!((hunks[1].new_start, hunks[1].new_end), (10, 11));
        assert_eq!((hunks[2].old_start, hunks[2].old_end), (20, 20));
        assert_eq!((hunks[2].new_start, hunks[2].new_end), (22, 22));
        assert_eq!(parse_range("7"), Some((7, 1)));
        assert_eq!(parse_range("7,4"), Some((7, 4)));
        assert_eq!(parse_range("bad"), None);
    }

    #[test]
    fn maps_config_keys_inside_hunk() {
        let text = "server:\n  port: 8080\napp.name=demo\n";
        let symbols = config_in_range(Some(text), "application.yml", 2, 3);
        let names = symbols
            .iter()
            .map(|symbol| symbol.name.as_str())
            .collect::<Vec<_>>();
        assert_eq!(names, vec!["port", "app.name"]);
        assert!(symbols.iter().all(|symbol| symbol.kind == "config"));
        // 非配置文件不能按配置键强行映射。
        assert!(config_in_range(Some(text), "A.java", 2, 3).is_empty());
    }

    #[test]
    fn maps_java_symbols_by_real_line_range() {
        let source = "package p;\npublic class A {\n  private int x;\n  public void one() {\n  }\n  public void two() {\n  }\n}\n";
        let project = JavaProject::from_sources(&[("src/A.java", source)]);
        let symbols = symbols_in_range(&project, "src/A.java", 4, 5);
        let names = symbols
            .iter()
            .map(|symbol| symbol.name.as_str())
            .collect::<Vec<_>>();
        assert!(names.contains(&"A#one"), "实际映射：{names:?}");
        assert!(
            !names.contains(&"A#two"),
            "不能把相邻方法算进 hunk：{names:?}"
        );
        let field = symbols_in_range(&project, "src/A.java", 3, 3);
        assert!(field.iter().any(|symbol| symbol.name == "A#x"));
    }

    #[test]
    fn separates_code_hits_from_structural_changes() {
        let file = ReviewFile {
            path: "src/A.java".to_string(),
            old_path: None,
            change_kind: "modified".to_string(),
            attribution: String::new(),
            preexisting: false,
            added: 1,
            deleted: 0,
            binary: false,
            truncated: false,
            module: String::new(),
            language: "Java".to_string(),
            symbols: Vec::new(),
            change_symbols: vec![ReviewChangeSymbol {
                name: "A#run".to_string(),
                kind: "method".to_string(),
                change: "changed".to_string(),
                file: "src/A.java".to_string(),
                line: 12,
                start_line: 12,
                end_line: 14,
                old_line: None,
                evidence: "src/A.java:12 · A#run".to_string(),
            }],
            unresolved_ranges: Vec::new(),
        };
        let node = |id: &str, title: &str| ReviewGraphNode {
            id: id.to_string(),
            kind: "method".to_string(),
            title: title.to_string(),
            file: "src/A.java".to_string(),
            line: 12,
            evidence: "src/A.java:12 · A#run".to_string(),
            ..Default::default()
        };
        let before = ReviewGraph {
            nodes: vec![node("run", "A.run"), node("old", "A.old")],
            edges: vec![ReviewGraphEdge {
                id: "old-edge".to_string(),
                from: "run".to_string(),
                to: "old".to_string(),
                title: "方法调用".to_string(),
                ..Default::default()
            }],
            truncated: false,
            ..Default::default()
        };
        let after = ReviewGraph {
            nodes: vec![node("run", "A.run"), node("new", "A.new")],
            edges: vec![ReviewGraphEdge {
                id: "new-edge".to_string(),
                from: "run".to_string(),
                to: "new".to_string(),
                title: "方法调用".to_string(),
                ..Default::default()
            }],
            truncated: false,
            ..Default::default()
        };
        let merged = merge_flow_graph(Some(&before), &after, &[file]);
        let status = |id: &str| {
            merged
                .nodes
                .iter()
                .find(|node| node.id == id)
                .map(|node| node.status.as_str())
        };
        // `run` 仍在同一位置且节点类型未变，只是命中源码：结构不变。
        assert_eq!(status("run"), Some("unchanged"));
        let run = merged.nodes.iter().find(|node| node.id == "run").unwrap();
        assert!(
            !run.code_changed,
            "符号范围命中只说明变更位置，不能冒充代码内容变化"
        );
        assert!(
            !run.evidence_changed,
            "源码命中但位置未变，不应伪造位置更新"
        );
        assert_eq!(status("new"), Some("added"));
        assert_eq!(status("old"), Some("removed"));
        assert_eq!(
            merged
                .edges
                .iter()
                .find(|edge| edge.id == "new-edge")
                .map(|edge| edge.status.as_str()),
            Some("added")
        );
        assert_eq!(
            merged
                .edges
                .iter()
                .find(|edge| edge.id == "old-edge")
                .map(|edge| edge.status.as_str()),
            Some("removed")
        );
    }

    #[test]
    fn compares_flow_steps() {
        let step = review::ReviewFlowStep {
            phase: "entry".to_string(),
            title: "Controller".to_string(),
            detail: "GET /a".to_string(),
            ..Default::default()
        };
        assert!(!flow_steps_changed(&[step.clone()], &[step.clone()]));
        let mut changed = step.clone();
        changed.detail = "GET /b".to_string();
        // 方法说明变化是代码/证据变化，不是流程结构变化。
        assert!(!flow_steps_changed(&[step.clone()], &[changed]));
        let structurally_changed = review::ReviewFlowStep {
            phase: "process".to_string(),
            ..step.clone()
        };
        assert!(flow_steps_changed(&[step], &[structurally_changed]));
    }

    #[test]
    fn string_literal_changes_do_not_change_flow_structure() {
        let before = ReviewGraph {
            nodes: vec![ReviewGraphNode {
                id: "db".to_string(),
                kind: "db".to_string(),
                title: "写入 demo".to_string(),
                detail: "insert into demo(value) values ('API策略')".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let after = ReviewGraph {
            nodes: vec![ReviewGraphNode {
                detail: "insert into demo(value) values ('新策略')".to_string(),
                ..before.nodes[0].clone()
            }],
            ..Default::default()
        };
        assert!(!chart_structurally_changed(&before, &after));
    }

    #[test]
    fn condition_variable_changes_are_structural_but_literal_changes_are_not() {
        let before = ReviewGraph {
            nodes: vec![ReviewGraphNode {
                id: "decision".to_string(),
                kind: "decision".to_string(),
                title: "tenantId == \"API策略\"".to_string(),
                detail: "条件判断 · tenantId".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let literal_changed = ReviewGraph {
            nodes: vec![ReviewGraphNode {
                title: "tenantId == \"新策略\"".to_string(),
                ..before.nodes[0].clone()
            }],
            ..Default::default()
        };
        assert!(!chart_structurally_changed(&before, &literal_changed));
        let variable_changed = ReviewGraph {
            nodes: vec![ReviewGraphNode {
                title: "statId == \"API策略\"".to_string(),
                ..before.nodes[0].clone()
            }],
            ..Default::default()
        };
        assert!(chart_structurally_changed(&before, &variable_changed));
    }

    #[test]
    fn duplicate_edge_ids_do_not_fake_structure_change() {
        let edge = ReviewGraphEdge {
            id: "edge".to_string(),
            from: "a".to_string(),
            to: "b".to_string(),
            kind: "sequence".to_string(),
            title: String::new(),
            evidence: "old".to_string(),
            ..Default::default()
        };
        let before = ReviewGraph {
            edges: vec![edge.clone(), edge.clone()],
            ..Default::default()
        };
        let after = ReviewGraph {
            edges: vec![
                ReviewGraphEdge {
                    evidence: "new".to_string(),
                    ..edge.clone()
                },
                edge,
            ],
            ..Default::default()
        };
        assert!(!chart_structurally_changed(&before, &after));
    }

    #[test]
    fn edge_literal_changes_are_not_structural() {
        let before = ReviewGraph {
            edges: vec![ReviewGraphEdge {
                id: "edge".to_string(),
                kind: "exception".to_string(),
                title: "抛出 \"API策略\"".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let after = ReviewGraph {
            edges: vec![ReviewGraphEdge {
                title: "抛出 \"新策略\"".to_string(),
                ..before.edges[0].clone()
            }],
            ..Default::default()
        };
        assert!(!chart_structurally_changed(&before, &after));
    }

    #[test]
    fn compares_flow_steps_by_stable_node_id() {
        let first = review::ReviewFlowStep {
            phase: "method".to_string(),
            title: "校验".to_string(),
            detail: "A#check".to_string(),
            node_id: "method:a".to_string(),
            ..Default::default()
        };
        let second = review::ReviewFlowStep {
            phase: "method".to_string(),
            title: "提交".to_string(),
            detail: "A#submit".to_string(),
            node_id: "method:b".to_string(),
            ..Default::default()
        };
        // 顺序变化不应被误报为步骤变化；同 node_id 的身份保持稳定。
        assert!(!flow_steps_changed(
            &[first.clone(), second.clone()],
            &[second.clone(), first.clone()]
        ));
        let mut changed = second.clone();
        changed.title = "提交答案".to_string();
        // 业务标题变化只是代码/展示变化，不能改变入口结构结论。
        assert!(!flow_steps_changed(
            &[first.clone(), second.clone()],
            &[first.clone(), changed]
        ));
        let mut kind_changed = second.clone();
        kind_changed.kind = "agent".to_string();
        assert!(flow_steps_changed(
            &[first, second.clone()],
            &[second, kind_changed]
        ));
    }
}
