//! 编码 Agent -> codeInfo 的本地 Hook 转发器。
//!
//! 这个模块同时承担两件事：
//! 1. 被 `codeinfo hook ...` 子命令调用，从 stdin 读取 Claude Code / Codex
//!    的 Hook JSON，归一化成 codeInfo 的轻量事件并 POST 到本机；
//! 2. 为自动接入提供统一的 Hook 命令构造能力。
//!
//! Hook 永远不向 Agent 输出内容，也不因为 codeInfo 未启动而阻塞或返回
//! 非零退出码；采集失败只写 stderr。

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::time::Duration;

pub fn run_cli(args: &[String]) {
    if let Err(error) = run(args) {
        eprintln!("codeinfo hook: {error}");
    }
}

fn run(args: &[String]) -> Result<()> {
    let mut agent = String::new();
    let mut event = String::new();
    let mut endpoint = "http://127.0.0.1:4317/api/dsh/events".to_string();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--agent" => {
                index += 1;
                agent = args.get(index).cloned().unwrap_or_default();
            }
            "--event" => {
                index += 1;
                event = args.get(index).cloned().unwrap_or_default();
            }
            "--endpoint" => {
                index += 1;
                endpoint = args.get(index).cloned().unwrap_or_default();
            }
            other => bail!("未知参数 {other}"),
        }
        index += 1;
    }
    let agent = match agent.trim().to_ascii_lowercase().as_str() {
        "claude" | "claude-code" => "claude",
        "codex" => "codex",
        other => bail!("不支持的 Agent {other}"),
    };
    let mut raw = String::new();
    std::io::stdin().read_to_string(&mut raw)?;
    if raw.trim().is_empty() {
        return Ok(());
    }
    let input: Value = serde_json::from_str(&raw).context("Hook 输入不是合法 JSON")?;
    let hook_event = if event.trim().is_empty() {
        text(&input, &["hook_event_name", "hookEventName", "event"])
    } else {
        event
    };
    let Some(event_type) = event_type(&hook_event) else {
        return Ok(());
    };
    let session = session_id(&input, agent);
    let turn = if event_type == "turn_start" {
        // 状态文件只是回合编号优化，写失败不能阻断事件上报。
        next_turn(agent, &session).unwrap_or(1)
    } else {
        current_turn(agent, &session)
    };
    let tool = text(&input, &["tool_name", "toolName", "tool"]);
    let input_value = input
        .get("tool_input")
        .or_else(|| input.get("toolInput"))
        .or_else(|| input.get("input"))
        .cloned()
        .unwrap_or(Value::Null);
    let path = path_of(&input_value);
    let summary = summary_of(&tool, &input_value);
    let payload = json!({
        "agent": if agent == "claude" { "Claude Code" } else { "Codex" },
        "session_id": session,
        "turn": turn.max(1),
        "cwd": text(&input, &["cwd", "working_directory", "workingDirectory"]),
        "type": event_type,
        "tool": tool,
        "path": path,
        "summary": summary,
    });
    post_json(&endpoint, &payload)
}

fn event_type(raw: &str) -> Option<&'static str> {
    match raw
        .trim()
        .to_ascii_lowercase()
        .replace(['_', '-'], "")
        .as_str()
    {
        "pretooluse" => Some("tool_start"),
        "posttooluse" => Some("tool_end"),
        "userpromptsubmit" => Some("turn_start"),
        "stop" => Some("turn_end"),
        _ => None,
    }
}

fn text(input: &Value, keys: &[&str]) -> String {
    for key in keys {
        if let Some(value) = input.get(*key).and_then(Value::as_str) {
            if !value.trim().is_empty() {
                return value.trim().to_string();
            }
        }
    }
    String::new()
}

fn session_id(input: &Value, agent: &str) -> String {
    let direct = text(
        input,
        &[
            "session_id",
            "sessionId",
            "thread_id",
            "threadId",
            "conversation_id",
        ],
    );
    if !direct.is_empty() {
        return direct;
    }
    let transcript = text(input, &["transcript_path", "transcriptPath"]);
    if let Some(name) = PathBuf::from(transcript)
        .file_stem()
        .and_then(|value| value.to_str())
    {
        return name.to_string();
    }
    format!("{agent}-unknown")
}

fn path_of(input: &Value) -> String {
    let Some(object) = input.as_object() else {
        return String::new();
    };
    for key in [
        "file_path",
        "filePath",
        "path",
        "notebook_path",
        "notebookPath",
    ] {
        if let Some(value) = object.get(key).and_then(Value::as_str) {
            if !value.trim().is_empty() {
                return value.trim().to_string();
            }
        }
    }
    if let Some(paths) = object.get("paths").and_then(Value::as_array) {
        if let Some(value) = paths.first().and_then(Value::as_str) {
            return value.trim().to_string();
        }
    }
    if let Some(patch) = object.get("patch").and_then(Value::as_str) {
        for line in patch.lines() {
            if let Some(path) = line
                .strip_prefix("*** Update File: ")
                .or_else(|| line.strip_prefix("*** Add File: "))
                .or_else(|| line.strip_prefix("*** Delete File: "))
            {
                return path.trim().to_string();
            }
        }
    }
    String::new()
}

fn summary_of(tool: &str, input: &Value) -> String {
    let Some(object) = input.as_object() else {
        return String::new();
    };
    let keys = match tool.to_ascii_lowercase().as_str() {
        "bash" | "shell" | "terminal" | "command" => &["command", "cmd"][..],
        "grep" | "rg" | "search" => &["pattern", "query"][..],
        "web_search" | "webfetch" | "web_fetch" => &["query", "url"][..],
        _ => &["description", "command", "query", "url", "pattern"][..],
    };
    for key in keys {
        if let Some(value) = object.get(*key).and_then(Value::as_str) {
            if !value.trim().is_empty() {
                return value.trim().chars().take(240).collect();
            }
        }
    }
    String::new()
}

fn state_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("CODEINFO_HOOK_STATE_DIR") {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir);
        }
    }
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(".codeinfo")
        .join("hook-state")
}

fn state_path(agent: &str, session: &str) -> PathBuf {
    let mut hasher = Sha256::new();
    hasher.update(session.as_bytes());
    let suffix = format!("{:x}", hasher.finalize());
    state_dir().join(format!("{agent}-{}.turn", &suffix[..16]))
}

fn current_turn(agent: &str, session: &str) -> i64 {
    fs::read_to_string(state_path(agent, session))
        .ok()
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(1)
}

fn next_turn(agent: &str, session: &str) -> Result<i64> {
    let path = state_path(agent, session);
    let current = fs::read_to_string(&path)
        .ok()
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(0);
    let next = current + 1;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, next.to_string())?;
    Ok(next)
}

fn post_json(endpoint: &str, payload: &Value) -> Result<()> {
    let endpoint = endpoint.trim();
    let rest = endpoint
        .strip_prefix("http://")
        .context("Hook 仅支持本机 http:// 事件入口")?;
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    let path = format!("/{path}");
    let mut addresses = authority.to_socket_addrs()?;
    let address = addresses.next().context("事件入口地址无法解析")?;
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_millis(800))?;
    stream.set_read_timeout(Some(Duration::from_millis(1200)))?;
    stream.set_write_timeout(Some(Duration::from_millis(800)))?;
    let body = serde_json::to_vec(payload)?;
    write!(
        stream,
        "POST {path} HTTP/1.1\r\nHost: {authority}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(&body)?;
    let mut response = Vec::new();
    let _ = stream.read_to_end(&mut response);
    let head = String::from_utf8_lossy(&response);
    let status = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(0);
    if !(200..300).contains(&status) {
        bail!("事件入口返回 HTTP {status}");
    }
    Ok(())
}

/// 生成写入 Claude Code / Codex 配置的 Hook 命令。路径和 endpoint 都做
/// 单引号转义，避免空格或 shell 元字符改变命令含义。
pub fn hook_command(agent: &str, event: &str, endpoint: &str) -> Result<String> {
    let exe = std::env::current_exe().context("无法定位 codeInfo 可执行文件")?;
    Ok(format!(
        "CODEINFO_AGENT_HOOK=1 {} hook --agent {} --event {} --endpoint {}",
        shell_quote(&exe.to_string_lossy()),
        agent,
        event,
        shell_quote(endpoint)
    ))
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}
