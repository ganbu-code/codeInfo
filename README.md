<div align="center">

<img src="web/assets/logo.svg" width="420" alt="codeInfo logo" />

# codeInfo

**codeInfo 在本机把代码仓库索引成可读、可追踪、可验证的工程知识层。**

本地优先 · 静态分析 · 代码审阅 · 业务链路 · JVM 证据

[![Rust](https://img.shields.io/badge/Rust-2024-000?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Axum](https://img.shields.io/badge/Axum-0.8-2f6feb)](https://github.com/tokio-rs/axum)
[![SQLite](https://img.shields.io/badge/SQLite-embedded-003b57?logo=sqlite&logoColor=white)](https://www.sqlite.org/)
[![Local first](https://img.shields.io/badge/local--first-no%20cloud-0f766e)](#数据与隐私)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)

[快速开始](#快速开始) · [为什么选择](#为什么选择-codeinfo) · [功能](#能做什么) · [实现](#怎么实现) · [API](docs/api.md)

</div>

## 快速开始

### 环境要求

- Rust stable（edition 2024）
- Node.js 20+（从源码构建前端需要；只运行已发布的二进制不需要）
- macOS / Linux / Windows

### 从源码运行

```bash
git clone <your-fork-url> codeInfo
cd codeInfo
npm install
npm run build
cp .env.example .env
cargo run
```

打开 <http://127.0.0.1:4317>。

`web/dist/` 是前端构建产物，不提交到 Git。`build.rs` 会在产物缺失或 `web/src/` 更新后自动执行 `npm run build`；如果自动构建失败，先手动执行上面的 `npm install && npm run build`。

### 第一次使用

首次启动会扫描当前目录、常见开发目录和已登记仓库的父目录，把识别出的 Git / Maven / Gradle / Node / Python / Rust 工程列为候选。点“添加并打开”即可登记并建立索引。

### 构建 release 二进制

```bash
cargo build --release
./target/release/codeinfo
```

## 为什么选择 codeInfo

大多数代码搜索工具回答“这个符号在哪”，codeInfo 进一步回答“它为什么在这里、谁在调用它、改动它会碰到什么”。

| 常规做法 | codeInfo |
| --- | --- |
| 从目录和类名开始翻源码 | 从业务入口和主流程开始读 |
| 调用链靠人脑拼接 | Controller → Service → Mapper → 表，节点带 `file:line` |
| Diff 只有文件行号 | Diff 映射到符号、入口、流程节点和测试 |
| 运行时行为靠猜 | 读取编译后的 class，展示字节码调用与静态推演 |
| 代码上传到云端分析 | 全部索引、查询、审阅都在本机完成 |

- **本地优先**：默认不把源码、diff 或查询发到远端；
- **证据优先**：节点、边、风险和测试尽量附源码位置；
- **静态优先**：不启动目标应用，不依赖运行时探针；
- **单二进制**：Rust 服务内嵌前端，SQLite 本地存储；
- **明确边界**：无法解析就显示“未解析”，不用 LLM 或猜测补全。

## 能做什么

### 代码审阅

代码审阅是 codeInfo 的核心工作台：

- 支持 **实时工作区变更** 和 **Git Commit** 两种来源；
- 文件 diff 与业务功能、HTTP 入口、主流程节点联动高亮；
- 展示直接/间接影响入口、调用路径、涉及的表与缓存；
- 生成可审计的 [10 问变更档案](docs/dossier.md)：目标、改动、原因、影响、风险、合理性与 AST/CFG 静态复杂度；支持 commit/live/turn，没有证据的结论标 `unknown`；
- 展示[分析器指标](docs/analyzer-metrics.md)：扫描耗时、索引规模、JVM 模型和缓存命中，和业务性能严格分开；
- 变更档案可导出[自包含 HTML/SVG 报告](docs/dossier.md#图文报告)，提交列表显示批量性能摘要；
- 对比父提交与目标提交的流程节点/连线增删改；
- 关联测试方法、断言与执行结果，区分“未验证”和“通过”；
- 多文件 diff 支持单栏、左右、上下、四宫格布局；
- 报告按仓库和提交缓存，避免重复分析。

### 项目地图

先给一屏工程全貌，而不是一屏类名：

- 规模、语言、构建配置、目录结构；
- 业务域、Controller、代表性路由；
- 实体 → 表 ← Mapper 对应关系；
- 启动类、配置类/Bean、定时任务、MQ 监听、Feign 客户端；
- 按分支过滤的 Git 提交图与贡献者。

### 业务功能与主流程

从 Spring HTTP 入口还原一条可验证的链路：

```text
GET /api/v1/account-context
  → AccountContextController.get
    → AccountContextService.resolve
      → TenantMapper.selectById → geo_tenant
      → Redis get / set
```

- 识别 `@RequestParam` / `@PathVariable` / `@RequestBody` 等请求契约；
- 展开 DTO/record 字段、校验注解和响应信封；
- 还原 MyBatis、MySQL、Redis、Feign、事务、异步、权限、MQ 等机制；
- 每个节点保留源码证据；无法静态解析的目标进入“未解析”。

### JVM 模型与执行推演

- 读取 `target/classes` / `target/test-classes`，不启动 `javap`；
- 读取类、方法、字段、参数的运行时注解，并与源码注解合并；源码负责路径语义，class 负责编译后事实；
- 支持 `@Bean` 返回类型和 Spring 构造器/字段初始化证据；
- 接口实现按 `new` 实例化（含构造器/字段初始化）、`@Bean`/Spring Bean、仅类型关系分级；多候选保留歧义，不强行收敛；
- 包树/平铺浏览类、继承关系、字段、方法描述符、行号和字节码调用；
- JVM 模型按仓库 class 快照缓存：`notify` 监听 class 输出目录，命中时不再遍历 class 树；缓存默认最多 3 个仓库 / 512 MB，按 LRU 淘汰；10 万 class 冷扫描与热请求基准见 [docs/quality.md](docs/quality.md#jvm-缓存基准)；
- 从 class 反推源码位置；
- 基于字节码和调用链做单次、线性的栈/堆/元空间静态推演。

### Agent Hooks

页面左下角“自动接入”可以为 DSH、Claude Code、Codex 写入本地 Hook，把工具调用、每轮文件变更和模型思考摘要回显到审阅面板。Hook 只发送归一化摘要，不发送文件内容或 token。

### MCP

`codeinfo mcp` 是只读 stdio MCP Server，Agent 可以直接做仓库导读、模块/符号搜索、读源码、表结构、入口影响、调用链、业务流、CFG、JVM 类和变更审阅。每个成功结果都带 `coverage`，明确哪些分析层没有覆盖；它复用本地 SQLite 和 `ChainEngine`，不要求 Web 服务常驻。

```bash
codeinfo mcp
```

配置方式、工具列表和安全边界见 [docs/mcp.md](docs/mcp.md)。

### Git pre-commit

如果不想先打开网页，可以把审阅挂到已有的 `git commit` 上：

```bash
integrations/git-hooks/install.sh /path/to/java-repo
```

hook 只调用本机 HTTP 一次，打印本次暂存文件关联的入口与高风险；默认只提示，`CODEINFO_HOOK_STRICT=1` 才在高风险时阻断。服务未启动或仓库未登记时直接跳过，不改变提交习惯。安装、行为和边界见 [docs/git-hook.md](docs/git-hook.md)。


HTTP 默认只接受 loopback Host 和同源 Origin，拒绝跨站请求；如果通过 `CODEINFO_HOST=0.0.0.0` 暴露到非本机，启动时会要求设置 `CODEINFO_AUTH_TOKEN`。前端审阅首屏会展示 `GET /api/repositories/{id}/capabilities` 返回的覆盖矩阵，入口会显示免登录/事务/字节码过期等策略证据。

## 怎么实现

```text
浏览器 (TypeScript)
      │  HTTP / WebSocket
      ▼
Axum API ── ChainEngine ── SQLite
      │           │
      │           └── 调用链缓存与证据
      ├── Indexer ── 扫描 / Tree-sitter / 模块 / 监听
      └── Frontend analyzers ── Java / JVM / Python / 业务故事 / 审阅
```

1. **发现**：扫描目录，识别 Git / Maven / Gradle / Node / Python / Rust 工程；
2. **索引**：Tree-sitter 提取文件、符号、导入、调用和机制线索；
3. **归组**：按 Maven 模块、Java 包、目录线索生成代码模块；
4. **分析**：Java 前端还原 Spring 入口、业务故事和调用链；
5. **审阅**：把 Git diff 映射到符号、入口、流程节点和测试；
6. **展示**：Axum 提供 REST/WS，TypeScript 前端渲染证据链。

- **后端**：Rust、Axum、SQLite WAL、Tree-sitter；
- **前端**：TypeScript + esbuild，构建产物被 Rust 二进制嵌入；
- **存储**：仓库、文件、符号、依赖、机制、审阅缓存按本地 SQLite 隔离；
- **不依赖**：远端数据库、容器、模型服务或 API Key。

详细模块说明见 [docs/architecture.md](docs/architecture.md)。

## 配置

复制 `.env.example` 为 `.env`。`.env` 已被忽略，不要提交真实密钥。

| 变量 | 默认值 | 说明 |
| --- | --- | --- |
| `CODEINFO_DATA_DIR` | `./data` | SQLite 索引目录 |
| `CODEINFO_HOST` | `127.0.0.1` | HTTP 绑定地址，默认仅本机 |
| `CODEINFO_PORT` | `4317` | HTTP 端口 |
| `CODEINFO_WATCH` | `true` | 监听已登记仓库并增量更新 |
| `CODEINFO_DISCOVER_ROOTS` | 自动探测 | 额外发现根目录，多个用 `:` 或 `;` 分隔 |
| `CODEINFO_DEBOUNCE_MS` | `600` | 文件事件合并窗口（毫秒） |
| `CODEINFO_MAX_FILE_BYTES` | `2000000` | 超过该大小的文件不索引 |
| `CODEINFO_AUTH_TOKEN` | 无 | 绑定非 loopback 时必填；请求带 `Authorization: Bearer <token>` 或 `X-CodeInfo-Token` |
| `CODEINFO_JVM_CACHE_ENTRIES` | `3` | 进程内 JVM 快照最多保留仓库数 |
| `CODEINFO_JVM_CACHE_MB` | `512` | 进程内 JVM 快照字节预算 |

`data/` 只保留一个活动索引 `codeinfo.sqlite3`；`-wal` / `-shm` 是 SQLite 运行副产物，随库保留。`data/` 整体已 gitignore，只提交 `.gitkeep` 占位。

## 数据与隐私

- 默认只监听 `127.0.0.1`，不对外暴露；
- 源码索引、diff、审阅缓存都保存在本地 SQLite；
- 默认不调用模型或远端代码分析服务，无 API Key；
- `.env`、`.env.*`（`.env.example` 除外）、SQLite、`data/`、`target/`、`node_modules/`、`web/dist/` 均已忽略；
- 源码查看接口会校验路径仍位于登记仓库内，拒绝目录穿越；
- Hook 只接受本地请求，保存归一化摘要而非文件内容。

> 静态分析会明确标注“未解析”和“未验证”。没有证据时，codeInfo 不会用 LLM 或猜测补全链路。

## 目录结构

```text
.
├── src/
│   ├── api/                 HTTP / WebSocket 路由
│   ├── chain/               链路缓存与证据查询
│   ├── core/                配置、SQLite、Git、仓库发现
│   │   ├── agent/            DSH / Claude Code / Codex 接入
│   │   ├── store/            SQLite、事件、领域模型
│   │   └── vcs/              Git 状态与提交图
│   ├── frontend/            语言与业务前端
│   │   ├── code/            Java / JVM / Python
│   │   ├── project/         项目地图、业务功能、运行时、表结构、故事
│   │   └── reviews/         实时/提交审阅、影响范围、流程图
│   └── indexing/            扫描、解析、模块、文件监听
├── web/
│   ├── assets/              logo、favicon
│   ├── src/                 TypeScript / CSS 源码
│   ├── dist/                本地构建产物（gitignored）
│   └── index.html
├── docs/                    架构与 API 文档
├── integrations/            DSH / Claude Code / Codex 接入
├── data/                    本地索引（gitignored）
├── build.rs                 前端产物检查/自动构建
├── Cargo.toml
└── package.json
```

## 开发

```bash
cargo check              # Rust 类型检查
cargo build              # debug 二进制
cargo test               # 单元/集成测试
npm run typecheck        # 前端类型检查
npm run build            # 前端构建
```

开发约定：

- `web/dist/` 不提交；修改 `web/src/` 后运行 `npm run build`，或直接让 `cargo build` 自动重建；
- 提交前检查 `git diff`，不要提交 `.env`、SQLite、构建缓存或本机绝对路径；
- 新增分析能力时，优先补充证据字段和“未解析”边界，不用猜测填充结果。

更多见 [CONTRIBUTING.md](CONTRIBUTING.md)。

## 参与贡献

欢迎提交 issue、复现用例和 PR。请先阅读 [CONTRIBUTING.md](CONTRIBUTING.md)。

## API 与集成

- [HTTP API 与 WebSocket 事件](docs/api.md)
- [MCP 接入](docs/mcp.md)
- [Git pre-commit](docs/git-hook.md)
- [DSH Hooks](integrations/dsh-codeinfo-hooks/README.md)
- [DSH 自动接入](integrations/dsh-onboarding/)

## License

[MIT](LICENSE) © 2026 codeInfo contributors