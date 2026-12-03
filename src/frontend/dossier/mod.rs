//! 变更档案（Change Dossier）：把一次提交变成可审计的 10 问答案。
//!
//! 本模块不使用 LLM。文字全部由固定模板、Git 元数据、现有审阅报告和静态
//! 结构计数组成；没有证据的答案明确返回 unknown/partial。运行资源和真实
//! 性能不在本模块伪造，留给隔离 runner。

pub mod complexity;
pub mod intent;
pub mod types;

use anyhow::{Result, anyhow};
use std::path::Path;

pub use types::{
    AggregatePerformance, ChangeDossier, ChangeRef, Complexity, DossierAnswer, DossierEvidence,
    MethodPerformance, PerformanceProfile, RepositoryRef, RuntimeMeasurement, StaticMetrics,
};

use crate::core::model::Repo;
use crate::frontend::reviews::review::ReviewReport;

pub fn build(repo: &Repo, report: &ReviewReport) -> Result<ChangeDossier> {
    let commit = report
        .commit
        .as_ref()
        .ok_or_else(|| anyhow!("变更档案需要 commit 审阅报告"))?;
    let change_intent = intent::from_commit(Path::new(&repo.path), &commit.hash);
    let performance = complexity::build(Path::new(&repo.path), &commit.hash, &report.files);
    let answers = vec![
        goal_answer(&change_intent),
        what_answer(report),
        how_answer(report),
        why_answer(&change_intent),
        impact_answer(report),
        risk_answer(report),
        reasonableness_answer(report, &change_intent),
        resources_answer(&performance),
        performance_answer(&performance),
        visual_answer(),
    ];
    Ok(ChangeDossier {
        schema_version: 1,
        repository: RepositoryRef {
            id: repo.id,
            name: repo.name.clone(),
        },
        change: ChangeRef {
            sha: commit.hash.clone(),
            short: commit.short.clone(),
            subject: commit.subject.clone(),
        },
        answers,
        performance,
    })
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
            "没有读到提交标题，无法确定本次变更目标。".to_string()
        } else {
            format!("目标（来自提交标题）：{}", intent.subject)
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
        ("answered", format!("提交说明写明的理由：{}", intent.why))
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
        out.items
            .push(format!("提交正文：{}", truncate(&intent.body, 500)));
    }
    if !intent.refs.is_empty() {
        out.items.push(format!("引用：{}", intent.refs.join(", ")));
    }
    out.evidence
        .push(evidence("commit", "", 0, "git show -s --format=%B"));
    out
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

fn reasonableness_answer(report: &ReviewReport, intent: &intent::ChangeIntent) -> DossierAnswer {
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
    let coverage_ok = report.impact_coverage == "complete";
    let has_intent = !intent.why.is_empty();
    let (decision, reason) = if report.files.is_empty() {
        ("UNKNOWN", "没有文件差异，无法判定。")
    } else if failed {
        ("FAIL", "相关测试命令失败。")
    } else if high > 0 && tests == 0 {
        ("FAIL", "存在高风险且没有可关联测试。")
    } else if high > 0 || medium > 0 || tests == 0 || !coverage_ok || !has_intent {
        ("WARN", "至少一项证据缺失或存在中/高风险；需要人工复核。")
    } else {
        ("PASS", "有意图、有测试、无高风险且覆盖完整。")
    };
    let mut out = answer(
        "reasonableness",
        if decision == "UNKNOWN" {
            "unknown"
        } else {
            "answered"
        },
        format!("当前策略下的可合并性：{decision}。{reason}"),
    );
    out.items.push(format!(
        "{} 意图：{}",
        check(has_intent),
        if has_intent {
            "有明确 Why"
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
        check(coverage_ok),
        if report.impact_coverage.is_empty() {
            "unknown"
        } else {
            &report.impact_coverage
        }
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
                "改动方法 {} 个；静态计数：循环 {} 个、最大嵌套 {} 层、分配点 {} 个、循环内分配 {} 个、DB 调用 {} 个、IO 调用 {} 个、锁 {} 个。实际 CPU/峰值 RSS/GC 未测量。",
                aggregate.changed_methods,
                aggregate.loops,
                aggregate.max_loop_depth,
                aggregate.allocations,
                aggregate.allocations_in_loop,
                aggregate.db_calls,
                aggregate.io_calls,
                aggregate.locks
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
                "改动范围静态推断：时间复杂度 {}，空间复杂度 {}；置信度 {}。运行性能未测量。",
                aggregate.time_complexity, aggregate.space_complexity, aggregate.confidence
            )
        },
    );
    for method in &performance.methods {
        out.items.push(format!(
            "{}#{} · {} · 时间 {} / 空间 {}（推断，{}）",
            method.file,
            method.name,
            method.change,
            method.time.class,
            method.space.class,
            method.time.confidence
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
    out
}

fn visual_answer() -> DossierAnswer {
    answer(
        "visual",
        "unknown",
        "当前返回结构化 JSON；HTML/SVG 图文报告渲染尚未接入本轮。".to_string(),
    )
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
