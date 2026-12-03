# Git pre-commit：提交前自动看影响

codeInfo 的最小触发器是 **本机 Git pre-commit**：每次 `git commit` 前，把当前仓库路径发给已经运行的 codeInfo，打印本次暂存文件关联的 HTTP 入口和风险。它不要求开发者打开网页，也不替代 `git commit` 的习惯。

## 安装

在目标 Java 仓库执行：

```bash
/path/to/codeInfo/integrations/git-hooks/install.sh /path/to/java-repo
```

或进入目标仓库后执行：

```bash
/path/to/codeInfo/integrations/git-hooks/install.sh
```

安装脚本会把 `pre-commit` 复制到 `.git/hooks/pre-commit`；如果已有 hook，会先备份为 `.git/hooks/pre-commit.codeinfo-backup.<时间>`。hook 只是把脚本复制过去，安装后不依赖 codeInfo 源码目录。

要求：

- codeInfo HTTP 已启动，默认地址 `http://127.0.0.1:4317`；可用 `CODEINFO_URL` 覆盖。
- 目标仓库已在 codeInfo 中登记；未登记时 hook 直接跳过，不阻断提交。
- 本机有 `curl`。

## 行为

默认 **只提示，不阻断**：

```text
codeInfo · 提交前影响
仓库: matrix-cloud
暂存: 2 个文件 · 命中审阅 2 个
影响: 1 个入口 · 覆盖 complete
- POST /matrix/stat/create-for-batch · 管理后台 - GEO 奇瑞统计 (indirect)
提示: 设置 CODEINFO_HOOK_STRICT=1 可在高风险时阻断提交。
```

需要强制拦截时：

```bash
CODEINFO_HOOK_STRICT=1 git commit -m "..."
```

严格模式下，只有**高风险且能关联到本次暂存文件/入口**时才返回非零退出码；普通风险仍然只提示。服务未启动、超时（30 秒）或仓库未登记时，hook 输出一行原因并以 0 退出，不改变提交。

## 接口

hook 只调用一个端点：

```http
GET /api/git-hook/pre-commit?path=<仓库绝对路径>&strict=false
```

返回 `text/plain`。`strict=true` 时，若存在与本次暂存变更关联的高风险，最后一行是：

```text
CODEINFO_BLOCK=1
```

hook 看到这一行才退出 1。

## 边界

- 审阅基于**当前工作区**；工作区里未暂存的文件也可能进入分析，hook 会在有未暂存文件时明确提示。
- 暂存文件按路径过滤入口和风险；如果后端无法把暂存文件映射到符号/入口，会显示“未映射”，不会把 0 个入口说成没有影响。
- 影响分析是静态推断，不执行测试，也不代表测试通过。
- 这个触发器不替代 GitHub Action 的 PR 评论，也不替代 IDE 里的选中方法查链路；它只负责把“提交前”这个时机占住。
