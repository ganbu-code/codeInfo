use crate::core::config::Config;
use crate::core::db::{self, Db};
use crate::core::events::EventHub;
use crate::core::model::Repo;
use crate::indexing::scan;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct Indexer {
    db: Arc<Db>,
    config: Arc<Config>,
    events: EventHub,
    handle: tokio::runtime::Handle,
    running: Arc<Mutex<HashSet<i64>>>,
    pending: Arc<Mutex<HashMap<i64, HashSet<PathBuf>>>>,
}

impl Indexer {
    pub fn new(
        db: Arc<Db>,
        config: Arc<Config>,
        events: EventHub,
        handle: tokio::runtime::Handle,
    ) -> Self {
        Self {
            db,
            config,
            events,
            handle,
            running: Arc::new(Mutex::new(HashSet::new())),
            pending: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn is_scanning(&self, repository_id: i64) -> bool {
        self.running
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .contains(&repository_id)
    }

    pub fn full(&self, repo: Repo) {
        let repository_id = repo.id;
        if !self.begin(repository_id) {
            return;
        }
        let this = self.clone();
        self.handle.spawn_blocking(move || this.run_full(repo));
    }

    pub fn paths(&self, repository_id: i64, paths: Vec<PathBuf>) {
        let paths: HashSet<PathBuf> = paths.into_iter().collect();
        if paths.is_empty() {
            return;
        }
        if !self.begin(repository_id) {
            self.pending
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .entry(repository_id)
                .or_default()
                .extend(paths);
            return;
        }
        let this = self.clone();
        self.handle
            .spawn_blocking(move || this.run_paths(repository_id, paths));
    }

    fn begin(&self, repository_id: i64) -> bool {
        self.running
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(repository_id)
    }

    fn finish(&self, repository_id: i64) {
        self.running
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(&repository_id);
    }

    fn drain_pending(&self, repository_id: i64) {
        let pending = self
            .pending
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(&repository_id);
        if let Some(paths) = pending
            && !paths.is_empty()
        {
            self.paths(repository_id, paths.into_iter().collect());
        }
    }

    fn run_full(&self, repo: Repo) {
        let repository_id = repo.id;
        let events = self.events.clone();
        events.emit(
            "scan_started",
            repository_id,
            payload(json!({"kind": "full"})),
        );

        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            scan::full_scan(&self.db, &self.config, &repo, |processed| {
                if processed % 25 == 0 {
                    events.emit(
                        "progress",
                        repository_id,
                        payload(json!({"kind": "full", "files_processed": processed})),
                    );
                }
            })
        }));

        self.finish(repository_id);
        match result {
            Ok(Ok(outcome)) => {
                events.emit(
                    "scan_completed",
                    repository_id,
                    payload(json!({
                        "kind": "full",
                        "files": outcome.files,
                        "lines": outcome.lines,
                        "changed_files": outcome.changed_files,
                        "duration_ms": outcome.duration_ms,
                    })),
                );
                if outcome.changed_files > 0 {
                    events.emit(
                        "files_changed",
                        repository_id,
                        payload(json!({"kind": "full", "changed_files": outcome.changed_files})),
                    );
                }
            }
            Ok(Err(error)) => {
                eprintln!("[scan:full:{repository_id}] {error:#}");
                events.emit(
                    "error",
                    repository_id,
                    payload(json!({"kind": "full", "message": error.to_string()})),
                );
            }
            Err(_) => {
                eprintln!("[scan:full:{repository_id}] 扫描线程异常退出");
                events.emit(
                    "error",
                    repository_id,
                    payload(json!({"kind": "full", "message": "扫描线程异常退出"})),
                );
            }
        }
        self.drain_pending(repository_id);
    }

    fn run_paths(&self, repository_id: i64, paths: HashSet<PathBuf>) {
        let repo = {
            let conn = self.db.read();
            db::get_repo(&conn, repository_id).ok().flatten()
        };
        let Some(repo) = repo else {
            self.finish(repository_id);
            return;
        };

        let events = self.events.clone();
        let path_list: Vec<PathBuf> = paths.into_iter().collect();
        events.emit(
            "scan_started",
            repository_id,
            payload(json!({"kind": "incremental", "files_queued": path_list.len()})),
        );

        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            scan::scan_paths(&self.db, &self.config, &repo, &path_list, |processed| {
                if processed % 20 == 0 {
                    events.emit(
                        "progress",
                        repository_id,
                        payload(json!({"kind": "incremental", "files_processed": processed})),
                    );
                }
            })
        }));

        self.finish(repository_id);
        match result {
            Ok(Ok(outcome)) => {
                events.emit(
                    "scan_completed",
                    repository_id,
                    payload(json!({
                        "kind": "incremental",
                        "files": outcome.files,
                        "lines": outcome.lines,
                        "changed_files": outcome.changed_files,
                        "duration_ms": outcome.duration_ms,
                    })),
                );
                if outcome.changed_files > 0 {
                    events.emit(
                        "files_changed",
                        repository_id,
                        payload(json!({
                            "kind": "incremental",
                            "changed_files": outcome.changed_files,
                        })),
                    );
                }
            }
            Ok(Err(error)) => {
                eprintln!("[scan:incremental:{repository_id}] {error:#}");
                events.emit(
                    "error",
                    repository_id,
                    payload(json!({"kind": "incremental", "message": error.to_string()})),
                );
            }
            Err(_) => {
                eprintln!("[scan:incremental:{repository_id}] 增量任务异常退出");
                events.emit(
                    "error",
                    repository_id,
                    payload(json!({"kind": "incremental", "message": "增量任务异常退出"})),
                );
            }
        }
        self.drain_pending(repository_id);
    }
}

fn payload(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}
