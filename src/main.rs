use codeinfo::api::{self, AppState};
use codeinfo::core::config::Config;
use std::sync::Arc;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = std::env::args().collect::<Vec<_>>();
    if args.get(1).map(String::as_str) == Some("hook") {
        codeinfo::core::agent_hook::run_cli(&args[2..]);
        return Ok(());
    }
    let config = Arc::new(Config::from_env()?);
    if args.get(1).map(String::as_str) == Some("mcp") {
        return codeinfo::mcp::run_stdio(config);
    }

    if !config.is_loopback_host() && config.auth_token.is_none() {
        anyhow::bail!(
            "绑定 {} 时必须设置 CODEINFO_AUTH_TOKEN，否则 HTTP API 会暴露给非本机请求",
            config.host
        );
    }
    let state = AppState::from_config(config.clone())?;
    state.bootstrap();

    let app = api::router(state);
    let listener = tokio::net::TcpListener::bind((config.host.as_str(), config.port)).await?;
    println!("codeInfo: http://{}:{}", config.host, config.port);
    println!("数据目录: {}", config.data_dir.display());
    axum::serve(listener, app).await?;
    Ok(())
}
