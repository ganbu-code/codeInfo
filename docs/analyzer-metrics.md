# 分析器指标

页面入口：**工程结构 → 分析器指标**。

接口：

```http
GET /api/repositories/{id}/analyzer-metrics
```

这些指标描述 **codeInfo 分析器自身**，不是被分析业务代码的运行时性能：

| 指标 | 来源 | 含义 |
| --- | --- | --- |
| 扫描文件/行数/耗时 | `scans` 表最后一条 | 最近一次全量或增量索引 |
| Java 文件、符号数 | `files` / `symbols` 表 | 当前仓库索引规模 |
| JVM 类/方法/字段 | `JvmProject` | 已解析 class 的结构计数 |
| 注解/字节码注解 | JVM 模型 | 来自 class 文件的注解事实 |
| JVM 直接缓存 | `JvmCache` | 条目、占用、直接命中、扫描、淘汰 |
| 工程缓存 | `ChainEngine` | 仓库级 Java 工程缓存命中/未命中 |

注意：

- 首次进入可能触发 class 扫描，耗时取决于 `target/classes` 规模；
- 工程缓存命中时不会再次访问 JVM 缓存，所以“JVM 直接命中率”可能很低，应同时看“工程缓存”；
- 这些数字随进程内访问变化，不是 benchmark；
- 需要 benchmark 时使用 `examples/jvm_cache_bench.rs` 或 `docs/quality.md` 的测试方法。
