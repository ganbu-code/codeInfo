# dsh-codeinfo-hooks

DSH Cordis 插件：把 DSH 的工具操作和每轮工作区文件变化转发到本地 codeInfo。

它监听四个 DSH hook：

| Hook | 用途 |
|---|---|
| `tools/pre-execute` | 工具开始：名称、目标路径、简短命令/查询摘要 |
| `tools/result` | 工具结束：成功/失败 |
| `session/event` → `user/message` | 用户 prompt：按 session/turn 送给 dossier 的 `why` |
| `session/event` → `turn/start` / `turn/end` | 轮次边界 |
| `session/event` → `workspace/changes` | `ctx.workspaceChanges.summary()` 给出的文件变化 |

只发送归一化摘要和用户 prompt：不发送文件内容、完整工具输出、配置值或 token。prompt 只用于生成变更档案的“为什么”，不会发送到外部服务。

## 安装

在 codeInfo 页面左下角点击 **自动接入**，在 DSH 一行点 **接入**。页面会自动探测 DSH 和 codeInfo 位置、找到 DSH profile、安装本插件并写入 `cordis.patch.yml`。

不需要执行 shell 脚本，也不需要手动改 YAML。接入完成后重启 DSH 客户端（或等待 profile 热加载），在 codeInfo 的“代码 Review”里应看到 DSH 事件。

自动接入的原理和完整说明见 [`../dsh-onboarding/README.md`](../dsh-onboarding/README.md)。

## 配置

| 字段 | 默认值 | 说明 |
|---|---|---|
| `endpoint` | `http://127.0.0.1:4317/api/dsh/events` | codeInfo 事件入口 |
| `repositoryId` | 不填 | 固定仓库 id；不填时由 `cwd` 匹配已登记仓库 |
| `token` | 不填 | 可选 Bearer token；codeInfo 当前默认不校验 |

## 验证

```bash
curl -s http://127.0.0.1:4317/api/repositories/1/dsh-events?limit=10 | python3 -m json.tool
```

DSH 每轮写文件后，`workspace_change` 行会带 `+added/-deleted`；工具调用会先出现 `tool_start`，结束后出现 `tool_end`。
