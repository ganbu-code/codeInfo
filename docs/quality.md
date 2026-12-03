# 质量门禁与已知边界

## CI 检查项

`.github/workflows/ci.yml` 在每次 push 和 PR 上执行：

1. `cargo fmt --all -- --check`
2. `cargo clippy --all-targets -- -D warnings`
3. `cargo test`
4. `npm run typecheck && npm run bundle`

Rust 编译前会由 `build.rs` 检查前端产物；CI 先执行 `npm ci`，避免把 `web/dist` 提交进仓库。

## unwrap 治理

当前约定：**生产代码不新增 `unwrap()` / `expect()`；测试代码允许使用**。

盘点方式（按每个文件首个 `#[cfg(test)]` 之前统计）：

```sh
python3 - <<'PY'
from pathlib import Path
for path in Path("src").rglob("*.rs"):
    source = path.read_text()
    cut = source.find("#[cfg(test)]")
    body = source if cut < 0 else source[:cut]
    if body.count("unwrap()"):
        print(path, body.count("unwrap()"))
PY
```

当前结果为空。测试模块里的 `unwrap()` 用于快速定位 fixture 失败，不进入生产路径。

## review 拆分

`src/frontend/reviews/review.rs` 已拆成：

- `review/evidence.rs`：ChainNode 证据标题、artifact、置信度文案；
- `review/tests.rs`：图、diff、同步/异步证据测试；
- `review/session_tests.rs`：会话、基线、真实 Git 工作区测试。

`review.rs` 保留会话生命周期、报告构建和图增强，避免把纯格式化与测试继续堆在入口文件里。

## JVM 缓存基准

基准代码：[`examples/jvm_cache_bench.rs`](../examples/jvm_cache_bench.rs)。它生成 100,000 个 267 字节的 class 文件（1,000 个目录 × 100 个文件），并给每个文件写入唯一的内部类名，确保 `parsed_entries=100000`，不是同一个 FQN 去重后的假规模。

```bash
cargo run --release --example jvm_cache_bench -- --classes 100000 --hot 500
```

环境：Apple M4、macOS 27.2、release 构建。冷启动只计时 `JvmProject::from_root`，包含递归遍历、读取/解析 class 和建立 watcher；热路径重复调用同一函数。连续 3 次：

| 次数 | 冷启动 | 热路径中位数 | 热路径 p95 |
| --- | ---: | ---: | ---: |
| 1 | 6,338 ms | 0.0067 ms | 0.0073 ms |
| 2 | 4,291 ms | 0.0065 ms | 0.0068 ms |
| 3 | 5,804 ms | 0.0066 ms | 0.0145 ms |
| 中位数 | **5,804 ms** | **0.0066 ms** | **0.0073 ms** |

冷启动范围 4,291–6,338 ms，热路径中位数范围 6.50–6.71 µs，p95 范围 6.75–14.5 µs，最大单次 55 µs。单次运行峰值 RSS 约 181.7 MiB（`/usr/bin/time -l`，包含 100k 样本和进程本身）。

端到端另测（真实仓库 `matrix-cloud`，1,976 个 class，不是同一 100k 合成集）：

- MCP `get_capabilities`：进程冷启动 **4,206 ms**；随后 11 次中位数 **2.67 ms**、p95 **3.34 ms**；
- HTTP `GET /capabilities`：已有 JVM 缓存时 12 次中位数 **6.82 ms**、p95 **7.77 ms**（首个 30.84 ms 为端点/序列化抖动，不是进程冷启动）。

这些数字的边界：

- “冷”是进程内缓存冷，不是磁盘页缓存冷；文件刚生成，macOS 页缓存可能仍命中，因此不能当作最差磁盘延迟；
- 100k 合成 class 只有 267 字节，解析成本偏小；真实项目有更大常量池、注解和方法体，绝对耗时会更高；
- 热路径 6.6 µs 是 `JvmProject::from_root` 的 Arc clone；用户实际等待还要加 DB、Flow、JSON 序列化，故同时给出 HTTP/MCP 端到端数字；
- 没有设置性能 SLA；该基准用于验证“命中时不再遍历 class 树”和给出可复现量级，不替代生产压测。

## 尚未覆盖

- 不执行被分析代码，不读取运行时；
- 不连接数据库，表结构由源码推断；
- 网关/Nacos 的实际鉴权与转发规则不在静态结论内；
- 工作区未索引改动不会自动进入结果；JVM 新鲜度依赖 class watcher 与 60 秒信任窗口。
