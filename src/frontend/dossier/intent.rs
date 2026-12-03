//! 变更意图的确定性读取。
//!
//! 这里只读取已经写在 Git 里的文本，不推断动机。`Why:` / `Refs:` 采用
//! Git trailer 的常见写法；没有正文或 trailer 时，调用方必须把答案标成
//! partial/unknown，不能补写理由。

use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Default)]
pub struct ChangeIntent {
    pub subject: String,
    pub body: String,
    pub why: String,
    pub refs: Vec<String>,
    pub source: String,
    pub has_body: bool,
}

pub fn from_commit(root: &Path, sha: &str) -> ChangeIntent {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["show", "-s", "--format=%B", sha])
        .output();
    let Ok(output) = output else {
        return ChangeIntent {
            source: "git-unavailable".to_string(),
            ..ChangeIntent::default()
        };
    };
    if !output.status.success() {
        return ChangeIntent {
            source: "git-show-failed".to_string(),
            ..ChangeIntent::default()
        };
    }
    let raw = String::from_utf8_lossy(&output.stdout);
    parse_commit_text(&raw)
}

pub fn parse_commit_text(raw: &str) -> ChangeIntent {
    let mut lines = raw.lines();
    let subject = lines.next().unwrap_or_default().trim().to_string();
    let rest = lines.collect::<Vec<_>>();
    let body = rest.join("\n").trim().to_string();
    let mut why = String::new();
    let mut refs = Vec::new();
    for line in body.lines() {
        let trimmed = line.trim();
        if let Some(value) = trimmed
            .strip_prefix("Why:")
            .or_else(|| trimmed.strip_prefix("why:"))
        {
            if !value.trim().is_empty() {
                if !why.is_empty() {
                    why.push('\n');
                }
                why.push_str(value.trim());
            }
        } else if let Some(value) = trimmed
            .strip_prefix("Refs:")
            .or_else(|| trimmed.strip_prefix("refs:"))
        {
            refs.extend(
                value
                    .split([',', ' '])
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(ToString::to_string),
            );
        }
    }
    ChangeIntent {
        subject,
        has_body: !body.is_empty(),
        body,
        why,
        refs,
        source: "commit".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_why_and_refs_trailers_without_guessing() {
        let intent = parse_commit_text(
            "fix(stat): 默认备注改为真机\n\nWhy: 生产环境必须显示真机\nRefs: #123, ISSUE-9\n",
        );
        assert_eq!(intent.subject, "fix(stat): 默认备注改为真机");
        assert_eq!(intent.why, "生产环境必须显示真机");
        assert_eq!(intent.refs, vec!["#123", "ISSUE-9"]);
        assert!(intent.has_body);
    }

    #[test]
    fn subject_only_has_no_reason() {
        let intent = parse_commit_text("fix: 小改动\n");
        assert_eq!(intent.subject, "fix: 小改动");
        assert!(intent.why.is_empty());
        assert!(!intent.has_body);
    }
}
