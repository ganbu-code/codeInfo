//! JVM 缓存冷/热路径基准。
//!
//! 生成 N 个 class 文件后，在同一进程内：
//! 1. 第一次 `JvmProject::from_root` 计时（冷启动：遍历 + 解析 + 建 watcher）；
//! 2. 连续调用，计时热路径（应只做 Arc clone，不遍历 class 树）。
//!
//! 运行：
//! ```bash
//! cargo run --release --example jvm_cache_bench -- --classes 100000
//! ```
//! 需要本机有 `javac`，或用 `--class-file path/to/Some.class` 指定样本。

use codeinfo::frontend::jvm::JvmProject;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Options {
    classes: usize,
    hot: usize,
    class_file: Option<PathBuf>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut options = Options {
        classes: 100_000,
        hot: 500,
        ..Options::default()
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--classes" => {
                options.classes = args
                    .next()
                    .ok_or("--classes 需要数量")?
                    .parse()
                    .map_err(|_| "--classes 不是整数")?
            }
            "--hot" => {
                options.hot = args
                    .next()
                    .ok_or("--hot 需要次数")?
                    .parse()
                    .map_err(|_| "--hot 不是整数")?
            }
            "--class-file" => {
                options.class_file =
                    Some(PathBuf::from(args.next().ok_or("--class-file 需要路径")?))
            }
            other => return Err(format!("未知参数 {other}").into()),
        }
    }
    if options.classes == 0 || options.hot == 0 {
        return Err("--classes 和 --hot 必须大于 0".into());
    }

    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let sample = match options.class_file {
        Some(path) => path,
        None => compile_sample(root)?,
    };
    let bytes = std::fs::metadata(&sample)?.len();
    populate_classes(root, &sample, options.classes)?;

    // 冷启动：包含递归遍历、读取/解析 class、构建 watcher。
    let cold_start = Instant::now();
    let cold_project = JvmProject::from_root(root);
    let cold = cold_start.elapsed();

    let mut hot_times = Vec::with_capacity(options.hot);
    for _ in 0..options.hot {
        let started = Instant::now();
        let project = JvmProject::from_root(root);
        hot_times.push(started.elapsed());
        assert_eq!(project.len(), cold_project.len());
    }

    hot_times.sort();
    let min = hot_times.first().copied().unwrap_or_default();
    let median = hot_times[hot_times.len() / 2];
    let p95 = hot_times[(hot_times.len() * 95 / 100).min(hot_times.len() - 1)];
    let max = hot_times.last().copied().unwrap_or_default();
    let report = serde_json::json!({
        "classes": options.classes,
        "class_bytes": bytes,
        "cold_ms": millis(cold),
        "hot_n": options.hot,
        "hot_min_ms": millis(min),
        "hot_median_ms": millis(median),
        "hot_p95_ms": millis(p95),
        "hot_max_ms": millis(max),
        "parsed_entries": cold_project.len(),
        "root": root.display().to_string(),
    });
    println!("{report}");
    Ok(())
}

fn compile_sample(root: &Path) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let source_dir = root.join("sample-src/demo");
    std::fs::create_dir_all(&source_dir)?;
    let source = source_dir.join("Demo.java");
    std::fs::write(
        &source,
        "package demo; public class Demo { public String hello() { return \"ok\"; } }\n",
    )?;
    let output = root.join("sample-classes");
    let status = Command::new("javac")
        .current_dir(root)
        .args([
            "-d",
            output.to_str().ok_or("临时目录路径不是 UTF-8")?,
            source.to_str().ok_or("临时源码路径不是 UTF-8")?,
        ])
        .status();
    match status {
        Ok(status) if status.success() => Ok(output.join("demo/Demo.class")),
        Ok(status) => Err(format!("javac 退出码 {status}").into()),
        Err(error) => Err(format!("无法执行 javac（可用 --class-file 指定样本）：{error}").into()),
    }
}

fn populate_classes(
    root: &Path,
    sample: &Path,
    count: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    let classes = root.join("target/classes");
    let dirs = 1_000.min(count);
    let per_dir = count.div_ceil(dirs);
    let template = std::fs::read(sample)?;
    // 默认样本的 class 内部名是 demo/Demo。用同长度的唯一名替换常量池，
    // 让 10 万个文件对应 10 万个不同 FQN，而不是重复 FQN 去重。
    let replace_name = template
        .windows("demo/Demo".len())
        .any(|window| window == b"demo/Demo");
    let mut written = 0usize;
    for dir in 0..dirs {
        let package = classes.join(format!("pkg{dir:04}"));
        std::fs::create_dir_all(&package)?;
        for index in 0..per_dir {
            if written >= count {
                break;
            }
            let path = package.join(format!("Demo{index:04}.class"));
            if replace_name {
                let name = format!("p{dir:05}/{index:02}");
                assert_eq!(name.len(), "demo/Demo".len());
                let bytes = template
                    .windows("demo/Demo".len())
                    .position(|window| window == b"demo/Demo")
                    .map(|offset| {
                        let mut bytes = template.clone();
                        bytes[offset..offset + name.len()].copy_from_slice(name.as_bytes());
                        bytes
                    })
                    .ok_or("样本里找不到 demo/Demo")?;
                std::fs::write(path, bytes)?;
            } else {
                std::fs::copy(sample, path)?;
            }
            written += 1;
        }
        if dir % 100 == 0 {
            eprintln!("生成 class：{written}/{count}");
        }
    }
    Ok(())
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}
