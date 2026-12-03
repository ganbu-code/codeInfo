use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use crate::core::model::Repo;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS repositories(
    id INTEGER PRIMARY KEY,
    path TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    added_at TEXT DEFAULT CURRENT_TIMESTAMP,
    last_indexed_at TEXT,
    git_stats TEXT,
    git_total_commits INTEGER NOT NULL DEFAULT 0,
    git_error TEXT
);

CREATE TABLE IF NOT EXISTS files(
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    language TEXT NOT NULL,
    bytes INTEGER NOT NULL DEFAULT 0,
    lines INTEGER NOT NULL DEFAULT 0,
    content_hash TEXT NOT NULL,
    mtime INTEGER NOT NULL DEFAULT 0,
    module_id INTEGER,
    is_test INTEGER NOT NULL DEFAULT 0,
    is_generated INTEGER NOT NULL DEFAULT 0,
    deleted INTEGER NOT NULL DEFAULT 0,
    indexed_at TEXT DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(repository_id, path)
);

CREATE TABLE IF NOT EXISTS modules(
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    key TEXT NOT NULL,
    name TEXT NOT NULL,
    evidence TEXT NOT NULL DEFAULT '',
    file_count INTEGER NOT NULL DEFAULT 0,
    symbol_count INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(repository_id, key)
);

CREATE TABLE IF NOT EXISTS symbols(
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL,
    file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    parent TEXT,
    line INTEGER NOT NULL,
    end_line INTEGER NOT NULL,
    signature TEXT NOT NULL DEFAULT '',
    snippet TEXT NOT NULL DEFAULT '',
    deleted INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS dependencies(
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL,
    file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    from_module TEXT NOT NULL,
    to_module TEXT NOT NULL,
    file TEXT NOT NULL,
    line INTEGER NOT NULL,
    evidence TEXT NOT NULL DEFAULT '',
    confidence REAL NOT NULL DEFAULT 0,
    cyclic INTEGER NOT NULL DEFAULT 0,
    internal INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS calls(
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL,
    file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    caller TEXT NOT NULL,
    callee TEXT NOT NULL,
    file TEXT NOT NULL,
    line INTEGER NOT NULL,
    certainty TEXT NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS mechanisms(
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL,
    file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    category TEXT NOT NULL,
    evidence TEXT NOT NULL DEFAULT '',
    file TEXT NOT NULL,
    line INTEGER NOT NULL,
    confidence REAL NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS scans(
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    kind TEXT NOT NULL DEFAULT 'full',
    files INTEGER NOT NULL,
    lines INTEGER NOT NULL,
    changed_files INTEGER NOT NULL DEFAULT 0,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    scanned_at TEXT DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS feature_aliases(
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    feature_key TEXT NOT NULL,
    name TEXT NOT NULL,
    updated_at TEXT DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY(repository_id, feature_key)
);

CREATE TABLE IF NOT EXISTS changes(
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    module TEXT NOT NULL DEFAULT '',
    kind TEXT NOT NULL,
    old_hash TEXT,
    new_hash TEXT,
    symbols_added TEXT NOT NULL DEFAULT '[]',
    symbols_removed TEXT NOT NULL DEFAULT '[]',
    symbols_changed TEXT NOT NULL DEFAULT '[]',
    created_at TEXT DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_files_repo ON files(repository_id, deleted);
CREATE INDEX IF NOT EXISTS idx_files_module ON files(module_id, deleted);
CREATE INDEX IF NOT EXISTS idx_symbols_file ON symbols(file_id, deleted);
CREATE INDEX IF NOT EXISTS idx_symbols_repo_name ON symbols(repository_id, name);
CREATE INDEX IF NOT EXISTS idx_modules_repo ON modules(repository_id);
CREATE INDEX IF NOT EXISTS idx_dependencies_repo ON dependencies(repository_id);
CREATE INDEX IF NOT EXISTS idx_calls_repo ON calls(repository_id);
CREATE INDEX IF NOT EXISTS idx_mechanisms_repo ON mechanisms(repository_id);
CREATE TABLE IF NOT EXISTS dsh_events(
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    session_id TEXT NOT NULL DEFAULT '',
    turn INTEGER NOT NULL DEFAULT 0,
    kind TEXT NOT NULL,
    tool TEXT NOT NULL DEFAULT '',
    path TEXT NOT NULL DEFAULT '',
    added INTEGER NOT NULL DEFAULT 0,
    deleted INTEGER NOT NULL DEFAULT 0,
    summary TEXT NOT NULL DEFAULT '',
    created_at TEXT DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS dsh_thoughts(
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    session_id TEXT NOT NULL DEFAULT '',
    turn INTEGER NOT NULL DEFAULT 0,
    step INTEGER NOT NULL DEFAULT 0,
    kind TEXT NOT NULL DEFAULT 'reasoning',
    text TEXT NOT NULL,
    created_at TEXT DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS turn_prompts(
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    session_id TEXT NOT NULL DEFAULT '',
    turn INTEGER NOT NULL DEFAULT 0,
    text TEXT NOT NULL,
    created_at TEXT DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY(repository_id, session_id, turn)
);

CREATE TABLE IF NOT EXISTS agent_sessions(
    id INTEGER PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    session_id TEXT NOT NULL DEFAULT '',
    turn INTEGER NOT NULL DEFAULT 0,
    agent TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'active',
    started_at TEXT DEFAULT CURRENT_TIMESTAMP,
    ended_at TEXT,
    base_ref TEXT NOT NULL DEFAULT '',
    baseline_json TEXT NOT NULL DEFAULT '',
    impact_json TEXT NOT NULL DEFAULT '',
    error TEXT NOT NULL DEFAULT '',
    updated_at TEXT DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(repository_id, session_id, turn)
);

CREATE TABLE IF NOT EXISTS agent_session_files(
    id INTEGER PRIMARY KEY,
    session_pk INTEGER NOT NULL REFERENCES agent_sessions(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    change_kind TEXT NOT NULL,
    attribution TEXT NOT NULL DEFAULT 'unknown',
    preexisting INTEGER NOT NULL DEFAULT 0,
    old_hash TEXT,
    new_hash TEXT,
    added INTEGER NOT NULL DEFAULT 0,
    deleted INTEGER NOT NULL DEFAULT 0,
    binary INTEGER NOT NULL DEFAULT 0,
    truncated INTEGER NOT NULL DEFAULT 0,
    patch TEXT NOT NULL DEFAULT '',
    module TEXT NOT NULL DEFAULT '',
    language TEXT NOT NULL DEFAULT '',
    UNIQUE(session_pk, path)
);

CREATE TABLE IF NOT EXISTS agent_session_blobs(
    session_pk INTEGER NOT NULL REFERENCES agent_sessions(id) ON DELETE CASCADE,
    hash TEXT NOT NULL,
    content BLOB NOT NULL,
    PRIMARY KEY(session_pk, hash)
);

CREATE TABLE IF NOT EXISTS commit_review_cache(
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    sha TEXT NOT NULL,
    cache_version INTEGER NOT NULL,
    report_json TEXT NOT NULL,
    cached_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY(repository_id, sha)
);

CREATE TABLE IF NOT EXISTS commit_review_file_cache(
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    sha TEXT NOT NULL,
    path TEXT NOT NULL,
    cache_version INTEGER NOT NULL,
    detail_json TEXT NOT NULL,
    cached_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY(repository_id, sha, path)
);

CREATE INDEX IF NOT EXISTS idx_changes_repo ON changes(repository_id, id DESC);
CREATE INDEX IF NOT EXISTS idx_dsh_events_repo ON dsh_events(repository_id, id DESC);
CREATE INDEX IF NOT EXISTS idx_dsh_thoughts_turn ON dsh_thoughts(repository_id, session_id, turn, id);
CREATE INDEX IF NOT EXISTS idx_turn_prompts_turn ON turn_prompts(repository_id, session_id, turn);
CREATE INDEX IF NOT EXISTS idx_agent_sessions_repo ON agent_sessions(repository_id, id DESC);
CREATE INDEX IF NOT EXISTS idx_agent_session_files_session ON agent_session_files(session_pk);
CREATE INDEX IF NOT EXISTS idx_commit_review_cache_repo ON commit_review_cache(repository_id, cached_at DESC);
CREATE INDEX IF NOT EXISTS idx_commit_review_file_cache_repo ON commit_review_file_cache(repository_id, sha);
"#;

pub struct Db {
    write: Mutex<Connection>,
    reads: Vec<Mutex<Connection>>,
    next: AtomicUsize,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        let write = connect(path)?;
        migrate(&write)?;
        let mut reads = Vec::new();
        for _ in 0..3 {
            reads.push(Mutex::new(connect(path)?));
        }
        Ok(Self {
            write: Mutex::new(write),
            reads,
            next: AtomicUsize::new(0),
        })
    }

    pub fn write(&self) -> MutexGuard<'_, Connection> {
        self.write
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn read(&self) -> MutexGuard<'_, Connection> {
        let index = self.next.fetch_add(1, Ordering::Relaxed) % self.reads.len();
        self.reads[index]
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn connect(path: &Path) -> Result<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("无法创建数据目录 {}", parent.display()))?;
    }
    let conn =
        Connection::open(path).with_context(|| format!("无法打开数据库 {}", path.display()))?;
    conn.busy_timeout(Duration::from_secs(5))?;
    conn.execute_batch(
        "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON;",
    )?;
    Ok(conn)
}

fn migrate(conn: &Connection) -> Result<()> {
    conn.execute_batch(SCHEMA)?;

    ensure_column(conn, "repositories", "last_indexed_at", "TEXT")?;
    ensure_column(conn, "repositories", "git_stats", "TEXT")?;
    ensure_column(
        conn,
        "repositories",
        "git_total_commits",
        "INTEGER NOT NULL DEFAULT 0",
    )?;
    ensure_column(conn, "repositories", "git_error", "TEXT")?;

    ensure_column(conn, "scans", "kind", "TEXT NOT NULL DEFAULT 'full'")?;
    ensure_column(conn, "scans", "changed_files", "INTEGER NOT NULL DEFAULT 0")?;
    ensure_column(conn, "scans", "duration_ms", "INTEGER NOT NULL DEFAULT 0")?;

    ensure_column(
        conn,
        "dependencies",
        "file_id",
        "INTEGER NOT NULL DEFAULT 0",
    )?;
    ensure_column(
        conn,
        "dependencies",
        "internal",
        "INTEGER NOT NULL DEFAULT 0",
    )?;
    ensure_column(conn, "calls", "file_id", "INTEGER NOT NULL DEFAULT 0")?;
    ensure_column(conn, "mechanisms", "file_id", "INTEGER NOT NULL DEFAULT 0")?;

    Ok(())
}

fn ensure_column(conn: &Connection, table: &str, column: &str, definition: &str) -> Result<()> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let name: String = row.get(1)?;
        if name == column {
            return Ok(());
        }
    }
    conn.execute_batch(&format!(
        "ALTER TABLE {table} ADD COLUMN {column} {definition}"
    ))?;
    Ok(())
}

pub fn all_repos(conn: &Connection) -> Result<Vec<Repo>> {
    let mut stmt =
        conn.prepare("SELECT id,path,name,last_indexed_at FROM repositories ORDER BY id DESC")?;
    let rows = stmt.query_map([], map_repo)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn get_repo(conn: &Connection, id: i64) -> Result<Option<Repo>> {
    let repo = conn
        .query_row(
            "SELECT id,path,name,last_indexed_at FROM repositories WHERE id=?1",
            [id],
            map_repo,
        )
        .optional()?;
    Ok(repo)
}

pub fn upsert_repo(conn: &Connection, path: &str, name: &str) -> Result<Repo> {
    conn.execute(
        "INSERT INTO repositories(path,name) VALUES(?1,?2)
         ON CONFLICT(path) DO UPDATE SET name=excluded.name",
        rusqlite::params![path, name],
    )?;
    let repo = conn.query_row(
        "SELECT id,path,name,last_indexed_at FROM repositories WHERE path=?1",
        [path],
        map_repo,
    )?;
    Ok(repo)
}

pub fn feature_aliases(conn: &Connection, repository_id: i64) -> Result<HashMap<String, String>> {
    let mut stmt =
        conn.prepare("SELECT feature_key,name FROM feature_aliases WHERE repository_id=?1")?;
    let rows = stmt.query_map([repository_id], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut aliases = HashMap::new();
    for row in rows {
        let (key, name) = row?;
        aliases.insert(key, name);
    }
    Ok(aliases)
}

pub fn set_feature_alias(
    conn: &Connection,
    repository_id: i64,
    feature_key: &str,
    name: &str,
) -> Result<()> {
    conn.execute(
        "INSERT INTO feature_aliases(repository_id,feature_key,name)
         VALUES(?1,?2,?3)
         ON CONFLICT(repository_id,feature_key) DO UPDATE SET name=excluded.name,updated_at=CURRENT_TIMESTAMP",
        rusqlite::params![repository_id, feature_key, name],
    )?;
    Ok(())
}

fn map_repo(row: &rusqlite::Row<'_>) -> rusqlite::Result<Repo> {
    Ok(Repo {
        id: row.get(0)?,
        path: row.get(1)?,
        name: row.get(2)?,
        last_indexed_at: row.get(3)?,
    })
}

/* ---------- Git commit review cache ---------- */

/// 缓存格式版本。ReviewReport / ReviewFileDetail 的 JSON 结构发生不兼容变化时递增，
/// 旧缓存会被忽略并重新分析，而不是把旧结构反序列化失败暴露给前端。
pub const COMMIT_REVIEW_CACHE_VERSION: i64 = 41;
const COMMIT_REVIEW_CACHE_LIMIT: i64 = 24;
const COMMIT_REVIEW_FILE_CACHE_LIMIT: i64 = 240;

pub fn commit_review_cache_get(
    conn: &Connection,
    repository_id: i64,
    sha: &str,
) -> Result<Option<String>> {
    let row = conn
        .query_row(
            "SELECT report_json FROM commit_review_cache
             WHERE repository_id=?1 AND sha=?2 AND cache_version=?3",
            rusqlite::params![repository_id, sha, COMMIT_REVIEW_CACHE_VERSION],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    Ok(row)
}

pub fn commit_review_cache_put(
    conn: &Connection,
    repository_id: i64,
    sha: &str,
    report_json: &str,
) -> Result<()> {
    conn.execute(
        "INSERT INTO commit_review_cache(repository_id,sha,cache_version,report_json,cached_at)
         VALUES(?1,?2,?3,?4,CURRENT_TIMESTAMP)
         ON CONFLICT(repository_id,sha) DO UPDATE SET
           cache_version=excluded.cache_version,
           report_json=excluded.report_json,
           cached_at=CURRENT_TIMESTAMP",
        rusqlite::params![repository_id, sha, COMMIT_REVIEW_CACHE_VERSION, report_json],
    )?;
    conn.execute(
        "DELETE FROM commit_review_cache
         WHERE repository_id=?1 AND sha NOT IN (
           SELECT sha FROM commit_review_cache
           WHERE repository_id=?1 ORDER BY cached_at DESC, sha LIMIT ?2
         )",
        rusqlite::params![repository_id, COMMIT_REVIEW_CACHE_LIMIT],
    )?;
    conn.execute(
        "DELETE FROM commit_review_file_cache
         WHERE repository_id=?1 AND sha NOT IN (
           SELECT sha FROM commit_review_cache WHERE repository_id=?1
         )",
        rusqlite::params![repository_id],
    )?;
    Ok(())
}

pub fn commit_review_file_cache_get(
    conn: &Connection,
    repository_id: i64,
    sha: &str,
    path: &str,
) -> Result<Option<String>> {
    let row = conn
        .query_row(
            "SELECT detail_json FROM commit_review_file_cache
             WHERE repository_id=?1 AND sha=?2 AND path=?3 AND cache_version=?4",
            rusqlite::params![repository_id, sha, path, COMMIT_REVIEW_CACHE_VERSION],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    Ok(row)
}

pub fn commit_review_file_cache_put(
    conn: &Connection,
    repository_id: i64,
    sha: &str,
    path: &str,
    detail_json: &str,
) -> Result<()> {
    conn.execute(
        "INSERT INTO commit_review_file_cache(repository_id,sha,path,cache_version,detail_json,cached_at)
         VALUES(?1,?2,?3,?4,?5,CURRENT_TIMESTAMP)
         ON CONFLICT(repository_id,sha,path) DO UPDATE SET
           cache_version=excluded.cache_version,
           detail_json=excluded.detail_json,
           cached_at=CURRENT_TIMESTAMP",
        rusqlite::params![
            repository_id,
            sha,
            path,
            COMMIT_REVIEW_CACHE_VERSION,
            detail_json
        ],
    )?;
    conn.execute(
        "DELETE FROM commit_review_file_cache
         WHERE repository_id=?1 AND rowid NOT IN (
           SELECT rowid FROM commit_review_file_cache
           WHERE repository_id=?1 ORDER BY cached_at DESC, sha, path LIMIT ?2
         )",
        rusqlite::params![repository_id, COMMIT_REVIEW_FILE_CACHE_LIMIT],
    )?;
    Ok(())
}

/// 删除某个仓库的提交审阅缓存；在仓库移除、或 Git 历史被改写后由分析侧显式调用。
pub fn commit_review_cache_clear(conn: &Connection, repository_id: i64) -> Result<()> {
    conn.execute(
        "DELETE FROM commit_review_file_cache WHERE repository_id=?1",
        rusqlite::params![repository_id],
    )?;
    conn.execute(
        "DELETE FROM commit_review_cache WHERE repository_id=?1",
        rusqlite::params![repository_id],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commit_review_cache_round_trip_and_clear() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(&dir.path().join("cache.sqlite3")).unwrap();
        let repo = upsert_repo(&db.write(), "/tmp/cache-test", "cache-test").unwrap();
        let sha = "0123456789abcdef";
        {
            let conn = db.write();
            assert!(
                commit_review_cache_get(&conn, repo.id, sha)
                    .unwrap()
                    .is_none()
            );
            commit_review_cache_put(&conn, repo.id, sha, r#"{"files":[]}"#).unwrap();
            assert_eq!(
                commit_review_cache_get(&conn, repo.id, sha)
                    .unwrap()
                    .as_deref(),
                Some(r#"{"files":[]}"#)
            );
            assert!(
                commit_review_file_cache_get(&conn, repo.id, sha, "a.rs")
                    .unwrap()
                    .is_none()
            );
            commit_review_file_cache_put(&conn, repo.id, sha, "a.rs", r#"{"patch":"+"}"#).unwrap();
            assert_eq!(
                commit_review_file_cache_get(&conn, repo.id, sha, "a.rs")
                    .unwrap()
                    .as_deref(),
                Some(r#"{"patch":"+"}"#)
            );
            commit_review_cache_clear(&conn, repo.id).unwrap();
            assert!(
                commit_review_cache_get(&conn, repo.id, sha)
                    .unwrap()
                    .is_none()
            );
            assert!(
                commit_review_file_cache_get(&conn, repo.id, sha, "a.rs")
                    .unwrap()
                    .is_none()
            );
        }
    }
}
