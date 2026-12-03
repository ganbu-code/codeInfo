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

## 尚未覆盖

- 不执行被分析代码，不读取运行时；
- 不连接数据库，表结构由源码推断；
- 网关/Nacos 的实际鉴权与转发规则不在静态结论内；
- 工作区未索引改动不会自动进入结果；JVM 新鲜度依赖 class watcher 与 60 秒信任窗口。
