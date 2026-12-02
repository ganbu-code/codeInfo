//! 本机 DSH 自动接入：探测安装位置，写入 profile 插件与 Cordis patch。
//!
//! 页面只暴露“一键接入”，不要求用户执行 shell。真正的插件安装仍复用
//! `dsh plugin --profile ... add link:...`，这样 DSH 自己维护依赖和 profile。

use anyhow::{Context, Result, bail};
use serde::Serialize;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::core::config::Config;

const HOOK_NAME: &str = "dsh-codeinfo-hooks";
const HOOK_ID: &str = "codeinfo-dsh-hooks";
const DEFAULT_PROFILE: &str = "desktop";
const INSTALL_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, Serialize)]
pub struct DshBinary {
    pub path: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CodeInfoInfo {
    pub binary: String,
    pub root: String,
    pub hook_dir: String,
    pub endpoint: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProfileInfo {
    pub name: String,
    pub path: String,
    pub installed: bool,
    pub configured: bool,
    pub endpoint: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DshSetupProbe {
    pub dsh: Option<DshBinary>,
    pub codeinfo: CodeInfoInfo,
    pub profiles: Vec<ProfileInfo>,
    pub ready: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DshSetupResult {
    pub ok: bool,
    pub message: String,
    pub needs_restart: bool,
    pub probe: DshSetupProbe,
    pub log: Vec<String>,
}

pub fn probe(config: &Config) -> DshSetupProbe {
    let codeinfo = detect_codeinfo(config);
    let dsh = detect_dsh();
    let profiles = detect_profiles(&codeinfo.endpoint);
    let ready = dsh.is_some() && !codeinfo.hook_dir.is_empty();
    DshSetupProbe {
        dsh,
        codeinfo,
        profiles,
        ready,
    }
}

pub fn install(config: &Config) -> Result<DshSetupResult> {
    let before = probe(config);
    let dsh = before.dsh.clone().context(
        "未检测到 DSH。请先安装 DeepSeek Harness 客户端，或设置 DSH_BIN 指向 dsh 启动器。",
    )?;
    if before.codeinfo.hook_dir.is_empty() {
        bail!("找不到 codeInfo 自带的 Hook 插件目录，请从完整源码目录启动 codeInfo。");
    }
    let hook_dir = PathBuf::from(&before.codeinfo.hook_dir);
    if !hook_dir.join("package.json").is_file() {
        bail!("Hook 插件目录不完整：{}", hook_dir.display());
    }

    let mut log = Vec::new();
    let home = home_dir().context("找不到用户主目录，无法定位 DSH profile")?;
    let profiles = if before.profiles.is_empty() {
        vec![profile_info(
            &home,
            DEFAULT_PROFILE,
            &before.codeinfo.endpoint,
        )]
    } else {
        before.profiles.clone()
    };

    let mut configured = 0usize;
    for profile in &profiles {
        log.push(format!("检查 DSH profile：{}", profile.name));
        fs::create_dir_all(&profile.path)
            .with_context(|| format!("无法创建 profile 目录 {}", profile.path))?;

        // 即使 package.json 里已有依赖也执行一次 add：link 路径可能已经变了，
        // DSH 会自行做幂等处理。
        let output = run_plugin_install(&dsh.path, &profile.name, &hook_dir)?;
        if !output.is_empty() {
            log.push(format!("{}: {}", profile.name, output));
        }

        let patch_path = PathBuf::from(&profile.path).join("cordis.patch.yml");
        let raw = fs::read_to_string(&patch_path).unwrap_or_default();
        let (next, changed) = upsert_patch(&raw, &before.codeinfo.endpoint);
        if changed {
            write_patch(&patch_path, &next)?;
            log.push(format!("已写入配置：{}", patch_path.display()));
        } else {
            log.push(format!("配置已存在：{}", patch_path.display()));
        }
        let after = profile_info(&home, &profile.name, &before.codeinfo.endpoint);
        if after.configured {
            configured += 1;
        }
    }

    let probe = probe(config);
    let message = format!(
        "已接入 {configured}/{} 个 DSH profile。请重启 DSH 客户端（或等待 profile 热加载），下一轮工具调用开始上报。",
        profiles.len()
    );
    Ok(DshSetupResult {
        ok: configured > 0,
        message,
        needs_restart: true,
        probe,
        log,
    })
}

fn run_plugin_install(dsh: &str, profile: &str, hook_dir: &Path) -> Result<String> {
    let link = format!("link:{}", hook_dir.display());
    let mut child = Command::new(dsh)
        .arg("plugin")
        .arg("--profile")
        .arg(profile)
        .arg("add")
        .arg(&link)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("无法执行 DSH 命令：{dsh}"))?;
    let mut stdout = child.stdout.take();
    let mut stderr = child.stderr.take();
    let status = wait_with_timeout(&mut child)?;
    let mut out = String::new();
    let mut err = String::new();
    if let Some(mut pipe) = stdout.take() {
        let _ = pipe.read_to_string(&mut out);
    }
    if let Some(mut pipe) = stderr.take() {
        let _ = pipe.read_to_string(&mut err);
    }
    if !status.success() {
        let detail = if err.trim().is_empty() {
            out.trim()
        } else {
            err.trim()
        };
        bail!(
            "DSH profile {} 安装失败：{}",
            profile,
            friendly_error(detail)
        );
    }
    let line = out.trim();
    Ok(if line.is_empty() {
        String::new()
    } else {
        line.to_string()
    })
}

fn friendly_error(detail: &str) -> String {
    let lower = detail.to_ascii_lowercase();
    if lower.contains("eperm") || lower.contains("operation not permitted") {
        return "没有权限写入 DSH profile（~/.dsh）。请用正常用户权限启动 codeInfo 后重试。"
            .to_string();
    }
    if lower.contains("enoent") || lower.contains("not found") {
        return "DSH 命令找不到所需的运行环境，请确认 DSH 客户端完整安装。".to_string();
    }
    detail
        .lines()
        .rev()
        .find(|line| {
            let line = line.trim();
            !line.is_empty() && !line.starts_with("at ") && !line.starts_with("Node.js")
        })
        .unwrap_or("dsh plugin 返回失败")
        .trim()
        .to_string()
}

fn wait_with_timeout(child: &mut Child) -> Result<std::process::ExitStatus> {
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if started.elapsed() > INSTALL_TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            bail!(
                "安装超过 {} 秒，已中止；请确认 DSH 客户端可用后重试。",
                INSTALL_TIMEOUT.as_secs()
            );
        }
        thread::sleep(Duration::from_millis(120));
    }
}

fn detect_codeinfo(config: &Config) -> CodeInfoInfo {
    let binary = std::env::current_exe()
        .ok()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "codeinfo".to_string());
    let root = find_codeinfo_root();
    let hook_dir = root
        .as_ref()
        .map(|root| root.join("integrations").join(HOOK_NAME))
        .filter(|path| path.join("package.json").is_file())
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    let host = match config.host.as_str() {
        "0.0.0.0" | "::" | "[::]" => "127.0.0.1",
        other => other,
    };
    CodeInfoInfo {
        binary,
        root: root
            .map(|path| path.display().to_string())
            .unwrap_or_default(),
        hook_dir,
        endpoint: format!("http://{host}:{}/api/dsh/events", config.port),
    }
}

fn find_codeinfo_root() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(root) = std::env::var_os("CODEINFO_ROOT") {
        candidates.push(PathBuf::from(root));
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd);
    }
    if let Ok(exe) = std::env::current_exe() {
        let exe = fs::canonicalize(&exe).unwrap_or(exe);
        for ancestor in exe.ancestors().skip(1) {
            candidates.push(ancestor.to_path_buf());
        }
    }
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    candidates.into_iter().find(|root| {
        root.join("integrations")
            .join(HOOK_NAME)
            .join("package.json")
            .is_file()
    })
}

fn detect_dsh() -> Option<DshBinary> {
    let mut candidates = Vec::new();
    if let Some(path) = std::env::var_os("DSH_BIN") {
        candidates.push(PathBuf::from(path));
    }
    if let Some(path) = find_in_path("dsh") {
        candidates.push(path);
    }
    candidates.push(PathBuf::from(
        "/Applications/DeepSeek Harness.app/Contents/Resources/runtime/cli/bin/dsh",
    ));
    if let Some(home) = home_dir() {
        candidates.push(home.join(".local/bin/dsh"));
        candidates.push(home.join("bin/dsh"));
    }
    candidates.push(PathBuf::from("/opt/homebrew/bin/dsh"));
    candidates.push(PathBuf::from("/usr/local/bin/dsh"));

    let mut seen = std::collections::HashSet::new();
    for candidate in candidates {
        let path = fs::canonicalize(&candidate).unwrap_or(candidate);
        if !path.is_file() || !seen.insert(path.clone()) {
            continue;
        }
        let version = Command::new(&path)
            .arg("--version")
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| {
                String::from_utf8_lossy(&output.stdout)
                    .lines()
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string()
            })
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "版本未知".to_string());
        return Some(DshBinary {
            path: path.display().to_string(),
            version,
        });
    }
    None
}

fn detect_profiles(endpoint: &str) -> Vec<ProfileInfo> {
    let Some(home) = home_dir() else {
        return Vec::new();
    };
    let root = home.join(".dsh").join("profiles");
    let mut names = Vec::new();
    if let Ok(entries) = fs::read_dir(&root) {
        for entry in entries.flatten() {
            if !entry.file_type().ok().is_some_and(|kind| kind.is_dir()) {
                continue;
            }
            let Some(name) = entry.file_name().to_str().map(ToString::to_string) else {
                continue;
            };
            if name == "node_modules" || name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            // DSH profile 至少有 package.json 或 patch；profiles 根目录下还可能有
            // pnpm 的 node_modules，它不是 profile，不能对它执行 dsh plugin。
            if path.join("package.json").is_file() || path.join("cordis.patch.yml").is_file() {
                names.push(name);
            }
        }
    }
    names.sort();
    if names.is_empty() {
        names.push(DEFAULT_PROFILE.to_string());
    }
    names
        .into_iter()
        .map(|name| profile_info(&home, &name, endpoint))
        .collect()
}

fn profile_info(home: &Path, name: &str, endpoint: &str) -> ProfileInfo {
    let path = home.join(".dsh").join("profiles").join(name);
    let package = fs::read_to_string(path.join("package.json")).unwrap_or_default();
    let installed =
        package.contains(HOOK_NAME) || path.join("node_modules").join(HOOK_NAME).exists();
    let patch_path = path.join("cordis.patch.yml");
    let patch = fs::read_to_string(&patch_path).unwrap_or_default();
    let configured = patch.contains(&format!("id: {HOOK_ID}"))
        && patch_endpoint(&patch).is_some_and(|value| value == endpoint);
    ProfileInfo {
        name: name.to_string(),
        path: path.display().to_string(),
        installed,
        configured,
        endpoint: patch_endpoint(&patch).unwrap_or_default(),
    }
}

fn patch_endpoint(patch: &str) -> Option<String> {
    patch.lines().find_map(|line| {
        line.trim().strip_prefix("endpoint:").map(|value| {
            value
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .to_string()
        })
    })
}

fn upsert_patch(raw: &str, endpoint: &str) -> (String, bool) {
    let mut lines: Vec<String> = raw.lines().map(ToString::to_string).collect();
    if raw.trim().is_empty() || raw.trim() == "[]" {
        lines.clear();
    }
    let id_index = lines.iter().position(|line| {
        let trimmed = line.trim_start();
        trimmed.starts_with(&format!("id: {HOOK_ID}"))
            || trimmed.starts_with(&format!("- id: {HOOK_ID}"))
    });

    let mut changed = false;
    if let Some(start) = id_index {
        let indent = leading_spaces(&lines[start]);
        let mut end = lines.len();
        for (index, line) in lines.iter().enumerate().skip(start + 1) {
            let trimmed = line.trim_start();
            if !trimmed.is_empty() && leading_spaces(line) <= indent && trimmed.starts_with("- ") {
                end = index;
                break;
            }
        }
        let endpoint_index =
            (start..end).find(|index| lines[*index].trim_start().starts_with("endpoint:"));
        if let Some(index) = endpoint_index {
            let pad = leading_spaces(&lines[index]);
            let next = format!("{}endpoint: \"{endpoint}\"", " ".repeat(pad));
            if lines[index] != next {
                lines[index] = next;
                changed = true;
            }
        } else {
            let config_index =
                (start..end).find(|index| lines[*index].trim_start().starts_with("config:"));
            let index = config_index.map(|index| index + 1).unwrap_or(start + 1);
            let pad = config_index
                .map(|index| leading_spaces(&lines[index]) + 2)
                .unwrap_or(indent + 4);
            lines.insert(
                index,
                format!("{}endpoint: \"{endpoint}\"", " ".repeat(pad)),
            );
            changed = true;
        }
    } else {
        let base = lines.join("\n").trim_end().to_string();
        let block = format!(
            "- insert:\n    - id: {HOOK_ID}\n      name: \"{HOOK_NAME}\"\n      config:\n        endpoint: \"{endpoint}\""
        );
        let next = if base.is_empty() {
            format!("{block}\n")
        } else {
            format!("{base}\n\n{block}\n")
        };
        return (next, true);
    }

    let mut next = lines.join("\n");
    if !next.ends_with('\n') {
        next.push('\n');
    }
    if next != raw {
        changed = true;
    }
    (next, changed)
}

fn write_patch(path: &Path, content: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    if path.exists() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let backup = path.with_file_name(format!(
            "{}.bak.{stamp}",
            path.file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("cordis.patch.yml")
        ));
        fs::copy(path, &backup).with_context(|| format!("无法备份 {}", path.display()))?;
    }
    let tmp = path.with_file_name(format!(
        ".{}.tmp",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("cordis.patch.yml")
    ));
    fs::write(&tmp, content).with_context(|| format!("无法写入 {}", tmp.display()))?;
    if let Ok(metadata) = fs::metadata(path) {
        let _ = fs::set_permissions(&tmp, metadata.permissions());
    }
    fs::rename(&tmp, path).with_context(|| format!("无法更新 {}", path.display()))?;
    Ok(())
}

fn find_in_path(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|dir| dir.join(name))
            .find(|candidate| candidate.is_file())
    })
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

fn leading_spaces(line: &str) -> usize {
    line.chars().take_while(|ch| *ch == ' ').count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_patch_when_missing() {
        let (next, changed) = upsert_patch("", "http://127.0.0.1:4317/api/dsh/events");
        assert!(changed);
        assert!(next.contains("- insert:"));
        assert!(next.contains("id: codeinfo-dsh-hooks"));
        assert!(next.contains("endpoint: \"http://127.0.0.1:4317/api/dsh/events\""));
    }

    #[test]
    fn is_idempotent_and_updates_endpoint() {
        let first = upsert_patch("[]", "http://127.0.0.1:4317/api/dsh/events").0;
        let (second, changed) = upsert_patch(&first, "http://127.0.0.1:4317/api/dsh/events");
        assert!(!changed);
        assert_eq!(first, second);
        let (third, changed) = upsert_patch(&first, "http://127.0.0.1:4399/api/dsh/events");
        assert!(changed);
        assert!(third.contains("http://127.0.0.1:4399/api/dsh/events"));
        assert!(!third.contains("4317"));
    }

    #[test]
    fn maps_permission_errors_to_actionable_message() {
        let message =
            friendly_error("Error: EPERM: operation not permitted, open .../package.json.lock");
        assert!(message.contains("没有权限"));
        assert!(message.contains("codeInfo"));
    }

    #[test]
    fn keeps_existing_profile_patch() {
        let raw = "- id: ui-theme\n  name: \"@deepseek-ai/dsh-client-ui-theme\"\n  config:\n    preference: light\n";
        let (next, changed) = upsert_patch(raw, "http://127.0.0.1:4317/api/dsh/events");
        assert!(changed);
        assert!(next.starts_with(raw));
        assert!(next.contains("codeinfo-dsh-hooks"));
    }
}
