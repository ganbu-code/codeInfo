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

| 工具 | 用途 |
| --- | --- |
| `list_repositories` | 列出已登记仓库，返回 `repo_id` |
| `list_entrypoints` | 列出 HTTP 入口，返回 `entry`、控制器、文件、行号 |
| `get_impact` | 按入口返回变更文件、候选测试、表、未解析项 |
| `get_chain` | 返回调用链节点、边、证据、置信度、未解析项 |
| `get_jvm_trace` | 返回 JVM 栈帧/对象/类加载静态推演 |

### 推荐调用顺序

```text
list_repositories
  ↓
list_entrypoints(repo_id)
  ↓
get_impact(repo_id, entry)        # 影响面优先
  ↓
get_chain(repo_id, entry)         # 需要解释为什么影响
  ↓
get_jvm_trace(repo_id, entry)     # 需要 JVM 级证据
```

`get_impact` 返回的 `summary` 包含变更文件、测试、表、未解析数量；`get_chain` 的节点和边默认截断，结果里会明确标记 `truncated`。

`get_chain` 的 `tables` 表示链路触达的表，`side_effects` 才表示真实副作用：Redis、外部服务以及数据库写表（形如 `写表 doubao_account`）。`SELECT ... FOR UPDATE` 按加锁读处理，归为 `READS`，不归为 `WRITES`。

## 结果形态

MCP 的 `tools/call` 同时返回：

- `content[0].text`：格式化 JSON，兼容只读取文本的客户端；
- `structuredContent`：同一份结构化结果，供支持结构化工具的客户端使用；
- `isError`：工具级错误标记，不把业务错误伪装成协议错误。

`initialize` 支持 MCP `2024-11-05`、`2025-03-26`、`2025-06-18`，不认识的版本回退到 `2024-11-05`。

## 安全边界

- 只读工具，不提供注册、删除、扫描、写文件能力；
- 不执行被分析仓库的代码，不访问网络；
- 不暴露任意文件系统路径，只按仓库 ID 和 entry 查询；
- 结果有数量和文本截断，避免把整张调用图塞进模型上下文；
- MCP 进程本身不启动 HTTP 端口。

## 能力边界

`get_jvm_trace` 是静态推演，不是 JVM 运行：

- 不执行方法，不读取运行时；
- 反射目标、Spring 代理、运行时条件装配仍可能缺失；
- 这些缺失会体现在 `unresolved` 或 `notes` 中，而不是伪造确定结论。
