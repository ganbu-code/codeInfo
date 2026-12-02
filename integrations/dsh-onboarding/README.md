# DSH 自动接入

codeInfo 现在通过页面完成接入，不需要执行脚本。

打开 codeInfo，在左下角点击 **自动接入**，在 DSH 一行点 **接入**。页面会探测本机的 DSH 启动器、codeInfo 源码/二进制位置和现有 DSH profile，然后自动安装本地 Hook。

## 自动做什么

1. 探测 DSH：优先使用 `DSH_BIN`，其次 PATH、macOS 应用目录和常见安装位置。
2. 探测 codeInfo：当前二进制、源码根目录、`integrations/dsh-codeinfo-hooks` 和事件入口。
3. 找到 `~/.dsh/profiles/*` 下已有 profile；没有则使用 `desktop`。
4. 对每个 profile 执行 DSH 自带的插件安装命令，把 `dsh-codeinfo-hooks` 以 `link:` 方式加入。
5. 幂等写入 `cordis.patch.yml` 的 `- insert:` 配置；写入前自动备份。
6. 返回接入的 profile 数，并提示重启 DSH（或等待热加载）。

探测接口 `GET /api/dsh/setup` 只读，不修改任何文件；只有 `POST /api/dsh/setup` 才会安装。

## 事件链路

```text
DSH 工具调用 / 轮次 / workspace changes
        │
        ▼
dsh-codeinfo-hooks（DSH Cordis 插件）
        │  POST 归一化摘要
        ▼
http://127.0.0.1:4317/api/dsh/events
        │
        ▼
codeInfo 按 DSH 会话 cwd 找已登记仓库
        │
        ├─ SQLite dsh_events
        ├─ /api/repositories/{id}/dsh-turns
        └─ WebSocket dsh_event → “代码 Review”
```

只发送：会话 id、轮次、工具名、目标路径、简短命令/查询摘要、文件增删行数。  
不发送：文件内容、完整工具输出、配置值、token、模型对话。

## 接入后

- 如果 DSH 没有自动热加载，重启一次 DSH 客户端。
- 在 DSH 里打开一个已登记仓库并执行一次操作；自动接入页的 DSH 状态会显示已接入，Review 里会出现对应回合。
- 仓库 cwd 必须等于已登记仓库根目录，或在它下面；否则服务端返回 404，不会把事件写到别的仓库。
- 同一个 DSH 会话只有一个 cwd；切到另一个仓库时，事件会按新的 cwd 归属。

## 配置字段

插件源码在 [`../dsh-codeinfo-hooks/`](../dsh-codeinfo-hooks/)。自动接入会写入默认配置：

| 字段 | 默认值 | 说明 |
|---|---|---|
| `endpoint` | 当前 codeInfo 的 `/api/dsh/events` | 自动使用实际监听地址和端口 |
| `repositoryId` | 不填 | 固定归属仓库 id；cwd 不能对齐时可用 |
| `token` | 不填 | 预留 Bearer token；当前服务端默认不校验 |

## 安全边界

- codeInfo 默认只监听 `127.0.0.1:4317`；不要直接把端口暴露到公网。
- 事件入口当前没有鉴权；`token` 只是插件预留字段，服务端尚未校验。
- 如果必须跨机，放在受控内网/反向代理后面，自己加认证和 TLS，并限制来源。
- 插件只发送摘要；如果组织对命令摘要敏感，先在 `integrations/dsh-codeinfo-hooks/index.js` 里审查 `summaryOf`。

## 卸载

在 DSH profile 的 `cordis.patch.yml` 删除 `codeinfo-dsh-hooks` 的 `- insert:` 块，并从 `package.json` / 插件依赖中移除 `dsh-codeinfo-hooks`，然后重启 DSH。

codeInfo 侧的 `dsh_events` 是普通 SQLite 数据；需要清理时按仓库删除即可，不影响源码。
