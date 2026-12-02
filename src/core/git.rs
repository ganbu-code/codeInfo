use crate::core::model::{Contributor, GitStats};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

pub fn is_git_repo(root: &Path) -> bool {
    root.join(".git").exists()
}

pub fn git_stats(root: &Path) -> GitStats {
    let output = Command::new("git")
        .args(["--no-pager", "-C"])
        .arg(root)
        .args([
            "log",
            "--all",
            "-1000",
            "--no-renames",
            "--format=COMMIT%x09%an%x09%ae%x09%aI",
            "--numstat",
        ])
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output();

    let output = match output {
        Ok(output) if output.status.success() => output,
        Ok(output) => {
            let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return GitStats {
                error: Some(if message.is_empty() {
                    "没有可读取的 Git 提交历史".to_string()
                } else {
                    message
                }),
                ..GitStats::default()
            };
        }
        Err(error) => {
            return GitStats {
                error: Some(format!("无法运行 git：{error}")),
                ..GitStats::default()
            };
        }
    };

    let text = String::from_utf8_lossy(&output.stdout);
    let mut aggregate: BTreeMap<(String, String), (usize, usize, usize)> = BTreeMap::new();
    let mut months: BTreeMap<String, usize> = BTreeMap::new();
    let mut total = 0usize;
    let mut current: Option<(String, String)> = None;

    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("COMMIT\t") {
            let parts: Vec<&str> = rest.splitn(3, '\t').collect();
            if parts.len() == 3 {
                let key = (parts[0].to_string(), parts[1].to_string());
                aggregate.entry(key.clone()).or_default().0 += 1;
                current = Some(key);
                total += 1;
                if parts[2].len() >= 7 {
                    *months.entry(parts[2][..7].to_string()).or_default() += 1;
                }
            }
            continue;
        }

        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() == 3
            && let Some(key) = current.as_ref()
        {
            let additions = fields[0].parse::<usize>().unwrap_or(0);
            let deletions = fields[1].parse::<usize>().unwrap_or(0);
            if let Some(value) = aggregate.get_mut(key) {
                value.1 += additions;
                value.2 += deletions;
            }
        }
    }

    let total_changes: usize = aggregate.values().map(|value| value.1 + value.2).sum();
    let mut contributors: Vec<Contributor> = aggregate
        .into_iter()
        .map(
            |((name, email), (commits, additions, deletions))| Contributor {
                name,
                email,
                commits,
                additions,
                deletions,
                commit_share: if total == 0 {
                    0.0
                } else {
                    commits as f64 * 100.0 / total as f64
                },
                change_share: if total_changes == 0 {
                    0.0
                } else {
                    (additions + deletions) as f64 * 100.0 / total_changes as f64
                },
            },
        )
        .collect();
    contributors.sort_by_key(|contributor| std::cmp::Reverse(contributor.commits));

    GitStats {
        contributors,
        total_commits: total,
        history_months: months,
        error: None,
    }
}
