use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path as AxumPath, Query, Request, State};
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, params, params_from_iter};
use serde::{Deserialize, Serialize};
use serde_json::{Value as JsonValue, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use tokio::sync::broadcast;

use crate::chain::engine::{ChainCacheStats, ChainEngine};
use crate::core::agent_setup;
use crate::core::config::Config;
use crate::core::db::{self, Db};
use crate::core::discover;
use crate::core::dsh;
use crate::core::dsh_setup;
use crate::core::events::{EventHub, now_ms};
use crate::core::git;
use crate::core::git_map::{GitMap, git_map_filtered};
use crate::core::model::*;
use crate::frontend::activity;
use crate::frontend::brief;
use crate::frontend::catalog;
use crate::frontend::cfg::CfgGraph;
use crate::frontend::dossier;
use crate::frontend::flow::FlowGraph;
use crate::frontend::impact;
use crate::frontend::java::{ChainEntry, ChainView};
use crate::frontend::jvm::{JvmCacheStats, JvmCall, JvmClass, JvmField, JvmMethod};
use crate::frontend::jvm_exec;
use crate::frontend::python::{PythonProject, attach_consumers};
use crate::frontend::review;
use crate::frontend::runtime;
use crate::frontend::schema;
use crate::indexing::indexer::Indexer;
use crate::indexing::watch::WatcherRegistry;

const CONFIG_FILES: &[&str] = &[
    "Cargo.toml",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "settings.gradle",
    "package.json",
    "go.mod",
    "pyproject.toml",
    "requirements.txt",
    "composer.json",
    "Gemfile",
    "CMakeLists.txt",
    "Makefile",
    "Dockerfile",
    "docker-compose.yml",
    "docker-compose.yaml",
];

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Db>,
    pub config: Arc<Config>,
    pub events: EventHub,
    pub indexer: Indexer,
    pub watchers: WatcherRegistry,
    pub chains: ChainEngine,
}

impl AppState {
    /// 创建进程内状态；HTTP 入口和 MCP stdio 入口共用，避免两套初始化漂移。
    pub fn from_config(config: Arc<Config>) -> anyhow::Result<Self> {
        let db = Arc::new(Db::open(&config.db_path())?);
        let events = EventHub::new();
        let indexer = Indexer::new(
            db.clone(),
            config.clone(),
            events.clone(),
            tokio::runtime::Handle::current(),
        );
        Ok(Self {
            db,
            config,
            events,
            indexer,
            watchers: WatcherRegistry::new(),
            chains: ChainEngine::default(),
        })
    }

    pub fn bootstrap(&self) {
        let repos = {
            let conn = self.db.read();
            db::all_repos(&conn).unwrap_or_default()
        };
        for repo in repos {
            if discover::is_unsafe_repo(Path::new(&repo.path)) {
                eprintln!(
                    "[repo:{}] 跳过系统根目录或用户主目录：{}",
                    repo.id, repo.path
                );
                continue;
            }
            if self.config.watch
                && let Err(error) =
                    self.watchers
                        .start(&repo, self.indexer.clone(), self.config.debounce_ms)
            {
                eprintln!("[watch:{}] {error:#}", repo.id);
            }
            let needs_index = {
                let conn = self.db.read();
                let files: i64 = conn
                    .query_row(
                        "SELECT COUNT(*) FROM files WHERE repository_id=?1 AND deleted=0",
                        [repo.id],
                        |row| row.get(0),
                    )
                    .unwrap_or(0);
                repo.last_indexed_at.is_none() || files == 0
            };
            if needs_index {
                self.indexer.full(repo.clone());
            }
        }
    }
}

pub fn router(state: AppState) -> Router {
    let guard_state = state.clone();
    Router::new()
        .route("/logo.svg", get(logo_svg))
        .route("/favicon.png", get(favicon_png))
        .route("/api/health", get(health))
        .route("/api/git-hook/pre-commit", get(git_hook_pre_commit))
        .route("/api/repositories", get(list_repositories).post(register))
        .route("/api/repositories/discover", get(discover_repositories))
        .route("/api/repositories/{id}", delete(delete_repository))
        .route("/api/repositories/{id}/scan", post(scan))
        .route("/api/repositories/{id}/overview", get(overview))
        .route("/api/repositories/{id}/git-map", get(get_git_map))
        .route("/api/repositories/{id}/brief", get(brief))
        .route("/api/repositories/{id}/runtime", get(runtime))
        .route("/api/repositories/{id}/tables", get(tables))
        .route("/api/repositories/{id}/impact", get(impact))
        .route("/api/repositories/{id}/modules", get(list_modules))
        .route(
            "/api/repositories/{id}/modules/{module_id}",
            get(module_detail),
        )
        .route("/api/repositories/{id}/symbols", get(search_symbols))
        .route("/api/repositories/{id}/changes", get(list_changes))
        .route("/api/repositories/{id}/dsh-events", get(list_dsh_events))
        .route("/api/repositories/{id}/dsh-turns", get(list_dsh_turns))
        .route("/api/repositories/{id}/capabilities", get(capabilities))
        .route(
            "/api/repositories/{id}/analyzer-metrics",
            get(analyzer_metrics),
        )
        .route("/api/repositories/{id}/review", get(get_review))
        .route("/api/repositories/{id}/review/file", get(get_review_file))
        .route("/api/repositories/{id}/reviews/turn", get(get_turn_review))
        .route(
            "/api/repositories/{id}/reviews/turn/file",
            get(get_turn_review_file),
        )
        .route(
            "/api/repositories/{id}/reviews/commit",
            get(get_commit_review),
        )
        .route("/api/repositories/{id}/dossier", get(get_dossier))
        .route(
            "/api/repositories/{id}/dossier/summaries",
            get(get_dossier_summaries),
        )
        .route(
            "/api/repositories/{id}/dossier/report",
            get(get_dossier_report),
        )
        .route(
            "/api/repositories/{id}/reviews/commit/file",
            get(get_commit_review_file),
        )
        .route("/api/dsh/events", post(ingest_dsh_event))
        .route("/api/dsh/status", get(dsh_status))
        .route(
            "/api/dsh/setup",
            get(dsh_setup_probe).post(install_dsh_setup),
        )
        .route("/api/agents/setup", get(agent_setup_probe))
        .route("/api/agents/setup/{agent}", post(install_agent_setup))
        .route("/api/repositories/{id}/entrypoints", get(list_entrypoints))
        .route("/api/repositories/{id}/features", get(list_features))
        .route(
            "/api/repositories/{id}/features/alias",
            put(set_feature_alias),
        )
        .route(
            "/api/repositories/{id}/features/artifacts",
            get(feature_artifacts),
        )
        .route("/api/repositories/{id}/feature", get(feature_detail))
        .route("/api/repositories/{id}/chains", get(get_chain))
        .route("/api/repositories/{id}/flow", get(get_flow))
        .route("/api/repositories/{id}/python-flow", get(get_python_flow))
        .route("/api/repositories/{id}/cfg", get(get_cfg))
        .route("/api/repositories/{id}/jvm", get(list_jvm_classes))
        .route("/api/repositories/{id}/jvm/class", get(get_jvm_class))
        .route("/api/repositories/{id}/jvm/tree", get(get_jvm_tree))
        .route("/api/repositories/{id}/jvm/trace", get(get_jvm_trace))
        .route("/api/repositories/{id}/source", get(source))
        .route("/api/ws", get(ws))
        .route("/", get(index))
        .route("/app.js", get(app_js))
        .route("/style.css", get(style_css))
        .layer(middleware::from_fn_with_state(guard_state, security_guard))
        .with_state(state)
}

async fn security_guard(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let headers = request.headers();
    let host = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .or_else(|| request.uri().host());
    let Some(host) = host else {
        return forbidden("缺少 Host 头，拒绝请求");
    };
    if !host_allowed(host, &state.config) {
        return forbidden("Host 不在允许列表，拒绝请求");
    }
    if let Some(origin) = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok())
        && !origin_allowed(origin, &state.config)
    {
        return forbidden("Origin 不在允许列表，拒绝请求");
    }
    if headers
        .get("sec-fetch-site")
        .and_then(|value| value.to_str().ok())
        == Some("cross-site")
    {
        return forbidden("拒绝跨站请求");
    }
    if !state.config.is_loopback_host() {
        let expected = state.config.auth_token.as_deref();
        if !token_allowed(headers, expected) {
            return unauthorized("需要有效的 CODEINFO_AUTH_TOKEN");
        }
    }
    next.run(request).await
}

fn forbidden(message: &str) -> Response {
    (StatusCode::FORBIDDEN, message.to_string()).into_response()
}

fn unauthorized(message: &str) -> Response {
    let mut response = (StatusCode::UNAUTHORIZED, message.to_string()).into_response();
    response.headers_mut().insert(
        header::WWW_AUTHENTICATE,
        "Bearer"
            .parse()
            .unwrap_or_else(|_| header::HeaderValue::from_static("Bearer")),
    );
    response
}

fn host_allowed(host: &str, config: &Config) -> bool {
    let Some((name, port)) = split_host(host) else {
        return false;
    };
    if let Some(port) = port
        && port != config.port
    {
        return false;
    }
    let name = name.trim_matches(|character| character == '[' || character == ']');
    let configured = config
        .host
        .trim_matches(|character| character == '[' || character == ']');
    name.eq_ignore_ascii_case("localhost")
        || name == "127.0.0.1"
        || name == "::1"
        || name.eq_ignore_ascii_case(configured)
        || (config.auth_token.is_some()
            && name
                .parse::<std::net::IpAddr>()
                .is_ok_and(|address| !address.is_loopback()))
}

fn split_host(host: &str) -> Option<(&str, Option<u16>)> {
    if host.starts_with('[') {
        let end = host.find(']')?;
        let name = &host[..=end];
        let rest = &host[end + 1..];
        if rest.is_empty() {
            return Some((name, None));
        }
        let port = rest.strip_prefix(':')?.parse().ok()?;
        return Some((name, Some(port)));
    }
    match host.rsplit_once(':') {
        Some((name, port)) if !name.is_empty() && !name.contains(':') => {
            Some((name, Some(port.parse().ok()?)))
        }
        _ => Some((host, None)),
    }
}

fn origin_allowed(origin: &str, config: &Config) -> bool {
    if origin == "null" {
        return false;
    }
    let Ok(uri) = origin.parse::<Uri>() else {
        return false;
    };
    let Some(scheme) = uri.scheme_str() else {
        return false;
    };
    if scheme != "http" && scheme != "https" {
        return false;
    }
    let Some(host) = uri.host() else {
        return false;
    };
    let port = uri
        .port_u16()
        .unwrap_or(if scheme == "https" { 443 } else { 80 });
    port == config.port && host_allowed(host, config)
}

fn token_allowed(headers: &HeaderMap, expected: Option<&str>) -> bool {
    let Some(expected) = expected else {
        return false;
    };
    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));
    let token = headers
        .get("x-codeinfo-token")
        .and_then(|value| value.to_str().ok());
    bearer.or(token).is_some_and(|value| value == expected)
}

#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }

    fn bad(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, message)
    }

    fn not_found(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, message)
    }

    fn internal(error: impl std::fmt::Display) -> Self {
        eprintln!("[api] {error}");
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "内部错误，请查看服务日志",
        )
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({"error": self.message}))).into_response()
    }
}

impl From<rusqlite::Error> for ApiError {
    fn from(error: rusqlite::Error) -> Self {
        Self::internal(error)
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(error: anyhow::Error) -> Self {
        Self::internal(error)
    }
}

async fn health(State(state): State<AppState>) -> Json<JsonValue> {
    Json(json!({
        "ok": true,
        "version": env!("CARGO_PKG_VERSION"),
        "watch": state.config.watch,
        "llm": false,
    }))
}

#[derive(Deserialize)]
struct Register {
    path: String,
}

async fn list_repositories(State(state): State<AppState>) -> Result<Json<Vec<RepoView>>, ApiError> {
    let conn = state.db.read();
    let repos = db::all_repos(&conn)?;
    let mut out = Vec::with_capacity(repos.len());
    for repo in repos {
        out.push(build_repo_view(&state, &conn, repo)?);
    }
    Ok(Json(out))
}

async fn discover_repositories(
    State(state): State<AppState>,
) -> Result<Json<discover::Discovery>, ApiError> {
    let registered = {
        let conn = state.db.read();
        db::all_repos(&conn)?
            .into_iter()
            .map(|repo| repo.path)
            .collect::<Vec<_>>()
    };
    let view = tokio::task::spawn_blocking(move || discover::discover(&registered))
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(view))
}

async fn register(
    State(state): State<AppState>,
    Json(input): Json<Register>,
) -> Result<impl IntoResponse, ApiError> {
    let raw = input.path.trim();
    if raw.is_empty() {
        return Err(ApiError::bad("请输入仓库目录的绝对路径"));
    }
    let canonical =
        std::fs::canonicalize(raw).map_err(|_| ApiError::bad("目录不存在或不可访问"))?;
    if !canonical.is_dir() {
        return Err(ApiError::bad("路径不是目录"));
    }
    if discover::is_unsafe_repo(&canonical) {
        return Err(ApiError::bad(
            "不能登记文件系统根目录或用户主目录，请选择具体工程根目录",
        ));
    }
    let name = canonical
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("repository")
        .to_string();

    let repo = {
        let conn = state.db.write();
        db::upsert_repo(&conn, &canonical.to_string_lossy(), &name)?
    };

    if state.config.watch
        && let Err(error) =
            state
                .watchers
                .start(&repo, state.indexer.clone(), state.config.debounce_ms)
    {
        eprintln!("[watch:{}] {error:#}", repo.id);
    }
    state.indexer.full(repo.clone());

    Ok((StatusCode::OK, Json(repo)))
}

async fn delete_repository(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<i64>,
) -> Result<Json<JsonValue>, ApiError> {
    let conn = state.db.write();
    let changed = conn.execute("DELETE FROM repositories WHERE id=?1", [id])?;
    drop(conn);
    state.watchers.stop(id);
    if changed == 0 {
        return Err(ApiError::not_found("仓库记录不存在"));
    }
    Ok(Json(json!({"ok": true})))
}

async fn scan(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<i64>,
) -> Result<(StatusCode, Json<JsonValue>), ApiError> {
    let repo = require_repo(&state, id)?;
    state.indexer.full(repo);
    Ok((
        StatusCode::ACCEPTED,
        Json(json!({"status": "accepted", "repository_id": id})),
    ))
}

#[derive(Debug, Deserialize)]
struct GitMapQuery {
    #[serde(default)]
    branches: Option<String>,
}

async fn get_git_map(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<i64>,
    Query(query): Query<GitMapQuery>,
) -> Result<Json<GitMap>, ApiError> {
    let repo = require_repo(&state, id)?;
    let root = Path::new(&repo.path);
    let requested: Vec<String> = query
        .branches
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|branch| !branch.is_empty())
        .map(ToString::to_string)
        .collect();
    if requested.len() > 24 {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "一次最多选择 24 个分支",
        ));
    }
    let known = crate::core::git_map::branch_names(root);
    if let Some(missing) = requested
        .iter()
        .find(|branch| !known.iter().any(|item| item == *branch))
    {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            format!("分支不存在或已删除：{missing}"),
        ));
    }
    Ok(Json(git_map_filtered(root, &requested)))
}

#[derive(Debug, Serialize)]
struct AnalyzerMetrics {
    repo_id: i64,
    scan: Option<ScanInfo>,
    files: i64,
    lines: i64,
    symbols: i64,
    java_files: i64,
    engine: ChainCacheStats,
    jvm: JvmCacheStats,
}

async fn analyzer_metrics(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
) -> Result<Json<AnalyzerMetrics>, ApiError> {
    let repo = require_repo(&state, repository_id)?;
    // 指标页按需加载 JVM 模型，避免没有 JVM 访问时把 0 个 class 误报成“没有字节码”。
    let state_for_jvm = state.clone();
    let repo_for_jvm = repo.clone();
    let _ = tokio::task::spawn_blocking(move || {
        state_for_jvm
            .chains
            .project(&state_for_jvm.db, &repo_for_jvm)
    })
    .await;
    let conn = state.db.read();
    let files: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM files WHERE repository_id=?1 AND deleted=0",
            [repository_id],
            |row| row.get(0),
        )
        .map_err(ApiError::internal)?;
    let lines: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(lines),0) FROM files WHERE repository_id=?1 AND deleted=0",
            [repository_id],
            |row| row.get(0),
        )
        .map_err(ApiError::internal)?;
    let symbols: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM symbols WHERE repository_id=?1 AND deleted=0",
            [repository_id],
            |row| row.get(0),
        )
        .map_err(ApiError::internal)?;
    let java_files: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM files WHERE repository_id=?1 AND deleted=0 AND language='Java'",
            [repository_id],
            |row| row.get(0),
        )
        .map_err(ApiError::internal)?;
    let scan = query_last_scan(&conn, repository_id)?;
    drop(conn);
    let engine = state.chains.cache_stats();
    let jvm = crate::frontend::jvm::cache_stats();
    Ok(Json(AnalyzerMetrics {
        repo_id: repository_id,
        scan,
        files,
        lines,
        symbols,
        java_files,
        engine,
        jvm,
    }))
}

async fn overview(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<i64>,
) -> Result<Json<Overview>, ApiError> {
    let repo = require_repo(&state, id)?;
    let conn = state.db.read();

    let files: i64 = conn.query_row(
        "SELECT COUNT(*) FROM files WHERE repository_id=?1 AND deleted=0",
        [id],
        |row| row.get(0),
    )?;
    let lines: i64 = conn.query_row(
        "SELECT COALESCE(SUM(lines),0) FROM files WHERE repository_id=?1 AND deleted=0",
        [id],
        |row| row.get(0),
    )?;
    let symbols: i64 = conn.query_row(
        "SELECT COUNT(*) FROM symbols WHERE repository_id=?1 AND deleted=0",
        [id],
        |row| row.get(0),
    )?;

    let mut languages = BTreeMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT language,COUNT(*) FROM files
             WHERE repository_id=?1 AND deleted=0 GROUP BY language ORDER BY 2 DESC",
        )?;
        let rows = stmt.query_map([id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })?;
        for row in rows {
            let (language, count) = row?;
            languages.insert(language, count);
        }
    }

    let mut configs = Vec::new();
    let mut dirs: BTreeSet<String> = BTreeSet::new();
    {
        let mut stmt = conn
            .prepare("SELECT path FROM files WHERE repository_id=?1 AND deleted=0 ORDER BY path")?;
        let rows = stmt.query_map([id], |row| row.get::<_, String>(0))?;
        for row in rows {
            let path = row?;
            if let Some(file) = path.rsplit('/').next()
                && CONFIG_FILES.contains(&file)
            {
                configs.push(path.clone());
            }
            let parts: Vec<&str> = path.split('/').collect();
            if parts.len() > 1 {
                let mut prefix = String::new();
                for part in &parts[..parts.len() - 1] {
                    if !prefix.is_empty() {
                        prefix.push('/');
                    }
                    prefix.push_str(part);
                    dirs.insert(prefix.clone());
                }
            }
        }
    }
    configs.truncate(100);
    let dirs: Vec<String> = dirs.into_iter().take(100).collect();

    let modules = query_modules(&conn, id)?;
    let last_scan = query_last_scan(&conn, id)?;
    drop(conn);

    let git_stats = git_stats_for(&state, &repo)?;

    Ok(Json(Overview {
        repo: repo.clone(),
        files,
        lines,
        symbols,
        languages,
        configs,
        dirs,
        modules,
        git: git_stats,
        last_scan,
        watching: state.watchers.is_watching(id),
        scanning: state.indexer.is_scanning(id),
        indexed_at: repo.last_indexed_at,
    }))
}

#[derive(Deserialize)]
struct ImpactQuery {
    entry: String,
}

async fn impact(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<ImpactQuery>,
) -> Result<Json<impact::Impact>, ApiError> {
    let repo = require_repo(&state, repository_id)?;
    let state_for_task = state.clone();
    let view = tokio::task::spawn_blocking(move || {
        let chain = state_for_task
            .chains
            .chain(&state_for_task.db, &repo, &query.entry)?
            .ok_or_else(|| anyhow::anyhow!("入口不存在或已随代码变更失效"))?;
        let project = state_for_task.chains.project(&state_for_task.db, &repo)?;
        let conn = state_for_task.db.read();
        let changes = query_changes(&conn, repository_id, None, 300)
            .map_err(|error| anyhow::anyhow!("{error:?}"))?;
        drop(conn);
        Ok::<_, anyhow::Error>(impact::build(&project, &chain, &changes))
    })
    .await
    .map_err(ApiError::internal)??;
    Ok(Json(view))
}

async fn tables(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
) -> Result<Json<schema::TableCatalog>, ApiError> {
    let repo = require_repo(&state, repository_id)?;
    let state_for_task = state.clone();
    let catalog = tokio::task::spawn_blocking(move || {
        let project = state_for_task.chains.project(&state_for_task.db, &repo)?;
        Ok::<_, anyhow::Error>(schema::build(&project))
    })
    .await
    .map_err(ApiError::internal)??;
    Ok(Json(catalog))
}

async fn runtime(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
) -> Result<Json<runtime::RuntimeView>, ApiError> {
    let repo = require_repo(&state, repository_id)?;
    let state_for_task = state.clone();
    let view = tokio::task::spawn_blocking(move || {
        let project = state_for_task.chains.project(&state_for_task.db, &repo)?;
        Ok::<_, anyhow::Error>(runtime::build(&project, Path::new(&repo.path)))
    })
    .await
    .map_err(ApiError::internal)??;
    Ok(Json(view))
}

async fn brief(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
) -> Result<Json<brief::Brief>, ApiError> {
    let repo = require_repo(&state, repository_id)?;
    let state_for_task = state.clone();
    let brief = tokio::task::spawn_blocking(move || {
        let project = state_for_task.chains.project(&state_for_task.db, &repo)?;
        Ok::<_, anyhow::Error>(brief::build(&project))
    })
    .await
    .map_err(ApiError::internal)??;
    Ok(Json(brief))
}

async fn list_modules(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<i64>,
) -> Result<Json<Vec<ModuleSummary>>, ApiError> {
    require_repo(&state, id)?;
    let conn = state.db.read();
    Ok(Json(query_modules(&conn, id)?))
}

#[derive(Deserialize)]
struct PageQuery {
    page: Option<usize>,
    page_size: Option<usize>,
}

async fn module_detail(
    State(state): State<AppState>,
    AxumPath((repository_id, module_id)): AxumPath<(i64, i64)>,
    Query(query): Query<PageQuery>,
) -> Result<Json<ModuleDetail>, ApiError> {
    require_repo(&state, repository_id)?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(50).clamp(1, 200);
    let offset = (page - 1) * page_size;
    let conn = state.db.read();

    let module = conn
        .query_row(
            "SELECT m.id,m.name,m.evidence,
               (SELECT COUNT(*) FROM files f WHERE f.module_id=m.id AND f.deleted=0),
               (SELECT COUNT(*) FROM symbols s JOIN files f ON s.file_id=f.id
                WHERE f.module_id=m.id AND s.deleted=0 AND f.deleted=0)
             FROM modules m WHERE m.id=?1 AND m.repository_id=?2",
            params![module_id, repository_id],
            |row| {
                Ok(ModuleSummary {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    evidence: row.get(2)?,
                    files: row.get(3)?,
                    symbols: row.get(4)?,
                })
            },
        )
        .optional()?
        .ok_or_else(|| ApiError::not_found("功能模块不存在"))?;

    let mut files = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT path,language,lines FROM files
             WHERE module_id=?1 AND deleted=0 ORDER BY path LIMIT 500",
        )?;
        let rows = stmt.query_map([module_id], |row| {
            Ok(FileView {
                path: row.get(0)?,
                language: row.get(1)?,
                lines: row.get(2)?,
            })
        })?;
        for row in rows {
            files.push(row?);
        }
    }

    let symbol_total: i64 = conn.query_row(
        "SELECT COUNT(*) FROM symbols s JOIN files f ON s.file_id=f.id
         WHERE f.module_id=?1 AND s.deleted=0 AND f.deleted=0",
        [module_id],
        |row| row.get(0),
    )?;

    let mut symbols = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT s.id,s.kind,s.name,s.parent,s.line,s.end_line,s.signature,s.snippet,f.path
             FROM symbols s JOIN files f ON s.file_id=f.id
             WHERE f.module_id=?1 AND s.deleted=0 AND f.deleted=0
             ORDER BY f.path,s.line LIMIT ?2 OFFSET ?3",
        )?;
        let rows = stmt.query_map(params![module_id, page_size as i64, offset as i64], |row| {
            Ok(Symbol {
                id: row.get(0)?,
                kind: row.get(1)?,
                name: row.get(2)?,
                parent: row.get(3)?,
                line: row.get::<_, i64>(4)? as usize,
                end_line: row.get::<_, i64>(5)? as usize,
                signature: row.get(6)?,
                snippet: row.get(7)?,
                file: row.get(8)?,
            })
        })?;
        for row in rows {
            symbols.push(row?);
        }
    }

    let mut dependencies_out = Vec::new();
    let mut dependencies_in = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT from_module,to_module,file,line,evidence,confidence,cyclic,internal
             FROM dependencies
             WHERE repository_id=?1 AND (from_module=?2 OR to_module=?2)
             ORDER BY id LIMIT 300",
        )?;
        let rows = stmt.query_map(params![repository_id, &module.name], |row| {
            Ok(Dependency {
                from: row.get(0)?,
                to: row.get(1)?,
                file: row.get(2)?,
                line: row.get(3)?,
                evidence: row.get(4)?,
                confidence: row.get(5)?,
                cyclic: row.get::<_, i64>(6)? != 0,
                internal: row.get::<_, i64>(7)? != 0,
            })
        })?;
        for row in rows {
            let dependency = row?;
            if dependency.from == module.name {
                dependencies_out.push(dependency);
            } else {
                dependencies_in.push(dependency);
            }
        }
    }

    let mut calls = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT c.caller,c.callee,c.file,c.line,c.certainty
             FROM calls c JOIN files f ON c.file_id=f.id
             WHERE f.module_id=?1 AND f.deleted=0 ORDER BY c.id LIMIT 300",
        )?;
        let rows = stmt.query_map([module_id], |row| {
            Ok(CallEdge {
                caller: row.get(0)?,
                callee: row.get(1)?,
                file: row.get(2)?,
                line: row.get(3)?,
                certainty: row.get(4)?,
            })
        })?;
        for row in rows {
            calls.push(row?);
        }
    }

    let mut mechanisms = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT m.category,m.evidence,m.file,m.line,m.confidence
             FROM mechanisms m JOIN files f ON m.file_id=f.id
             WHERE f.module_id=?1 AND f.deleted=0 ORDER BY m.id LIMIT 300",
        )?;
        let rows = stmt.query_map([module_id], |row| {
            Ok(Mechanism {
                category: row.get(0)?,
                evidence: row.get(1)?,
                file: row.get(2)?,
                line: row.get(3)?,
                confidence: row.get(4)?,
            })
        })?;
        for row in rows {
            mechanisms.push(row?);
        }
    }

    let changes = query_changes(&conn, repository_id, Some(&module.name), 20)?;

    Ok(Json(ModuleDetail {
        module,
        files,
        symbols: Page {
            items: symbols,
            total: symbol_total,
            page,
            page_size,
        },
        dependencies_out,
        dependencies_in,
        calls,
        mechanisms,
        changes,
    }))
}

#[derive(Deserialize)]
struct SymbolQuery {
    q: Option<String>,
    kind: Option<String>,
    page: Option<usize>,
    page_size: Option<usize>,
}

async fn search_symbols(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<SymbolQuery>,
) -> Result<Json<Page<Symbol>>, ApiError> {
    require_repo(&state, repository_id)?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(50).clamp(1, 200);
    let offset = (page - 1) * page_size;
    let term = query.q.unwrap_or_default();
    let pattern = format!("%{}%", term.trim().replace(['%', '_'], ""));
    let conn = state.db.read();

    let mut conditions = vec![
        "s.repository_id=?1".to_string(),
        "s.deleted=0".to_string(),
        "f.deleted=0".to_string(),
    ];
    let mut values: Vec<Value> = vec![Value::Integer(repository_id)];
    conditions.push(format!(
        "(s.name LIKE ?{} OR s.signature LIKE ?{} OR f.path LIKE ?{})",
        values.len() + 1,
        values.len() + 1,
        values.len() + 1
    ));
    values.push(Value::Text(pattern));

    if let Some(kind) = query.kind.filter(|kind| !kind.trim().is_empty()) {
        conditions.push(format!("s.kind=?{}", values.len() + 1));
        values.push(Value::Text(kind));
    }

    let where_sql = conditions.join(" AND ");
    let count_sql =
        format!("SELECT COUNT(*) FROM symbols s JOIN files f ON s.file_id=f.id WHERE {where_sql}");
    let total: i64 = conn.query_row(&count_sql, params_from_iter(values.iter()), |row| {
        row.get(0)
    })?;

    let items_sql = format!(
        "SELECT s.id,s.kind,s.name,s.parent,s.line,s.end_line,s.signature,s.snippet,f.path
         FROM symbols s JOIN files f ON s.file_id=f.id
         WHERE {where_sql} ORDER BY f.path,s.line LIMIT ?{} OFFSET ?{}",
        values.len() + 1,
        values.len() + 2
    );
    let mut item_values = values.clone();
    item_values.push(Value::Integer(page_size as i64));
    item_values.push(Value::Integer(offset as i64));

    let mut items = Vec::new();
    {
        let mut stmt = conn.prepare(&items_sql)?;
        let rows = stmt.query_map(params_from_iter(item_values.iter()), |row| {
            Ok(Symbol {
                id: row.get(0)?,
                kind: row.get(1)?,
                name: row.get(2)?,
                parent: row.get(3)?,
                line: row.get::<_, i64>(4)? as usize,
                end_line: row.get::<_, i64>(5)? as usize,
                signature: row.get(6)?,
                snippet: row.get(7)?,
                file: row.get(8)?,
            })
        })?;
        for row in rows {
            items.push(row?);
        }
    }

    Ok(Json(Page {
        items,
        total,
        page,
        page_size,
    }))
}

#[derive(Deserialize)]
struct LimitQuery {
    limit: Option<usize>,
}

async fn list_changes(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<LimitQuery>,
) -> Result<Json<Vec<Change>>, ApiError> {
    require_repo(&state, repository_id)?;
    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let conn = state.db.read();
    Ok(Json(query_changes(&conn, repository_id, None, limit)?))
}

#[derive(Deserialize)]
struct EntryQuery {
    q: Option<String>,
    limit: Option<usize>,
}

async fn list_entrypoints(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<EntryQuery>,
) -> Result<Json<Vec<ChainEntry>>, ApiError> {
    let repo = require_repo(&state, repository_id)?;
    let needle = query.q.unwrap_or_default().trim().to_lowercase();
    let limit = query.limit.unwrap_or(1000).clamp(1, 3000);
    let state_for_task = state.clone();
    let mut entries = tokio::task::spawn_blocking(move || {
        state_for_task.chains.entries(&state_for_task.db, &repo)
    })
    .await
    .map_err(ApiError::internal)??;
    if !needle.is_empty() {
        entries.retain(|entry| {
            format!(
                "{} {} {} {} {}",
                entry.http_method, entry.path, entry.feature, entry.controller, entry.method
            )
            .to_lowercase()
            .contains(&needle)
        });
    }
    entries.truncate(limit);
    Ok(Json(entries))
}

#[derive(Deserialize)]
struct FeatureQuery {
    name: Option<String>,
}

async fn list_features(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
) -> Result<Json<catalog::ApiCatalog>, ApiError> {
    let repo = require_repo(&state, repository_id)?;
    let aliases = {
        let conn = state.db.read();
        db::feature_aliases(&conn, repo.id).map_err(ApiError::internal)?
    };
    let state_for_task = state.clone();
    let view = tokio::task::spawn_blocking(move || {
        let project = state_for_task.chains.project(&state_for_task.db, &repo)?;
        Ok::<_, anyhow::Error>(catalog::catalog(&project, &aliases))
    })
    .await
    .map_err(ApiError::internal)??;
    Ok(Json(view))
}

async fn feature_detail(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<FeatureQuery>,
) -> Result<Json<catalog::ApiModuleDetail>, ApiError> {
    let name = query.name.unwrap_or_default().trim().to_string();
    if name.is_empty() {
        return Err(ApiError::bad("缺少功能模块名"));
    }
    let repo = require_repo(&state, repository_id)?;
    let alias = {
        let conn = state.db.read();
        db::feature_aliases(&conn, repo.id)
            .map_err(ApiError::internal)?
            .get(&name)
            .cloned()
    };
    let state_for_task = state.clone();
    let detail_name = name.clone();
    let view = tokio::task::spawn_blocking(move || {
        let project = state_for_task.chains.project(&state_for_task.db, &repo)?;
        Ok::<_, anyhow::Error>(catalog::detail(&project, &detail_name, alias.as_deref()))
    })
    .await
    .map_err(ApiError::internal)??
    .ok_or_else(|| ApiError::not_found("功能模块不存在"))?;
    Ok(Json(view))
}

async fn feature_artifacts(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<FeatureQuery>,
) -> Result<Json<catalog::ModuleArtifacts>, ApiError> {
    let name = query.name.unwrap_or_default().trim().to_string();
    if name.is_empty() {
        return Err(ApiError::bad("缺少功能模块名"));
    }
    let repo = require_repo(&state, repository_id)?;
    let state_for_task = state.clone();
    let artifacts = tokio::task::spawn_blocking(move || {
        let project = state_for_task.chains.project(&state_for_task.db, &repo)?;
        Ok::<_, anyhow::Error>(catalog::artifacts_for(&project, &name))
    })
    .await
    .map_err(ApiError::internal)??
    .ok_or_else(|| ApiError::not_found("功能模块不存在"))?;
    Ok(Json(artifacts))
}

#[derive(Deserialize)]
struct FeatureAliasBody {
    key: String,
    name: String,
}

async fn set_feature_alias(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Json(body): Json<FeatureAliasBody>,
) -> Result<Json<JsonValue>, ApiError> {
    let key = body.key.trim();
    let name = body.name.trim();
    if key.is_empty() || name.is_empty() {
        return Err(ApiError::bad("功能键和名称不能为空"));
    }
    if name.chars().count() > 40 {
        return Err(ApiError::bad("功能名称不能超过 40 个字"));
    }
    let repo = require_repo(&state, repository_id)?;
    let conn = state.db.write();
    db::set_feature_alias(&conn, repo.id, key, name).map_err(ApiError::internal)?;
    drop(conn);
    Ok(Json(json!({"ok": true, "key": key, "name": name})))
}

#[derive(Deserialize)]
struct ChainQuery {
    entry: String,
}

#[derive(Deserialize)]
struct CfgQuery {
    class: String,
    method: String,
}

#[derive(Deserialize)]
struct FlowQuery {
    entry: String,
    python_repo: Option<i64>,
}

async fn get_chain(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<ChainQuery>,
) -> Result<Json<ChainView>, ApiError> {
    let repo = require_repo(&state, repository_id)?;
    let state_for_task = state.clone();
    let view = tokio::task::spawn_blocking(move || {
        state_for_task
            .chains
            .chain(&state_for_task.db, &repo, &query.entry)
    })
    .await
    .map_err(ApiError::internal)??;
    view.map(Json)
        .ok_or_else(|| ApiError::not_found("入口不存在或已随代码变更失效"))
}

async fn get_flow(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<FlowQuery>,
) -> Result<Json<FlowGraph>, ApiError> {
    let repo = require_repo(&state, repository_id)?;
    let python_repo = query
        .python_repo
        .map(|id| require_repo(&state, id))
        .transpose()?;
    let python_repo_id = python_repo.as_ref().map(|repo| repo.id);
    let state_for_task = state.clone();
    let flow = tokio::task::spawn_blocking(move || {
        let view = state_for_task
            .chains
            .chain(&state_for_task.db, &repo, &query.entry)?;
        let chain = view.ok_or_else(|| anyhow::anyhow!("入口不存在或已随代码变更失效"))?;
        let mut flow = FlowGraph::from_chain(&chain);
        if let Some(python_repo) = python_repo {
            let project = load_python_project(&state_for_task, &python_repo)?;
            attach_consumers(&mut flow, &project);
        }
        for node in &mut flow.nodes {
            node.source_repo_id = if node.language == "python" {
                python_repo_id
            } else {
                Some(repository_id)
            };
        }
        Ok::<_, anyhow::Error>(flow)
    })
    .await
    .map_err(ApiError::internal)??;
    Ok(Json(flow))
}

async fn get_cfg(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<CfgQuery>,
) -> Result<Json<CfgGraph>, ApiError> {
    let repo = require_repo(&state, repository_id)?;
    let state_for_task = state.clone();
    let cfg = tokio::task::spawn_blocking(move || {
        let project = state_for_task.chains.project(&state_for_task.db, &repo)?;
        Ok::<_, anyhow::Error>(project.method_cfg(&query.class, &query.method))
    })
    .await
    .map_err(ApiError::internal)??
    .ok_or_else(|| ApiError::not_found("方法不存在或没有可绘制的控制流"))?;
    Ok(Json(cfg))
}

async fn get_python_flow(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
) -> Result<Json<FlowGraph>, ApiError> {
    let repo = require_repo(&state, repository_id)?;
    let state_for_task = state.clone();
    let flow = tokio::task::spawn_blocking(move || {
        let project = load_python_project(&state_for_task, &repo)?;
        let mut flow = project.flow(&repo.name);
        for node in &mut flow.nodes {
            node.source_repo_id = Some(repository_id);
        }
        Ok::<_, anyhow::Error>(flow)
    })
    .await
    .map_err(ApiError::internal)??;
    Ok(Json(flow))
}

fn load_python_project(state: &AppState, repo: &Repo) -> anyhow::Result<PythonProject> {
    let files = {
        let conn = state.db.read();
        let mut stmt = conn.prepare(
            "SELECT path FROM files
             WHERE repository_id=?1 AND deleted=0 AND language='Python'
             ORDER BY path",
        )?;
        let rows = stmt.query_map([repo.id], |row| row.get::<_, String>(0))?;
        let mut files = Vec::new();
        for row in rows {
            files.push(row?);
        }
        files
    };
    Ok(PythonProject::from_paths(
        std::path::Path::new(&repo.path),
        &files,
    ))
}

#[derive(Deserialize)]
struct JvmTraceQuery {
    entry: String,
}

async fn get_jvm_trace(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<JvmTraceQuery>,
) -> Result<Json<jvm_exec::JvmTrace>, ApiError> {
    let repo = require_repo(&state, repository_id)?;
    let state_for_task = state.clone();
    let entry = query.entry;
    let trace = tokio::task::spawn_blocking(move || {
        let project = state_for_task.chains.project(&state_for_task.db, &repo)?;
        let chain = project
            .chain(&entry)
            .ok_or_else(|| anyhow::anyhow!("入口不存在或已随代码变更失效"))?;
        Ok::<_, anyhow::Error>(jvm_exec::build(&chain, &project.jvm, Path::new(&repo.path)))
    })
    .await
    .map_err(ApiError::internal)??;
    Ok(Json(trace))
}

#[derive(Deserialize)]
struct JvmQuery {
    q: Option<String>,
    page: Option<usize>,
    page_size: Option<usize>,
}

#[derive(Serialize)]
struct JvmClassSummary {
    name: String,
    package: String,
    super_name: Option<String>,
    interfaces: Vec<String>,
    class_file: String,
    is_interface: bool,
    method_count: usize,
    field_count: usize,
    has_lines: bool,
    is_test: bool,
}

#[derive(Serialize)]
struct JvmOverview {
    classes: usize,
    interface_count: usize,
    method_count: usize,
    call_count: usize,
    line_count: usize,
    total: usize,
    page: usize,
    page_size: usize,
    items: Vec<JvmClassSummary>,
}

#[derive(Serialize)]
struct JvmTree {
    classes: usize,
    interface_count: usize,
    method_count: usize,
    call_count: usize,
    line_count: usize,
    total: usize,
    packages: Vec<JvmPackageGroup>,
}

#[derive(Serialize)]
struct JvmPackageGroup {
    name: String,
    label: String,
    classes: Vec<JvmClassSummary>,
}

#[derive(Serialize)]
struct JvmClassDetail {
    name: String,
    package: String,
    super_name: Option<String>,
    interfaces: Vec<String>,
    class_file: String,
    is_interface: bool,
    is_test: bool,
    source_file: Option<String>,
    implementations: Vec<String>,
    fields: Vec<JvmFieldView>,
    methods: Vec<JvmMethodView>,
}

#[derive(Serialize)]
struct JvmFieldView {
    name: String,
    descriptor: String,
    signature: String,
}

#[derive(Serialize)]
struct JvmMethodView {
    name: String,
    signature: String,
    descriptor: String,
    line: usize,
    calls: Vec<JvmCallView>,
}

#[derive(Serialize)]
struct JvmCallView {
    owner: String,
    name: String,
    descriptor: String,
    line: usize,
    opcode: String,
}

#[derive(Deserialize)]
struct JvmClassQuery {
    name: String,
}

fn jvm_package(class: &JvmClass) -> String {
    let file = class.class_file.replace('\\', "/");
    for marker in [
        "target/classes/",
        "target/test-classes/",
        "/target/classes/",
        "/target/test-classes/",
    ] {
        if let Some(index) = file.find(marker) {
            let relative = &file[index + marker.len()..];
            if let Some((directory, _)) = relative.rsplit_once('/') {
                return directory.replace('/', ".");
            }
        }
    }
    class
        .name
        .rsplit_once('.')
        .map(|(package, _)| package.to_string())
        .unwrap_or_default()
}

fn jvm_class_summary(class: &JvmClass) -> JvmClassSummary {
    JvmClassSummary {
        name: class.name.clone(),
        package: jvm_package(class),
        super_name: class.super_name.clone(),
        interfaces: class.interfaces.clone(),
        class_file: class.class_file.clone(),
        is_interface: class.is_interface,
        method_count: class.methods.len(),
        field_count: class.fields.len(),
        has_lines: class.methods.iter().any(|method| method.line > 0),
        is_test: class.class_file.contains("test-classes"),
    }
}

/// 由 `target/classes/.../Foo.class` 推回 Maven/Gradle 常见的源码位置。
fn jvm_source_file(root: &Path, class_file: &str) -> Option<String> {
    let normalized = class_file.replace('\\', "/");
    let candidates = [
        ("target/test-classes/", "src/test/java/"),
        ("target/classes/", "src/main/java/"),
    ];
    for (marker, source_root) in candidates {
        let Some(index) = normalized.find(marker) else {
            continue;
        };
        let prefix = normalized[..index].trim_end_matches('/');
        let Some(relative) = normalized[index + marker.len()..].strip_suffix(".class") else {
            continue;
        };
        let outer = relative.split('$').next().unwrap_or(relative);
        let stems = if outer == relative {
            vec![relative]
        } else {
            vec![relative, outer]
        };
        for stem in stems {
            let candidate = if prefix.is_empty() {
                format!("{source_root}{stem}.java")
            } else {
                format!("{prefix}/{source_root}{stem}.java")
            };
            if root.join(&candidate).is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn jvm_field_view(field: &JvmField) -> JvmFieldView {
    JvmFieldView {
        name: field.name.clone(),
        descriptor: field.descriptor.clone(),
        signature: field.signature.clone(),
    }
}

fn jvm_call_view(call: &JvmCall) -> JvmCallView {
    JvmCallView {
        owner: call.owner.clone(),
        name: call.name.clone(),
        descriptor: call.descriptor.clone(),
        line: call.line,
        opcode: call.opcode.clone(),
    }
}

fn jvm_method_view(method: &JvmMethod) -> JvmMethodView {
    JvmMethodView {
        name: method.name.clone(),
        signature: method.signature.clone(),
        descriptor: method.descriptor.clone(),
        line: method.line,
        calls: method.calls.iter().map(jvm_call_view).collect(),
    }
}

async fn list_jvm_classes(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<JvmQuery>,
) -> Result<Json<JvmOverview>, ApiError> {
    let repo = require_repo(&state, repository_id)?;
    let needle = query.q.unwrap_or_default().trim().to_lowercase();
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(80).clamp(1, 200);
    let state_for_task = state.clone();
    let view = tokio::task::spawn_blocking(move || {
        let project = state_for_task.chains.project(&state_for_task.db, &repo)?;
        let all: Vec<&JvmClass> = project.jvm.classes().collect();
        let interface_count = all.iter().filter(|class| class.is_interface).count();
        let method_count = all.iter().map(|class| class.methods.len()).sum::<usize>();
        let call_count = all
            .iter()
            .flat_map(|class| class.methods.iter())
            .map(|method| method.calls.len())
            .sum::<usize>();
        let line_count = all
            .iter()
            .flat_map(|class| class.methods.iter())
            .filter(|method| method.line > 0)
            .count();
        let mut items: Vec<JvmClassSummary> = all
            .iter()
            .filter(|class| {
                needle.is_empty()
                    || format!(
                        "{} {} {} {}",
                        class.name,
                        class.super_name.as_deref().unwrap_or_default(),
                        class.interfaces.join(" "),
                        class.class_file
                    )
                    .to_lowercase()
                    .contains(&needle)
            })
            .map(|class| jvm_class_summary(class))
            .collect();
        items.sort_by(|left, right| left.name.cmp(&right.name));
        let total = items.len();
        let offset = (page - 1) * page_size;
        let items = items.into_iter().skip(offset).take(page_size).collect();
        Ok::<_, anyhow::Error>(JvmOverview {
            classes: all.len(),
            interface_count,
            method_count,
            call_count,
            line_count,
            total,
            page,
            page_size,
            items,
        })
    })
    .await
    .map_err(ApiError::internal)??;
    Ok(Json(view))
}

#[derive(Deserialize)]
struct JvmTreeQuery {
    q: Option<String>,
}

fn compact_package(package: &str) -> String {
    let parts: Vec<&str> = package.split('.').filter(|part| !part.is_empty()).collect();
    if parts.len() <= 3 {
        package.to_string()
    } else {
        format!("…{}", parts[parts.len() - 3..].join("."))
    }
}

async fn get_jvm_tree(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<JvmTreeQuery>,
) -> Result<Json<JvmTree>, ApiError> {
    let repo = require_repo(&state, repository_id)?;
    let needle = query.q.unwrap_or_default().trim().to_lowercase();
    let state_for_task = state.clone();
    let tree = tokio::task::spawn_blocking(move || {
        let project = state_for_task.chains.project(&state_for_task.db, &repo)?;
        let all: Vec<&JvmClass> = project.jvm.classes().collect();
        let interface_count = all.iter().filter(|class| class.is_interface).count();
        let method_count = all.iter().map(|class| class.methods.len()).sum::<usize>();
        let call_count = all
            .iter()
            .flat_map(|class| class.methods.iter())
            .map(|method| method.calls.len())
            .sum::<usize>();
        let line_count = all
            .iter()
            .flat_map(|class| class.methods.iter())
            .filter(|method| method.line > 0)
            .count();
        let mut grouped: BTreeMap<String, Vec<JvmClassSummary>> = BTreeMap::new();
        for class in &all {
            if !needle.is_empty()
                && !format!(
                    "{} {} {} {}",
                    class.name,
                    class.super_name.as_deref().unwrap_or_default(),
                    class.interfaces.join(" "),
                    class.class_file
                )
                .to_lowercase()
                .contains(&needle)
            {
                continue;
            }
            let package = jvm_package(class);
            grouped
                .entry(package)
                .or_default()
                .push(jvm_class_summary(class));
        }
        let mut total = 0;
        let mut packages = Vec::with_capacity(grouped.len());
        for (name, mut classes) in grouped {
            classes.sort_by(|left, right| left.name.cmp(&right.name));
            total += classes.len();
            packages.push(JvmPackageGroup {
                label: compact_package(&name),
                name,
                classes,
            });
        }
        Ok::<_, anyhow::Error>(JvmTree {
            classes: all.len(),
            interface_count,
            method_count,
            call_count,
            line_count,
            total,
            packages,
        })
    })
    .await
    .map_err(ApiError::internal)??;
    Ok(Json(tree))
}

async fn get_jvm_class(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<JvmClassQuery>,
) -> Result<Json<JvmClassDetail>, ApiError> {
    let repo = require_repo(&state, repository_id)?;
    let state_for_task = state.clone();
    let view = tokio::task::spawn_blocking(move || {
        let project = state_for_task.chains.project(&state_for_task.db, &repo)?;
        let Some(class) = project.jvm.class(&query.name) else {
            return Ok(None);
        };
        let source_file = jvm_source_file(Path::new(&repo.path), &class.class_file);
        let implementations = project
            .jvm
            .implementations(&class.name)
            .into_iter()
            .map(|class| class.name.clone())
            .collect();
        let mut methods: Vec<&JvmMethod> = class.methods.iter().collect();
        methods.sort_by(|left, right| {
            left.line
                .cmp(&right.line)
                .then(left.name.cmp(&right.name))
                .then(left.signature.cmp(&right.signature))
        });
        Ok::<_, anyhow::Error>(Some(JvmClassDetail {
            name: class.name.clone(),
            package: jvm_package(class),
            super_name: class.super_name.clone(),
            interfaces: class.interfaces.clone(),
            class_file: class.class_file.clone(),
            is_interface: class.is_interface,
            is_test: class.class_file.contains("test-classes"),
            source_file,
            implementations,
            fields: class.fields.iter().map(jvm_field_view).collect(),
            methods: methods.into_iter().map(jvm_method_view).collect(),
        }))
    })
    .await
    .map_err(ApiError::internal)??;
    view.map(Json)
        .ok_or_else(|| ApiError::not_found("JVM class 不存在或尚未编译"))
}

#[derive(Deserialize)]
struct SourceQuery {
    path: String,
    line: Option<usize>,
}

async fn source(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<SourceQuery>,
) -> Result<Json<SourceResponse>, ApiError> {
    let repo = require_repo(&state, repository_id)?;
    let root =
        std::fs::canonicalize(&repo.path).map_err(|_| ApiError::not_found("仓库目录不可用"))?;
    let candidate = std::fs::canonicalize(root.join(&query.path))
        .map_err(|_| ApiError::bad("文件路径无效或不属于该仓库"))?;
    if !candidate.starts_with(&root) || !candidate.is_file() {
        return Err(ApiError::bad("文件路径无效或不属于该仓库"));
    }
    let metadata = std::fs::metadata(&candidate).map_err(|_| ApiError::bad("无法读取文件信息"))?;
    if metadata.len() > 4_000_000 {
        return Err(ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "文件过大，无法在源码查看器中打开",
        ));
    }
    let text = std::fs::read_to_string(&candidate)
        .map_err(|_| ApiError::new(StatusCode::UNSUPPORTED_MEDIA_TYPE, "文件不是可读取的文本"))?;
    let rows: Vec<&str> = text.lines().collect();
    let total = rows.len();
    if total == 0 {
        return Ok(Json(SourceResponse {
            path: query.path,
            line: 1,
            total_lines: 0,
            excerpt: String::new(),
        }));
    }
    let focus = query.line.unwrap_or(1).clamp(1, total);
    let start = focus.saturating_sub(30).max(1);
    let end = (focus + 30).min(total);
    let excerpt = rows[start - 1..end]
        .iter()
        .enumerate()
        .map(|(index, line)| format!("{:>5}  {line}", start + index))
        .collect::<Vec<_>>()
        .join("\n");

    Ok(Json(SourceResponse {
        path: query.path,
        line: focus,
        total_lines: total,
        excerpt,
    }))
}

#[derive(Debug, Deserialize)]
struct DshFileInput {
    path: String,
    #[serde(default)]
    added: i64,
    #[serde(default)]
    deleted: i64,
}

#[derive(Debug, Deserialize)]
struct DshEventInput {
    #[serde(default)]
    repository_id: Option<i64>,
    #[serde(default)]
    agent: String,
    #[serde(default)]
    cwd: Option<String>,
    #[serde(default)]
    session_id: String,
    #[serde(default)]
    turn: i64,
    #[serde(rename = "type")]
    event_type: String,
    #[serde(default)]
    tool: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    step: i64,
    #[serde(default)]
    files: Vec<DshFileInput>,
}

#[derive(Debug, Serialize)]
struct DshIngestResponse {
    inserted: usize,
}

#[derive(Debug, Deserialize)]
struct DshFeedQuery {
    #[serde(default)]
    limit: Option<usize>,
}

async fn dsh_status(State(state): State<AppState>) -> Result<Json<dsh::DshStatus>, ApiError> {
    let conn = state.db.read();
    dsh::status(&conn).map(Json).map_err(ApiError::internal)
}

async fn dsh_setup_probe(State(state): State<AppState>) -> Json<dsh_setup::DshSetupProbe> {
    Json(dsh_setup::probe(&state.config))
}

async fn agent_setup_probe(State(state): State<AppState>) -> Json<agent_setup::AgentSetupProbe> {
    Json(agent_setup::probe(&state.config))
}

async fn install_agent_setup(
    AxumPath(agent): AxumPath<String>,
    State(state): State<AppState>,
) -> Result<Json<agent_setup::AgentSetupResult>, ApiError> {
    let config = state.config.clone();
    let result = tokio::task::spawn_blocking(move || agent_setup::install(&config, &agent))
        .await
        .map_err(ApiError::internal)?;
    result
        .map(Json)
        .map_err(|error| ApiError::new(StatusCode::BAD_REQUEST, error.to_string()))
}

async fn install_dsh_setup(
    State(state): State<AppState>,
) -> Result<Json<dsh_setup::DshSetupResult>, ApiError> {
    let config = state.config.clone();
    let result = tokio::task::spawn_blocking(move || dsh_setup::install(&config))
        .await
        .map_err(ApiError::internal)?;
    result
        .map(Json)
        .map_err(|error| ApiError::new(StatusCode::BAD_REQUEST, error.to_string()))
}

async fn ingest_dsh_event(
    State(state): State<AppState>,
    Json(input): Json<DshEventInput>,
) -> Result<Json<DshIngestResponse>, ApiError> {
    if input.event_type.trim().is_empty() {
        return Err(ApiError::bad("DSH 事件缺少 type"));
    }
    let path_hint = if input.path.trim().is_empty() {
        input
            .files
            .first()
            .map(|file| file.path.as_str())
            .unwrap_or("")
    } else {
        input.path.as_str()
    };
    let repo = resolve_dsh_repo(
        &state,
        input.repository_id,
        input.cwd.as_deref(),
        path_hint,
        &input.session_id,
    )?;
    let summary = clip_text(&input.summary, 500);
    let path = clip_raw(&input.path, 500);
    let tool = clip_text(&input.tool, 80);
    let session_id = clip_text(&input.session_id, 160);
    let turn = input.turn;

    // 审阅基线必须在第一个工具执行前建立。turn_start 是 DSH Hook 的
    // 回合起点；旧 Hook 没有该事件时，第一条事件也会尽力补基线。
    // 第一事件即使不是 turn_start（例如旧 Hook / cwd 父目录导致 turn_start
    // 归属失败），也要在工具执行前把入口主流程快照写进基线。
    let has_session = if session_id.is_empty() {
        false
    } else {
        let conn = state.db.read();
        conn.query_row(
            "SELECT 1 FROM agent_sessions
             WHERE repository_id=?1 AND session_id=?2 AND turn=?3",
            params![repo.id, session_id, turn],
            |_| Ok(()),
        )
        .optional()
        .map_err(ApiError::internal)?
        .is_some()
    };
    let baseline_project = if input.event_type == "turn_start" || !has_session {
        state.chains.fresh_project(&state.db, &repo).ok()
    } else {
        None
    };
    let agent_name = if input.agent.trim().is_empty() {
        "DSH".to_string()
    } else {
        input.agent.trim().chars().take(40).collect()
    };
    let session_pk = {
        let db = state.db.clone();
        let repo_for_task = repo.clone();
        let session_for_task = session_id.clone();
        tokio::task::spawn_blocking(move || {
            review::ensure_session(
                &db,
                &repo_for_task,
                &session_for_task,
                turn,
                &agent_name,
                baseline_project.as_deref(),
            )
        })
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::internal)?
    };

    if input.event_type == "prompt" {
        let text = clip_text(&input.text, 20_000);
        if !text.is_empty() {
            let conn = state.db.write();
            dsh::insert_prompt(&conn, repo.id, &session_id, turn, &text)
                .map_err(ApiError::internal)?;
            drop(conn);
            let mut payload = serde_json::Map::new();
            payload.insert(
                "event".to_string(),
                json!({
                    "repository_id": repo.id,
                    "session_id": session_id,
                    "turn": turn,
                    "kind": "prompt",
                    "created_at": "",
                }),
            );
            state.events.emit("dsh_event", repo.id, payload);
        }
        return Ok(Json(DshIngestResponse { inserted: 0 }));
    }

    if input.event_type == "reasoning" {
        let text = clip_text(&input.text, 20_000);
        if !text.is_empty() {
            let conn = state.db.write();
            dsh::insert_thought(&conn, repo.id, &session_id, turn, input.step, &text)
                .map_err(ApiError::internal)?;
            drop(conn);
            let mut payload = serde_json::Map::new();
            payload.insert(
                "event".to_string(),
                json!({
                    "repository_id": repo.id,
                    "session_id": session_id,
                    "turn": turn,
                    "kind": "reasoning",
                    "created_at": "",
                }),
            );
            state.events.emit("dsh_event", repo.id, payload);
        }
        return Ok(Json(DshIngestResponse { inserted: 0 }));
    }

    let mut inserted = Vec::new();
    {
        let conn = state.db.write();
        if input.event_type == "workspace_changes" && !input.files.is_empty() {
            for file in input.files.iter().take(500) {
                let file_path = clip_raw(&file.path, 500);
                if file_path.is_empty() {
                    continue;
                }
                let change_summary = format!("+{} / -{} 行", file.added, file.deleted);
                inserted.push(
                    dsh::insert(
                        &conn,
                        &dsh::NewDshEvent {
                            repository_id: repo.id,
                            session_id: &session_id,
                            turn: input.turn,
                            kind: "workspace_change",
                            tool: "",
                            path: &file_path,
                            added: file.added,
                            deleted: file.deleted,
                            summary: &change_summary,
                        },
                    )
                    .map_err(ApiError::internal)?,
                );
            }
        } else {
            inserted.push(
                dsh::insert(
                    &conn,
                    &dsh::NewDshEvent {
                        repository_id: repo.id,
                        session_id: &session_id,
                        turn: input.turn,
                        kind: &input.event_type,
                        tool: &tool,
                        path: &path,
                        added: 0,
                        deleted: 0,
                        summary: &summary,
                    },
                )
                .map_err(ApiError::internal)?,
            );
        }
    }
    for event in &inserted {
        let mut payload = serde_json::Map::new();
        payload.insert("event".to_string(), json!(event));
        state.events.emit("dsh_event", repo.id, payload);
    }

    if session_pk > 0 && input.event_type == "workspace_changes" && !input.files.is_empty() {
        let db = state.db.clone();
        let repo_for_task = repo.clone();
        tokio::task::spawn_blocking(move || {
            if let Err(error) = review::refresh_files(&db, &repo_for_task, session_pk) {
                eprintln!("[review] 刷新文件差异失败：{error:#}");
            }
        });
    }
    if session_pk > 0 && input.event_type == "turn_end" {
        let state_for_task = state.clone();
        let repo_for_task = repo.clone();
        tokio::task::spawn_blocking(move || {
            let project = state_for_task
                .chains
                .fresh_project(&state_for_task.db, &repo_for_task)
                .ok();
            let result = review::finalize(
                &state_for_task.db,
                &repo_for_task,
                session_pk,
                project.as_deref(),
            );
            if let Err(error) = &result {
                eprintln!("[review] 冻结会话失败：{error:#}");
                review::mark_failed(&state_for_task.db, session_pk, &format!("{error:#}"));
            }
            let mut payload = serde_json::Map::new();
            payload.insert("session".to_string(), json!(session_pk));
            payload.insert("ok".to_string(), json!(result.is_ok()));
            state_for_task
                .events
                .emit("review_ready", repo_for_task.id, payload);
        });
    }
    Ok(Json(DshIngestResponse {
        inserted: inserted.len(),
    }))
}

#[derive(Deserialize, Default)]
struct ReviewQuery {
    light: Option<String>,
}

async fn capabilities(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<i64>,
) -> Result<Json<JsonValue>, ApiError> {
    let repo = require_repo(&state, id)?;
    let project = state
        .chains
        .project(&state.db, &repo)
        .map_err(ApiError::internal)?;
    let symbols = crate::mcp::coverage::symbol_stats(&state, &repo).map_err(ApiError::internal)?;
    Ok(Json(crate::mcp::coverage::matrix(
        Some(&repo),
        Some(project.jvm.len()),
        Some(symbols),
    )))
}

async fn get_review(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<ReviewQuery>,
) -> Result<Json<review::ReviewReport>, ApiError> {
    let repo = require_repo(&state, repository_id)?;
    let repo_for_task = repo.clone();
    let db = state.db.clone();
    let refreshed =
        tokio::task::spawn_blocking(move || review::refresh_active(&db, &repo_for_task))
            .await
            .map_err(ApiError::internal)?;
    if let Err(error) = refreshed {
        eprintln!("[review] 活动回合实时刷新失败：{error:#}");
    }
    let light = matches!(query.light.as_deref(), Some("1" | "true" | "yes"));
    let report = if light {
        review::report_light(&state.db, repository_id)
    } else {
        review::report(&state.db, repository_id)
    };
    report
        .map(|mut report| {
            review::append_policy_risks(&mut report);
            Json(report)
        })
        .map_err(ApiError::internal)
}

#[derive(Debug, Deserialize)]
struct ReviewFileQuery {
    path: String,
}

#[derive(Debug, Deserialize)]
struct GitHookQuery {
    path: String,
    #[serde(default)]
    strict: bool,
}

/// 本地 `pre-commit` 的一次性入口：按仓库路径找到登记记录，基于当前工作区
/// 审阅结果，只汇报暂存文件关联的入口和风险。默认只提示，不阻断提交。
async fn git_hook_pre_commit(
    State(state): State<AppState>,
    Query(query): Query<GitHookQuery>,
) -> Result<Response, ApiError> {
    let target = canonical_path(&query.path);
    let repo = {
        let conn = state.db.read();
        db::all_repos(&conn)?
            .into_iter()
            .find(|repo| canonical_path(&repo.path) == target)
    }
    .ok_or_else(|| ApiError::bad("该仓库尚未在 codeInfo 中登记"))?;
    let root = repo.path.clone();
    let (staged, unstaged) =
        tokio::task::spawn_blocking(move || git_hook_changes(Path::new(&root)))
            .await
            .map_err(ApiError::internal)?;
    if staged.is_empty() {
        return Ok(text_response(
            "codeInfo · 提交前影响\n暂存区没有变更，跳过。\n".to_string(),
        ));
    }
    let db = state.db.clone();
    let repo_id = repo.id;
    let mut report = tokio::task::spawn_blocking(move || review::worktree_report(&db, repo_id))
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::internal)?;
    review::append_policy_risks(&mut report);
    Ok(text_response(git_hook_text(
        &repo,
        &report,
        &staged,
        &unstaged,
        query.strict,
    )))
}

fn text_response(body: String) -> Response {
    ([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], body).into_response()
}

fn canonical_path(raw: &str) -> PathBuf {
    std::fs::canonicalize(raw).unwrap_or_else(|_| PathBuf::from(raw))
}

fn git_hook_changes(root: &Path) -> (Vec<String>, Vec<String>) {
    (git_diff_names(root, true), git_diff_names(root, false))
}

fn git_diff_names(root: &Path, cached: bool) -> Vec<String> {
    let mut command = Command::new("git");
    command.arg("-C").arg(root).arg("diff");
    if cached {
        command.arg("--cached");
    }
    command.args(["--name-only", "-z"]);
    let Ok(output) = command.output() else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&output.stdout)
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(ToString::to_string)
        .collect()
}

fn git_hook_text(
    repo: &Repo,
    report: &review::ReviewReport,
    staged: &[String],
    unstaged: &[String],
    strict: bool,
) -> String {
    let staged_set = staged.iter().cloned().collect::<BTreeSet<_>>();
    let files = report
        .files
        .iter()
        .filter(|file| staged_set.contains(&file.path))
        .count();
    let entries = report
        .entrypoints
        .iter()
        .filter(|entry| git_hook_entry_touches(entry, &staged_set, &report.flows))
        .collect::<Vec<_>>();
    let risks = report
        .risks
        .iter()
        .filter(|risk| {
            risk.level == "high"
                && (entries.iter().any(|entry| {
                    risk.detail.contains(&entry.route) || risk.detail.contains(&entry.id)
                }) || staged.iter().any(|path| risk.detail.contains(path)))
        })
        .collect::<Vec<_>>();
    let blocks = strict && !risks.is_empty();
    let mut out = String::new();
    let _ = writeln!(out, "codeInfo · 提交前影响");
    let _ = writeln!(out, "仓库: {}", repo.name);
    let _ = writeln!(out, "暂存: {} 个文件 · 命中审阅 {} 个", staged.len(), files);
    let _ = writeln!(
        out,
        "影响: {} 个入口 · 覆盖 {}",
        entries.len(),
        if report.impact_coverage.is_empty() {
            "unknown"
        } else {
            &report.impact_coverage
        }
    );
    if report.impact_coverage != "complete" {
        let _ = writeln!(out, "注意: 影响覆盖不是 complete，0 个入口不等于没有影响。");
    }
    if repo.last_indexed_at.is_none() {
        let _ = writeln!(out, "提示: 仓库尚未完成索引，入口映射可能为空。");
    }
    if files == 0 {
        let _ = writeln!(
            out,
            "暂存文件不在最近一次审阅结果中；请先打开仓库或等待索引。"
        );
    }
    for entry in entries.iter().take(8) {
        let _ = writeln!(
            out,
            "- {} {} · {} ({})",
            entry.http_method, entry.route, entry.feature, entry.relation
        );
    }
    if entries.len() > 8 {
        let _ = writeln!(out, "  还有 {} 个入口，见网页审阅页", entries.len() - 8);
    }
    if entries.is_empty() && files > 0 {
        let _ = writeln!(
            out,
            "未把暂存文件映射到 HTTP 入口；仅凭这一点不能判定没有影响。"
        );
    }
    if !risks.is_empty() {
        let _ = writeln!(out, "高风险:");
        for risk in risks.iter().take(5) {
            let _ = writeln!(out, "- {}", risk.title);
            let detail = risk.detail.trim();
            if !detail.is_empty() {
                let _ = writeln!(out, "  {}", truncate_chars(detail, 160));
            }
        }
    }
    if !unstaged.is_empty() {
        let _ = writeln!(
            out,
            "提示: 工作区另有 {} 个未暂存文件，审阅结果可能包含它们。",
            unstaged.len()
        );
    }
    if strict {
        let _ = writeln!(out, "CODEINFO_BLOCK={}", u8::from(blocks));
    } else {
        let _ = writeln!(
            out,
            "提示: 设置 CODEINFO_HOOK_STRICT=1 可在高风险时阻断提交。"
        );
    }
    out
}

fn git_hook_entry_touches(
    entry: &activity::TurnEntrypoint,
    staged: &BTreeSet<String>,
    flows: &[review::ReviewFlow],
) -> bool {
    if staged.contains(&entry.file) {
        return true;
    }
    if staged
        .iter()
        .any(|path| entry.impact_evidence.contains(path) || entry.reason.contains(path))
    {
        return true;
    }
    flows
        .iter()
        .filter(|flow| flow.entry_id == entry.id)
        .flat_map(|flow| flow.steps.iter())
        .any(|step| staged.iter().any(|path| step.evidence.contains(path)))
}

fn truncate_chars(value: &str, limit: usize) -> String {
    let mut chars = value.chars();
    let text = chars.by_ref().take(limit).collect::<String>();
    if chars.next().is_some() {
        format!("{text}…")
    } else {
        text
    }
}

async fn get_review_file(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<ReviewFileQuery>,
) -> Result<Json<review::ReviewFileDetail>, ApiError> {
    require_repo(&state, repository_id)?;
    review::file_detail(&state.db, repository_id, &query.path)
        .map_err(ApiError::internal)?
        .map(Json)
        .ok_or_else(|| ApiError::not_found("该文件不在最近一次审阅会话中"))
}

#[derive(Debug, Deserialize)]
struct TurnReviewFileQuery {
    session_id: String,
    turn: i64,
    path: String,
}

async fn get_turn_review_file(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<TurnReviewFileQuery>,
) -> Result<Json<review::ReviewFileDetail>, ApiError> {
    review::file_detail_for_turn(
        &state.db,
        repository_id,
        &query.session_id,
        query.turn,
        &query.path,
    )
    .map_err(ApiError::internal)?
    .map(Json)
    .ok_or_else(|| ApiError::not_found("该文件不在这一轮变更中"))
}

#[derive(Debug, Deserialize)]
struct CommitReviewQuery {
    sha: String,
    #[serde(default)]
    refresh: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct DossierQuery {
    #[serde(default)]
    sha: Option<String>,
    #[serde(default)]
    session_id: Option<String>,
    #[serde(default)]
    turn: Option<i64>,
    #[serde(default)]
    refresh: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct TurnReviewQuery {
    session_id: String,
    turn: i64,
}

async fn get_turn_review(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<TurnReviewQuery>,
) -> Result<Json<review::ReviewReport>, ApiError> {
    require_repo(&state, repository_id)?;
    let mut report =
        review::report_for_turn(&state.db, repository_id, &query.session_id, query.turn)
            .map_err(ApiError::internal)?
            .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "历史轮次审阅快照不存在"))?;
    review::append_policy_risks(&mut report);
    Ok(Json(report))
}

fn append_policy_risks_to_json(value: &mut JsonValue) {
    let entries = value
        .get("entrypoints")
        .cloned()
        .and_then(|value| {
            serde_json::from_value::<Vec<crate::frontend::activity::TurnEntrypoint>>(value).ok()
        })
        .unwrap_or_default();
    let flows = value
        .get("flows")
        .cloned()
        .and_then(|value| serde_json::from_value::<Vec<review::ReviewFlow>>(value).ok())
        .unwrap_or_default();
    let risks = review::policy_risks(&entries, &flows);
    if risks.is_empty() {
        return;
    }
    let Some(object) = value.as_object_mut() else {
        return;
    };
    let list = object
        .entry("risks")
        .or_insert_with(|| JsonValue::Array(Vec::new()));
    let Some(array) = list.as_array_mut() else {
        return;
    };
    let existing = array
        .iter()
        .filter_map(|risk| Some((risk.get("title")?.as_str()?, risk.get("detail")?.as_str()?)))
        .map(|(title, detail)| format!("{title}\u{0}{detail}"))
        .collect::<std::collections::BTreeSet<_>>();
    for risk in risks {
        let key = format!("{}\u{0}{}", risk.title, risk.detail);
        if existing.contains(&key) {
            continue;
        }
        if let Ok(value) = serde_json::to_value(risk) {
            array.push(value);
        }
    }
    array.truncate(10);
}

async fn get_commit_review(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<CommitReviewQuery>,
) -> Result<Json<JsonValue>, ApiError> {
    let repo = require_repo(&state, repository_id)?;
    let root = repo.path.clone();
    let sha = query.sha.clone();
    let cache_sha = crate::frontend::commit_review::resolve_commit(Path::new(&root), &sha)
        .unwrap_or_else(|_| sha.clone());
    let force = query.refresh.unwrap_or(false);
    if !force {
        let cached =
            crate::core::db::commit_review_cache_get(&state.db.read(), repository_id, &cache_sha)
                .map_err(ApiError::internal)?;
        if let Some(raw) = cached
            && let Ok(value) = serde_json::from_str::<JsonValue>(&raw)
        {
            let mut value = value;
            append_policy_risks_to_json(&mut value);
            return Ok(Json(value));
        }
    }
    let mut report = tokio::task::spawn_blocking(move || {
        crate::frontend::commit_review::report(Path::new(&root), &sha)
    })
    .await
    .map_err(ApiError::internal)?
    .map_err(|error| ApiError::new(StatusCode::BAD_REQUEST, format!("{error:#}")))?;
    review::append_policy_risks(&mut report);
    let value = serde_json::to_value(&report).map_err(ApiError::internal)?;
    let raw = serde_json::to_string(&value).map_err(ApiError::internal)?;
    crate::core::db::commit_review_cache_put(&state.db.write(), repository_id, &cache_sha, &raw)
        .map_err(ApiError::internal)?;
    Ok(Json(value))
}

#[derive(Debug, Deserialize)]
struct CommitReviewFileQuery {
    sha: String,
    path: String,
    #[serde(default)]
    refresh: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct DossierSummariesQuery {
    shas: String,
}

#[derive(Debug, Serialize)]
struct DossierSummary {
    sha: String,
    short: String,
    subject: String,
    cached: bool,
    time_complexity: String,
    space_complexity: String,
    confidence: String,
    changed_methods: usize,
    high_risks: usize,
    medium_risks: usize,
    tests: usize,
    coverage: String,
}

async fn get_dossier_summaries(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<DossierSummariesQuery>,
) -> Result<Json<Vec<DossierSummary>>, ApiError> {
    let repo = require_repo(&state, repository_id)?;
    let mut shas = Vec::new();
    for sha in query
        .shas
        .split(',')
        .map(str::trim)
        .filter(|sha| !sha.is_empty())
    {
        if !shas.iter().any(|item| item == sha) {
            shas.push(sha.to_string());
        }
        if shas.len() >= 40 {
            break;
        }
    }
    let mut out = Vec::new();
    for sha in shas {
        let cache_sha = crate::frontend::commit_review::resolve_commit(Path::new(&repo.path), &sha)
            .unwrap_or_else(|_| sha.clone());
        let report =
            crate::core::db::commit_review_cache_get(&state.db.read(), repository_id, &cache_sha)
                .map_err(ApiError::internal)?
                .and_then(|raw| {
                    serde_json::from_str::<crate::frontend::review::ReviewReport>(&raw).ok()
                });
        let Some(report) = report else {
            out.push(DossierSummary {
                sha: sha.clone(),
                short: sha.chars().take(8).collect(),
                subject: String::new(),
                cached: false,
                time_complexity: "unknown".to_string(),
                space_complexity: "unknown".to_string(),
                confidence: "unknown".to_string(),
                changed_methods: 0,
                high_risks: 0,
                medium_risks: 0,
                tests: 0,
                coverage: "unknown".to_string(),
            });
            continue;
        };
        let dossier = tokio::task::spawn_blocking({
            let repo = repo.clone();
            let report = report.clone();
            move || dossier::build(&repo, &report)
        })
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::internal)?;
        let commit = report.commit.clone().unwrap_or_default();
        out.push(DossierSummary {
            sha: cache_sha,
            short: commit.short.clone(),
            subject: commit.subject.clone(),
            cached: true,
            time_complexity: dossier.performance.aggregate.time_complexity,
            space_complexity: dossier.performance.aggregate.space_complexity,
            confidence: dossier.performance.aggregate.confidence,
            changed_methods: dossier.performance.aggregate.changed_methods,
            high_risks: report
                .risks
                .iter()
                .filter(|risk| risk.level == "high")
                .count(),
            medium_risks: report
                .risks
                .iter()
                .filter(|risk| risk.level == "medium")
                .count(),
            tests: report.tests.len(),
            coverage: report.impact_coverage,
        });
    }
    Ok(Json(out))
}

async fn resolve_dossier_report(
    state: &AppState,
    repo: &Repo,
    query: DossierQuery,
) -> Result<(crate::frontend::review::ReviewReport, Option<String>), ApiError> {
    let root = repo.path.clone();
    let refresh = query.refresh.unwrap_or(false);
    let (mut report, cache_sha) = if let Some(sha) = query.sha.clone() {
        let cache_sha = crate::frontend::commit_review::resolve_commit(Path::new(&root), &sha)
            .unwrap_or_else(|_| sha.clone());
        let cached = if refresh {
            None
        } else {
            crate::core::db::commit_review_cache_get(&state.db.read(), repo.id, &cache_sha)
                .map_err(ApiError::internal)?
                .and_then(|raw| {
                    serde_json::from_str::<crate::frontend::review::ReviewReport>(&raw).ok()
                })
        };
        let report = if let Some(report) = cached {
            report
        } else {
            let root = root.clone();
            let sha = sha.clone();
            tokio::task::spawn_blocking(move || {
                crate::frontend::commit_review::report(Path::new(&root), &sha)
            })
            .await
            .map_err(ApiError::internal)?
            .map_err(|error| ApiError::new(StatusCode::BAD_REQUEST, format!("{error:#}")))?
        };
        (report, Some(cache_sha))
    } else if let (Some(session_id), Some(turn)) = (query.session_id.clone(), query.turn) {
        let db = state.db.clone();
        let repo_id = repo.id;
        let report = tokio::task::spawn_blocking(move || {
            review::report_for_turn(&db, repo_id, &session_id, turn)
        })
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("历史轮次审阅快照不存在"))?;
        (report, None)
    } else {
        let repo_for_task = repo.clone();
        let db = state.db.clone();
        let repo_id = repo.id;
        let report = tokio::task::spawn_blocking(move || {
            let _ = review::refresh_active(&db, &repo_for_task);
            review::report(&db, repo_id)
        })
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::internal)?;
        (report, None)
    };
    review::append_policy_risks(&mut report);
    if let Some(cache_sha) = cache_sha {
        let raw = serde_json::to_string(&report).map_err(ApiError::internal)?;
        crate::core::db::commit_review_cache_put(&state.db.write(), repo.id, &cache_sha, &raw)
            .map_err(ApiError::internal)?;
    }
    let prompt = if report.commit.is_none() {
        let conn = state.db.read();
        report.session.as_ref().and_then(|session| {
            dsh::session_prompt(&conn, repo.id, &session.session_id, session.turn)
                .ok()
                .flatten()
        })
    } else {
        None
    };
    Ok((report, prompt))
}

async fn get_dossier(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<DossierQuery>,
) -> Result<Json<dossier::ChangeDossier>, ApiError> {
    let repo = require_repo(&state, repository_id)?;
    let (report, prompt) = resolve_dossier_report(&state, &repo, query).await?;
    let dossier =
        tokio::task::spawn_blocking(move || dossier::build_with_prompt(&repo, &report, prompt))
            .await
            .map_err(ApiError::internal)?
            .map_err(ApiError::internal)?;
    Ok(Json(dossier))
}

async fn get_dossier_report(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<DossierQuery>,
) -> Result<Html<String>, ApiError> {
    let repo = require_repo(&state, repository_id)?;
    let (report, prompt) = resolve_dossier_report(&state, &repo, query).await?;
    let report_for_render = report.clone();
    let repo_for_task = repo.clone();
    let dossier = tokio::task::spawn_blocking(move || {
        dossier::build_with_prompt(&repo_for_task, &report, prompt)
    })
    .await
    .map_err(ApiError::internal)?
    .map_err(ApiError::internal)?;
    Ok(Html(dossier::visual::render(&dossier, &report_for_render)))
}

async fn get_commit_review_file(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<CommitReviewFileQuery>,
) -> Result<Json<JsonValue>, ApiError> {
    let repo = require_repo(&state, repository_id)?;
    let root = repo.path.clone();
    let sha = query.sha.clone();
    let path = query.path.clone();
    let cache_sha = crate::frontend::commit_review::resolve_commit(Path::new(&root), &sha)
        .unwrap_or_else(|_| sha.clone());
    let cache_path = path.clone();
    let force = query.refresh.unwrap_or(false);
    if !force {
        let cached = crate::core::db::commit_review_file_cache_get(
            &state.db.read(),
            repository_id,
            &cache_sha,
            &path,
        )
        .map_err(ApiError::internal)?;
        if let Some(raw) = cached
            && let Ok(value) = serde_json::from_str::<JsonValue>(&raw)
        {
            return Ok(Json(value));
        }
    }
    let detail = tokio::task::spawn_blocking(move || {
        crate::frontend::commit_review::file_detail(Path::new(&root), &sha, &path)
    })
    .await
    .map_err(ApiError::internal)?
    .map_err(|error| ApiError::new(StatusCode::BAD_REQUEST, format!("{error:#}")))?
    .ok_or_else(|| ApiError::not_found("该文件不在这个提交的变更中"))?;
    let value = serde_json::to_value(&detail).map_err(ApiError::internal)?;
    let raw = serde_json::to_string(&value).map_err(ApiError::internal)?;
    crate::core::db::commit_review_file_cache_put(
        &state.db.write(),
        repository_id,
        &cache_sha,
        &cache_path,
        &raw,
    )
    .map_err(ApiError::internal)?;
    Ok(Json(value))
}

#[derive(Debug, Deserialize)]
struct DshTurnsQuery {
    #[serde(default)]
    limit: Option<usize>,
}

async fn list_dsh_turns(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<DshTurnsQuery>,
) -> Result<Json<activity::DshTurns>, ApiError> {
    let repo = require_repo(&state, repository_id)?;
    let max_turns = query.limit.unwrap_or(12).clamp(1, 30);
    let state_for_task = state.clone();
    let view = tokio::task::spawn_blocking(move || {
        let project = state_for_task.chains.project(&state_for_task.db, &repo)?;
        let conn = state_for_task.db.read();
        let mut events = dsh::recent(&conn, repo.id, (max_turns * 40).clamp(200, 2000))?;
        if events.is_empty() {
            activity::build_watch(&conn, &project, repo.id, 40)
        } else {
            review::normalize_event_paths(Path::new(&repo.path), &mut events);
            activity::build(&conn, &project, repo.id, events, max_turns)
        }
    })
    .await
    .map_err(ApiError::internal)??;
    Ok(Json(view))
}

async fn list_dsh_events(
    State(state): State<AppState>,
    AxumPath(repository_id): AxumPath<i64>,
    Query(query): Query<DshFeedQuery>,
) -> Result<Json<DshFeed>, ApiError> {
    require_repo(&state, repository_id)?;
    let limit = query.limit.unwrap_or(120).clamp(1, 200);
    let conn = state.db.read();
    let events = dsh::recent(&conn, repository_id, limit).map_err(ApiError::internal)?;
    let last_event_at = dsh::last_event_at(&conn, repository_id).map_err(ApiError::internal)?;
    Ok(Json(DshFeed {
        events,
        last_event_at,
    }))
}

fn resolve_dsh_repo(
    state: &AppState,
    repository_id: Option<i64>,
    cwd: Option<&str>,
    path: &str,
    session_id: &str,
) -> Result<Repo, ApiError> {
    if let Some(id) = repository_id {
        return require_repo(state, id);
    }
    let repos = {
        let conn = state.db.read();
        db::all_repos(&conn).map_err(ApiError::internal)?
    };
    let cwd = cwd.map(str::trim).filter(|value| !value.is_empty());
    if let Some(cwd) = cwd
        && let Some(repo) = repo_containing(&repos, cwd)
    {
        return Ok(repo);
    }
    let path = path.trim();
    if !path.is_empty() {
        if let Some(repo) = repo_containing(&repos, path) {
            return Ok(repo);
        }
        // DSH 工具参数里的路径可能是相对 cwd 的；先拼回绝对路径再归属。
        if let Some(cwd) = cwd
            && !Path::new(path).is_absolute()
        {
            let joined = Path::new(cwd).join(path);
            if let Some(repo) = repo_containing(&repos, &joined.to_string_lossy()) {
                return Ok(repo);
            }
        }
    }
    if !session_id.is_empty() {
        let bound: Option<i64> = {
            let conn = state.db.read();
            conn.query_row(
                "SELECT repository_id FROM agent_sessions WHERE session_id=?1 ORDER BY id DESC LIMIT 1",
                [session_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(ApiError::internal)?
        };
        if let Some(id) = bound
            && let Some(repo) = repos.iter().find(|repo| repo.id == id)
        {
            return Ok(repo.clone());
        }
    }
    Err(ApiError::not_found(format!(
        "没有登记包含 cwd={cwd:?} 或 path={path:?} 的仓库"
    )))
}

fn repo_containing(repos: &[Repo], path: &str) -> Option<Repo> {
    let path = path.trim_end_matches('/');
    repos
        .iter()
        .filter(|repo| {
            let root = repo.path.trim_end_matches('/');
            !root.is_empty() && (path == root || path.starts_with(&format!("{root}/")))
        })
        .max_by_key(|repo| repo.path.len())
        .cloned()
}

fn clip_text(value: &str, max: usize) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(max)
        .collect()
}

fn clip_raw(value: &str, max: usize) -> String {
    value.trim().chars().take(max).collect()
}

async fn ws(State(state): State<AppState>, upgrade: WebSocketUpgrade) -> impl IntoResponse {
    let receiver = state.events.subscribe();
    upgrade.on_upgrade(move |socket| ws_loop(socket, receiver))
}

async fn ws_loop(mut socket: WebSocket, mut receiver: broadcast::Receiver<String>) {
    let hello = json!({"type": "hello", "ts": now_ms()}).to_string();
    if socket.send(Message::Text(hello.into())).await.is_err() {
        return;
    }
    loop {
        match receiver.recv().await {
            Ok(message) => {
                if socket.send(Message::Text(message.into())).await.is_err() {
                    break;
                }
            }
            Err(broadcast::error::RecvError::Lagged(_)) => continue,
            Err(broadcast::error::RecvError::Closed) => break,
        }
    }
}

async fn index() -> Html<&'static str> {
    Html(include_str!("../../web/index.html"))
}

async fn favicon_png() -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
        ],
        include_bytes!("../../web/assets/favicon.png").as_slice(),
    )
}

async fn logo_svg() -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, "image/svg+xml; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
        ],
        include_bytes!("../../web/assets/logo.svg").as_slice(),
    )
}

async fn app_js() -> impl IntoResponse {
    (
        [(
            header::CONTENT_TYPE,
            "application/javascript; charset=utf-8",
        )],
        include_str!("../../web/dist/app.js"),
    )
}

async fn style_css() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        include_str!("../../web/dist/style.css"),
    )
}

fn require_repo(state: &AppState, id: i64) -> Result<Repo, ApiError> {
    let conn = state.db.read();
    db::get_repo(&conn, id)?.ok_or_else(|| ApiError::not_found("仓库记录不存在"))
}

fn build_repo_view(state: &AppState, conn: &Connection, repo: Repo) -> Result<RepoView, ApiError> {
    let (files, lines, modules, symbols): (i64, i64, i64, i64) = conn.query_row(
        "SELECT
           (SELECT COUNT(*) FROM files WHERE repository_id=?1 AND deleted=0),
           (SELECT COALESCE(SUM(lines),0) FROM files WHERE repository_id=?1 AND deleted=0),
           (SELECT COUNT(*) FROM modules WHERE repository_id=?1),
           (SELECT COUNT(*) FROM symbols WHERE repository_id=?1 AND deleted=0)",
        [repo.id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
    )?;
    Ok(RepoView {
        git: git::is_git_repo(Path::new(&repo.path)),
        watching: state.watchers.is_watching(repo.id),
        scanning: state.indexer.is_scanning(repo.id),
        repo,
        files,
        lines,
        modules,
        symbols,
    })
}

fn query_modules(conn: &Connection, repository_id: i64) -> Result<Vec<ModuleSummary>, ApiError> {
    let mut stmt = conn.prepare(
        "SELECT id,name,evidence,file_count,symbol_count FROM modules
         WHERE repository_id=?1 ORDER BY file_count DESC,name ASC",
    )?;
    let rows = stmt.query_map([repository_id], |row| {
        Ok(ModuleSummary {
            id: row.get(0)?,
            name: row.get(1)?,
            evidence: row.get(2)?,
            files: row.get(3)?,
            symbols: row.get(4)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

fn query_last_scan(conn: &Connection, repository_id: i64) -> Result<Option<ScanInfo>, ApiError> {
    let scan = conn
        .query_row(
            "SELECT id,kind,files,lines,changed_files,duration_ms,scanned_at
             FROM scans WHERE repository_id=?1 ORDER BY id DESC LIMIT 1",
            [repository_id],
            |row| {
                Ok(ScanInfo {
                    id: row.get(0)?,
                    kind: row.get(1)?,
                    files: row.get(2)?,
                    lines: row.get(3)?,
                    changed_files: row.get(4)?,
                    duration_ms: row.get(5)?,
                    scanned_at: row.get(6)?,
                })
            },
        )
        .optional()?;
    Ok(scan)
}

fn query_changes(
    conn: &Connection,
    repository_id: i64,
    module: Option<&str>,
    limit: usize,
) -> Result<Vec<Change>, ApiError> {
    let mut out = Vec::new();
    match module {
        Some(module) => {
            let mut stmt = conn.prepare(
                "SELECT id,path,module,kind,symbols_added,symbols_removed,symbols_changed,created_at
                 FROM changes WHERE repository_id=?1 AND module=?2 ORDER BY id DESC LIMIT ?3",
            )?;
            let rows = stmt.query_map(params![repository_id, module, limit as i64], map_change)?;
            for row in rows {
                out.push(row?);
            }
        }
        None => {
            let mut stmt = conn.prepare(
                "SELECT id,path,module,kind,symbols_added,symbols_removed,symbols_changed,created_at
                 FROM changes WHERE repository_id=?1 ORDER BY id DESC LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![repository_id, limit as i64], map_change)?;
            for row in rows {
                out.push(row?);
            }
        }
    }
    Ok(out)
}

fn map_change(row: &rusqlite::Row<'_>) -> rusqlite::Result<Change> {
    let added: String = row.get(4)?;
    let removed: String = row.get(5)?;
    let changed: String = row.get(6)?;
    Ok(Change {
        id: row.get(0)?,
        path: row.get(1)?,
        module: row.get(2)?,
        kind: row.get(3)?,
        symbols_added: serde_json::from_str(&added).unwrap_or_default(),
        symbols_removed: serde_json::from_str(&removed).unwrap_or_default(),
        symbols_changed: serde_json::from_str(&changed).unwrap_or_default(),
        created_at: row.get(7)?,
    })
}

fn git_stats_for(state: &AppState, repo: &Repo) -> Result<GitStats, ApiError> {
    let stored: Option<String> = {
        let conn = state.db.read();
        conn.query_row(
            "SELECT git_stats FROM repositories WHERE id=?1",
            [repo.id],
            |row| row.get(0),
        )
        .optional()?
        .flatten()
    };

    if let Some(json) = stored
        && let Ok(stats) = serde_json::from_str::<GitStats>(&json)
    {
        return Ok(stats);
    }

    let root = Path::new(&repo.path);
    let stats = if git::is_git_repo(root) {
        git::git_stats(root)
    } else {
        GitStats {
            error: Some("目录没有可读取的 Git 历史".to_string()),
            ..GitStats::default()
        }
    };
    let json = serde_json::to_string(&stats).unwrap_or_else(|_| "{}".to_string());
    let conn = state.db.write();
    conn.execute(
        "UPDATE repositories SET git_stats=?1, git_total_commits=?2, git_error=?3 WHERE id=?4",
        params![json, stats.total_commits as i64, stats.error, repo.id],
    )?;
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use std::sync::Arc;
    use tempfile::TempDir;
    use tower::ServiceExt;

    fn test_state(host: &str, token: Option<&str>) -> (AppState, TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let config = Arc::new(Config {
            data_dir: dir.path().to_path_buf(),
            host: host.to_string(),
            port: 4317,
            watch: false,
            debounce_ms: 50,
            max_file_bytes: 1_000_000,
            auth_token: token.map(ToString::to_string),
        });
        (AppState::from_config(config).unwrap(), dir)
    }

    async fn status(
        app: Router,
        host: Option<&str>,
        origin: Option<&str>,
        token: Option<&str>,
    ) -> StatusCode {
        let mut builder = Request::builder().uri("/api/health");
        if let Some(host) = host {
            builder = builder.header(header::HOST, host);
        }
        if let Some(origin) = origin {
            builder = builder.header(header::ORIGIN, origin);
        }
        if let Some(token) = token {
            builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        app.oneshot(builder.body(Body::empty()).unwrap())
            .await
            .unwrap()
            .status()
    }

    #[test]
    fn git_hook_blocks_only_when_strict_and_linked_high_risk() {
        let repo = Repo {
            id: 1,
            path: "/tmp/hook-repo".to_string(),
            name: "hook-repo".to_string(),
            last_indexed_at: None,
        };
        let report = review::ReviewReport {
            session: None,
            commit: None,
            summary: review::ReviewSummary {
                files: 1,
                added: 1,
                deleted: 0,
                agent_files: 0,
                preexisting_files: 0,
                external_files: 1,
                entrypoints: 1,
                tests: 0,
                symbols: 0,
                unresolved_files: 0,
                related_entries: 0,
                other_entries: 0,
                verified: false,
                truncated: false,
            },
            files: Vec::new(),
            entrypoints: vec![activity::TurnEntrypoint {
                id: "demo#create".to_string(),
                http_method: "POST".to_string(),
                route: "/api/order".to_string(),
                controller: "DemoController".to_string(),
                method: "create".to_string(),
                feature: "下单".to_string(),
                business_goal: String::new(),
                file: "src/Order.java".to_string(),
                reason: String::new(),
                relation: "direct".to_string(),
                impact_confidence: "file".to_string(),
                impact_evidence: "src/Order.java:12".to_string(),
                matched_steps: Vec::new(),
                policy: Default::default(),
            }],
            related_entrypoints: Vec::new(),
            other_entries: Vec::new(),
            flows: Vec::new(),
            risks: vec![review::ReviewRisk {
                level: "high".to_string(),
                title: "写操作".to_string(),
                detail: "POST /api/order 命中写表".to_string(),
            }],
            tests: Vec::new(),
            notes: Vec::new(),
            verified: false,
            impact_coverage: "complete".to_string(),
            impact_coverage_reasons: Vec::new(),
        };
        let staged = vec!["src/Order.java".to_string()];
        let strict = git_hook_text(&repo, &report, &staged, &[], true);
        assert!(strict.contains("POST /api/order"), "{strict}");
        assert!(strict.contains("CODEINFO_BLOCK=1"), "{strict}");
        let loose = git_hook_text(&repo, &report, &staged, &[], false);
        assert!(!loose.contains("CODEINFO_BLOCK"), "{loose}");
    }

    #[tokio::test]
    async fn git_hook_rejects_unregistered_repo() {
        let (state, dir) = test_state("127.0.0.1", None);
        let path = dir.path().join("not-registered");
        std::fs::create_dir(&path).unwrap();
        let uri = format!("/api/git-hook/pre-commit?path={}", path.to_string_lossy());
        let response = router(state)
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .header(header::HOST, "127.0.0.1:4317")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn git_hook_skips_repo_without_staged_files() {
        let (state, dir) = test_state("127.0.0.1", None);
        let path = dir.path().join("hook-repo");
        std::fs::create_dir(&path).unwrap();
        let status = Command::new("git")
            .arg("init")
            .arg("-q")
            .arg(&path)
            .status()
            .unwrap();
        assert!(status.success());
        let path = path.canonicalize().unwrap();
        {
            let conn = state.db.write();
            db::upsert_repo(&conn, path.to_str().unwrap(), "hook-repo").unwrap();
        }
        let uri = format!("/api/git-hook/pre-commit?path={}", path.to_string_lossy());
        let response = router(state)
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .header(header::HOST, "127.0.0.1:4317")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("暂存区没有变更"), "{text}");
    }

    #[tokio::test]
    async fn allows_loopback_host_and_origin() {
        let (state, _dir) = test_state("127.0.0.1", None);
        assert_eq!(
            status(
                router(state),
                Some("127.0.0.1:4317"),
                Some("http://127.0.0.1:4317"),
                None
            )
            .await,
            StatusCode::OK
        );
    }

    #[tokio::test]
    async fn rejects_untrusted_host() {
        let (state, _dir) = test_state("127.0.0.1", None);
        assert_eq!(
            status(router(state), Some("evil.example:4317"), None, None).await,
            StatusCode::FORBIDDEN
        );
    }

    #[tokio::test]
    async fn rejects_untrusted_origin_and_cross_site_request() {
        let (state, _dir) = test_state("127.0.0.1", None);
        assert_eq!(
            status(
                router(state.clone()),
                Some("127.0.0.1:4317"),
                Some("https://evil.example"),
                None
            )
            .await,
            StatusCode::FORBIDDEN
        );
        let builder = Request::builder()
            .uri("/api/health")
            .header(header::HOST, "127.0.0.1:4317")
            .header("sec-fetch-site", "cross-site");
        let response = router(state)
            .oneshot(builder.body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn requires_token_when_bound_to_non_loopback() {
        let (state, _dir) = test_state("0.0.0.0", Some("secret"));
        assert_eq!(
            status(router(state.clone()), Some("127.0.0.1:4317"), None, None).await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            status(router(state), Some("127.0.0.1:4317"), None, Some("secret")).await,
            StatusCode::OK
        );
    }
}
