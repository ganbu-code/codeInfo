# HTTP API

默认地址：`http://127.0.0.1:4317`。所有接口只监听本机回环地址，除非显式修改 `CODEINFO_HOST`。

## 健康与仓库

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| `GET` | `/api/health` | 健康检查：版本、监听开关、LLM 是否启用 |
| `GET` | `/api/repositories` | 仓库列表与计数 |
| `GET` | `/api/repositories/discover` | 自动发现本机工程根目录 |
| `POST` | `/api/repositories` | 登记仓库，body：`{"path":"/abs/path"}` |
| `DELETE` | `/api/repositories/{id}` | 移除登记与索引，不删除仓库文件 |
| `POST` | `/api/repositories/{id}/scan` | 触发全量重扫（异步） |

## 项目理解

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| `GET` | `/api/repositories/{id}/overview` | 概览、模块摘要、语言、Git 统计 |
| `GET` | `/api/repositories/{id}/brief` | 工程导读：业务域、表/实体/Mapper、启动类、阅读路线 |
| `GET` | `/api/repositories/{id}/runtime` | 运行时装配：启动类、Bean、触发器、Feign、配置键 |
| `GET` | `/api/repositories/{id}/tables` | 表结构：列、主键、版本/逻辑删除、实体关系 |
| `GET` | `/api/repositories/{id}/impact?entry=<id>` | 变更影响：链路文件变更、相关测试、涉及表 |
| `GET` | `/api/repositories/{id}/modules` | 代码模块列表 |
| `GET` | `/api/repositories/{id}/modules/{module_id}` | 模块详情；`page` / `page_size` 控制符号分页 |
| `GET` | `/api/repositories/{id}/symbols` | 符号搜索；`q` / `kind` / `page` / `page_size` |
| `GET` | `/api/repositories/{id}/changes` | 最近索引变更；`limit` 默认 40，最大 200 |
| `GET` | `/api/repositories/{id}/git-map?branches=main,release` | Git 提交图；只接受当前真实 ref |
| `GET` | `/api/repositories/{id}/source?path=...&line=1` | 源码片段；路径必须位于登记仓库内 |

## 业务功能与链路

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| `GET` | `/api/repositories/{id}/features` | 业务功能目录：合并后的名称、技术名、分类、接口数 |
| `PUT` | `/api/repositories/{id}/features/alias` | 重命名业务功能，body：`{key,name}` |
| `GET` | `/api/repositories/{id}/features/artifacts?name=<key>` | 单个功能的 MQ/表/缓存摘要 |
| `GET` | `/api/repositories/{id}/feature?name=<key>` | 功能详情：主流程、请求/响应契约、CFG、功能拓扑 |
| `GET` | `/api/repositories/{id}/entrypoints?q=&limit=1000` | Spring HTTP 入口列表；`limit` 最大 3000 |
| `GET` | `/api/repositories/{id}/chains?entry=<id>` | 指定入口的调用链与证据 |

`entry` 参数需要 URL 编码；前端会自动处理。

### 链路响应

`GET /api/repositories/{id}/chains` 返回：

- `entry`：HTTP 方法、路径、Controller、功能名、源码位置；
- `nodes`：`entry` / `method` / `mapper` / `repository` / `table` / `cache` / `external` / `unresolved`；
- `edges`：`ENTRY` / `CALL` / `CALL_IMPL` / `READS` / `WRITES` / `CACHES` / `EXTERNAL` / `UNRESOLVED`，每条带证据和置信度；
- `tables`：链路触达的表；
- `side_effects`：Redis、外部服务、数据库写表等；写表项形如 `写表 doubao_account`；
- `unresolved`：静态分析无法确认的目标；
- `jvm`：节点 id 到编译证据的映射；
- `jvm_classes`：本次链路加载的 JVM class 数量。

## 代码审阅

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| `GET` | `/api/repositories/{id}/capabilities` | 覆盖矩阵：符号、调用链、注解、参数、配置、工作区等分析层及未覆盖项 |
| `GET` | `/api/repositories/{id}/analyzer-metrics` | 分析器自身指标：最近扫描、索引规模、JVM 模型、工程缓存和 JVM 缓存；不是业务运行时性能 |
| `GET` | `/api/repositories/{id}/review` | 最近一次冻结报告 |
| `GET` | `/api/repositories/{id}/review/file?path=...` | 单文件前后文本与 diff |
| `GET` | `/api/repositories/{id}/reviews/commit?sha=<hash>` | 指定提交的 diff、父/目标流程对比、风险和受影响入口 |
| `GET` | `/api/repositories/{id}/dossier` | 10 问变更档案；`?sha=` 为提交，`?session_id=&turn=` 为历史轮次，不传为实时工作区；未运行项显式标 `not_measured` |
| `GET` | `/api/repositories/{id}/dossier/summaries?shas=a,b` | 批量提交性能摘要；只读已有 review 缓存，未缓存返回 `cached=false` |
| `GET` | `/api/repositories/{id}/dossier/report` | 自包含 HTML + 内联 SVG 图文报告；参数同 dossier |
| `GET` | `/api/repositories/{id}/reviews/commit/file?sha=<hash>&path=...` | 指定提交的单文件前后文本与 diff |
| `GET` | `/api/repositories/{id}/reviews/turn?session_id=...&turn=...` | 指定 DSH 回合冻结的完整报告 |
| `GET` | `/api/repositories/{id}/reviews/turn/file?session_id=...&turn=...&path=...` | 指定回合冻结的单文件 patch |
| `GET` | `/api/git-hook/pre-commit?path=<repo>&strict=false` | 本地 pre-commit 用：按暂存文件返回入口/风险文本；`strict=true` 时高风险返回 `CODEINFO_BLOCK=1` |

短 SHA 会先规范化为完整 SHA。提交报告按仓库和 SHA 缓存；加 `refresh=true` 强制重算。

## JVM

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| `GET` | `/api/repositories/{id}/jvm?q=&page=&page_size=` | JVM class 列表 |
| `GET` | `/api/repositories/{id}/jvm/class?name=<fqn>` | class 详情：继承、字段、方法、字节码 |
| `GET` | `/api/repositories/{id}/jvm/tree?q=` | 包树；按类/包/class 文件过滤 |
| `GET` | `/api/repositories/{id}/jvm/trace?entry=<id>` | 基于入口的静态执行推演 |

`jvm/trace` 返回 `summary`、`steps`、`frames`、`objects`、`metaspace`；`steps.kind` 包含 `class_load` / `push` / `allocate` / `field_write` / `pop` / `table` / `cache` / `cycle`。

## Agent 接入

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| `GET` | `/api/agents/setup` | 探测 DSH / Claude Code / Codex 的安装与 Hook 状态 |
| `POST` | `/api/agents/setup/{agent}` | 为 `dsh`、`claude` 或 `codex` 幂等写入 Hook |
| `GET` | `/api/dsh/status` | DSH 接入状态：事件总数、最近时间、各仓库事件数 |
| `GET` | `/api/dsh/setup` | 只读探测 DSH、codeInfo、profile 与 Hook 目录 |
| `POST` | `/api/dsh/setup` | 一键安装 Hook，幂等写入 profile 配置 |
| `POST` | `/api/dsh/events` | Agent Hook 写入：工具、cwd、会话、轮次、文件摘要 |
| `GET` | `/api/repositories/{id}/dsh-events?limit=120` | DSH 原始事件 |
| `GET` | `/api/repositories/{id}/dsh-turns?limit=12` | DSH 回合摘要；无事件时回退为文件监听变更卡 |

## WebSocket

连接 `GET /api/ws`。事件均带 `type`、`ts`；与仓库相关的事件带 `repository_id`。

| 事件 | 说明 |
| --- | --- |
| `hello` | 连接建立 |
| `scan_started` | 扫描开始；`kind` 为 `full` / `incremental` |
| `progress` | `files_processed` |
| `scan_completed` | `kind`、`files`、`lines`、`changed_files`、`duration_ms` |
| `files_changed` | 增量索引完成，前端据此刷新 |
| `dsh_event` | Agent Hook 事件 |
| `error` | `message` |

## 错误

API 使用常规 HTTP 状态码，错误 body 为：

```json
{ "error": "可读的错误信息" }
```

源码接口会规范化路径并校验仍位于登记仓库内；目录穿越请求返回 `400` / `403`，不会读取仓库外文件。

## 访问校验

除 MCP 外，HTTP 入口统一经过 Host / Origin / `Sec-Fetch-Site` 校验：

- Host 必须是 loopback、配置的绑定地址，或 token 已配置时的 IP 字面量；
- Origin 必须是同 host、同端口的 `http`/`https` 源；
- `Sec-Fetch-Site: cross-site` 直接拒绝；
- 绑定非 loopback 时，必须设置 `CODEINFO_AUTH_TOKEN`，否则启动失败；请求使用 `Authorization: Bearer <token>` 或 `X-CodeInfo-Token`。

这些校验用于阻断 DNS rebinding、跨站写请求和误暴露；它们不替代网关/Nacos 的正式鉴权。
