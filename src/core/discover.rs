//! 本机仓库发现：扫描常见开发目录，找出工程根目录。
//! 只读目录和 manifest，不读取源码内容，也不自动启动索引。

use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const MAX_DEPTH: usize = 3;
const MAX_DIRS: usize = 12_000;
const MAX_CANDIDATES: usize = 80;
const MAX_ELAPSED: Duration = Duration::from_millis(2_800);

#[derive(Debug, Clone, Serialize)]
pub struct DiscoveredRepo {
    pub path: String,
    pub name: String,
    pub kind: String,
    pub markers: Vec<String>,
    pub git: bool,
    pub already_registered: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Discovery {
    pub roots: Vec<String>,
    pub candidates: Vec<DiscoveredRepo>,
    pub truncated: bool,
    pub scanned_dirs: usize,
    pub duration_ms: u64,
}

/// 发现根目录来自：显式环境变量、当前目录及其父目录、常见 home 目录、已登记仓库的父目录。
pub fn roots(registered: &[String]) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(raw) = std::env::var("CODEINFO_DISCOVER_ROOTS") {
        for part in raw.split([':', ';']) {
            let part = part.trim();
            if !part.is_empty() {
                roots.push(PathBuf::from(part));
            }
        }
    }

    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd.clone());
        if let Some(parent) = cwd.parent() {
            roots.push(parent.to_path_buf());
            if let Some(grandparent) = parent.parent() {
                roots.push(grandparent.to_path_buf());
            }
        }
    }

    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        for name in [
            "project",
            "projects",
            "Projects",
            "code",
            "Code",
            "workspace",
            "Workspace",
            "dev",
            "src",
            "repos",
            "github",
            "git",
            "work",
        ] {
            roots.push(home.join(name));
        }
    }

    for path in registered {
        if let Some(parent) = Path::new(path).parent() {
            roots.push(parent.to_path_buf());
        }
    }

    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for root in roots {
        let Ok(canonical) = std::fs::canonicalize(&root) else {
            continue;
        };
        if !canonical.is_dir() || canonical == Path::new("/") {
            continue;
        }
        let key = canonical.to_string_lossy().to_string();
        if seen.insert(key.clone()) {
            out.push(PathBuf::from(key));
        }
    }
    out
}

pub fn discover(registered: &[String]) -> Discovery {
    let started = Instant::now();
    let roots = roots(registered);
    let registered = registered
        .iter()
        .filter_map(|path| std::fs::canonicalize(path).ok())
        .map(|path| path.to_string_lossy().to_string())
        .collect::<HashSet<_>>();
    let mut candidates = Vec::new();
    let mut seen_paths = HashSet::new();
    let mut scanned_dirs = 0;
    let mut truncated = false;

    'roots: for root in &roots {
        let mut stack = vec![(root.clone(), 0usize)];
        while let Some((dir, depth)) = stack.pop() {
            if scanned_dirs >= MAX_DIRS
                || started.elapsed() > MAX_ELAPSED
                || candidates.len() >= MAX_CANDIDATES
            {
                truncated = true;
                break 'roots;
            }
            scanned_dirs += 1;
            if let Some(candidate) = inspect(&dir, &registered) {
                let key = candidate.path.clone();
                if seen_paths.insert(key) {
                    candidates.push(candidate);
                }
                // 一个工程根目录下的子模块不再逐个列出，避免 monorepo 噪声。
                continue;
            }
            if depth >= MAX_DEPTH {
                continue;
            }
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let Ok(file_type) = entry.file_type() else {
                    continue;
                };
                if !file_type.is_dir() || file_type.is_symlink() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().to_string();
                if skip_dir(&name) {
                    continue;
                }
                stack.push((entry.path(), depth + 1));
            }
        }
    }

    candidates.sort_by(|left, right| {
        left.already_registered
            .cmp(&right.already_registered)
            .then(kind_rank(&left.kind).cmp(&kind_rank(&right.kind)))
            .then(left.path.cmp(&right.path))
    });

    Discovery {
        roots: roots
            .iter()
            .map(|root| root.to_string_lossy().to_string())
            .collect(),
        candidates,
        truncated,
        scanned_dirs,
        duration_ms: started.elapsed().as_millis() as u64,
    }
}

/// 系统根目录和用户主目录不能作为代码仓库扫描；否则会遍历整个磁盘/家目录。
pub fn is_unsafe_repo(path: &Path) -> bool {
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let home = std::env::var_os("HOME").and_then(|home| std::fs::canonicalize(home).ok());
    canonical
        .parent()
        .is_none_or(|parent| parent == Path::new("/"))
        || home
            .as_deref()
            .is_some_and(|home| home == canonical.as_path())
}

fn inspect(dir: &Path, registered: &HashSet<String>) -> Option<DiscoveredRepo> {
    let mut markers = Vec::new();
    let mut kinds = Vec::new();
    let git = dir.join(".git").exists();
    if git {
        markers.push(".git".to_string());
    }
    for (file, label, kind) in [
        ("pom.xml", "Maven", "Java"),
        ("build.gradle", "Gradle", "Java"),
        ("build.gradle.kts", "Gradle Kotlin", "Kotlin"),
        ("settings.gradle", "Gradle", "Java"),
        ("settings.gradle.kts", "Gradle Kotlin", "Kotlin"),
        ("package.json", "Node", "Node"),
        ("Cargo.toml", "Cargo", "Rust"),
        ("pyproject.toml", "Python", "Python"),
        ("requirements.txt", "Python", "Python"),
        ("go.mod", "Go", "Go"),
        ("composer.json", "Composer", "PHP"),
        ("Gemfile", "Bundler", "Ruby"),
    ] {
        if dir.join(file).is_file() {
            markers.push(label.to_string());
            kinds.push(kind);
        }
    }
    if has_extension(dir, "sln") || has_extension(dir, "csproj") {
        markers.push(".NET".to_string());
        kinds.push(".NET");
    }
    if markers.is_empty() {
        return None;
    }
    let kind = kinds.first().copied().unwrap_or("Git").to_string();
    let path = std::fs::canonicalize(dir)
        .unwrap_or_else(|_| dir.to_path_buf())
        .to_string_lossy()
        .to_string();
    let name = dir
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("repository")
        .to_string();
    Some(DiscoveredRepo {
        already_registered: registered.contains(&path),
        path,
        name,
        kind,
        markers,
        git,
    })
}

fn has_extension(dir: &Path, ext: &str) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|entry| {
        entry
            .path()
            .extension()
            .and_then(|value| value.to_str())
            .is_some_and(|value| value.eq_ignore_ascii_case(ext))
    })
}

fn skip_dir(name: &str) -> bool {
    name.starts_with('.')
        || matches!(
            name,
            "node_modules"
                | "target"
                | "build"
                | "dist"
                | "out"
                | "bin"
                | "obj"
                | "vendor"
                | "venv"
                | ".venv"
                | "__pycache__"
                | "Pods"
                | "DerivedData"
                | ".gradle"
                | ".idea"
                | ".vscode"
                | "Library"
                | "Applications"
        )
}

fn kind_rank(kind: &str) -> u8 {
    match kind {
        "Java" => 0,
        "Kotlin" => 1,
        "Node" => 2,
        "Rust" => 3,
        "Python" => 4,
        "Go" => 5,
        ".NET" => 6,
        "PHP" => 7,
        "Ruby" => 8,
        _ => 9,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_generated_directories() {
        for name in ["node_modules", "target", ".git", "build", "dist"] {
            assert!(skip_dir(name), "{name} should be skipped");
        }
        assert!(!skip_dir("src"));
    }

    #[test]
    fn ranks_java_before_other_stacks() {
        assert!(kind_rank("Java") < kind_rank("Node"));
        assert!(kind_rank("Rust") < kind_rank("Git"));
    }
}
