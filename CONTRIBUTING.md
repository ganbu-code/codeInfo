# 参与贡献

感谢你愿意改进 codeInfo。这个项目优先保证三件事：本地优先、证据可核对、边界说清楚。

## 开始之前

- 先搜索已有 issue，避免重复；
- 小改动可以直接提交 PR；较大的能力（新的语言前端、新的审阅模型、数据库 schema 变更）建议先开 issue 说明目标和边界；
- 不要提交 `.env`、SQLite 索引、`target/`、`node_modules/` 或任何包含本机绝对路径的截图/日志。

## 开发环境

```bash
git clone <your-fork-url> codeInfo
cd codeInfo
npm install
npm run build
cp .env.example .env
cargo run
```

前端改动需要 Node.js 20+：

```bash
npm run typecheck
npm run build
cargo build
```

`web/dist/` 是提交到仓库的构建产物。只改 Rust 时不需要重新构建前端；改 `web/src/` 后必须重新 `npm run build`，再 `cargo build`，否则二进制仍嵌入旧资源。

## 分支与提交

- 从 `main` 创建功能分支，例如 `feat/python-entrypoints`、`fix/review-diff-trim`；
- 提交信息使用 `type(scope): 中文摘要`，例如：
  - `feat(review): 支持按提交缓存报告`
  - `fix(indexing): 跳过超限文件`
  - `docs: 补充 Agent Hook 说明`
- 一个 PR 尽量只做一件事；目录移动、格式化等纯机械改动单独提交，方便 review。

## 代码约定

- Rust 使用 edition 2024，提交前至少运行 `cargo check`；涉及解析/数据库的改动运行 `cargo test`；
- 前端至少运行 `npm run typecheck` 和 `npm run build`；
- 新增静态分析结果时，优先补充 `file:line` 证据和“未解析”状态，不要用猜测填充；
- 修改数据库 schema 时提供兼容迁移，避免已有本地索引直接失效；
- 修改 API 响应时同步更新 `docs/api.md`；
- 修改目录结构时同步更新 README 的目录树和模块文档。

## 测试与复现

- Java/Spring 改动请附最小复现仓库或关键源码片段；
- 审阅相关改动请说明：实时变更还是 Git Commit、是否涉及流程节点、是否涉及测试关联；
- 无法自动测试的静态分析边界，请在 PR 里列出“已知未解析场景”。

## 提交 PR

PR 描述建议包含：

1. 要解决的问题；
2. 改动范围；
3. 验证方式（命令、仓库、截图/DOM 检查）；
4. 已知边界和未覆盖场景。

维护者可能会要求补充最小复现或把纯重构拆成单独提交。

## License

提交代码即表示同意以 [MIT](LICENSE) 许可发布。