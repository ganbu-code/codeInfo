//! 变更合理性策略。
//!
//! 默认规则保持保守；仓库可以用 `.codeinfo/policy.json` 覆盖阈值。策略只
//! 决定 PASS/WARN/FAIL/UNKNOWN，不替人写理由，也不把“没有测试”说成“测试通过”。

use serde::Deserialize;
use std::path::Path;

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
struct PolicyRules {
    require_intent: bool,
    require_tests: bool,
    require_complete_coverage: bool,
    fail_on_missing_evidence: bool,
    fail_on_test_failure: bool,
    max_high_risks: usize,
    max_medium_risks: usize,
}

impl Default for PolicyRules {
    fn default() -> Self {
        Self {
            require_intent: true,
            require_tests: true,
            require_complete_coverage: true,
            fail_on_missing_evidence: false,
            fail_on_test_failure: true,
            max_high_risks: 0,
            max_medium_risks: usize::MAX,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
struct PolicyFile {
    version: u32,
    rules: PolicyRules,
}

#[derive(Debug, Clone)]
pub struct Policy {
    pub source: String,
    pub version: u32,
    rules: PolicyRules,
    pub load_error: String,
}

impl Policy {
    pub fn load(root: &Path) -> Self {
        let path = root.join(".codeinfo/policy.json");
        let raw = match std::fs::read_to_string(&path) {
            Ok(raw) => raw,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Self {
                    source: "default".to_string(),
                    version: 1,
                    rules: PolicyRules::default(),
                    load_error: String::new(),
                };
            }
            Err(error) => {
                return Self {
                    source: "default".to_string(),
                    version: 1,
                    rules: PolicyRules::default(),
                    load_error: format!("读取 {} 失败：{error}", path.display()),
                };
            }
        };
        match serde_json::from_str::<PolicyFile>(&raw) {
            Ok(file) => Self {
                source: ".codeinfo/policy.json".to_string(),
                version: file.version.max(1),
                rules: file.rules,
                load_error: String::new(),
            },
            Err(error) => Self {
                source: "default".to_string(),
                version: 1,
                rules: PolicyRules::default(),
                load_error: format!("解析 {} 失败，已退回默认策略：{error}", path.display()),
            },
        }
    }

    pub fn summary(&self) -> String {
        format!(
            "{} v{} · intent={} · tests={} · coverage={} · high≤{} · medium≤{}",
            self.source,
            self.version,
            self.rules.require_intent,
            self.rules.require_tests,
            self.rules.require_complete_coverage,
            self.rules.max_high_risks,
            if self.rules.max_medium_risks == usize::MAX {
                "∞".to_string()
            } else {
                self.rules.max_medium_risks.to_string()
            }
        )
    }
}

#[derive(Debug, Clone)]
pub struct Decision {
    pub decision: &'static str,
    pub reasons: Vec<String>,
    pub rules: Vec<(String, bool, String)>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Facts {
    pub has_files: bool,
    pub has_intent: bool,
    pub tests: usize,
    pub failed_tests: bool,
    pub high_risks: usize,
    pub medium_risks: usize,
    pub coverage_complete: bool,
}

pub fn decide(policy: &Policy, facts: Facts) -> Decision {
    if !facts.has_files {
        return Decision {
            decision: "UNKNOWN",
            reasons: vec!["没有文件差异，无法判定。".to_string()],
            rules: Vec::new(),
        };
    }
    let rules = &policy.rules;
    let mut checks = Vec::<(String, bool, String)>::new();
    checks.push((
        "intent.required".to_string(),
        !rules.require_intent || facts.has_intent,
        if facts.has_intent {
            "有明确目标".to_string()
        } else {
            "缺 Why/issue/DSH 目标".to_string()
        },
    ));
    checks.push((
        "tests.required".to_string(),
        !rules.require_tests || facts.tests > 0,
        format!("关联测试 {} 个，失败 {}", facts.tests, facts.failed_tests),
    ));
    checks.push((
        "tests.failure".to_string(),
        !rules.fail_on_test_failure || !facts.failed_tests,
        if facts.failed_tests {
            "测试命令失败"
        } else {
            "没有测试失败"
        }
        .to_string(),
    ));
    checks.push((
        "coverage.complete".to_string(),
        !rules.require_complete_coverage || facts.coverage_complete,
        if facts.coverage_complete {
            "影响覆盖完整"
        } else {
            "影响覆盖不完整"
        }
        .to_string(),
    ));
    checks.push((
        "risk.high.max".to_string(),
        facts.high_risks <= rules.max_high_risks,
        format!(
            "高风险 {}，策略上限 {}",
            facts.high_risks, rules.max_high_risks
        ),
    ));
    checks.push((
        "risk.medium.max".to_string(),
        facts.medium_risks <= rules.max_medium_risks,
        format!(
            "中风险 {}，策略上限 {}",
            facts.medium_risks,
            if rules.max_medium_risks == usize::MAX {
                "∞".to_string()
            } else {
                rules.max_medium_risks.to_string()
            }
        ),
    ));

    let failed: Vec<&(String, bool, String)> = checks.iter().filter(|(_, ok, _)| !ok).collect();
    let hard_fail = (rules.fail_on_test_failure && facts.failed_tests)
        || facts.high_risks > rules.max_high_risks
        || facts.medium_risks > rules.max_medium_risks;
    let missing_required = (!rules.require_intent || facts.has_intent)
        && (!rules.require_tests || facts.tests > 0)
        && (!rules.require_complete_coverage || facts.coverage_complete);
    let decision = if hard_fail || (rules.fail_on_missing_evidence && !missing_required) {
        "FAIL"
    } else if !failed.is_empty() {
        "WARN"
    } else {
        "PASS"
    };
    Decision {
        decision,
        reasons: failed
            .iter()
            .map(|(id, _, detail)| format!("{id}：{detail}"))
            .collect(),
        rules: checks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_policy_warns_when_evidence_missing() {
        let policy = Policy::load(Path::new("/nonexistent-codeinfo-policy"));
        let decision = decide(
            &policy,
            Facts {
                has_files: true,
                has_intent: false,
                ..Facts::default()
            },
        );
        assert_eq!(decision.decision, "WARN");
        assert!(
            decision
                .reasons
                .iter()
                .any(|reason| reason.contains("intent.required"))
        );
    }

    #[test]
    fn high_risk_without_tests_fails() {
        let policy = Policy::load(Path::new("/nonexistent-codeinfo-policy"));
        let decision = decide(
            &policy,
            Facts {
                has_files: true,
                has_intent: true,
                high_risks: 1,
                coverage_complete: true,
                ..Facts::default()
            },
        );
        assert_eq!(decision.decision, "FAIL");
    }
    #[test]
    fn disabling_test_failure_rule_does_not_fail_by_itself() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join(".codeinfo")).unwrap();
        std::fs::write(
            dir.path().join(".codeinfo/policy.json"),
            r#"{"rules":{"fail_on_test_failure":false,"require_tests":false,"require_intent":false,"require_complete_coverage":false}}"#,
        )
        .unwrap();
        let policy = Policy::load(dir.path());
        let decision = decide(
            &policy,
            Facts {
                has_files: true,
                failed_tests: true,
                ..Facts::default()
            },
        );
        assert_eq!(decision.decision, "PASS");
    }

    #[test]
    fn reads_repository_policy_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join(".codeinfo")).unwrap();
        std::fs::write(
            dir.path().join(".codeinfo/policy.json"),
            r#"{"version":2,"rules":{"max_high_risks":1,"max_medium_risks":4,"require_tests":false}}"#,
        )
        .unwrap();
        let policy = Policy::load(dir.path());
        assert_eq!(policy.source, ".codeinfo/policy.json");
        assert_eq!(
            policy.summary(),
            ".codeinfo/policy.json v2 · intent=true · tests=false · coverage=true · high≤1 · medium≤4"
        );
        let decision = decide(
            &policy,
            Facts {
                has_files: true,
                has_intent: true,
                tests: 0,
                high_risks: 1,
                medium_risks: 3,
                coverage_complete: true,
                ..Facts::default()
            },
        );
        assert_eq!(decision.decision, "PASS");
    }
}
