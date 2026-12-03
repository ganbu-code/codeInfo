# 架构说明

codeInfo 是一个本地优先的代码知识层。目标不是“再做一个代码搜索”，而是把仓库里的静态事实组织成能回答业务问题、能支撑代码审阅的证据链。

## 分层

```text
┌────────────────────────────────────────────────────────────┐
│ web/   TypeScript 单页应用（构建后嵌入 Rust 二进制）        │
└───────────────────────────┬────────────────────────────────┘
                            │ HTTP / WebSocket
┌───────────────────────────▼────────────────────────────────┐
│ src/api/        Axum 路由、静态资源、SSE/WS 事件            │
├────────────────────────────────────────────────────────────┤
│ src/chain/      调用链缓存、遍历、证据查询                  │
├────────────────────────────────────────────────────────────┤
│ src/frontend/   语言/业务语义层                             │
│   code/         Java、JVM、Python 解析                      │
│   project/      项目地图、业务功能、运行时、表结构、故事    │
│   reviews/      实时/提交审阅、影响范围、流程图              │
├────────────────────────────────────────────────────────────┤
│ src/indexing/   扫描、Tree-sitter、模块归组、文件监听        │
├────────────────────────────────────────────────────────────┤
│ src/core/       配置、SQLite、Git、仓库发现、Agent Hook      │
└────────────────────────────────────────────────────────────┘
```

`src/lib.rs` 是分层入口，`main.rs` 只负责启动进程；各层通过 `lib.rs` 暴露模块。

## 索引流水线

1. **发现**：扫描显式路径、当前目录、常见开发目录和已登记仓库父目录，识别 Git / Maven / Gradle / Node / Python / Rust 工程。
2. **登记**：仓库根目录写入 `repositories`，首次触发全量扫描。
3. **遍历**：按 `.gitignore` 和大小上限过滤文件，跳过 SQLite、构建产物和二进制文件。
4. **解析**：Tree-sitter 提取文件、符号、导入、调用和机制线索；Java 额外解析 Spring/MyBatis 注解、Maven/Gradle 目录，并在有 class 文件时读取运行时注解与常量值。
5. **归组**：按 Maven 模块、Java 包、目录线索生成代码模块，写入 `modules` / `symbols` / `dependencies`。
6. **监听**：`notify` + 防抖，文件变化后增量更新，并通过 WebSocket 通知前端。
7. **查询**：API 从 SQLite 与内存链路缓存组合出项目地图、入口、故事和审阅报告。

SQLite 使用 WAL。主要表：

| 表 | 用途 |
| --- | --- |
| `repositories` | 仓库登记、扫描状态、统计 |
| `files` | 路径、语言、行数、hash、删除标记 |
| `symbols` | 类/方法/字段/函数等符号与位置 |
| `dependencies` | 文件/模块/符号间依赖 |
| `modules` | 代码模块与父子关系 |
| `mechanisms` | Redis、MQ、事务、权限等机制线索 |
| `scans` | 扫描历史与结果统计 |
| `agent_sessions` / `agent_session_files` | Agent Hook 会话与文件变更摘要 |
| `commit_review_cache` / `commit_review_file_cache` | 按提交缓存的审阅报告与文件 diff |
| `feature_aliases` | 业务功能重命名 |

## Java / Spring 链路

入口来自 Spring MVC 注解。解析顺序：

```text
HTTP 入口
  → Controller 方法
    → Service 调用（接口/实现匹配）
      → Mapper / Repository
        → 表 / 缓存 / MQ / Feign / 未解析
```

- Controller、Service、Mapper 的识别综合注解、命名、包路径和调用关系；
- 方法调用优先按类型解析，无法唯一确定时保留 `CALL` 并标为推断/未解析；
- `@RequestParam`、`@RequestBody`、`@PathVariable` 等生成请求契约；
- 返回类型拆掉 `ApiResponse` / `ResponseEntity` 信封，展开业务字段；
- 节点和边都携带 `file`、`line`、证据片段和置信度；
- Java 注解有两个来源：源码负责 `raw` 和路径语义，class 文件负责运行时注解和编译后常量；两边按简单名合并，源码缺失时补字节码注解；
- JVM 方法按形参下标保存运行时参数注解，合并到源码参数；构造器和 `<clinit>` 只提取 `new` 证据，不进入方法列表；
- 接口分派候选按 `new` 实例化（含构造器/字段初始化）> `@Bean` 返回类型 > Spring Bean > 仅类型关系排序；`new` 和 `@Bean` 只提高置信度，不做硬过滤，多候选保留 `ambiguous`；
- JVM 模型按仓库 class 路径、大小和 mtime 缓存，class 快照变化才重新解析；
- 不启动 Spring、不连接数据库、不执行用户代码。

## 代码审阅流水线

### 实时变更

- 读取 Git 工作区 diff，按文件建立基线；
- 将 diff 行映射到符号、入口和主流程节点；
- 区分 Agent 事件、任务开始前的脏文件、外部变化；
- 输出文件、入口、流程节点/连线、测试和风险。

### Git Commit

- 选择父提交和目标提交，导出临时源码快照；
- 分别构建 Java 入口和主流程；
- 用 Git hunk 的真实行号把变化映射到符号；
- 按稳定 node/edge id 比较流程，输出新增、删除、修改、未变化；
- 报告按仓库和完整 SHA 缓存；`refresh=true` 强制重算；
- 临时快照用完即清理，不写入仓库。

### 边界

- 动态代理、反射、运行时生成代码可能无法解析；
- 没有匹配到测试只表示没有测试线索，不表示验证通过；
- 单文件读取上限 2 MB；单轮最多 200 个文件；diff 超过 160,000 字符会截断；
- 仓库必须有首个提交，登记路径必须是 Git 工作树根目录。

## 前端

- `web/src/main.ts`：状态、API 调用、视图渲染、审阅工作区、多窗格 diff；
- `web/src/style.css`：深色侧栏 + 浅色内容区，响应式布局；
- esbuild 打包到 `web/dist/app.js` 和 `web/dist/style.css`；
- Rust 使用 `include_str!` 嵌入这两个文件，因此：
  - 普通运行不需要 Node；
  - 修改前端后必须 `npm run build`，再 `cargo build`，否则二进制仍是旧资源。

前端使用 hash 路由（`#project-map`、`#review`、`#features`、`#structure` 等）和查询参数深链，例如：

```text
/?repo=3
/?repo=3&entry=<entry-id>
/?repo=3&feature=<group-key>#catalog
/?repo=3&jvm=<class-fqn>
```

## 设计原则

1. **本地优先**：默认不把源码、diff 或查询发到远端。
2. **证据优先**：节点、边、风险和测试都尽量附 `file:line`。
3. **静态优先**：不启动目标应用，不依赖运行时探针。
4. **明确边界**：无法解析就显示“未解析”，不用 LLM 或猜测补全。