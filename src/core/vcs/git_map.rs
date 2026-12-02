//! Git 分支状态、提交 DAG 和今日提交；全部来自本机 git，不访问远端。

use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Serialize, Default)]
pub struct GitMap {
    pub branch: String,
    pub head: Option<String>,
    pub upstream: Option<String>,
    pub remote: Option<String>,
    pub ahead: usize,
    pub behind: usize,
    pub detached: bool,
    pub clean: bool,
    pub staged: usize,
    pub unstaged: usize,
    pub untracked: usize,
    pub refs: Vec<GitRef>,
    pub commits: Vec<GitCommit>,
    pub today: Vec<GitCommit>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct GitRef {
    pub name: String,
    pub object: String,
    pub head: bool,
    pub upstream: Option<String>,
    pub remote: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct GitCommit {
    pub hash: String,
    pub short: String,
    pub parents: Vec<String>,
    pub author: String,
    pub email: String,
    pub time: String,
    pub subject: String,
    pub refs: Vec<String>,
    pub is_head: bool,
    pub is_today: bool,
    pub additions: usize,
    pub deletions: usize,
    pub files: Vec<GitFileChange>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct GitFileChange {
    pub path: String,
    pub additions: usize,
    pub deletions: usize,
}

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("--no-pager")
        .arg("-C")
        .arg(root)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .map_err(|error| format!("无法运行 git：{error}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout)
            .trim_end()
            .to_string())
    } else {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if message.is_empty() {
            format!("git {} 失败", args.join(" "))
        } else {
            message
        })
    }
}

fn git_owned(root: &Path, args: &[String]) -> Result<String, String> {
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    git(root, &refs)
}

fn parse_commits(text: &str) -> Vec<GitCommit> {
    text.split('\u{1e}')
        .filter_map(|record| {
            let record = record.trim_matches(|c| c == '\n' || c == '\r');
            if record.is_empty() {
                return None;
            }
            let fields: Vec<&str> = record.split('\0').collect();
            if fields.len() < 7 {
                return None;
            }
            Some(GitCommit {
                hash: fields[0].to_string(),
                short: fields[1].to_string(),
                parents: fields[2]
                    .split_whitespace()
                    .filter(|parent| !parent.is_empty())
                    .map(str::to_string)
                    .collect(),
                author: fields[3].to_string(),
                email: fields[4].to_string(),
                time: fields[5].to_string(),
                subject: fields[6].to_string(),
                ..GitCommit::default()
            })
        })
        .collect()
}

fn read_refs(root: &Path) -> Vec<GitRef> {
    let Ok(text) = git(
        root,
        &[
            "for-each-ref",
            "--format=%(refname)%00%(refname:short)%00%(objectname)%00%(HEAD)%00%(upstream:short)",
            "refs/heads",
            "refs/remotes",
        ],
    ) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split('\0').collect();
            if fields.len() < 5 || fields[0].ends_with("/HEAD") {
                return None;
            }
            Some(GitRef {
                name: fields[1].to_string(),
                object: fields[2].to_string(),
                head: fields[3].trim() == "*",
                upstream: (!fields[4].is_empty()).then(|| fields[4].to_string()),
                remote: fields[0].starts_with("refs/remotes/"),
            })
        })
        .collect()
}

fn files_for(root: &Path, hash: &str) -> (usize, usize, Vec<GitFileChange>) {
    let Ok(text) = git(
        root,
        &["show", "--numstat", "--format=", "--no-renames", hash],
    ) else {
        return (0, 0, Vec::new());
    };
    let mut additions = 0usize;
    let mut deletions = 0usize;
    let mut files = Vec::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() < 3 {
            continue;
        }
        let add = fields[0].parse::<usize>().unwrap_or(0);
        let del = fields[1].parse::<usize>().unwrap_or(0);
        additions += add;
        deletions += del;
        files.push(GitFileChange {
            path: fields[2].to_string(),
            additions: add,
            deletions: del,
        });
    }
    (additions, deletions, files)
}

fn log_args(branches: &[String], limit: usize, since: Option<&str>) -> Vec<String> {
    let mut args = vec!["log".to_string()];
    if branches.is_empty() {
        args.push("--all".to_string());
    } else {
        args.extend(branches.iter().cloned());
    }
    if let Some(since) = since {
        args.push(format!("--since={since}"));
    }
    args.extend([
        "--date-order".to_string(),
        format!("--max-count={limit}"),
        "--pretty=format:%H%x00%h%x00%P%x00%an%x00%ae%x00%aI%x00%s%x1e".to_string(),
    ]);
    args
}

/// 给前端分支选择器使用的真实 ref 列表；只读本机 refs，不联系远端。
pub fn branch_names(root: &Path) -> Vec<String> {
    read_refs(root).into_iter().map(|item| item.name).collect()
}

pub fn git_map(root: &Path) -> GitMap {
    git_map_filtered(root, &[])
}

/// 只读取指定分支可达的提交；空切片等价于 `--all`，即默认展示所有本地与远端分支。
pub fn git_map_filtered(root: &Path, branches: &[String]) -> GitMap {
    let check = git(root, &["rev-parse", "--is-inside-work-tree"]);
    if !matches!(check.as_deref(), Ok("true")) {
        return GitMap {
            error: Some(check.err().unwrap_or_else(|| "不是 Git 仓库".to_string())),
            ..GitMap::default()
        };
    }

    let branch = git(root, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_default();
    let detached = branch == "HEAD" || branch.is_empty();
    let head = git(root, &["rev-parse", "HEAD"])
        .ok()
        .filter(|value| !value.is_empty());
    let upstream = git(
        root,
        &[
            "rev-parse",
            "--abbrev-ref",
            "--symbolic-full-name",
            "@{upstream}",
        ],
    )
    .ok()
    .filter(|value| !value.is_empty() && value != "@{upstream}");
    let remote = upstream
        .as_deref()
        .and_then(|value| value.split_once('/').map(|(remote, _)| remote.to_string()));

    let (mut ahead, mut behind) = (0usize, 0usize);
    if let Some(upstream) = upstream.as_deref() {
        if let Ok(counts) = git(
            root,
            &[
                "rev-list",
                "--left-right",
                "--count",
                &format!("HEAD...{upstream}"),
            ],
        ) {
            let parts: Vec<&str> = counts.split_whitespace().collect();
            if parts.len() == 2 {
                ahead = parts[0].parse().unwrap_or(0);
                behind = parts[1].parse().unwrap_or(0);
            }
        }
    }

    let mut staged = 0usize;
    let mut unstaged = 0usize;
    let mut untracked = 0usize;
    if let Ok(status) = git(root, &["status", "--porcelain=v1", "--untracked-files=all"]) {
        for line in status.lines() {
            let bytes = line.as_bytes();
            if bytes.len() < 2 {
                continue;
            }
            if bytes[0] == b'?' && bytes[1] == b'?' {
                untracked += 1;
                continue;
            }
            if bytes[0] != b' ' && bytes[0] != b'?' {
                staged += 1;
            }
            if bytes[1] != b' ' && bytes[1] != b'?' {
                unstaged += 1;
            }
        }
    }

    let refs = read_refs(root);
    let mut refs_by_hash: HashMap<String, Vec<String>> = HashMap::new();
    for entry in &refs {
        refs_by_hash
            .entry(entry.object.clone())
            .or_default()
            .push(entry.name.clone());
    }

    let today_text = git_owned(root, &log_args(branches, 50, Some("midnight"))).unwrap_or_default();
    let mut today = parse_commits(&today_text);
    let today_hashes: HashSet<String> = today.iter().map(|commit| commit.hash.clone()).collect();
    let mut file_cache: HashMap<String, (usize, usize, Vec<GitFileChange>)> = HashMap::new();
    for commit in today.iter_mut().take(30) {
        let (additions, deletions, files) = files_for(root, &commit.hash);
        commit.additions = additions;
        commit.deletions = deletions;
        commit.files = files.clone();
        commit.refs = refs_by_hash.get(&commit.hash).cloned().unwrap_or_default();
        if head.as_deref() == Some(commit.hash.as_str()) {
            commit.is_head = true;
            commit.refs.insert(0, "HEAD".to_string());
        }
        file_cache.insert(commit.hash.clone(), (additions, deletions, files));
    }

    let text = git_owned(root, &log_args(branches, 90, None)).unwrap_or_default();
    let mut commits = parse_commits(&text);
    for commit in &mut commits {
        commit.is_head = head.as_deref() == Some(commit.hash.as_str());
        commit.is_today = today_hashes.contains(&commit.hash);
        commit.refs = refs_by_hash.remove(&commit.hash).unwrap_or_default();
        if commit.is_head {
            commit.refs.insert(0, "HEAD".to_string());
        }
        let (additions, deletions, files) = file_cache
            .get(&commit.hash)
            .cloned()
            .unwrap_or_else(|| files_for(root, &commit.hash));
        commit.additions = additions;
        commit.deletions = deletions;
        commit.files = files;
    }

    GitMap {
        branch: if detached {
            "detached HEAD".to_string()
        } else {
            branch
        },
        head,
        upstream,
        remote,
        ahead,
        behind,
        detached,
        clean: staged == 0 && unstaged == 0 && untracked == 0,
        staged,
        unstaged,
        untracked,
        refs,
        commits,
        today,
        error: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_commit_records() {
        let text = concat!(
            "aaa111\0aaa111\0bbb222 ccc333\0Alice\0alice@example.com\0",
            "2026-12-01T10:00:00+08:00\0fix: first\u{1e}",
            "bbb222\0bbb222\0\0Bob\0bob@example.com\0",
            "2026-11-30T09:00:00+08:00\0feat: second",
        );
        let commits = parse_commits(text);
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0].hash, "aaa111");
        assert_eq!(commits[0].parents, vec!["bbb222", "ccc333"]);
        assert_eq!(commits[0].subject, "fix: first");
        assert_eq!(commits[1].author, "Bob");
    }

    #[test]
    fn builds_all_branch_or_selected_branch_log_args() {
        let all = log_args(&[], 90, None);
        assert!(all.iter().any(|arg| arg == "--all"));
        let selected = log_args(
            &["main".to_string(), "release".to_string()],
            50,
            Some("midnight"),
        );
        assert!(!selected.iter().any(|arg| arg == "--all"));
        assert!(selected.iter().any(|arg| arg == "main"));
        assert!(selected.iter().any(|arg| arg == "release"));
        assert!(selected.iter().any(|arg| arg == "--since=midnight"));
        assert!(selected.iter().any(|arg| arg == "--max-count=50"));
    }

    #[test]
    fn non_git_directory_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let map = git_map(dir.path());
        assert!(map.error.is_some());
        assert!(map.commits.is_empty());
    }
}
