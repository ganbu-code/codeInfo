//! 编码 Agent 自动接入：探测 DSH / Claude Code / Codex，写入本地 Hook。
//!
//! DSH 复用 `dsh_setup`；Claude Code 写 `~/.claude/settings.json` 的 Hooks；
//! Codex 写 `$CODEX_HOME/hooks.json`。三者最终都调用同一个
//! `codeinfo hook` 转发器，只发送归一化摘要。

use anyhow::{Context, Result, bail};
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::core::agent_hook;
use crate::core::config::Config;
use crate::core::dsh_setup;

const CLAUDE_EVENTS: &[&str] = &["UserPromptSubmit", "PreToolUse", "PostToolUse", "Stop"];
const CODEX_EVENTS: &[&str] = &["UserPromptSubmit", "PreToolUse", "PostToolUse", "Stop"];

#[derive(Debug, Clone, Serialize)]
pub struct AgentItem {
    pub id: String,
    pub name: String,
    pub description: String,
    pub detected: bool,
    pub configured: bool,
    pub version: String,
    pub path: String,
    pub config_path: String,
    pub hint: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentSetupProbe {
    pub endpoint: String,
    pub agents: Vec<AgentItem>,
    pub connected: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentSetupResult {
    pub ok: bool,
    pub message: String,
    pub needs_restart: bool,
    pub probe: AgentSetupProbe,
}

pub fn probe(config: &Config) -> AgentSetupProbe {
    let endpoint = endpoint(config);
    let dsh = dsh_setup::probe(config);
    let claude_path = find_executable("claude").or_else(find_claude_common);
    let claude_config = claude_settings_path();
    let codex_path = find_executable("codex").or_else(find_codex_common);
    let codex_config = codex_hooks_path();
    let agents = vec![
        AgentItem {
            id: "dsh".to_string(),
            name: "DSH".to_string(),
            description: "DeepSeek Harness".to_string(),
            detected: dsh.dsh.is_some(),
            configured: dsh.profiles.iter().any(|profile| profile.configured),
            version: dsh
                .dsh
                .as_ref()
                .map(|binary| binary.version.clone())
                .unwrap_or_default(),
            path: dsh
                .dsh
                .as_ref()
                .map(|binary| binary.path.clone())
                .unwrap_or_default(),
            config_path: dsh
                .profiles
                .iter()
                .find(|profile| profile.configured)
                .or_else(|| dsh.profiles.first())
                .map(|profile| profile.path.clone())
                .unwrap_or_default(),
            hint: "安装本地 Hook，自动归因 DSH 的每轮修改".to_string(),
        },
        AgentItem {
            id: "claude".to_string(),
            name: "Claude Code".to_string(),
            description: "Anthropic Claude Code".to_string(),
            detected: claude_path.is_some(),
            configured: config_has_hook(&claude_config),
            version: claude_path.as_deref().map(version_of).unwrap_or_default(),
            path: claude_path
                .map(|path| path.to_string_lossy().to_string())
                .unwrap_or_default(),
            config_path: claude_config.to_string_lossy().to_string(),
            hint: "写入 Claude Code Hooks，自动上报工具调用和回合".to_string(),
        },
        AgentItem {
            id: "codex".to_string(),
            name: "Codex".to_string(),
            description: "OpenAI Codex".to_string(),
            detected: codex_path.is_some(),
            configured: config_has_hook(&codex_config),
            version: codex_path.as_deref().map(version_of).unwrap_or_default(),
            path: codex_path
                .map(|path| path.to_string_lossy().to_string())
                .unwrap_or_default(),
            config_path: codex_config.to_string_lossy().to_string(),
            hint: "写入 Codex Hooks，自动上报工具调用和回合".to_string(),
        },
    ];
    let connected = agents.iter().filter(|agent| agent.configured).count();
    AgentSetupProbe {
        endpoint,
        agents,
        connected,
    }
}

pub fn install(config: &Config, id: &str) -> Result<AgentSetupResult> {
    let endpoint = endpoint(config);
    let message = match id {
        "dsh" => {
            let result = dsh_setup::install(config)?;
            result.message
        }
        "claude" => {
            find_executable("claude")
                .or_else(find_claude_common)
                .context("未检测到 Claude Code。请先安装 Claude Code，或把它加入 PATH。")?;
            install_claude(&endpoint)?;
            "已写入 Claude Code Hooks。重启 Claude Code 后，下一轮工具调用开始上报。".to_string()
        }
        "codex" => {
            find_executable("codex")
                .or_else(find_codex_common)
                .context("未检测到 Codex。请先安装 Codex，或把它加入 PATH。")?;
            install_codex(&endpoint)?;
            "已写入 Codex Hooks。重启 Codex 后首次会请求确认 Hook，允许后下一轮工具调用开始上报。"
                .to_string()
        }
        other => bail!("未知 Agent {other}"),
    };
    let probe = probe(config);
    let agent = probe
        .agents
        .iter()
        .find(|agent| agent.id == id)
        .cloned()
        .context("接入后无法重新读取 Agent 状态")?;
    Ok(AgentSetupResult {
        ok: agent.configured,
        message,
        needs_restart: true,
        probe,
    })
}

fn endpoint(config: &Config) -> String {
    let host = match config.host.as_str() {
        "" | "0.0.0.0" | "::" | "[::]" => "127.0.0.1",
        other => other,
    };
    format!("http://{host}:{}/api/dsh/events", config.port)
}

fn install_claude(endpoint: &str) -> Result<()> {
    let path = claude_settings_path();
    let mut root = read_object(&path)?;
    let hooks = root
        .entry("hooks".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    let hooks = hooks
        .as_object_mut()
        .context("Claude Code settings.json 的 hooks 不是对象，未修改配置")?;
    for event in CLAUDE_EVENTS {
        let command = agent_hook::hook_command("claude", event, endpoint)?;
        append_hook(hooks, event, &command, false)?;
    }
    write_json(&path, &Value::Object(root))
}

fn install_codex(endpoint: &str) -> Result<()> {
    let path = codex_hooks_path();
    let mut root = read_object(&path)?;
    let hooks = root
        .entry("hooks".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    let hooks = hooks
        .as_object_mut()
        .context("Codex hooks.json 的 hooks 不是对象，未修改配置")?;
    for event in CODEX_EVENTS {
        let command = agent_hook::hook_command("codex", event, endpoint)?;
        append_hook(
            hooks,
            event,
            &command,
            matches!(*event, "PreToolUse" | "PostToolUse"),
        )?;
    }
    write_json(&path, &Value::Object(root))
}

fn append_hook(
    hooks: &mut Map<String, Value>,
    event: &str,
    command: &str,
    matcher: bool,
) -> Result<()> {
    let entries = hooks
        .entry(event.to_string())
        .or_insert_with(|| Value::Array(Vec::new()));
    let entries = entries
        .as_array_mut()
        .with_context(|| format!("{event} 的 Hook 配置不是数组，未修改配置"))?;
    if entries.iter().any(|entry| {
        entry
            .get("hooks")
            .and_then(Value::as_array)
            .map(|handlers| handlers.iter().any(|handler| hook_matches(handler)))
            .unwrap_or(false)
    }) {
        return Ok(());
    }
    let mut entry = Map::new();
    if matcher {
        entry.insert("matcher".to_string(), Value::String(".*".to_string()));
    }
    entry.insert(
        "hooks".to_string(),
        Value::Array(vec![json!({
            "type": "command",
            "command": command,
        })]),
    );
    entries.push(Value::Object(entry));
    Ok(())
}

fn hook_matches(value: &Value) -> bool {
    value
        .get("command")
        .and_then(Value::as_str)
        .map(|command| command.contains("CODEINFO_AGENT_HOOK=1") && command.contains(" hook "))
        .unwrap_or(false)
}

fn config_has_hook(path: &Path) -> bool {
    let Ok(raw) = fs::read_to_string(path) else {
        return false;
    };
    let Ok(value) = serde_json::from_str::<Value>(&raw) else {
        return false;
    };
    value_has_hook(&value)
}

fn value_has_hook(value: &Value) -> bool {
    match value {
        Value::Object(object) => object.values().any(value_has_hook),
        Value::Array(items) => items.iter().any(value_has_hook),
        Value::String(text) => text.contains("CODEINFO_AGENT_HOOK=1") && text.contains(" hook "),
        _ => false,
    }
}

fn read_object(path: &Path) -> Result<Map<String, Value>> {
    match fs::read_to_string(path) {
        Ok(raw) => {
            let value: Value = serde_json::from_str(&raw)
                .with_context(|| format!("{} 不是合法 JSON，未修改配置", path.display()))?;
            value
                .as_object()
                .cloned()
                .with_context(|| format!("{} 顶层不是对象，未修改配置", path.display()))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Map::new()),
        Err(error) => Err(error).with_context(|| format!("无法读取 {}", path.display())),
    }
}

fn write_json(path: &Path, value: &Value) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let raw = serde_json::to_string_pretty(value)? + "\n";
    let temp = path.with_extension("codeinfo-tmp");
    fs::write(&temp, raw)?;
    if let Ok(metadata) = fs::metadata(path) {
        // 保留用户原有权限，避免把可能含凭据的 settings.json 放宽。
        fs::set_permissions(&temp, metadata.permissions())?;
    } else {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&temp, fs::Permissions::from_mode(0o600))?;
        }
    }
    fs::rename(&temp, path)?;
    Ok(())
}

fn claude_settings_path() -> PathBuf {
    if let Some(dir) = std::env::var_os("CLAUDE_CONFIG_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir).join("settings.json");
        }
    }
    home_dir().join(".claude").join("settings.json")
}

fn codex_hooks_path() -> PathBuf {
    if let Some(dir) = std::env::var_os("CODEX_HOME") {
        if !dir.is_empty() {
            return PathBuf::from(dir).join("hooks.json");
        }
    }
    home_dir().join(".codex").join("hooks.json")
}

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn find_executable(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
        #[cfg(windows)]
        {
            let candidate = dir.join(format!("{name}.exe"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn find_claude_common() -> Option<PathBuf> {
    [
        home_dir().join(".local/bin/claude"),
        PathBuf::from("/opt/homebrew/bin/claude"),
        PathBuf::from("/usr/local/bin/claude"),
    ]
    .into_iter()
    .find(|path| path.is_file())
}

fn find_codex_common() -> Option<PathBuf> {
    [
        home_dir().join(".codex/bin/codex"),
        PathBuf::from(
            "/Applications/ChatGPT.app/Contents/Resources/codex-cli/CodexCLI.app/Contents/MacOS/codex",
        ),
    ]
    .into_iter()
    .find(|path| path.is_file())
}

fn version_of(path: &Path) -> String {
    let Ok(output) = Command::new(path).arg("--version").output() else {
        return String::new();
    };
    let text = if output.stdout.is_empty() {
        String::from_utf8_lossy(&output.stderr).to_string()
    } else {
        String::from_utf8_lossy(&output.stdout).to_string()
    };
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("WARNING"))
        .unwrap_or("")
        .chars()
        .take(80)
        .collect()
}
