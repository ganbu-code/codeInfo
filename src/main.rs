use codeinfo::api::{self, AppState};
use codeinfo::chain::ChainEngine;
use codeinfo::core::config::Config;
use codeinfo::core::db::Db;
use codeinfo::core::events::EventHub;
use codeinfo::indexing::indexer::Indexer;
use codeinfo::indexing::watch::WatcherRegistry;
use std::sync::Arc;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = std::env::args().collect::<Vec<_>>();
    if args.get(1).map(String::as_str) == Some("hook") {
        codeinfo::core::agent_hook::run_cli(&args[2..]);
        return Ok(());
    }
    let config = Arc::new(Config::from_env()?);
    let db = Arc::new(Db::open(&config.db_path())?);
    let events = EventHub::new();
    let indexer = Indexer::new(
        db.clone(),
        config.clone(),
        events.clone(),
        tokio::runtime::Handle::current(),
    );
    let watchers = WatcherRegistry::new();
    let state = AppState {
        db,
        config: config.clone(),
        events,
        indexer,
        watchers,
        chains: ChainEngine::default(),
    };
    state.bootstrap();

    let app = api::router(state);
    let listener = tokio::net::TcpListener::bind((config.host.as_str(), config.port)).await?;
    println!("codeInfo: http://{}:{}", config.host, config.port);
    println!("数据目录: {}", config.data_dir.display());
    axum::serve(listener, app).await?;
    Ok(())
}
