//! Build the embedded frontend when its source changes.
//!
//! `web/dist/` is generated output and intentionally not committed. A clean
//! source checkout must run `npm install` once; this script then keeps the
//! bundle in sync with `web/src/` during `cargo build`.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::SystemTime;

const APP_JS: &str = "web/dist/app.js";
const STYLE_CSS: &str = "web/dist/style.css";

fn main() {
    println!("cargo:rerun-if-changed=web/src");
    println!("cargo:rerun-if-changed=web/index.html");
    println!("cargo:rerun-if-changed=package.json");

    let app = Path::new(APP_JS);
    let css = Path::new(STYLE_CSS);
    let dist_ready = app.is_file() && css.is_file();
    let source_newest = newest_mtime(Path::new("web/src"));
    let dist_oldest = [app, css].iter().filter_map(|path| modified(*path)).min();

    let stale = match (source_newest, dist_oldest) {
        (Some(source), Some(dist)) => source > dist,
        _ => true,
    };

    if !dist_ready || stale {
        run_frontend_build();
    }

    for path in [app, css] {
        if !path.is_file() {
            panic!(
                "缺少 {}。请先安装 Node.js，然后在仓库根目录执行 `npm install && npm run build`。",
                path.display()
            );
        }
    }
}

fn run_frontend_build() {
    let npm = std::env::var("NPM").unwrap_or_else(|_| "npm".to_string());
    println!("cargo:warning=前端产物缺失或过期，正在运行 `{npm} run build`");

    let status = Command::new(&npm)
        .args(["run", "build"])
        .status()
        .unwrap_or_else(|error| {
            panic!("无法运行 `{npm}`（{error}）。请先安装 Node.js 并执行 `npm install`。")
        });

    if !status.success() {
        panic!("前端构建失败（`{npm} run build` 退出码 {status}）。请先修复前端构建错误。");
    }
}

fn modified(path: impl AsRef<Path>) -> Option<SystemTime> {
    fs::metadata(path.as_ref())
        .and_then(|metadata| metadata.modified())
        .ok()
}

fn newest_mtime(path: &Path) -> Option<SystemTime> {
    if path.is_file() {
        return modified(path);
    }
    let mut newest = None;
    let entries = fs::read_dir(path).ok()?;
    for entry in entries.flatten() {
        let candidate = newest_mtime(&entry.path());
        if candidate > newest {
            newest = candidate;
        }
    }
    newest
}
