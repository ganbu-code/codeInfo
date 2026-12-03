use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Config {
    pub data_dir: PathBuf,
    pub host: String,
    pub port: u16,
    pub watch: bool,
    pub debounce_ms: u64,
    pub max_file_bytes: u64,
    /// 非 loopback 绑定时必须提供；本地 loopback 默认不要求。
    pub auth_token: Option<String>,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        dotenvy::dotenv().ok();

        let data_dir = env_value("CODEINFO_DATA_DIR")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
            .unwrap_or_else(default_data_dir);
        std::fs::create_dir_all(&data_dir)
            .with_context(|| format!("无法创建数据目录 {}", data_dir.display()))?;

        let host = env_value("CODEINFO_HOST")
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| "127.0.0.1".to_string());
        let port = parse_env("CODEINFO_PORT", 4317u16)?;
        let watch = parse_bool_env("CODEINFO_WATCH", true)?;
        let debounce_ms = parse_env::<u64>("CODEINFO_DEBOUNCE_MS", 600)?.clamp(50, 10_000);
        let max_file_bytes = parse_env::<u64>("CODEINFO_MAX_FILE_BYTES", 2_000_000)?;
        let auth_token = env_value("CODEINFO_AUTH_TOKEN");

        Ok(Self {
            data_dir,
            host,
            port,
            watch,
            debounce_ms,
            max_file_bytes,
            auth_token,
        })
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("codeinfo.sqlite3")
    }

    pub fn is_loopback_host(&self) -> bool {
        is_loopback_host(&self.host)
    }
}

pub fn is_loopback_host(host: &str) -> bool {
    let host = host.trim().trim_start_matches('[').trim_end_matches(']');
    host.eq_ignore_ascii_case("localhost")
        || host == "::1"
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|address| address.is_loopback())
}

fn default_data_dir() -> PathBuf {
    // Keep existing installations working when the database is still next to
    // the binary; new installations use the tidier ./data directory.
    if Path::new("codeinfo.sqlite3").exists() {
        PathBuf::from(".")
    } else {
        PathBuf::from("data")
    }
}

fn env_value(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .filter(|value| !value.trim().is_empty())
}

fn parse_env<T>(key: &str, default: T) -> Result<T>
where
    T: std::str::FromStr,
    T::Err: std::fmt::Display,
{
    match env_value(key) {
        Some(value) => value
            .trim()
            .parse::<T>()
            .map_err(|err| anyhow::anyhow!("{key} 配置无效: {err}")),
        None => Ok(default),
    }
}

fn parse_bool_env(key: &str, default: bool) -> Result<bool> {
    let Some(value) = env_value(key) else {
        return Ok(default);
    };
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        other => anyhow::bail!("{key} 配置无效: {other}（应为 true/false）"),
    }
}
