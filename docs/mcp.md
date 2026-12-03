# MCP 接入

codeInfo 提供一个**只读** MCP stdio 服务，让 Claude Code、Cursor、DSH 等 Agent 直接查询本机代码影响分析。

```bash
codeinfo mcp
```

MCP 进程直接打开 `CODEINFO_DATA_DIR` 下的 SQLite，复用与 Web 页面相同的 `ChainEngine`，不要求 HTTP 服务常驻，也不会修改仓库。

## 前提

MCP 读取的是已有索引。第一次使用前先启动一次 Web 服务并完成仓库扫描：

```bash
cargo run
# 打开 http://127.0.0.1:4317 添加仓库
```

之后 MCP 和 Web 可以同时访问同一个 `data/codeinfo.sqlite3`；SQLite WAL 允许并发读写。

## Agent 配置

### Claude Code

在项目根目录创建 `.mcp.json`：

```json
{
  "mcpServers": {
    "codeinfo": {
      "command": "/absolute/path/to/codeinfo",
      "args": ["mcp"],
      "env": {
        "CODEINFO_DATA_DIR": "/absolute/path/to/codeInfo/data"
      }
    }
  }
}
```

### Cursor

在 MCP 设置中使用同样的 `command`、`args`、`env` 结构。`command` 必须是绝对路径，因为 Agent 的工作目录通常不是 codeInfo 目录。

### 通用 MCP 宿主

任何支持 stdio MCP Server 的宿主都可以接入：

```text
command: /absolute/path/to/codeinfo
args:    ["mcp"]
env:     CODEINFO_DATA_DIR=/absolute/path/to/codeInfo/data
```

`CODEINFO_DATA_DIR` 建议显式设置；否则默认相对当前进程目录的 `data`，可能与 Web 服务的索引目录不一致。

## 工具

### 仓库定位

| 工具 | 用途 |
| --- | --- |
| `list_repositories` | 列出已登记仓库，返回 `repo_id` |
| `get_repository_overview` | 工程导读：文件/符号/语言/模块、业务域、表、启动类、阅读入口 |
| `get_repository_runtime` | 运行时装配：启动类、Bean、定时任务、MQ、Feign、中间件、配置键名 |
| `list_modules` | 功能模块及文件/符号数量，返回 `module_id` |
| `get_module` | 模块文件、符号、出入依赖、调用边、机制和最近变更 |
| `search_symbols` | 按名称、签名、路径搜索符号，返回文件和行号 |
| `read_source` | 读取仓库相对路径的源码片段，带行号 |
| `list_tables` | 源码推断的表结构：列、主键、逻辑删除、实体关系 |
| `list_changes` | 最近索引到的文件变更和符号变化 |
| `get_capabilities` | 覆盖矩阵、工具清单和已知边界；可带 `repo_id` 细化注解覆盖 |

### 入口与流程

| 工具 | 用途 |
| --- | --- |
| `list_entrypoints` | 列出 HTTP 入口，返回 `entry`、控制器、文件、行号和入口策略 |
| `get_impact` | 按入口返回变更文件、候选测试、表、未解析项 |
| `get_chain` | 调用链节点、边、证据、置信度、入口策略、`unresolved` |
| `get_flow` | 业务流程图 IR，可附加 Python 消费端 |
| `get_cfg` | 方法级控制流：分支、循环、跨方法展开 |
| `get_jvm_trace` | JVM 栈帧/对象/类加载静态推演 |
| `list_jvm_classes` | 编译产物中的 JVM class 列表 |
| `get_jvm_class` | JVM class 的字段、方法、注解、调用点和实现类 |

### 业务与审阅

| 工具 | 用途 |
| --- | --- |
| `list_features` | 按业务功能聚合入口，返回功能 ID、入口数和产物 |
| `get_feature` | 功能详情：入口、请求/响应契约、主流程、流程图 |
| `get_review` | 最近一次 Agent/工作区审阅：diff、受影响入口、风险、测试 |
| `get_review_file` | 最近一次审阅中单个文件的 before/after 和 diff |
| `get_commit_review` | 指定 commit 的审阅；需要生成快照，通常比 `get_review` 慢 |
| `get_commit_review_file` | 指定 commit 中单个文件的 before/after 和 diff |
| `get_python_flow` | Python 仓库的跨文件业务流 |
| `get_git_map` | Git 分支/提交拓扑，可限定分支 |

### 覆盖声明

每个成功的 MCP 结果顶层都有 `coverage`，说明本次结果依赖了哪些证据层、哪些层没有做：

```json
{
  "coverage": {
    "schema_version": 1,
    "analysis_version": "0.1.0",
    "scope": "repository",
    "indexed_at": "2026-12-01 10:00:00",
    "levels": {
      "symbols": "partial",
      "call_graph": "static-inferred",
      "annotations": "source+bytecode",
      "parameter_bindings": "controller-only",
      "literals": "none",
      "column_usage": "none",
      "config": "repo-keys-only",
      "worktree": "not-checked",
      "runtime": "none"
    },
    "symbols_files": 2474,
    "symbols_with_symbols": 1814,
    "not_covered": [
      "660 个索引文件没有符号（Other/Config/SQL/Markdown 或解析失败文件）",
      "字符串/日志/常量字面量的引用方",
      "列级字段血缘",
      "网关/Nacos/外部配置的实际生效值",
      "运行时反射、动态代理、条件装配和真实流量",
      "未索引的工作区改动"
    ],
    "unresolved_meaning": "unresolved 只表示当前调用链内有符号或边未解析；不代表未列出的分析层已经覆盖。"
  }
}
```

`symbols` 只有在**所有索引文件都有符号**时才是 `full`；当前仓库若有 Config/SQL/Markdown 或解析失败文件，会是 `partial`，并给出 `symbols_files` / `symbols_with_symbols`。`unresolved: []` 只代表当前链路没有未解析调用，**不代表 coverage 里的 `literals`、`column_usage`、`runtime` 已经覆盖**。需要完整矩阵时调用 `get_capabilities`。

### 用户怎么说

用户只需要给**目标 + 仓库**，不需要说工具名。例如：

```text
看下 matrix-cloud 的豆包银行更新账号逻辑，
重点看读写、事务边界和异常出口。
```

```text
matrix-cloud 里 DoubaoBankServiceImpl.updateAccount 如果改了，
会影响哪些入口和表？
```

```text
看下 matrix-cloud 最近一次提交，
豆包账号更新这块有没有引入写表风险。
```

Agent 会自己决定先看导读、搜符号、读源码，还是直接查入口和调用链。工具名只出现在 Agent 内部，不要求用户记忆。

### Agent 内部调用顺序

以下顺序是 Agent 的编排参考，不是用户话术。

新仓库先建立全局认识：

```text
list_repositories
  ↓
get_repository_overview          # 业务域、表、启动类
  ↓
list_modules / list_features     # 找模块
  ↓
search_symbols                   # 找类、方法、文件
  ↓
read_source                      # 读实现
```

改接口或排影响：

```text
list_entrypoints(repo_id, query)
  ↓
get_impact                       # 变更文件、测试、表
  ↓
get_chain                        # 为什么影响
  ↓
get_flow / get_cfg               # 业务步骤、分支循环
  ↓
get_jvm_trace                    # 编译后证据
```

审阅：

```text
get_review                       # 最近一轮
get_commit_review(sha)           # 指定提交
```

`get_impact` 返回的 `summary` 包含变更文件、测试、表、未解析数量；`get_chain` 的节点和边默认截断，结果里会明确标记 `truncated`。

`get_chain` 的 `tables` 表示链路触达的表，`side_effects` 才表示真实副作用：Redis、外部服务以及数据库写表（形如 `写表 doubao_account`）。`SELECT ... FOR UPDATE` 按加锁读处理，归为 `READS`，不归为 `WRITES`。

`search_symbols` 返回的 `file` 可以直接传给 `read_source`；`read_source` 只允许仓库内文件，默认最多 160 行、单次最多 400 行。

## 结果形态

MCP 的 `tools/call` 同时返回：

- `content[0].text`：格式化 JSON，兼容只读取文本的客户端；
- `structuredContent`：同一份结构化结果，供支持结构化工具的客户端使用；
- `isError`：工具级错误标记，不把业务错误伪装成协议错误。

`initialize` 支持 MCP `2024-11-05`、`2025-03-26`、`2025-06-18`，不认识的版本回退到 `2024-11-05`。

## 安全边界

- 只读工具，不提供注册、删除、扫描、写文件能力；
- 不执行被分析仓库的代码，不访问网络；
- `read_source` 只允许仓库相对路径，并拒绝越界路径和超大文件，不提供任意文件系统读取；
- 结果有数量和文本截断，避免把整张调用图塞进模型上下文；
- MCP 进程本身不启动 HTTP 端口。

## 能力边界

`get_jvm_trace` 是静态推演，不是 JVM 运行：

- 不执行方法，不读取运行时；
- 反射目标、Spring 代理、运行时条件装配仍可能缺失；
- 这些缺失会体现在 `unresolved`、`coverage` 或 `notes` 中，而不是伪造确定结论。

`@PermitAll` 等入口策略来自 Controller 类/方法注解，属于**代码层结论**。网关、Nacos 的 `ignore-urls` 或外部鉴权是否真正放行不在仓库内，工具会用 `high` 风险提示但不会冒充已确认的线上可达性。

`@Transactional` 的 `rollbackFor`、`@TenantIgnore` 同样只报告注解事实；事务是否生效还受代理方式、调用路径和运行时配置影响。
