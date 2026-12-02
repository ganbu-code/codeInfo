use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Repo {
    pub id: i64,
    pub path: String,
    pub name: String,
    pub last_indexed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RepoView {
    #[serde(flatten)]
    pub repo: Repo,
    pub files: i64,
    pub lines: i64,
    pub modules: i64,
    pub symbols: i64,
    pub git: bool,
    pub watching: bool,
    pub scanning: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Overview {
    pub repo: Repo,
    pub files: i64,
    pub lines: i64,
    pub symbols: i64,
    pub languages: BTreeMap<String, i64>,
    pub configs: Vec<String>,
    pub dirs: Vec<String>,
    pub modules: Vec<ModuleSummary>,
    pub git: GitStats,
    pub last_scan: Option<ScanInfo>,
    pub watching: bool,
    pub scanning: bool,
    pub indexed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModuleSummary {
    pub id: i64,
    pub name: String,
    pub evidence: String,
    pub files: i64,
    pub symbols: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct FileView {
    pub path: String,
    pub language: String,
    pub lines: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Symbol {
    pub id: i64,
    pub kind: String,
    pub name: String,
    pub parent: Option<String>,
    pub file: String,
    pub line: usize,
    pub end_line: usize,
    pub signature: String,
    pub snippet: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Dependency {
    pub from: String,
    pub to: String,
    pub file: String,
    pub line: i64,
    pub evidence: String,
    pub confidence: f64,
    pub cyclic: bool,
    pub internal: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CallEdge {
    pub caller: String,
    pub callee: String,
    pub file: String,
    pub line: i64,
    pub certainty: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Mechanism {
    pub category: String,
    pub evidence: String,
    pub file: String,
    pub line: i64,
    pub confidence: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Change {
    pub id: i64,
    pub path: String,
    pub module: String,
    pub kind: String,
    pub symbols_added: Vec<String>,
    pub symbols_removed: Vec<String>,
    pub symbols_changed: Vec<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DshEvent {
    pub id: i64,
    pub repository_id: i64,
    pub session_id: String,
    pub turn: i64,
    pub kind: String,
    pub tool: String,
    pub path: String,
    pub added: i64,
    pub deleted: i64,
    pub summary: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DshFeed {
    pub events: Vec<DshEvent>,
    pub last_event_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub total: i64,
    pub page: usize,
    pub page_size: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModuleDetail {
    pub module: ModuleSummary,
    pub files: Vec<FileView>,
    pub symbols: Page<Symbol>,
    pub dependencies_out: Vec<Dependency>,
    pub dependencies_in: Vec<Dependency>,
    pub calls: Vec<CallEdge>,
    pub mechanisms: Vec<Mechanism>,
    pub changes: Vec<Change>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Contributor {
    pub name: String,
    pub email: String,
    pub commits: usize,
    pub additions: usize,
    pub deletions: usize,
    pub commit_share: f64,
    pub change_share: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GitStats {
    pub contributors: Vec<Contributor>,
    pub total_commits: usize,
    pub history_months: BTreeMap<String, usize>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScanInfo {
    pub id: i64,
    pub kind: String,
    pub files: i64,
    pub lines: i64,
    pub changed_files: i64,
    pub duration_ms: i64,
    pub scanned_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SourceResponse {
    pub path: String,
    pub line: usize,
    pub total_lines: usize,
    pub excerpt: String,
}
