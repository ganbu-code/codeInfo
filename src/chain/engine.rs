use anyhow::Result;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::core::db::Db;
use crate::core::model::Repo;
use crate::frontend::java::{ChainEntry, ChainView, JavaProject};

#[derive(Clone, Default)]
pub struct ChainEngine {
    cache: Arc<Mutex<HashMap<i64, CachedProject>>>,
    build_lock: Arc<Mutex<()>>,
    stats: Arc<Mutex<ChainCacheStats>>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ChainCacheStats {
    pub projects: usize,
    pub hits: u64,
    pub misses: u64,
}

struct CachedProject {
    signature: String,
    project: Arc<JavaProject>,
}

impl ChainEngine {
    pub fn entries(&self, db: &Db, repo: &Repo) -> Result<Vec<ChainEntry>> {
        Ok(self.project(db, repo)?.entries())
    }

    pub fn chain(&self, db: &Db, repo: &Repo, entry_id: &str) -> Result<Option<ChainView>> {
        Ok(self.project(db, repo)?.chain(entry_id))
    }

    /// 绕过签名缓存，按当前工作区源码重新解析。审阅基线/冻结必须用它：
    /// 文件监听可能还没把本轮改动写进索引，缓存可能仍是上一轮的项目。
    pub fn fresh_project(&self, db: &Db, repo: &Repo) -> Result<Arc<JavaProject>> {
        let files = {
            let conn = db.read();
            let mut stmt = conn.prepare(
                "SELECT path FROM files
                 WHERE repository_id=?1 AND deleted=0 AND language='Java'
                 ORDER BY path",
            )?;
            let rows = stmt.query_map([repo.id], |row| row.get::<_, String>(0))?;
            let mut files = Vec::new();
            for row in rows {
                files.push(row?);
            }
            files
        };
        Ok(Arc::new(JavaProject::from_paths(
            std::path::Path::new(&repo.path),
            &files,
        )))
    }

    /// Java 语义图 + JVM 模型共用同一个带签名缓存的构建结果。
    pub fn project(&self, db: &Db, repo: &Repo) -> Result<Arc<JavaProject>> {
        let files = {
            let conn = db.read();
            let mut stmt = conn.prepare(
                "SELECT path FROM files
                 WHERE repository_id=?1 AND deleted=0 AND language='Java'
                 ORDER BY path",
            )?;
            let rows = stmt.query_map([repo.id], |row| row.get::<_, String>(0))?;
            let mut files = Vec::new();
            for row in rows {
                files.push(row?);
            }
            files
        };
        let signature = format!(
            "{}:{}:{}",
            repo.last_indexed_at.clone().unwrap_or_default(),
            files.len(),
            files.first().cloned().unwrap_or_default()
        );
        if let Ok(cache) = self.cache.lock()
            && let Some(cached) = cache.get(&repo.id)
            && cached.signature == signature
        {
            let project = cached.project.clone();
            drop(cache);
            if let Ok(mut stats) = self.stats.lock() {
                stats.hits += 1;
            }
            return Ok(project);
        }

        // 同一仓库的首次打开会同时触发 /features、/brief、/runtime 等多个请求。
        // 串行化冷构建，避免每个请求都重新解析整棵 Java 语法树。
        let _build = self
            .build_lock
            .lock()
            .map_err(|_| anyhow::anyhow!("工程构建锁已损坏"))?;
        if let Ok(cache) = self.cache.lock()
            && let Some(cached) = cache.get(&repo.id)
            && cached.signature == signature
        {
            let project = cached.project.clone();
            drop(cache);
            if let Ok(mut stats) = self.stats.lock() {
                stats.hits += 1;
            }
            return Ok(project);
        }
        if let Ok(mut stats) = self.stats.lock() {
            stats.misses += 1;
        }
        let project = Arc::new(JavaProject::from_paths(
            std::path::Path::new(&repo.path),
            &files,
        ));
        if let Ok(mut cache) = self.cache.lock() {
            cache.insert(
                repo.id,
                CachedProject {
                    signature,
                    project: project.clone(),
                },
            );
        }
        Ok(project)
    }

    pub fn cache_stats(&self) -> ChainCacheStats {
        let projects = self.cache.lock().map(|cache| cache.len()).unwrap_or(0);
        let mut stats = self
            .stats
            .lock()
            .map(|stats| stats.clone())
            .unwrap_or_default();
        stats.projects = projects;
        stats
    }
}
