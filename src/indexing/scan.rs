use crate::core::config::Config;
use crate::core::db::Db;
use crate::core::git;
use crate::core::model::Repo;
use crate::indexing::{modules, parser};
use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, UNIX_EPOCH};

pub struct ScanOutcome {
    pub files: usize,
    pub lines: usize,
    pub changed_files: usize,
    pub duration_ms: u64,
}

/// 单个仓库的扫描边界。主目录/系统目录被误登记时，不能让索引器无限遍历。
const MAX_SCAN_FILES: usize = 50_000;
const MAX_WALK_ENTRIES: usize = 250_000;
const MAX_WALK_DURATION: Duration = Duration::from_secs(20);

struct ExistingFile {
    id: i64,
    hash: String,
    module_id: Option<i64>,
}

pub fn full_scan<F: FnMut(usize)>(
    db: &Db,
    config: &Config,
    repo: &Repo,
    mut progress: F,
) -> Result<ScanOutcome> {
    let started = Instant::now();
    let root = PathBuf::from(&repo.path);
    if !root.is_dir() {
        anyhow::bail!("仓库目录不可用: {}", root.display());
    }
    let paths = walk_files(&root, config)?;
    let mut conn = db.write();
    let tx = conn.transaction().context("无法开始索引事务")?;

    let mut existing = load_existing(&tx, repo.id)?;
    let initial_index = existing.is_empty();
    let mut seen: HashSet<String> = HashSet::new();
    let mut changed = 0usize;
    let mut processed = 0usize;

    for path in paths {
        let Some(relative) = relative_path(&root, &path) else {
            continue;
        };
        if modules::is_ignored_rel(&relative) {
            continue;
        }
        seen.insert(relative.clone());
        let Ok(metadata) = std::fs::metadata(&path) else {
            continue;
        };
        if !metadata.is_file() || metadata.len() > config.max_file_bytes {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let hash = hash_bytes(&bytes);
        let Ok(text) = String::from_utf8(bytes) else {
            continue;
        };

        processed += 1;

        let (name, evidence) = modules::feature_name(&relative);
        let key = modules::module_key(&name, &evidence);
        let module_id = upsert_module(&tx, repo.id, &key, &name, &evidence)?;
        let old = existing.get(&relative);

        if let Some(old) = old
            && old.hash == hash
        {
            if old.module_id != Some(module_id) {
                tx.execute(
                    "UPDATE files SET module_id=?1 WHERE id=?2",
                    params![module_id, old.id],
                )?;
            }
            if processed.is_multiple_of(25) {
                progress(processed);
            }
            continue;
        }

        let parsed = parser::parse_file(&relative, &text, &name);
        let old_fingerprints = match old {
            Some(old) => symbol_fingerprints(&tx, old.id)?,
            None => Vec::new(),
        };
        let file_id = upsert_file(&tx, repo.id, &relative, &text, &hash, &metadata, module_id)?;
        if old.is_some() {
            delete_children(&tx, file_id)?;
        }
        insert_children(&tx, repo.id, file_id, &relative, &name, &parsed)?;

        if !initial_index {
            let change_kind = if old.is_some() { "modified" } else { "added" };
            record_change(
                &tx,
                repo.id,
                &relative,
                &name,
                change_kind,
                old.map(|value| value.hash.as_str()),
                Some(&hash),
                &old_fingerprints,
                &parsed.symbols,
            )?;
        }
        changed += 1;

        if processed.is_multiple_of(20) {
            progress(processed);
        }
    }

    let stale: Vec<(String, ExistingFile)> = existing
        .drain()
        .filter(|(path, _)| !seen.contains(path))
        .collect();
    for (relative, old) in stale {
        delete_active_file(&tx, repo.id, &relative, old.id, &old.hash)?;
        changed += 1;
    }

    recompute_modules(&tx, repo.id)?;
    mark_internal(&tx, repo.id)?;
    mark_cycles(&tx, repo.id)?;
    prune_changes(&tx, repo.id)?;
    let (files, lines) = repo_totals(&tx, repo.id)?;
    tx.commit().context("提交索引事务失败")?;
    drop(conn);

    let stats = git::git_stats(&root);
    let stats_json = serde_json::to_string(&stats).unwrap_or_else(|_| "{}".to_string());
    let conn = db.write();
    conn.execute(
        "UPDATE repositories
         SET last_indexed_at=CURRENT_TIMESTAMP, git_stats=?1, git_total_commits=?2, git_error=?3
         WHERE id=?4",
        params![stats_json, stats.total_commits as i64, stats.error, repo.id],
    )?;
    let duration_ms = started.elapsed().as_millis() as u64;
    conn.execute(
        "INSERT INTO scans(repository_id,kind,files,lines,changed_files,duration_ms)
         VALUES(?1,'full',?2,?3,?4,?5)",
        params![
            repo.id,
            files as i64,
            lines as i64,
            changed as i64,
            duration_ms as i64
        ],
    )?;

    Ok(ScanOutcome {
        files,
        lines,
        changed_files: changed,
        duration_ms,
    })
}

pub fn scan_paths<F: FnMut(usize)>(
    db: &Db,
    config: &Config,
    repo: &Repo,
    paths: &[PathBuf],
    mut progress: F,
) -> Result<ScanOutcome> {
    let started = Instant::now();
    let root = PathBuf::from(&repo.path);
    if !root.is_dir() {
        anyhow::bail!("仓库目录不可用: {}", root.display());
    }
    let mut relatives: BTreeSet<String> = BTreeSet::new();
    let mut missing_roots: BTreeSet<String> = BTreeSet::new();
    let mut existing_dirs: BTreeSet<String> = BTreeSet::new();

    for path in paths {
        if path.is_dir() {
            if let Some(relative) = relative_path(&root, path)
                && !modules::is_ignored_rel(&relative)
            {
                existing_dirs.insert(relative);
            }
            for file in walk_files(path, config)? {
                if let Some(relative) = relative_path(&root, &file)
                    && !modules::is_ignored_rel(&relative)
                {
                    relatives.insert(relative);
                }
            }
        } else if let Some(relative) = relative_path(&root, path)
            && !modules::is_ignored_rel(&relative)
        {
            if path.exists() {
                relatives.insert(relative);
            } else {
                missing_roots.insert(relative);
            }
        }
    }

    let mut conn = db.write();
    let tx = conn.transaction().context("无法开始增量事务")?;
    let mut changed = 0usize;
    let mut processed = 0usize;

    for relative in relatives {
        processed += 1;
        let absolute = root.join(&relative);
        let old: Option<(i64, String, Option<i64>)> = tx
            .query_row(
                "SELECT id,content_hash,module_id FROM files
                 WHERE repository_id=?1 AND path=?2 AND deleted=0",
                params![repo.id, &relative],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;

        if !absolute.exists() {
            if let Some((file_id, hash, _)) = old {
                delete_active_file(&tx, repo.id, &relative, file_id, &hash)?;
                changed += 1;
            }
            continue;
        }

        let Ok(metadata) = std::fs::metadata(&absolute) else {
            continue;
        };
        if !metadata.is_file() {
            continue;
        }
        if metadata.len() > config.max_file_bytes {
            if mark_unavailable(&tx, repo.id, &relative, &old)? {
                changed += 1;
            }
            continue;
        }
        let Ok(bytes) = std::fs::read(&absolute) else {
            continue;
        };
        let hash = hash_bytes(&bytes);
        let Ok(text) = String::from_utf8(bytes) else {
            if mark_unavailable(&tx, repo.id, &relative, &old)? {
                changed += 1;
            }
            continue;
        };

        let (name, evidence) = modules::feature_name(&relative);
        let key = modules::module_key(&name, &evidence);
        let module_id = upsert_module(&tx, repo.id, &key, &name, &evidence)?;

        if let Some((file_id, old_hash, old_module)) = &old
            && old_hash == &hash
        {
            if *old_module != Some(module_id) {
                tx.execute(
                    "UPDATE files SET module_id=?1 WHERE id=?2",
                    params![module_id, file_id],
                )?;
            }
            if processed.is_multiple_of(20) {
                progress(processed);
            }
            continue;
        }

        let parsed = parser::parse_file(&relative, &text, &name);
        let old_fingerprints = match &old {
            Some((file_id, _, _)) => symbol_fingerprints(&tx, *file_id)?,
            None => Vec::new(),
        };
        let file_id = upsert_file(&tx, repo.id, &relative, &text, &hash, &metadata, module_id)?;
        if old.is_some() {
            delete_children(&tx, file_id)?;
        }
        insert_children(&tx, repo.id, file_id, &relative, &name, &parsed)?;

        let change_kind = if old.is_some() { "modified" } else { "added" };
        record_change(
            &tx,
            repo.id,
            &relative,
            &name,
            change_kind,
            old.as_ref().map(|(_, hash, _)| hash.as_str()),
            Some(&hash),
            &old_fingerprints,
            &parsed.symbols,
        )?;
        changed += 1;

        if processed.is_multiple_of(20) {
            progress(processed);
        }
    }

    for missing in missing_roots {
        for (file_id, relative, hash) in indexed_files_under(&tx, repo.id, &missing, true)? {
            if root.join(&relative).exists() {
                continue;
            }
            delete_active_file(&tx, repo.id, &relative, file_id, &hash)?;
            changed += 1;
        }
    }
    for directory in existing_dirs {
        for (file_id, relative, hash) in indexed_files_under(&tx, repo.id, &directory, false)? {
            if root.join(&relative).is_file() {
                continue;
            }
            delete_active_file(&tx, repo.id, &relative, file_id, &hash)?;
            changed += 1;
        }
    }

    recompute_modules(&tx, repo.id)?;
    mark_internal(&tx, repo.id)?;
    mark_cycles(&tx, repo.id)?;
    prune_changes(&tx, repo.id)?;
    let (files, lines) = repo_totals(&tx, repo.id)?;
    tx.commit().context("提交增量事务失败")?;
    drop(conn);

    let duration_ms = started.elapsed().as_millis() as u64;
    let conn = db.write();
    conn.execute(
        "UPDATE repositories SET last_indexed_at=CURRENT_TIMESTAMP WHERE id=?1",
        [repo.id],
    )?;
    conn.execute(
        "INSERT INTO scans(repository_id,kind,files,lines,changed_files,duration_ms)
         VALUES(?1,'incremental',?2,?3,?4,?5)",
        params![
            repo.id,
            files as i64,
            lines as i64,
            changed as i64,
            duration_ms as i64
        ],
    )?;

    Ok(ScanOutcome {
        files,
        lines,
        changed_files: changed,
        duration_ms,
    })
}

fn mark_unavailable(
    tx: &Transaction<'_>,
    repo_id: i64,
    relative: &str,
    old: &Option<(i64, String, Option<i64>)>,
) -> Result<bool> {
    let Some((file_id, hash, _)) = old else {
        return Ok(false);
    };
    delete_active_file(tx, repo_id, relative, *file_id, hash)?;
    Ok(true)
}

fn delete_active_file(
    tx: &Transaction<'_>,
    repo_id: i64,
    relative: &str,
    file_id: i64,
    hash: &str,
) -> Result<()> {
    let fingerprints = symbol_fingerprints(tx, file_id)?;
    tx.execute("UPDATE files SET deleted=1 WHERE id=?1", [file_id])?;
    delete_children(tx, file_id)?;
    let (name, _) = modules::feature_name(relative);
    record_change(
        tx,
        repo_id,
        relative,
        &name,
        "deleted",
        Some(hash),
        None,
        &fingerprints,
        &[],
    )?;
    Ok(())
}

fn indexed_files_under(
    tx: &Transaction<'_>,
    repo_id: i64,
    prefix: &str,
    include_exact: bool,
) -> Result<Vec<(i64, String, String)>> {
    let sql = if include_exact {
        "SELECT id,path,content_hash FROM files
         WHERE repository_id=?1 AND deleted=0
           AND (path=?2 OR substr(path,1,length(?2)+1)=?2||'/')
         ORDER BY path"
    } else {
        "SELECT id,path,content_hash FROM files
         WHERE repository_id=?1 AND deleted=0
           AND substr(path,1,length(?2)+1)=?2||'/'
         ORDER BY path"
    };
    let mut stmt = tx.prepare(sql)?;
    let rows = stmt.query_map(params![repo_id, prefix], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

fn load_existing(tx: &Transaction<'_>, repo_id: i64) -> Result<HashMap<String, ExistingFile>> {
    let mut stmt = tx.prepare(
        "SELECT id,path,content_hash,module_id FROM files
         WHERE repository_id=?1 AND deleted=0",
    )?;
    let rows = stmt.query_map([repo_id], |row| {
        Ok((
            row.get::<_, String>(1)?,
            ExistingFile {
                id: row.get(0)?,
                hash: row.get(2)?,
                module_id: row.get(3)?,
            },
        ))
    })?;
    let mut out = HashMap::new();
    for row in rows {
        let (path, file) = row?;
        out.insert(path, file);
    }
    Ok(out)
}

fn upsert_module(
    tx: &Transaction<'_>,
    repo_id: i64,
    key: &str,
    name: &str,
    evidence: &str,
) -> Result<i64> {
    tx.execute(
        "INSERT INTO modules(repository_id,key,name,evidence) VALUES(?1,?2,?3,?4)
         ON CONFLICT(repository_id,key) DO UPDATE SET name=excluded.name,evidence=excluded.evidence",
        params![repo_id, key, name, evidence],
    )?;
    let id = tx.query_row(
        "SELECT id FROM modules WHERE repository_id=?1 AND key=?2",
        params![repo_id, key],
        |row| row.get(0),
    )?;
    Ok(id)
}

fn upsert_file(
    tx: &Transaction<'_>,
    repo_id: i64,
    relative: &str,
    text: &str,
    hash: &str,
    metadata: &std::fs::Metadata,
    module_id: i64,
) -> Result<i64> {
    let extension = extension(relative);
    let language = parser::language_name(extension);
    let lines = text.lines().count() as i64;
    let bytes = text.len() as i64;
    let mtime = modified_seconds(metadata);
    let is_test = modules::is_test_path(relative) as i64;
    let is_generated = modules::is_generated_path(relative) as i64;

    let existing: Option<i64> = tx
        .query_row(
            "SELECT id FROM files WHERE repository_id=?1 AND path=?2",
            params![repo_id, relative],
            |row| row.get(0),
        )
        .optional()?;

    if let Some(file_id) = existing {
        tx.execute(
            "UPDATE files SET language=?1,bytes=?2,lines=?3,content_hash=?4,mtime=?5,
             module_id=?6,is_test=?7,is_generated=?8,deleted=0,indexed_at=CURRENT_TIMESTAMP
             WHERE id=?9",
            params![
                language,
                bytes,
                lines,
                hash,
                mtime,
                module_id,
                is_test,
                is_generated,
                file_id
            ],
        )?;
        Ok(file_id)
    } else {
        tx.execute(
            "INSERT INTO files(repository_id,path,language,bytes,lines,content_hash,mtime,
             module_id,is_test,is_generated,deleted,indexed_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,0,CURRENT_TIMESTAMP)",
            params![
                repo_id,
                relative,
                language,
                bytes,
                lines,
                hash,
                mtime,
                module_id,
                is_test,
                is_generated
            ],
        )?;
        Ok(tx.last_insert_rowid())
    }
}

fn insert_children(
    tx: &Transaction<'_>,
    repo_id: i64,
    file_id: i64,
    relative: &str,
    module_name: &str,
    parsed: &parser::ParsedFile,
) -> Result<()> {
    for symbol in &parsed.symbols {
        tx.execute(
            "INSERT INTO symbols(repository_id,file_id,kind,name,parent,line,end_line,signature,snippet)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![
                repo_id,
                file_id,
                symbol.kind,
                symbol.name,
                symbol.parent,
                symbol.line as i64,
                symbol.end_line as i64,
                symbol.signature,
                symbol.snippet
            ],
        )?;
    }

    for dependency in &parsed.dependencies {
        tx.execute(
            "INSERT INTO dependencies(repository_id,file_id,from_module,to_module,file,line,evidence,confidence,cyclic,internal)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,0,0)",
            params![
                repo_id,
                file_id,
                module_name,
                dependency.to,
                relative,
                dependency.line as i64,
                dependency.evidence,
                dependency.confidence
            ],
        )?;
    }

    for call in &parsed.calls {
        tx.execute(
            "INSERT INTO calls(repository_id,file_id,caller,callee,file,line,certainty)
             VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![
                repo_id,
                file_id,
                call.caller,
                call.callee,
                relative,
                call.line as i64,
                call.certainty
            ],
        )?;
    }

    for mechanism in &parsed.mechanisms {
        tx.execute(
            "INSERT INTO mechanisms(repository_id,file_id,category,evidence,file,line,confidence)
             VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![
                repo_id,
                file_id,
                mechanism.category,
                mechanism.evidence,
                relative,
                mechanism.line as i64,
                mechanism.confidence
            ],
        )?;
    }

    Ok(())
}

fn delete_children(tx: &Transaction<'_>, file_id: i64) -> Result<()> {
    tx.execute("DELETE FROM symbols WHERE file_id=?1", [file_id])?;
    tx.execute("DELETE FROM dependencies WHERE file_id=?1", [file_id])?;
    tx.execute("DELETE FROM calls WHERE file_id=?1", [file_id])?;
    tx.execute("DELETE FROM mechanisms WHERE file_id=?1", [file_id])?;
    Ok(())
}

fn symbol_fingerprints(
    tx: &Transaction<'_>,
    file_id: i64,
) -> Result<Vec<(String, String, String)>> {
    let mut stmt = tx.prepare("SELECT kind,name,signature FROM symbols WHERE file_id=?1")?;
    let rows = stmt.query_map([file_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn record_change(
    tx: &Transaction<'_>,
    repo_id: i64,
    relative: &str,
    module: &str,
    kind: &str,
    old_hash: Option<&str>,
    new_hash: Option<&str>,
    old_symbols: &[(String, String, String)],
    new_symbols: &[parser::SymbolRow],
) -> Result<()> {
    let old_map: BTreeMap<String, String> = old_symbols
        .iter()
        .map(|(kind, name, signature)| (format!("{kind} {name}"), signature.clone()))
        .collect();
    let new_map: BTreeMap<String, String> = new_symbols
        .iter()
        .map(|symbol| {
            (
                format!("{} {}", symbol.kind, symbol.name),
                symbol.signature.clone(),
            )
        })
        .collect();

    let added: Vec<String> = new_map
        .keys()
        .filter(|key| !old_map.contains_key(*key))
        .cloned()
        .collect();
    let removed: Vec<String> = old_map
        .keys()
        .filter(|key| !new_map.contains_key(*key))
        .cloned()
        .collect();
    let changed: Vec<String> = new_map
        .iter()
        .filter(|(key, signature)| {
            old_map
                .get(*key)
                .map(|old| old != *signature)
                .unwrap_or(false)
        })
        .map(|(key, _)| key.clone())
        .collect();

    tx.execute(
        "INSERT INTO changes(repository_id,path,module,kind,old_hash,new_hash,
         symbols_added,symbols_removed,symbols_changed)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![
            repo_id,
            relative,
            module,
            kind,
            old_hash,
            new_hash,
            serde_json::to_string(&added)?,
            serde_json::to_string(&removed)?,
            serde_json::to_string(&changed)?
        ],
    )?;
    Ok(())
}

fn recompute_modules(tx: &Transaction<'_>, repo_id: i64) -> Result<()> {
    tx.execute(
        "UPDATE modules SET
           file_count=(SELECT COUNT(*) FROM files f WHERE f.module_id=modules.id AND f.deleted=0),
           symbol_count=(SELECT COUNT(*) FROM symbols s JOIN files f ON s.file_id=f.id
                         WHERE f.module_id=modules.id AND s.deleted=0 AND f.deleted=0),
           updated_at=CURRENT_TIMESTAMP
         WHERE repository_id=?1",
        [repo_id],
    )?;
    tx.execute(
        "DELETE FROM modules WHERE repository_id=?1
         AND id NOT IN (
           SELECT DISTINCT module_id FROM files
           WHERE repository_id=?1 AND module_id IS NOT NULL AND deleted=0
         )",
        [repo_id],
    )?;
    Ok(())
}

fn mark_internal(tx: &Transaction<'_>, repo_id: i64) -> Result<()> {
    tx.execute(
        "UPDATE dependencies SET internal =
           CASE WHEN EXISTS(
             SELECT 1 FROM modules m
             WHERE m.repository_id=dependencies.repository_id AND m.name=dependencies.to_module
           ) THEN 1 ELSE 0 END
         WHERE repository_id=?1",
        [repo_id],
    )?;
    Ok(())
}

fn mark_cycles(tx: &Transaction<'_>, repo_id: i64) -> Result<()> {
    let mut edges: Vec<(i64, String, String)> = Vec::new();
    {
        let mut stmt =
            tx.prepare("SELECT id,from_module,to_module FROM dependencies WHERE repository_id=?1")?;
        let rows = stmt.query_map([repo_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        for row in rows {
            edges.push(row?);
        }
    }
    if edges.is_empty() {
        return Ok(());
    }

    let mut graph: HashMap<String, Vec<String>> = HashMap::new();
    let mut nodes: BTreeSet<String> = BTreeSet::new();
    for (_, from, to) in &edges {
        graph.entry(from.clone()).or_default().push(to.clone());
        nodes.insert(from.clone());
        nodes.insert(to.clone());
    }

    let mut visited: HashSet<String> = HashSet::new();
    let mut order: Vec<String> = Vec::new();
    for node in &nodes {
        if visited.contains(node) {
            continue;
        }
        visited.insert(node.clone());
        let mut stack: Vec<(String, usize)> = vec![(node.clone(), 0)];
        while let Some((current, index)) = stack.last_mut() {
            let neighbors = graph
                .get(current.as_str())
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            if *index < neighbors.len() {
                let next = neighbors[*index].clone();
                *index += 1;
                if visited.insert(next.clone()) {
                    stack.push((next, 0));
                }
            } else {
                order.push(current.clone());
                stack.pop();
            }
        }
    }

    let mut reverse: HashMap<String, Vec<String>> = HashMap::new();
    for (from, targets) in &graph {
        for target in targets {
            reverse
                .entry(target.clone())
                .or_default()
                .push(from.clone());
        }
    }

    let mut component: HashMap<String, usize> = HashMap::new();
    let mut component_sizes: Vec<usize> = Vec::new();
    for node in order.iter().rev() {
        if component.contains_key(node) {
            continue;
        }
        let id = component_sizes.len();
        let mut size = 0usize;
        let mut stack = vec![node.clone()];
        component.insert(node.clone(), id);
        while let Some(current) = stack.pop() {
            size += 1;
            if let Some(neighbors) = reverse.get(&current) {
                for next in neighbors {
                    if !component.contains_key(next) {
                        component.insert(next.clone(), id);
                        stack.push(next.clone());
                    }
                }
            }
        }
        component_sizes.push(size);
    }

    let mut update = tx.prepare("UPDATE dependencies SET cyclic=?1 WHERE id=?2")?;
    for (id, from, to) in edges {
        let from_component = component.get(&from).copied().unwrap_or(usize::MAX);
        let to_component = component.get(&to).copied().unwrap_or(usize::MAX);
        let cyclic = from_component == to_component
            && (from == to || component_sizes.get(from_component).copied().unwrap_or(0) > 1);
        update.execute(params![cyclic as i64, id])?;
    }
    Ok(())
}

fn prune_changes(tx: &Transaction<'_>, repo_id: i64) -> Result<()> {
    tx.execute(
        "DELETE FROM changes WHERE repository_id=?1 AND id NOT IN (
           SELECT id FROM changes WHERE repository_id=?1 ORDER BY id DESC LIMIT 2000
         )",
        [repo_id],
    )?;
    Ok(())
}

fn repo_totals(conn: &Connection, repo_id: i64) -> Result<(usize, usize)> {
    let files: i64 = conn.query_row(
        "SELECT COUNT(*) FROM files WHERE repository_id=?1 AND deleted=0",
        [repo_id],
        |row| row.get(0),
    )?;
    let lines: i64 = conn.query_row(
        "SELECT COALESCE(SUM(lines),0) FROM files WHERE repository_id=?1 AND deleted=0",
        [repo_id],
        |row| row.get(0),
    )?;
    Ok((files as usize, lines as usize))
}

fn walk_files(root: &Path, config: &Config) -> Result<Vec<PathBuf>> {
    let started = Instant::now();
    let root_owned = root.to_path_buf();
    let max_bytes = config.max_file_bytes;
    let mut builder = ignore::WalkBuilder::new(root);
    builder
        .hidden(false)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .follow_links(false)
        .filter_entry(move |entry| {
            !modules::is_ignored_abs(&root_owned, entry.path())
                && entry
                    .path()
                    .metadata()
                    .map(|metadata| metadata.len() <= max_bytes || metadata.is_dir())
                    .unwrap_or(true)
        });

    let mut out = Vec::new();
    let mut visited = 0usize;
    for entry in builder.build().flatten() {
        visited += 1;
        if visited > MAX_WALK_ENTRIES {
            anyhow::bail!(
                "仓库目录条目超过 {}，已停止扫描；请选择具体工程根目录",
                MAX_WALK_ENTRIES
            );
        }
        if started.elapsed() > MAX_WALK_DURATION {
            anyhow::bail!(
                "仓库目录遍历超过 {} 秒，已停止扫描；请选择具体工程根目录",
                MAX_WALK_DURATION.as_secs()
            );
        }
        if !entry
            .file_type()
            .map(|kind| kind.is_file())
            .unwrap_or(false)
        {
            continue;
        }
        if modules::is_ignored_abs(root, entry.path()) {
            continue;
        }
        if let Ok(metadata) = entry.path().metadata()
            && metadata.len() > config.max_file_bytes
        {
            continue;
        }
        out.push(entry.into_path());
        if out.len() > MAX_SCAN_FILES {
            anyhow::bail!(
                "仓库可索引文件超过 {}，已停止扫描；请选择具体工程根目录",
                MAX_SCAN_FILES
            );
        }
    }
    out.sort();
    Ok(out)
}

fn relative_path(root: &Path, path: &Path) -> Option<String> {
    path.strip_prefix(root)
        .ok()
        .map(|relative| relative.to_string_lossy().replace('\\', "/"))
        .filter(|relative| !relative.is_empty())
}

fn hash_bytes(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn modified_seconds(metadata: &std::fs::Metadata) -> i64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

fn extension(path: &str) -> &str {
    path.rsplit('.').next().unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn config(data_dir: PathBuf) -> Config {
        Config {
            data_dir,
            host: "127.0.0.1".to_string(),
            port: 0,
            watch: false,
            debounce_ms: 50,
            max_file_bytes: 1_000_000,
            auth_token: None,
        }
    }

    #[test]
    fn indexes_full_and_incremental_changes() {
        let temp = tempfile::tempdir().unwrap();
        let repo_root = temp.path().join("repo");
        fs::create_dir_all(repo_root.join("src/orders")).unwrap();
        let source_path = repo_root.join("src/orders/orders.rs");
        fs::write(&source_path, "pub fn create() { save(); }\nfn save() {}\n").unwrap();

        let db = Db::open(&temp.path().join("index.sqlite3")).unwrap();
        let cfg = config(temp.path().to_path_buf());
        let repo = {
            let conn = db.write();
            crate::core::db::upsert_repo(&conn, &repo_root.to_string_lossy(), "repo").unwrap()
        };

        let outcome = full_scan(&db, &cfg, &repo, |_| {}).unwrap();
        assert_eq!(outcome.files, 1);

        let (symbols, modules): (i64, i64) = {
            let conn = db.read();
            (
                conn.query_row("SELECT COUNT(*) FROM symbols", [], |row| row.get(0))
                    .unwrap(),
                conn.query_row("SELECT COUNT(*) FROM modules", [], |row| row.get(0))
                    .unwrap(),
            )
        };
        assert!(symbols >= 2);
        assert_eq!(modules, 1);
        let initial_changes: i64 = {
            let conn = db.read();
            conn.query_row("SELECT COUNT(*) FROM changes", [], |row| row.get(0))
                .unwrap()
        };
        assert_eq!(initial_changes, 0);

        fs::write(
            &source_path,
            "pub fn create() { save(); }\nfn save() {}\npub fn remove() {}\n",
        )
        .unwrap();
        let outcome = scan_paths(&db, &cfg, &repo, &[source_path], |_| {}).unwrap();
        assert_eq!(outcome.changed_files, 1);

        let conn = db.read();
        let added: String = conn
            .query_row(
                "SELECT symbols_added FROM changes ORDER BY id DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(added.contains("remove"));
        let symbol_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM symbols", [], |row| row.get(0))
            .unwrap();
        assert!(symbol_count >= 3);
    }

    #[test]
    fn keeps_index_when_repository_root_disappears() {
        let temp = tempfile::tempdir().unwrap();
        let repo_root = temp.path().join("repo");
        fs::create_dir_all(repo_root.join("src")).unwrap();
        fs::write(repo_root.join("src/a.rs"), "pub fn a() {}\n").unwrap();

        let db = Db::open(&temp.path().join("index.sqlite3")).unwrap();
        let cfg = config(temp.path().to_path_buf());
        let repo = {
            let conn = db.write();
            crate::core::db::upsert_repo(&conn, &repo_root.to_string_lossy(), "repo").unwrap()
        };
        assert_eq!(full_scan(&db, &cfg, &repo, |_| {}).unwrap().files, 1);

        fs::remove_dir_all(&repo_root).unwrap();
        assert!(full_scan(&db, &cfg, &repo, |_| {}).is_err());
        let conn = db.read();
        let files: i64 = conn
            .query_row("SELECT COUNT(*) FROM files WHERE deleted=0", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(files, 1);
    }

    #[test]
    fn removes_directory_tree_on_incremental_delete() {
        let temp = tempfile::tempdir().unwrap();
        let repo_root = temp.path().join("repo");
        fs::create_dir_all(repo_root.join("src/orders/nested")).unwrap();
        fs::create_dir_all(repo_root.join("src/users")).unwrap();
        fs::write(repo_root.join("src/orders/a.rs"), "pub fn a() {}\n").unwrap();
        fs::write(repo_root.join("src/orders/nested/b.rs"), "pub fn b() {}\n").unwrap();
        fs::write(repo_root.join("src/users/u.rs"), "pub fn u() {}\n").unwrap();

        let db = Db::open(&temp.path().join("index.sqlite3")).unwrap();
        let cfg = config(temp.path().to_path_buf());
        let repo = {
            let conn = db.write();
            crate::core::db::upsert_repo(&conn, &repo_root.to_string_lossy(), "repo").unwrap()
        };
        let initial = full_scan(&db, &cfg, &repo, |_| {}).unwrap();
        assert_eq!(initial.files, 3);

        let orders = repo_root.join("src/orders");
        fs::remove_dir_all(&orders).unwrap();
        let outcome = scan_paths(&db, &cfg, &repo, &[orders], |_| {}).unwrap();
        assert_eq!(outcome.changed_files, 2);
        assert_eq!(outcome.files, 1);

        let conn = db.read();
        let modules: i64 = conn
            .query_row("SELECT COUNT(*) FROM modules", [], |row| row.get(0))
            .unwrap();
        assert_eq!(modules, 1);
        let deleted: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM changes WHERE kind='deleted'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(deleted, 2);
    }
}
