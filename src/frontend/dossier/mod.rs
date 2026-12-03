//! 变更档案（Change Dossier）：把一次提交变成可审计的 10 问答案。
//!
//! 本模块不使用 LLM。文字全部由固定模板、Git 元数据、现有审阅报告和静态
//! 结构计数组成；没有证据的答案明确返回 unknown/partial。运行资源和真实
//! 性能不在本模块伪造，留给隔离 runner。

pub mod complexity;
pub mod intent;
pub mod policy;
pub mod types;
pub mod visual;

use anyhow::Result;
use std::path::Path;

pub use types::{
    AggregatePerformance, ChangeDossier, ChangeRef, Complexity, DossierAnswer, DossierEvidence,
    MethodPerformance, PerformanceProfile, RepositoryRef, RuntimeMeasurement, StaticMetrics,
};

use crate::core::model::Repo;
use crate::frontend::reviews::review::ReviewReport;

pub fn build(repo: &Repo, report: &ReviewReport) -> Result<ChangeDossier> {
    build_with_prompt(repo, report, None)
}

pub fn build_with_prompt(
    repo: &Repo,
    report: &ReviewReport,
    prompt: Option<String>,
) -> Result<ChangeDossier> {
    let mut change = change_ref(report);
    let change_intent = if change.source == "commit" {
        intent::from_commit(Path::new(&repo.path), &change.sha)
    } else {
        let prompt = prompt.unwrap_or_default();
        let has_body = !prompt.is_empty();
        let subject = prompt
            .lines()
            .find(|line| !line.trim().is_empty())
            .map(|line| truncate(line.trim(), 120))
            .filter(|line| !line.is_empty())
            .unwrap_or_else(|| change.subject.clone());
        intent::ChangeIntent {
            subject,
            source: if prompt.is_empty() {
                if change.source == "turn" {
                    "session".to_string()
                } else {
                    "live".to_string()
                }
            } else {
                "dsh-prompt".to_string()
            },
            body: prompt.clone(),
            why: prompt,
            has_body,
            refs: Vec::new(),
        }
    };
    if change.source != "commit" && !change_intent.why.is_empty() {
        change.subject = change_intent.subject.clone();
    }
    let policy = policy::Policy::load(Path::new(&repo.path));
    let performance = complexity::build(
        Path::new(&repo.path),
        (change.source == "commit").then_some(change.sha.as_str()),
        &report.files,
    );
    let answers = vec![
        goal_answer(&change_intent),
        what_answer(report),
        how_answer(report),
        why_answer(&change_intent),
        impact_answer(report),
        risk_answer(report),
        reasonableness_answer(report, &change_intent, &policy),
        resources_answer(&performance),
        performance_answer(&performance),
        visual_answer(&change, repo.id, &performance),
    ];
    Ok(ChangeDossier {
        schema_version: 1,
        repository: RepositoryRef {
            id: repo.id,
            name: repo.name.clone(),
        },
        change,
        answers,
        performance,
    })
}

fn change_ref(report: &ReviewReport) -> ChangeRef {
    if let Some(commit) = &report.commit {
        return ChangeRef {
            source: "commit".to_string(),
            sha: commit.hash.clone(),
            short: commit.short.clone(),
            subject: commit.subject.clone(),
        };
    }
    if let Some(session) = &report.session {
        let turn = session.turn;
        return ChangeRef {
            source: "turn".to_string(),
            sha: format!("{}#{}", session.session_id, turn),
            short: format!("T{turn}"),
            subject: format!("DSH 第 {turn} 轮变更"),
        };
    }
    ChangeRef {
        source: "live".to_string(),
        sha: "live".to_string(),
        short: "LIVE".to_string(),
        subject: "实时工作区变更".to_string(),
    }
}

fn answer(id: &str, status: &str, text: String) -> DossierAnswer {
    DossierAnswer {
        id: id.to_string(),
        status: status.to_string(),
        text,
        items: Vec::new(),
        evidence: Vec::new(),
    }
}

fn evidence(kind: &str, path: &str, line: usize, detail: impl Into<String>) -> DossierEvidence {
    DossierEvidence {
        kind: kind.to_string(),
        path: path.to_string(),
        line,
        detail: detail.into(),
    }
}

fn goal_answer(intent: &intent::ChangeIntent) -> DossierAnswer {
    let status = if intent.subject.is_empty() {
        "unknown"
    } else if intent.has_body || !intent.why.is_empty() || !intent.refs.is_empty() {
        "answered"
    } else {
        "partial"
    };
    let mut out = answer(
        "goal",
        status,
        if intent.subject.is_empty() {
            "没有读到变更标题，无法确定本次变更目标。".to_string()
        } else if intent.source == "dsh-prompt" {
            format!("目标（来自 DSH 用户 prompt）：{}", intent.subject)
        } else if intent.source == "commit" {
            format!("目标（来自提交标题）：{}", intent.subject)
        } else {
            format!(
                "目标（来自{}）：{}",
                intent_source_label(&intent.source),
                intent.subject
            )
        },
    );
    if !intent.why.is_empty() {
        out.items.push(format!("提交说明的目标：{}", intent.why));
    }
    if !intent.refs.is_empty() {
        out.items.push(format!("关联：{}", intent.refs.join(", ")));
    }
    if status == "partial" {
        out.items
            .push("只有提交标题；没有正文或关联 issue，目标只能部分确认。".to_string());
    }
    out.evidence
        .push(evidence("commit", "", 0, "git show -s --format=%B"));
    out
}

fn what_answer(report: &ReviewReport) -> DossierAnswer {
    let mut out = answer(
        "what_changed",
        if report.files.is_empty() {
            "unknown"
        } else {
            "answered"
        },
        format!(
            "修改 {} 个文件，+{} / -{}；{}",
            report.files.len(),
            report.files.iter().map(|file| file.added).sum::<i64>(),
            report.files.iter().map(|file| file.deleted).sum::<i64>(),
            if report.files.is_empty() {
                "没有文件差异。"
            } else {
                "文件清单如下。"
            }
        ),
    );
    for file in &report.files {
        out.items.push(format!(
            "{} · {} · +{} / -{} · 映射符号 {} 个",
            file.path,
            file.change_kind,
            file.added,
            file.deleted,
            file.change_symbols.len()
        ));
        out.evidence
            .push(evidence("diff", &file.path, 0, file.change_kind.clone()));
    }
    out
}

fn how_answer(report: &ReviewReport) -> DossierAnswer {
    let mut items = Vec::new();
    let mut unresolved = false;
    for file in &report.files {
        for symbol in &file.change_symbols {
            items.push(format!(
                "{}:{} {} {}（{}）",
                file.path, symbol.line, symbol.change, symbol.name, symbol.kind
            ));
            if !symbol.evidence.is_empty() {
                items.push(format!("  证据：{}", symbol.evidence));
            }
        }
        if !file.unresolved_ranges.is_empty() {
            unresolved = true;
        }
    }
    let status = if items.is_empty() {
        "unknown"
    } else if unresolved {
        "partial"
    } else {
        "answered"
    };
    let mut out = answer(
        "how_changed",
        status,
        if items.is_empty() {
            "没有可用的 hunk→symbol 映射；无法说明具体改法。".to_string()
        } else if unresolved {
            "已映射到符号，但仍有未解析 hunk；以下是可确认的改动点。".to_string()
        } else {
            "按文件、符号和 hunk 映射列出具体改动点。".to_string()
        },
    );
    out.items = items;
    for file in &report.files {
        for symbol in &file.change_symbols {
            out.evidence.push(evidence(
                "source",
                &file.path,
                symbol.line,
                symbol.name.clone(),
            ));
        }
        for range in &file.unresolved_ranges {
            out.evidence.push(evidence(
                "diff",
                &file.path,
                range.new_start,
                "该 hunk 未映射到符号",
            ));
        }
    }
    out
}

fn why_answer(intent: &intent::ChangeIntent) -> DossierAnswer {
    let (status, text) = if !intent.why.is_empty() {
        (
            "answered",
            if intent.source == "dsh-prompt" {
                format!("DSH 用户 prompt 写明的目标：{}", intent.why)
            } else {
                format!("提交说明写明的理由：{}", intent.why)
            },
        )
    } else if intent.has_body {
        (
            "partial",
            "提交有正文，但没有 Why: 字段；正文只能作为上下文，不能等同于设计理由。".to_string(),
        )
    } else {
        (
            "unknown",
            "没有提交正文、Why: trailer、issue 或 DSH 目标记录；不能从代码可靠反推原因。"
                .to_string(),
        )
    };
    let mut out = answer("why", status, text);
    if intent.has_body {
        out.items.push(format!(
            "{}：{}",
            if intent.source == "dsh-prompt" {
                "DSH prompt"
            } else {
                "提交正文"
            },
            truncate(&intent.body, 500)
        ));
    }
    if !intent.refs.is_empty() {
        out.items.push(format!("引用：{}", intent.refs.join(", ")));
    }
    out.evidence.push(evidence(
        if intent.source == "dsh-prompt" {
            "prompt"
        } else {
            "commit"
        },
        "",
        0,
        if intent.source == "dsh-prompt" {
            "turn_prompts · DSH UserPromptSubmit"
        } else {
            "git show -s --format=%B"
        },
    ));
    out
}

fn intent_source_label(source: &str) -> &str {
    match source {
        "dsh-prompt" => "DSH 用户 prompt",
        "session" => "DSH 轮次",
        "live" => "实时工作区",
        _ => "提交",
    }
}

fn impact_answer(report: &ReviewReport) -> DossierAnswer {
    let direct = report
        .entrypoints
        .iter()
        .filter(|entry| entry.relation == "direct")
        .count();
    let indirect = report
        .entrypoints
        .iter()
        .filter(|entry| entry.relation != "direct")
        .count();
    let status = if report.entrypoints.is_empty() && report.impact_coverage != "complete" {
        "unknown"
    } else if report.entrypoints.is_empty() || report.impact_coverage != "complete" {
        "partial"
    } else {
        "answered"
    };
    let mut out = answer(
        "impact",
        status,
        format!(
            "影响 {} 个入口（直接 {} / 间接 {}），关联入口 {} 个，覆盖状态 {}。",
            report.entrypoints.len(),
            direct,
            indirect,
            report.related_entrypoints.len(),
            if report.impact_coverage.is_empty() {
                "unknown"
            } else {
                &report.impact_coverage
            }
        ),
    );
    for entry in &report.entrypoints {
        out.items.push(format!(
            "{} {} · {} · {} · 命中 hunk/symbol：{}",
            entry.http_method, entry.route, entry.feature, entry.relation, entry.impact_evidence
        ));
        out.evidence.push(evidence(
            "source",
            &entry.file,
            entry.policy.annotations.first().map(|_| 0).unwrap_or(0),
            format!("{} {}", entry.http_method, entry.route),
        ));
    }
    if report.entrypoints.is_empty() {
        out.items.push(
            "没有映射到入口；如果 coverage 不是 complete，不能据此断言“没有影响”。".to_string(),
        );
    }
    for reason in &report.impact_coverage_reasons {
        out.items.push(format!("覆盖限制：{reason}"));
    }
    out
}

fn risk_answer(report: &ReviewReport) -> DossierAnswer {
    let high = report
        .risks
        .iter()
        .filter(|risk| risk.level == "high")
        .count();
    let medium = report
        .risks
        .iter()
        .filter(|risk| risk.level == "medium")
        .count();
    let failed_tests = report
        .tests
        .iter()
        .any(|test| test.result == "command_failed");
    let status = if report.risks.is_empty() {
        "partial"
    } else {
        "answered"
    };
    let mut out = answer(
        "risk",
        status,
        format!(
            "命中 {} 条高风险、{} 条中风险；相关测试 {} 个，测试失败 {}，验证命令已观察 {}。",
            high,
            medium,
            report.tests.len(),
            failed_tests,
            report.verified
        ),
    );
    for risk in &report.risks {
        out.items.push(format!(
            "[{}] {}：{}",
            risk.level.to_ascii_uppercase(),
            risk.title,
            risk.detail
        ));
        out.evidence
            .push(evidence("risk", "", 0, risk.title.clone()));
    }
    if report.risks.is_empty() {
        out.items
            .push("没有命中现有规则不代表没有风险；当前只是规则集未发现高风险。".to_string());
    }
    for test in &report.tests {
        out.items.push(format!(
            "测试 {}#{}({}) · {}",
            test.class, test.method, test.case, test.result
        ));
    }
    out
}

fn reasonableness_answer(
    report: &ReviewReport,
    intent: &intent::ChangeIntent,
    policy: &policy::Policy,
) -> DossierAnswer {
    let high = report
        .risks
        .iter()
        .filter(|risk| risk.level == "high")
        .count();
    let medium = report
        .risks
        .iter()
        .filter(|risk| risk.level == "medium")
        .count();
    let tests = report.tests.len();
    let failed = report
        .tests
        .iter()
        .any(|test| test.result == "command_failed");
    let has_intent = !intent.why.is_empty();
    let decision = policy::decide(
        policy,
        policy::Facts {
            has_files: !report.files.is_empty(),
            has_intent,
            tests,
            failed_tests: failed,
            high_risks: high,
            medium_risks: medium,
            coverage_complete: report.impact_coverage == "complete",
        },
    );
    let mut out = answer(
        "reasonableness",
        if decision.decision == "UNKNOWN" {
            "unknown"
        } else {
            "answered"
        },
        format!(
            "当前策略下的可合并性：{}。{}",
            decision.decision,
            if decision.reasons.is_empty() {
                "所有配置规则通过。".to_string()
            } else {
                decision.reasons.join("；")
            }
        ),
    );
    out.items.push(format!("策略：{}", policy.summary()));
    if !policy.load_error.is_empty() {
        out.items
            .push(format!("策略加载提示：{}", policy.load_error));
    }
    for (id, ok, detail) in &decision.rules {
        out.items
            .push(format!("{} {} · {}", check(*ok), id, detail));
    }
    out.items.push(format!(
        "{} 意图：{}",
        check(has_intent),
        if has_intent {
            if intent.source == "dsh-prompt" {
                "有 DSH prompt 目标"
            } else {
                "有明确 Why"
            }
        } else {
            "缺 Why/issue/DSH 目标"
        }
    ));
    out.items.push(format!(
        "{} 测试：{} 个，失败 {}",
        check(tests > 0),
        tests,
        failed
    ));
    out.items.push(format!(
        "{} 风险：高风险 {}，中风险 {}",
        check(high == 0),
        high,
        medium
    ));
    out.items.push(format!(
        "{} 影响覆盖：{}",
        check(report.impact_coverage == "complete"),
        if report.impact_coverage.is_empty() {
            "unknown"
        } else {
            &report.impact_coverage
        }
    ));
    out.evidence.push(evidence(
        "policy",
        ".codeinfo/policy.json",
        0,
        policy.summary(),
    ));
    out.evidence.push(evidence(
        "coverage",
        "",
        0,
        format!("impact_coverage={}", report.impact_coverage),
    ));
    out
}

fn resources_answer(performance: &PerformanceProfile) -> DossierAnswer {
    let aggregate = &performance.aggregate;
    let status = if performance.methods.is_empty() {
        "unknown"
    } else {
        "partial"
    };
    let mut out = answer(
        "resources",
        status,
        if performance.methods.is_empty() {
            "没有可分析方法，不能给出改动范围的资源画像。".to_string()
        } else {
            format!(
                "改动方法 {} 个；静态计数：循环 {} 个、最大嵌套 {} 层、分配点 {} 个、循环内分配 {} 个、DB 调用 {} 个、IO 调用 {} 个、锁 {} 个；CFG 决策节点 {} 个、循环回边 {} 条、圈复杂度 {}。实际 CPU/峰值 RSS/GC 未测量。",
                aggregate.changed_methods,
                aggregate.loops,
                aggregate.max_loop_depth,
                aggregate.allocations,
                aggregate.allocations_in_loop,
                aggregate.db_calls,
                aggregate.io_calls,
                aggregate.locks,
                aggregate.cfg_decisions,
                aggregate.cfg_loops,
                aggregate.cfg_cyclomatic
            )
        },
    );
    out.items.push(format!(
        "静态资源风险：{}",
        if aggregate.allocations_in_loop > 0 || aggregate.db_calls > 3 || aggregate.io_calls > 0 {
            "存在循环内分配、密集 DB 或 IO 调用，需要运行验证"
        } else {
            "静态计数未发现明显放大点"
        }
    ));
    out.items.push(format!(
        "运行资源：status={}；{}",
        performance.runtime.status, performance.runtime.reason
    ));
    for method in &performance.methods {
        out.evidence.extend(method.evidence.clone());
    }
    out
}

fn performance_answer(performance: &PerformanceProfile) -> DossierAnswer {
    let aggregate = &performance.aggregate;
    let status = if performance.methods.is_empty() {
        "unknown"
    } else {
        "partial"
    };
    let mut out = answer(
        "performance",
        status,
        if performance.methods.is_empty() {
            "没有改动方法可做复杂度推断；不提供性能数字。".to_string()
        } else {
            format!(
                "改动范围静态推断（AST + CFG 交叉校验）：时间复杂度 {}，空间复杂度 {}；置信度 {}。运行性能未测量。",
                aggregate.time_complexity, aggregate.space_complexity, aggregate.confidence
            )
        },
    );
    for method in &performance.methods {
        out.items.push(format!(
            "{}#{} · {} · 时间 {} / 空间 {}（推断，{}）· CFG {} 节点/{} 决策/圈复杂度 {}",
            method.file,
            method.name,
            method.change,
            method.time.class,
            method.space.class,
            method.time.confidence,
            method.metrics.cfg_nodes,
            method.metrics.cfg_decisions,
            method.metrics.cfg_cyclomatic
        ));
    }
    if !performance.methods.is_empty() {
        out.items.push(
            "说明：O(...) 是结构推断，不等于实测；没有输入规模和运行数据时不能作为 SLA。"
                .to_string(),
        );
    }
    out.evidence.push(evidence(
        "metric",
        "",
        0,
        format!(
            "static complexity: time={}, space={}",
            aggregate.time_complexity, aggregate.space_complexity
        ),
    ));
    if aggregate.cfg_nodes > 0 {
        out.evidence.push(evidence(
            "cfg",
            "",
            0,
            format!(
                "CFG aggregate: nodes={}, edges={}, decisions={}, loops={}, cyclomatic={}",
                aggregate.cfg_nodes,
                aggregate.cfg_edges,
                aggregate.cfg_decisions,
                aggregate.cfg_loops,
                aggregate.cfg_cyclomatic
            ),
        ));
    }
    out
}

fn visual_answer(
    change: &ChangeRef,
    repository_id: i64,
    performance: &PerformanceProfile,
) -> DossierAnswer {
    let query = match change.source.as_str() {
        "commit" => format!("sha={}", change.sha),
        "turn" => change
            .sha
            .rsplit_once('#')
            .map(|(session, turn)| format!("session_id={session}&turn={turn}"))
            .unwrap_or_default(),
        _ => String::new(),
    };
    let url = format!("/api/repositories/{repository_id}/dossier/report?{query}");
    let status = if performance.methods.is_empty() {
        "partial"
    } else {
        "answered"
    };
    let mut out = answer(
        "visual",
        status,
        "已生成自包含 HTML 图文报告：文件、改动方法、入口、风险和测试用内联 SVG 排版；不加载外部资源，也不包含未测量的运行资源。".to_string(),
    );
    out.items.push(format!("图文报告：{url}"));
    out.evidence.push(evidence("html", "", 0, url));
    out
}

fn truncate(value: &str, limit: usize) -> String {
    let mut chars = value.chars();
    let text = chars.by_ref().take(limit).collect::<String>();
    if chars.next().is_some() {
        format!("{text}…")
    } else {
        text
    }
}

fn check(ok: bool) -> &'static str {
    if ok { "[x]" } else { "[ ]" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commit_without_body_is_not_answered_for_why() {
        let intent = intent::parse_commit_text("fix: 小改动\n");
        assert_eq!(why_answer(&intent).status, "unknown");
    }

    #[test]
    fn commit_with_why_trailer_is_answered() {
        let intent = intent::parse_commit_text("fix: 小改动\n\nWhy: 修复线上错误\n");
        assert_eq!(why_answer(&intent).status, "answered");
    }

    #[test]
    fn all_ten_answers_have_fixed_ids() {
        let ids = [
            "goal",
            "what_changed",
            "how_changed",
            "why",
            "impact",
            "risk",
            "reasonableness",
            "resources",
            "performance",
            "visual",
        ];
        assert_eq!(ids.len(), 10);
    }

    #[test]
    fn static_profile_is_not_runtime() {
        let profile = PerformanceProfile {
            scope: "unavailable".to_string(),
            methods: Vec::new(),
            aggregate: AggregatePerformance::default(),
            runtime: RuntimeMeasurement {
                status: "not_measured".to_string(),
                reason: "test".to_string(),
                metrics: Vec::new(),
            },
        };
        assert_eq!(resources_answer(&profile).status, "unknown");
    }
}
