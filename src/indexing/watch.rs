use crate::core::model::Repo;
use crate::indexing::indexer::Indexer;
use crate::indexing::modules;
use anyhow::{Context, Result};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

#[derive(Clone)]
pub struct WatcherRegistry {
    watchers: Arc<Mutex<HashMap<i64, RecommendedWatcher>>>,
}

impl WatcherRegistry {
    pub fn new() -> Self {
        Self {
            watchers: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn is_watching(&self, repository_id: i64) -> bool {
        self.watchers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .contains_key(&repository_id)
    }

    pub fn start(&self, repo: &Repo, indexer: Indexer, debounce_ms: u64) -> Result<()> {
        if self.is_watching(repo.id) {
            return Ok(());
        }
        let root = std::fs::canonicalize(&repo.path)
            .with_context(|| format!("无法监听仓库目录 {}", repo.path))?;
        let (sender, receiver) = mpsc::channel::<PathBuf>();
        let mut watcher =
            notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
                let Ok(event) = result else {
                    return;
                };
                if matches!(event.kind, EventKind::Access(_)) {
                    return;
                }
                for path in event.paths {
                    let _ = sender.send(path);
                }
            })?;
        watcher.watch(&root, RecursiveMode::Recursive)?;

        let thread_root = root.clone();
        let repository_id = repo.id;
        std::thread::Builder::new()
            .name(format!("rkl-watch-{repository_id}"))
            .spawn(move || {
                debounce_loop(receiver, thread_root, repository_id, indexer, debounce_ms);
            })
            .context("无法启动监听线程")?;

        self.watchers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(repo.id, watcher);
        Ok(())
    }

    pub fn stop(&self, repository_id: i64) {
        self.watchers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(&repository_id);
    }
}

fn debounce_loop(
    receiver: mpsc::Receiver<PathBuf>,
    root: PathBuf,
    repository_id: i64,
    indexer: Indexer,
    debounce_ms: u64,
) {
    loop {
        let first = match receiver.recv() {
            Ok(path) => path,
            Err(_) => return,
        };
        let mut batch: HashSet<PathBuf> = HashSet::new();
        batch.insert(first);

        loop {
            match receiver.recv_timeout(Duration::from_millis(debounce_ms)) {
                Ok(path) => {
                    batch.insert(path);
                }
                Err(mpsc::RecvTimeoutError::Timeout) => break,
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
        }

        let paths: Vec<PathBuf> = batch
            .into_iter()
            .filter(|path| !skip_path(&root, path))
            .collect();
        if !paths.is_empty() {
            indexer.paths(repository_id, paths);
        }
    }
}

fn skip_path(root: &Path, path: &Path) -> bool {
    if path == root {
        return true;
    }
    if modules::is_ignored_abs(root, path) {
        return true;
    }
    if let Some(name) = path.file_name().and_then(|name| name.to_str())
        && (name == ".DS_Store"
            || name.starts_with("codeinfo.sqlite3")
            || name.starts_with("repo-knowledge-lite.sqlite3"))
    {
        return true;
    }
    false
}

impl Default for WatcherRegistry {
    fn default() -> Self {
        Self::new()
    }
}
