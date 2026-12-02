use anyhow::{Context, Result};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Config {
    pub data_dir: PathBuf,
    pub host: String,
    pub port: u16,
    pub watch: bool,
    pub debounce_ms: u64,
    pub max_file_bytes: u64,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        dotenvy::dotenv().ok();

        let data_dir = env_value("CODEINFO_DATA_DIR", "RKL_DATA_DIR")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("."));
        std::fs::create_dir_all(&data_dir)
            .with_context(|| format!("无法创建数据目录 {}", data_dir.display()))?;

        let host = env_value("CODEINFO_HOST", "RKL_HOST")
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| "127.0.0.1".to_string());
        let port = parse_env("CODEINFO_PORT", "RKL_PORT", 4317u16)?;
        let watch = parse_bool_env("CODEINFO_WATCH", "RKL_WATCH", true)?;
        let debounce_ms =
            parse_env::<u64>("CODEINFO_DEBOUNCE_MS", "RKL_DEBOUNCE_MS", 600)?.clamp(50, 10_000);
        let max_file_bytes =
            parse_env::<u64>("CODEINFO_MAX_FILE_BYTES", "RKL_MAX_FILE_BYTES", 2_000_000)?;

        Ok(Self {
            data_dir,
            host,
            port,
            watch,
            debounce_ms,
            max_file_bytes,
        })
    }

    pub fn db_path(&self) -> PathBuf {
        let next = self.data_dir.join("codeinfo.sqlite3");
        if next.exists() {
            return next;
        }
        // 兼容旧版本索引，避免改名后第一次启动看起来“数据丢了”。
        let legacy = self.data_dir.join("repo-knowledge-lite.sqlite3");
        if legacy.exists() {
            return legacy;
        }
        next
    }
}

fn env_value(key: &str, legacy: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| {
            std::env::var(legacy)
                .ok()
                .filter(|value| !value.trim().is_empty())
        })
}

fn parse_env<T>(key: &str, legacy: &str, default: T) -> Result<T>
where
    T: std::str::FromStr,
    T::Err: std::fmt::Display,
{
    match env_value(key, legacy) {
        Some(value) => value
            .trim()
            .parse::<T>()
            .map_err(|err| anyhow::anyhow!("{key} 配置无效: {err}")),
        None => Ok(default),
    }
}

fn parse_bool_env(key: &str, legacy: &str, default: bool) -> Result<bool> {
    let Some(value) = env_value(key, legacy) else {
        return Ok(default);
    };
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        other => anyhow::bail!("{key} 配置无效: {other}（应为 true/false）"),
    }
}
