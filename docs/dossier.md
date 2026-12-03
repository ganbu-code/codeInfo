# 变更档案（Dossier）

`GET /api/repositories/{id}/dossier?sha=<hash>` 把一次提交转成固定 10 问的结构化档案。它复用 commit review 的 diff、hunk→symbol、入口、风险和测试证据，不使用 LLM。

## 10 个问题

| id | 含义 | 数据来源 |
| --- | --- | --- |
| `goal` | 代码目标 | 提交标题、`Why:`、`Refs:` |
| `what_changed` | 改了什么 | 文件 diff 汇总 |
| `how_changed` | 怎么改的 | `change_symbols` / hunk 映射 |
| `why` | 为什么改 | 提交正文、`Why:` trailer；没有则 `unknown` |
| `impact` | 影响哪些入口 | 审阅报告的入口和 `impact_coverage` |
| `risk` | 有什么风险 | 现有风险规则、测试结果 |
| `reasonableness` | 是否合理 | 固定策略，输出 `PASS/WARN/FAIL/UNKNOWN` |
| `resources` | 资源画像 | 改动方法的静态结构计数；运行值未测时为 `not_measured` |
| `performance` | 性能画像 | 静态复杂度推断；运行性能未测 |
| `visual` | 图文报告 | 当前为 `unknown`，渲染阶段接入 |

每个答案固定包含：

```json
{"id":"why","status":"unknown","text":"...","items":[],"evidence":[]}
```

`status` 只允许 `answered`、`partial`、`unknown`。没有证据时不能写成确定结论。

## 复杂度怎么来的

`performance.methods[]` 对每个改动方法做确定性结构扫描：

- 循环数量、最大嵌套深度、对数型步进（`i *= 2` 等）；
- 分配点、循环内分配、集合写入；
- 递归自调用、DB 调用、IO 调用、锁；
- 以 `O(1)`、`O(log n)`、`O(n)`、`O(n log n)`、`O(n²)`、`O(n³)`、`O(2^n)` 标注，并带 `status=inferred`、`confidence`、`basis`。

这只是结构推断，不展开调用方、不计算输入规模、不做常量优化；`confidence=low` 时不能当 SLA。没有改动方法时返回 `unknown`。

## 资源和运行性能

静态扫描只能回答“有没有循环内分配、DB/IO 密集、递归、锁竞争的结构风险”。以下数字必须运行测量，当前接口明确返回 `runtime.status=not_measured`：

- CPU 时间、峰值 RSS、线程数；
- GC 次数/停顿、分配速率；
- p50/p95/p99、吞吐、错误率。

运行器应放在隔离临时 worktree / 容器中，默认禁网、设置超时和 CPU/内存上限，不能直接跑不可信 PR。运行结果接入前，接口不会用静态计数冒充这些数字。

## 边界

- 历史提交没有正文或 issue 时，`why` 永远是 `unknown`；
- 没有 benchmark/负载场景时，不生成性能数字；
- `reasonableness` 是团队策略判定，不是“代码绝对正确”的证明；
- `change_symbols` 未覆盖的 hunk 会保留在 `unresolved_ranges`，`how_changed` 标为 `partial`。
