# codeInfo

本地运行的工程知识层：先按业务功能读一条主流程，再沿功能链路追到方法、表和中间件。

P1 从 Spring HTTP 入口出发，沿 Controller → Service → Mapper → 数据库表还原一条可验证的调用链，并把 Redis 等副作用、源码证据和未解析点一起展示。链路完全由 Tree-sitter + 规则 + 类型解析构建，**不调用 LLM、不需要 API Key、源码不离开本机**。

单个 Rust 二进制、内嵌前端、SQLite 本地存储；运行时不需要 Node、容器、远程数据库或模型服务。前端源码使用 TypeScript，改动前端时才需要 Node 构建。

## 快速开始

需要 Rust stable。

```bash
cp .env.example .env
cargo run
```

打开 http://127.0.0.1:4317。首页会自动扫描当前目录、常见开发目录和已登记仓库的父目录，把识别出的 Git / Maven / Gradle / Node / Python / Rust 工程列为候选；点“添加并打开”即可登记，不需要输入路径。首次登记会自动全量扫描；之后修改文件、切换分支或让 DSH / Claude Code / Codex / Cursor 等 Agent 编辑文件，监听器会自动做增量更新。

如果要把 DSH / Claude Code / Codex 的**工具操作和每轮文件变化**也回显到 codeInfo，在页面左下角“自动接入”为对应 Agent 点“接入”。DSH 安装本仓库自带的 Cordis Hook 插件，Claude Code 写入 `~/.claude/settings.json`，Codex 写入 `$CODEX_HOME/hooks.json`；三者都通过同一个本地 `codeinfo hook` 转发器上报。不安装时，codeInfo 仍会通过工作区文件监听看到最终文件变化，但看不到工具调用与轮次。

默认数据目录是当前工作目录，索引文件为 `codeinfo.sqlite3`；如果检测到旧版 `repo-knowledge-lite.sqlite3`，会继续使用旧库，避免改名后丢失已有索引。服务只绑定回环地址。

## 当前能力

### 业务功能 → 主流程（P1）

“业务功能”是面向开发者的第一层入口，不再要求先读目录、Controller 或类名：

- 业务名优先使用可解释的入口语义（例如 `AdminMatrix` / `BrandProfile` 合并为“品牌监测”，`Me` 为“账户上下文”，`Task` 为“任务处理”），其次使用 `@Tag` / Controller 名；
- 同一业务语义下的多个 Controller 会合并成一个分组，例如“品牌监测”同时覆盖 `AdminMatrix` 和 `BrandProfile`；
- 列表分为“业务功能 / 后台管理 / 技术入口”三段；无法确认业务名的分组保留 Controller 名，并支持直接重命名；
- 重命名写入本地 SQLite（`feature_aliases`），刷新和重启后仍然保留；分组键不因重命名改变；
- 左侧列出接口数、主要入口、功能说明和该功能涉及的 MQ/表/缓存；摘要按可见卡片异步加载，避免拖慢首屏；
- 点开模块，默认只展示一个主入口的编号主流程；其余接口、方法控制流和完整拓扑默认折叠。
- **请求参数**：`@RequestParam` / `@PathVariable` / `@RequestHeader` / `@CookieValue` / `@RequestPart` 的位置、类型、必填和校验约束；
- **请求体**：解析 `@RequestBody` 指向的 DTO / record 字段，展开嵌套对象和集合项；字段约束来自 `@NotBlank`、`@Size` 等注解；
- **返回格式**：保留原始签名（如 `ResponseEntity<ApiResponse<Map<String, Object>>>`），解析 `ApiResponse` / `CommonResult` / `Result` 等响应信封，展开 `data` 内的 DTO 字段；
- **核心技术**：从调用链和注解推导 Spring MVC、MyBatis、MySQL、Redis、Feign、Bean Validation、事务、异步、权限、消息队列等，并附 `file:line` 证据；
- **主流程**：默认按“请求入口 → 业务处理 → 发送 MQ → 消费者 → 写 MySQL / Redis → 流程终止”编号展示；每一步先给做什么、输入输出和源码位置，方法明细/分支默认折叠；
- **深入查看**：实现路径、单方法控制流（CFG，菱形判断/循环回边）和 Controller → Service → Mapper 功能拓扑按需展开；
- **中间件关联**：主流程只展示该链路确认的 Topic、消费者、表和 Redis 操作；全工程中间件总览仍保留在“运行时装配”；
- 支持深链：`/?repo=<id>&feature=<group-key>#catalog`；旧的 `feature=<Controller>` 会自动解析到合并后的业务分组。

以 `Me` 模块为例，点开后能直接看到 `GET /api/v1/account-context`、`PATCH /api/v1/account-context` 等接口，以及 `If-Match` header、`SwitchContextRequest` 的 `activeOrganizationId` / `activeTenantId` / `reason` 字段和 `ApiResponse<Map<String,Object>>` 的 `code/message/data/meta` 返回结构。

### 功能链路（P1）

打开仓库后，JVM 模型和功能链路是并列的独立面板；功能链路本身：

- 左侧入口以**业务目标 + 路由**展示，可按目标、路由、Controller、功能名搜索；默认只渲染前 80 条，搜索/过滤后查看；
- 选中入口后，右侧默认显示**业务故事**：接收请求 → 处理 → 读/写表 → 缓存/外部调用 → 返回；
- 每个处理步骤补参数、返回类型和 `if/switch/loop/catch` 分支；Service 步骤与表访问合并，例如“准备 Tenant · geo_tenant”；
- **功能链路不再展示 JVM 加载证据**；JVM 签名和字节码推演只放在独立“JVM 模型”；
- 调用树改为**平铺调用明细**：按 from → to 列边，保留 `file:line`，需要核对时展开，不再渲染嵌套树；
- 每个节点和边都带 `file:line` 证据，点文件名可直接打开源码；
- 无法静态解析的目标进入“未解析”，不会用模型猜测；
- 支持深链：`/?repo=<id>&entry=<entry-id>`。

以 yudao 仓库为例，`GET /geo/ai-dashboard/stats` 可以还原出：

```text
AiDashboardController.stats
  → AiDashboardService.stats
      → cached
          → Redis get / set
      → context
          → resolveTenant → TenantMapper → geo_tenant
          → resolveQuestion → QuestionMapper → geo_question
          → loadObservations → ObservationMapper → geo_observation
          → platformRows → ObservationPlatformMapper → geo_observation_platform
```

### 工程导读（P1）

打开仓库后，先给一屏“工程地图”，不要求用户从类名或 JVM 开始读：

- **规模摘要**：源码类、HTTP 入口、Controller、Service、Mapper、表/实体；
- **业务域**：按入口功能聚合，显示每个域的入口数、Controller、代表性路由，点击路由直接跳到完整链路；
- **数据资产**：`实体 → 表 ← Mapper` 对应表，带所属模块和源码入口；点“结构”查看字段、主键和实体关系；
- **启动类**：标注 `@SpringBootApplication`，快速定位多模块工程的启动入口；
- **建议阅读路线**：先入口 → 跟一条链路 → 看表 → 看模块边界，每一步都可点击。

数据全部由静态索引聚合，不调用 LLM，也不生成“看似合理”的业务解释。

### 运行时装配（P1）

独立面板回答“工程怎么被启起来、装配了什么、由什么触发”：

- 启动类：`@SpringBootApplication`；
- 装配：`@Configuration` / `@Bean` 数量与来源，按 Bean 数排序；
- 触发：`@Scheduled`、Rabbit/Kafka/RocketMQ 监听；
- 外部客户端：`@FeignClient`；
- 配置：`application*.yml/yaml/properties`、`bootstrap*`，按前缀分组展示**键名**；
- **中间件清单**：MySQL/MyBatis、Redis、RabbitMQ、Kafka、RocketMQ，区分“使用中 / 仅代码 / 仅配置 / 未发现”，同时给出配置键和代码使用点；
- 配置值不返回前端，避免密码、token、连接串泄露。

### 数据库（P1，独立视图）

从实体源码和 MyBatis-Plus 注解推断，明确标注“不是数据库 DDL”；不再嵌在工程导读里，而是独立“数据库”工作区：

- 表名、实体、Mapper、所属模块、源码行；
- 列名、Java 字段、Java 类型；
- `@TableId` 主键、`@Version` 版本字段、`@TableLogic` 逻辑删除；
- `@TableField(exist = false)` 默认排除；
- 实体关系：字段类型直接引用实体时给 `many-to-one` / `one-to-many`；`xxxId` 字段按命名推断 `lookup`，并标置信度；
- 表详情支持继续跳到关联表。

### 变更影响与测试（P2）

独立面板，基于当前链路涉及的源码文件：

- 查找 `changes` 表中这些文件的最近变更；
- 按测试类 import / 类名与链路类型匹配测试方法，给出可直接打开的 `file:line`；
- 从测试源码静态提取测试方法、`@DisplayName`/方法名作为用例名、断言表达式和行号；不执行测试，也不伪造覆盖率；
- 测试结果只展示命令级证据：`未运行`、`命令通过`、`命令失败`、`命令结果未知`。命令通过只代表整轮测试命令退出码为 0，不能推导到某个测试用例已通过；`未运行` 也不是通过；
- 汇总涉及表、未解析点；
- 明确“没有匹配到测试”只表示静态分析没找到测试，不代表已有覆盖，也不代表无需测试。

### AI 变更审阅（面向人）

当 DSH Hook 发来一轮任务时，codeInfo 把这一轮当成一次可复核的变更，而不是让 Agent 自己汇报：

- **任务开始固化基线**：记录 `git rev-parse HEAD`，把任务开始前已修改/未跟踪文件的当前内容存入本地 SQLite；干净文件的历史内容在结束时用 `git show <base>:<path>` 取回。这样“任务前已有改动”和“这一轮 Agent 改的”不会被混在一起。
- **任务结束冻结结果**：按文件计算新增/删除行和 unified diff；按受影响入口生成业务功能分组和主流程步骤，汇总相关测试，并给出显式风险（基线不完整、外部改动、无测试、无验证、未解析调用、diff 截断等）。之后即使工作区继续变化，审阅页仍展示这一轮冻结的快照。
- **历史轮次同源**：点击 DSH 历史回合时，前端按 `session_id + turn` 读取该回合冻结的完整报告，文件列表、右侧 diff、影响入口、流程对比和测试关联都切到同一轮，不会把 DSH 事件摘要或当前工作区报告拼进来。历史报告接口为 `GET /api/repositories/{id}/reviews/turn?session_id=...&turn=...`；冻结快照的文件数可能与 DSH 事件摘要不同，页面会明确说明以快照为准。
- **变更符号**：Git hunk 按真实行号映射到父提交/目标提交的 Java 类、方法、字段和配置键，返回 `path + symbol + line + change + evidence`；映射不到的行段保留为“未解析变更”，不会因为无法归类而丢弃。文件列表仍是 Diff 入口，不是业务主流程。
- **可追溯影响**：每个受影响入口都在“变更文件/方法 → 调用路径 → 入口”上标注 `直接`、`间接` 或 `推断`。直接关系要求入口 Controller 方法本身命中变更符号，不能只凭“Controller 文件变了”就判定全部路由受影响；间接关系必须有流程节点或连线的源码证据；只在同一叶子目录出现、没有调用证据的入口单独列为“同模块相关，不计入影响”，不会冒充受影响流程。
- **业务语义节点**：把真实 `ChainView` 的入口、方法、表、MQ、Redis、外部调用节点和关系转成统一图数据。每个节点先回答“业务上做什么、为什么进入、发生后得到什么”：`business` 是业务动作，`reason` 是上游动作，`outcome` 是下游动作；方法/接口名只作副标题，源码位置、置信度和 `evidence` 保留在节点证据里。标题优先取本地 Javadoc 和源码事实，无法解析时保留 `未解析`，不猜测业务含义。
- **异步分支**：从本地源码识别 `CompletableFuture` 的等待/完成调用（`get/join` 与 `complete`），把入口拆成两条独立路径：HTTP 请求线程在“返回接口响应”结束，Agent 恢复从“等待答案返回”开始。两条路径只在证据足够时用 `SIGNAL` 交接连接；强证据要求共享 Future 存储（如 `pending`）、关联键（如 `questionId`）和可用的 `runId` 校验同时成立，否则标为 `推断`、虚线连接；连 `SIGNAL` 都没有时显示“未归类异步路径 / 异步关系未确认”，不拆 Agent 分支，也不按串行步骤补造顺序。主流程步骤同步改用业务动作，并保留源码位置和证据。
- **证据展示**：步骤和节点主视图显示“业务动作 + 方法名 + 1–2 行核心源码”，文件路径不再重复，收进可展开的“源码位置与原始证据”。`synchronized`、`ReentrantLock`、`ConcurrentHashMap`、`CompletableFuture` 会标出锁/并发/异步等待，`@Scheduled` + Redis 抢锁（`setIfAbsent` / Lua 解锁）会标出 `Redis 锁` 或 `Redis 看门狗`；标记全部来自本地源码匹配，无法解析时不补标记。
- **图布局**：右栏节点按业务分支分左右泳道，窄面板自动退回单列；节点标题两行内换行，完整链路、长接口路径和源码证据放在节点证据面板，避免横向溢出。节点/连线按父提交与目标提交比较，区分新增、删除、修改、未变化；MQ 节点尽量按文件/标题/Topic 稳定化，减少行号漂移造成的假增删。
- **流程前后对比**：对每个有变更前快照的入口，分别列出新增、删除、修改的节点和连线，并附源码文件/行号；节点和连线使用稳定 `node_id` / 边 ID 匹配，不再靠标题或相邻位置。新增入口会明确显示“父提交无此流程”，不会伪造变更前步骤；关系也有 `added/modified/removed` 状态。
- **分支画布与长流程折叠**：有分支数据时，右侧画布按 HTTP / Agent / 校验数据分列布局，Agent 列从“完成等待信号”这一行开始，避免被读成从入口并行；默认 1280px 下两条路径、HTTP 响应和 Agent 继续执行都在首屏，不再把 Agent 路径排到 HTTP 步骤之后；顶部有列说明和异步交接标记。入口详情默认“只看变化”，展示入口到变更节点的最短上游路径和变更节点本身；切换“查看完整流程”才展开全部节点/连线并独立滚动。点击节点会在右侧停靠区显示节点证据、关系、源码片段和对应 Diff。
- **空状态与边界**：本轮 0 文件差异时只显示“本次没有检测到代码变更，暂无影响流程”，不生成低风险结论，也不声称差异和入口关联已完成。有文件变更但没有 HTTP 入口时显示“已找到变更符号，但未能连接到 HTTP 入口”（没有映射到符号时改为“已找到变更文件，但未能映射到变更符号或 HTTP 入口”），并保留定时任务、MQ 消费者等其他入口；静态没有匹配到测试只代表没有测试线索，不代表验证通过。
- **归属标注**：路径出现在本轮 DSH 事件或本轮索引变更中，标为 `agent`；任务开始前就是脏文件，标为 `preexisting`；其余标为 `external`。不猜测未观察到的改动。
- **界面**：首页“最近一次 AI 变更”摘要卡给出文件数、增删行、业务功能/入口/测试数；“AI 变更”页按业务动作（而不是泛化的 Chat 功能名）分组为“业务功能 → 入口 → 主流程”。点击文件后，页面左侧保留审阅内容和接口高亮、右侧展开默认 42% 宽度的代码工作区，不再用遮罩抽屉；中间分隔条可拖动并限制左右最小宽度，右上角“收起”才关闭工作区。流程与 Diff 之间另有可拖动分隔条，默认给流程 72% 高度并保留可滚动 Diff；也可用“展开流程 / 恢复 Diff”切换，窄屏不横向溢出。点击“业务功能与主流程”的接口时，右侧同时展示该接口的主流程对比和首个关联文件 diff，不再只显示流程；点击文件时左侧接口框和流程节点同步高亮，无关联文件只展示 diff、不误高亮。工作区支持单栏、左右、上下和四宫格，可同时打开最多 4 个文件 diff，每个窗格独立滚动和关闭；DSH 历史回合的文件也会按该回合冻结的 patch 打开。索引变更、Agent 轮次和工具明细也在同一个右侧检查器中打开详情。
- **边界**：单文件读取上限 2 MB、单轮最多 200 个文件、基线最多记录 1,000 个脏文件；diff 超过 160,000 字符会截断并明确提示。仓库必须有首个提交，且登记路径必须是 Git 工作树根目录。

HTTP 接口：`GET /api/repositories/{id}/review` 返回最近一次冻结报告，`GET /api/repositories/{id}/review/file?path=...` 返回单文件的前后文本和 diff；历史 DSH 回合用 `GET /api/repositories/{id}/reviews/turn?session_id=...&turn=...` 读取该回合冻结的完整报告，用 `GET /api/repositories/{id}/reviews/turn/file?session_id=...&turn=...&path=...` 读取该回合冻结的 patch。

**项目地图**：仓库卡头部保持名称单行/正常换行，不再被右侧徽章挤成逐字竖排。“工程构成”按语言、构建配置、目录结构三组折叠，每组内部超过上限自行滚动；“功能模块”“今日提交”“中间件”“贡献者”和 Git 图也都在固定最大高度内滚动，避免页面无限延长。

**Git 分支过滤**：项目地图的“提交与分支”默认读取 `git log --all`，即所有本地与远端分支；下拉可多选分支，每行还提供“仅此”快捷只保留一个分支。筛选通过 `GET /api/repositories/{id}/git-map?branches=main,release` 完成，服务端只接受当前真实 ref，提交选择器同步使用筛选后的提交。

**Git Commit 审阅**：Review 页可切换到“Git Commit”，从最近提交中选择一个版本。服务端会用父提交和目标提交导出临时源码快照，分别构建 Java 入口与主流程，再按真实行号把 Git hunk 映射到符号、按节点/连线比较流程，同时返回提交文件差异、未解析行段、其他入口、风险提示和受影响入口；文件详情走 `GET /api/repositories/{id}/reviews/commit/file?sha=...&path=...`。它只分析已提交代码，不混入工作区未提交修改；临时快照用完即清理。没有 Agent 文件变更时，实时审阅首次进入会自动切到最近一次提交，避免空白页；用户手动切回实时变更后不会反复跳转。

**提交审阅缓存**：服务端把查看过的提交报告和单文件 diff 写入 SQLite（`commit_review_cache` / `commit_review_file_cache`，按仓库与完整 commit SHA 唯一），再次查看直接命中，不再重复导出 archive 和构建 Java 入口。缓存按仓库保留最近 24 个提交报告、最多 240 个文件 diff；带 `cache_version`，报告结构升级时自动失效。只有点击“重新分析”才发 `refresh=true` 强制重算；短 SHA 会先规范化为完整 SHA，避免同一提交缓存两份。

### JVM 模型（独立模块）

侧栏的“JVM 模型”是独立面板，不依赖功能链路：

- 直接读取仓库内已编译的 `target/classes` / `target/test-classes`，不启动 `javap`；
- 默认“包树”：按 `cn → iocoder → yudao → …` 层级折叠浏览，类和包都用短名，完整 FQN 放在 tooltip/详情；
- 也可切到“平铺”，按类名、包名、父类、class 文件搜索并分页加载；
- 右侧显示继承/实现关系、字段、方法描述符、`LineNumberTable` 行号和每条字节码调用；
- 能从 `module/target/classes/.../Foo.class` 反推 `module/src/main/java/.../Foo.java` 时，提供源码定位；
- 支持深链：`/?repo=<id>&jvm=<class-fqn>`。

JVM 面板是**编译产物视图**；功能链路才是业务调用视图。两者共用同一份缓存模型，不会重复扫描 class。没有可反推源码的 class 会标记为“仅 class”，不再伪造源码链接。

### JVM 执行推演（静态）

JVM 面板的第二个标签是“执行推演”。它不是 `jcmd`/JMX 实时采集，而是基于字节码和链路的**结构化预测**：

- 选一个 Spring HTTP 入口，按调用链逐次压栈/出栈；
- **栈**：每帧显示类、方法、描述符、`this`/参数槽、`max_locals`、`max_stack` 和源码行号；
- **堆**：从方法中的 `new` 指令产生“预计对象”，包含类型、分配行、所属栈帧和字段结构；不计算真实对象大小与字段值；
- **元空间**：第一次用到某个 class 时产生 `class_load` 步骤，累计类元数据、方法/字段数量和 `.class` 字节数；
- **写字段**：从 `putfield` / `putstatic` 标出预计写入目标，不推导具体值；
- 时间线可以逐步前进/后退，每一步都给出当时的活动栈帧、堆对象和元空间类。

这是单次、线性的静态推演：循环和分支不展开真实控制流，重复调用会再次入栈；没有运行时对象地址、GC 回收和真实字段值。深链：`/?repo=<id>&jvmView=execution`。

### 代码模块（内部保留，不再作为主导航）

用户反馈“按目录汇总”帮助有限，因此从主导航移除；模块 API 和内部数据仍保留，供符号/依赖排查使用：

- 按 Maven 模块、Java 包、`<project>-framework/<starter>` 或目录线索归组；
- 可查看文件、符号、入向/出向依赖、同文件调用、机制线索和最近变更；
- 它回答“代码放在哪里”，不承担“功能怎么跑通”的语义。

## 配置

复制 `.env.example` 为 `.env`。`.env` 已被忽略，**不要提交真实密钥**。

| 变量 | 默认值 | 说明 |
| --- | --- | --- |
| `CODEINFO_DATA_DIR` | `.` | SQLite 索引所在目录 |
| `CODEINFO_HOST` | `127.0.0.1` | HTTP 绑定地址，默认仅本机 |
| `CODEINFO_PORT` | `4317` | HTTP 端口 |
| `CODEINFO_WATCH` | `true` | 是否监听已登记仓库并增量更新 |
| `CODEINFO_DISCOVER_ROOTS` | 自动探测 | 额外的仓库发现根目录，多个用 `:` 或 `;` 分隔；默认扫描当前目录、常见开发目录和已登记仓库父目录 |
| `CODEINFO_DEBOUNCE_MS` | `600` | 文件事件合并窗口（毫秒） |
| `CODEINFO_MAX_FILE_BYTES` | `2000000` | 超过该大小的文件不索引 |

旧版 `RKL_*` 变量仍可作为兼容回退；新配置请使用 `CODEINFO_*`。

### 默认不调用 LLM

功能链路、模块、符号、依赖、调用与机制分析全部是规则 / Tree-sitter 实现：**不调用模型、不需要 API Key、源码不离开本机**。

`.env.example` 中保留的 `CODEINFO_LLM_*` 仅作为未来可选的 P2 能力占位，当前代码不读取、不启用。即使以后启用，也只应通过本地 `.env` 配置，禁止把 key 写入仓库、日志或提交历史。

## 它如何工作

1. **登记与全量扫描**：`ignore` 按 `.gitignore` 遍历仓库，跳过 `.git`、`node_modules`、`target`、`build`、`dist`、`vendor` 等目录；按内容 SHA-256 去重，按文件记录语言、行数、符号、导入、调用和机制线索。
2. **语法索引**：Tree-sitter 提取类 / 接口 / 函数、签名、行号、导入和同文件调用；这是 P0 的通用底座。
3. **Java 语义图（P1）**：额外解析 Java 包、import、类型、字段、方法参数、注解和方法调用；解析简单类型、同包类型、通配 import 和 Spring 构造器/字段注入，再沿调用链向下遍历。
4. **JVM 模型（P1）**：扫描仓库内已编译的 `target/classes/**/*.class`，解析类层级、字段/方法描述符、`LineNumberTable` 和 `invokevirtual` / `invokeinterface` / `invokestatic` / `invokespecial` 目标；用于补全方法签名、class 文件证据和接口实现分派。
5. **框架规则**：识别 `@RestController` / `@RequestMapping` / `@GetMapping` 等路由；识别 `BaseMapperX<T>` / `BaseMapper<T>` / `JpaRepository<T, ID>` 的实体泛型，结合 `@TableName` / `@Table` 得到表名；识别 `RedisTemplate` / `RedisClient` 的缓存读写。
6. **链路构建**：从入口方法做有界 DFS，遇到 Mapper/Repository 生成“读取/写入表”边，遇到 Redis 生成缓存节点，遇到接口调用按 JVM 实现类补全 `CALL_IMPL`，遇到无法解析的目标标记 `unresolved`；按 `last_indexed_at` 缓存 Java 语义图，扫描后自动失效。
7. **增量更新**：`notify` 监听已登记仓库，防抖后只重新解析发生变化的文件；未变化文件按哈希跳过。符号增删改形成 delta，模块聚合随之更新，并写入变更日志。
8. **实时推送**：WebSocket 广播扫描进度、完成和文件变更；前端只刷新当前仓库的相关视图。
9. **本地 Git 统计**：读取本地最近最多 1,000 次提交，统计作者提交数、增删行与月度活动；不访问 GitHub / GitCode 等远端 API。

SQLite 使用 WAL 模式，一个写连接 + 三个读连接；schema 通过增量迁移保留已有索引。

### JVM 模型

Java 链路不只看源码，还会在 `JavaProject` 构建时扫描仓库内的 `target/classes`：

- 用 [cafebabe](https://crates.io/crates/cafebabe) 直接解析 `.class`，不启动 `javap`；
- 读取 `this_class`、父类、接口、字段和方法描述符；
- 读取 `Code` 属性中的 `LineNumberTable`、`invoke*` / `new` / `putfield` / `putstatic` 指令；
- 构建接口/父类型到实现类的索引。

它仍通过 API 的 `chain.jvm` 暴露结构化数据，但**功能链路前端不再展示 JVM 证据**；JVM 独立面板负责类结构和执行推演。数据结构以节点 id 为键：

```json
{
  "jvm": {
    "m:com.example.DsBankService#snapshot": {
      "signature": "snapshot(String, int): DsBankSnapshot",
      "descriptor": "(Ljava/lang/String;I)Lcom/example/DsBankSnapshot;",
      "class_file": "module/target/classes/com/example/DsBankService.class",
      "line": 71
    }
  },
  "jvm_classes": 1571
}
```

这些签名和 class 信息只在“JVM 模型”里展示，不再混入功能链路。另外还有两处：

1. **接口调用**：源码只能确认调用到接口时，用 JVM 实现类补出 `CALL_IMPL` 边，置信度 0.75；
2. **边证据**：`evidence` 追加字节码目标，例如 `· JVM invokevirtual owner:name(descriptor)`。

没有编译产物时 JVM 模型为空，链路自动回退到源码分析；`.class` 过期时以源码行号为准，JVM 只作为编译后证据。首次请求会扫描 class 文件，之后随 Java 语义图一起缓存。

## 前端

链路优先界面，源码使用 TypeScript：

- `web/src/main.ts`：入口搜索、链路渲染、JVM 证据块、实时刷新、源码查看；
- `web/src/style.css`：深色侧栏 + 浅色内容区的响应式布局；
- esbuild 打包为 `web/dist/app.js` 和 `web/dist/style.css`，Rust 通过 `include_str!` 嵌入二进制。

只有修改前端时才需要 Node：

```bash
npm install
npm run build
```

`npm install` 使用项目内 `.npm-cache` 即可，不依赖全局 npm 缓存。`web/dist` 已提交，因此普通 `cargo run` 不需要 Node。

界面能力：

- 仓库列表、自动发现候选、文件 / 行 / 模块 / 符号指标、语言分布、配置与目录；
- 工作区：一次只显示一个组件（工程导读 / 业务功能 / 运行时装配 / 功能链路 / 数据库 / 变更影响 / AI 变更 / JVM），不再把全部面板纵向堆叠；
- 工程导读：业务域卡片、表/实体/Mapper、启动类、建议阅读路线；
- 业务功能：业务分组目录 + 主流程 + 接口契约（请求参数、请求体、返回字段、核心技术、CFG、拓扑、源码/链路跳转）；
- 运行时装配：启动类、配置类/Bean、定时任务、消息监听、Feign、中间件使用、配置键分组；
- 功能链路：业务目标入口、带参数/分支的业务故事、平铺调用明细、表/缓存摘要、未解析提示、源码定位；
- 数据库：独立表清单 + 字段/主键/版本/逻辑删除/实体关系；
- 变更影响：链路文件最近变更、相关测试、涉及表；
- JVM 模型：类层级、签名/描述符、class 文件与执行推演，独立于功能链路；
- 模块卡片与模块详情（文件、分页符号、入向 / 出向依赖、同文件调用、机制线索、变更）；
- AI 变更：每轮冻结基线与结果，展示文件 diff、受影响入口（直接/间接/推断及调用路径）、流程节点/连线增删改、测试方法与断言和命令级结果；下方保留 DSH 工具/轮次回显和源码定位；文件监听产生增量索引流水收进默认折叠的“索引诊断”，不与 Agent 变更混排；索引变更、Agent 轮次和工具明细统一在右侧停靠检查器中查看；
- Git Commit 审阅：在 Review 页选择历史提交，查看文件 diff、父/目标主流程对比、风险提示和可能受影响的入口；基于提交快照静态分析，不使用假数据；
- 自动接入编码 Agent：左下角“自动接入”探测 DSH / Claude Code / Codex，按 Agent 一键写入 Hook，并提示是否需要重启；
- WebSocket 自动重连，扫描完成后只刷新当前仓库；
- 支持 `/?repo=<id>`、`/?repo=<id>&entry=<entry-id>`、`/?repo=<id>&feature=<module-name>`、`/?repo=<id>&module=<id>` 与 `/?repo=<id>&table=<table-name>` 深链。

目录结构：

## Agent Hooks 自动接入

`integrations/dsh-codeinfo-hooks` 是一个 DSH Cordis 插件，监听 DSH 的 `tools/pre-execute`、`tools/result`、`session/event`（`turn/start`、`turn/end`、`workspace/changes`，以及 `assistant/message` 里的 reasoning），把工具名、目标路径、简短命令/查询摘要、每轮文件 `+added/-deleted` 和模型原始思考文本 POST 到：

```text
POST http://127.0.0.1:4317/api/dsh/events
```

只发送归一化摘要，不发送文件内容、完整工具输出、配置值或 token。服务端按 `cwd` 匹配已登记仓库，也可以用 `repositoryId` 固定仓库。

在 codeInfo 页面左下角点击 **自动接入**，在 DSH 一行点 **接入**。页面会自动：

1. 探测本机 DSH 启动器和 codeInfo 源码/二进制位置；
2. 找到现有 DSH profile（例如 `desktop`、`web`）；
3. 执行 `dsh plugin --profile <name> add link:...`，并幂等写入 `cordis.patch.yml`（写入前备份）；
4. 返回接入结果，并提示是否需要重启 DSH。

不需要执行 shell 脚本，也不需要手改 YAML。接入后重启 DSH 客户端（或等待 profile 热加载），下一轮工具调用开始上报。

Claude Code 和 Codex 使用同一套事件入口和转发器：在“自动接入”页分别点 **接入**，Claude Code 会写入 `~/.claude/settings.json` 的 Hooks，Codex 会写入 `$CODEX_HOME/hooks.json`；已有 Hook 和配置会保留，重复接入不会重复添加。重启对应客户端后生效，Codex 首次会请求确认 Hook。前端“代码 Review”面板按 DSH 回合聚合，显示 `DSH 已连接`（最近 5 分钟有事件）、变更文件与 `+added/-deleted`、符号差异、可能影响的 HTTP 入口、相关测试类、执行过的测试/构建命令和未验证提示。每个回合默认折叠，标题直接显示工具、文件、增删行、思考段数、入口和验证状态；展开后先展示模型原始 reasoning（`dsh_thoughts`），非中文文本提供 Google 翻译按钮（会提示文本发送到外部服务），原始工具调用再折叠在“工具明细”里。WebSocket 事件名为 `dsh_event`。如果某个仓库没有 DSH 事件但有文件监听变更，面板会显示一张标注为“文件监听”的变更卡，不会把文件变更伪装成 DSH 工具调用；DSH 在该仓库工作后自动切换为 DSH 回合。

插件字段与原理见 [`integrations/dsh-codeinfo-hooks/README.md`](integrations/dsh-codeinfo-hooks/README.md)，自动接入的目录说明见 [`integrations/dsh-onboarding/`](integrations/dsh-onboarding/)。

## HTTP API

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| `GET` | `/api/health` | 健康检查，返回版本、监听开关、LLM 是否启用 |
| `GET` | `/api/repositories` | 仓库列表与计数 |
| `GET` | `/api/repositories/discover` | 自动发现本机工程根目录；返回候选、扫描根目录、目录数、耗时与是否截断 |
| `POST` | `/api/repositories` | 登记仓库，body：`{"path":"/abs/path"}` |
| `DELETE` | `/api/repositories/{id}` | 移除登记与索引，不删除仓库文件 |
| `POST` | `/api/repositories/{id}/scan` | 触发全量重扫（异步） |
| `GET` | `/api/repositories/{id}/overview` | 概览、模块摘要、语言、Git 统计 |
| `GET` | `/api/repositories/{id}/brief` | 工程导读：业务域、表/实体/Mapper、启动类、阅读路线 |
| `GET` | `/api/repositories/{id}/runtime` | 运行时装配：启动类、Bean、触发器、Feign、配置键 |
| `GET` | `/api/repositories/{id}/tables` | 表结构：列、主键、版本/逻辑删除、实体关系 |
| `GET` | `/api/repositories/{id}/impact?entry=<id>` | 变更影响：链路文件变更、相关测试、涉及表 |
| `GET` | `/api/repositories/{id}/reviews/commit?sha=<hash>` | 指定 Git 提交的 diff、父/目标流程对比、风险和受影响入口 |
| `GET` | `/api/repositories/{id}/reviews/commit/file?sha=<hash>&path=...` | 指定 Git 提交的单文件前后文本与 diff |
| `GET` | `/api/repositories/{id}/reviews/turn?session_id=...&turn=...` | 指定 DSH 回合冻结的完整审阅报告：文件、Diff、入口、流程对比、测试关联、风险 |
| `GET` | `/api/repositories/{id}/reviews/turn/file?session_id=...&turn=...&path=...` | 指定 DSH 回合冻结的单文件 diff |
| `GET` | `/api/repositories/{id}/features` | 业务功能目录：合并后的名称、技术名、分类、接口数、主要入口 |
| `PUT` | `/api/repositories/{id}/features/alias` | 重命名业务功能；body 为 `{key,name}`，写入 SQLite |
| `GET` | `/api/repositories/{id}/features/artifacts?name=<key>` | 单个功能的 MQ/表/缓存摘要，供列表按需加载 |
| `GET` | `/api/repositories/{id}/feature?name=<key>` | 功能详情：主流程、逐接口请求/响应、实现路径、CFG、功能拓扑 |
| `GET` | `/api/repositories/{id}/entrypoints` | Spring HTTP 入口列表；`q` 过滤，`limit` 默认 1000、最大 3000 |
| `GET` | `/api/repositories/{id}/chains` | 指定入口的链路；`entry` 为 entrypoint id |
| `GET` | `/api/repositories/{id}/jvm` | JVM class 列表；`q` / `page` / `page_size` |
| `GET` | `/api/repositories/{id}/jvm/class` | JVM class 详情；`name` 为 class FQN |
| `GET` | `/api/repositories/{id}/jvm/tree` | JVM 包树；`q` 过滤类/包/class 文件 |
| `GET` | `/api/repositories/{id}/jvm/trace` | JVM 执行推演；`entry` 为 entrypoint id |
| `GET` | `/api/repositories/{id}/modules` | 模块列表 |
| `GET` | `/api/repositories/{id}/modules/{module_id}` | 模块详情；`page` / `page_size` 控制符号分页 |
| `GET` | `/api/repositories/{id}/symbols` | 符号搜索；`q` / `kind` / `page` / `page_size` |
| `GET` | `/api/repositories/{id}/changes` | 最近索引变更；`limit` 默认 40，最大 200 |
| `GET` | `/api/repositories/{id}/dsh-events` | DSH Hook 原始事件；`limit` 默认 120，最大 200 |
| `GET` | `/api/repositories/{id}/dsh-turns` | DSH 回合摘要；无 DSH 事件时回退为最近文件监听变更卡；`limit` 默认 12 |
| `GET` | `/api/agents/setup` | 探测 DSH / Claude Code / Codex 的安装与 Hook 状态 |
| `POST` | `/api/agents/setup/{agent}` | 为 `dsh`、`claude` 或 `codex` 幂等写入 Hook |
| `GET` | `/api/dsh/status` | DSH 接入状态：事件总数、最近时间、各仓库事件数 |
| `GET` | `/api/dsh/setup` | 只读探测 DSH、codeInfo、profile 与 Hook 目录 |
| `POST` | `/api/dsh/setup` | 一键安装 Hook，幂等写入 profile 配置 |
| `POST` | `/api/dsh/events` | Agent Hook 写入：`agent`、`type`、`cwd`/`repository_id`、`session_id`、`turn`、`tool`、`path`、`summary`、`files` |
| `GET` | `/api/repositories/{id}/source` | 源码片段；`path` 必填，`line` 默认 1 |
| `GET` | `/api/ws` | WebSocket 实时事件 |

`entry` 参数需要 URL 编码；前端会自动处理。源码接口会规范化路径并校验仍位于登记仓库内，拒绝目录穿越。

### 链路响应

`GET /api/repositories/{id}/chains` 返回：

- `entry`：HTTP 方法、路径、Controller、功能名、源码位置；
- `nodes`：`entry` / `method` / `mapper` / `repository` / `table` / `cache` / `external` / `unresolved`；
- `edges`：`ENTRY` / `CALL` / `CALL_IMPL` / `READS` / `WRITES` / `CACHES` / `EXTERNAL` / `UNRESOLVED`，每条带证据和置信度；
- `tables`：链路触达的表；
- `side_effects`：Redis、外部服务等；
- `unresolved`：静态分析无法确认的目标；
- `jvm`：节点 id 到编译证据的映射，包含 `signature` / `descriptor` / `class_file` / `line`；
- `jvm_classes`：本次链路加载的 JVM class 数量，0 表示没有编译产物。

`GET /api/repositories/{id}/jvm/trace?entry=<id>` 返回 `summary`、`steps`、`frames`、`objects`、`metaspace`。`steps.kind` 包含 `class_load` / `push` / `allocate` / `field_write` / `pop` / `table` / `cache` / `cycle`。

### 业务功能契约响应

`GET /api/repositories/{id}/feature?name=<module>` 返回该模块下每个入口的：

- `entry`：HTTP 方法、路径、Controller、方法、文件/行号、功能名和业务目标；
- `request.content_type`：`application/json` / `multipart/form-data` / `query / path / header` / `无请求体`；
- `request.params[]`：`name`、`location`（query/path/header/cookie/form）、`ty`、`required`、`notes`；`notes` 保留 `@Size` 等约束原文；
- `request.body`：`@RequestBody` DTO/record 的递归字段树，`children` 表示嵌套对象或集合项；
- `response.raw_type`：方法原始返回签名；`response.data_type`：拆掉 `ApiResponse` / `ResponseEntity` 后的业务数据类型；
- `response.fields[]`：响应信封和 `data` 的递归字段树；
- `main_flow`：`summary` + 编号步骤；每步有 `role`、`action`、`detail`、`input`、`output`、`file/line`、`children`（折叠的方法/证据）；
- `technologies[]`：`name` + `evidence`（`file:line`），来自调用链和注解；
- `implementation[]`：`kind`、`title`、`detail`、`evidence`，来自业务故事阶段；
- `flowchart` / `feature_flow`：方法级 CFG 与 Controller → Service → Mapper 功能拓扑；
- `feature_flow` 受节点预算和深度限制，深层未展开调用保留为调用节点，不伪造边；
- `tables` / `side_effects`：该接口触达的表和缓存/外部调用。

字段树最多展开 3 层；遇到未解析泛型、动态 `Map` 或同名类无法唯一确定时保留原类型并写 `notes`，不会编造字段。

### WebSocket 事件

事件均带 `type`、`ts`；与仓库相关的事件带 `repository_id`。

- `hello`：连接建立；
- `scan_started`：`kind` 为 `full` / `incremental`；
- `progress`：`files_processed`；
- `scan_completed`：`kind`、`files`、`lines`、`changed_files`、`duration_ms`；
- `files_changed`：增量索引完成，前端据此刷新；
- `error`：`message`。

## 支持范围与边界

**P1 链路只支持 Java / Spring**：

- 路由：`@RestController` / `@Controller`、`@RequestMapping`、`@GetMapping` / `@PostMapping` / `@PutMapping` / `@DeleteMapping` / `@PatchMapping`；
- 注入：字段类型、构造器参数、同包/import 简单类型解析；
- 数据访问：MyBatis-Plus `BaseMapper` / `BaseMapperX<T>`、JPA `Repository<T, ID>`，表名优先取 `@TableName` / `@Table`，缺失时按实体类名推断；
- 副作用：`RedisTemplate` / `RedisClient` 的 `get` / `set` 等常见操作；
- 接口契约：`@RequestParam` / `@PathVariable` / `@RequestHeader` / `@CookieValue` / `@RequestPart` / `@RequestBody`，以及 DTO/record 字段和常见响应信封；不解析真实数据库 DDL，也不执行接口；
- 只读/写入按 Mapper 方法名前缀判断（`select/get/list/find` vs `insert/update/delete/save`）。

**当前是静态分析，不是运行时追踪**：

- 反射、`ApplicationContext.getBean()`、SpEL、动态代理、AOP 改写后的真实调用无法静态确认；
- 字符串拼接 SQL、动态表名、自定义 MyBatis XML 中的 SQL 目前不会展开；
- 接口多实现优先用 JVM 模型补全实现类，但 `@Qualifier`、条件装配、运行时选择仍可能产生歧义；没有 `.class` 时只能退回源码类型匹配；
- 同一方法被多处调用时，链路按图共享节点；UI 会提示“该节点已在上方展开”；
- Redis key、MQ topic 等运行时值不展开，只标记操作类型；
- 业务名来自入口语义、`@Tag`、Controller 名和人工重命名，是可解释的规则聚类；未命中的分组不会强行编造业务名。

这些限制会以 `unresolved` 或低置信度节点显式暴露，**不会用 LLM 编造边**。变更影响与测试也是静态匹配；后续可接入 OpenTelemetry / Java agent 用运行时 trace 补全静态图，但那不是当前数据源。

**其他语言**：Rust、TypeScript / TSX、JavaScript / JSX、Python 仍保留 P0 的符号、导入、同文件调用和机制线索；暂不生成功能链路。

**通用限制**：

- 模块归组是路径启发式，遇到 monorepo、分层架构或同名目录时可能需要人工校正；
- Git 贡献占比按历史增删行总量计算，表示活动量，不代表当前代码所有权；浅克隆或历史不足时结果不完整；
- 首次全量扫描耗时随仓库规模增长；增量扫描只处理变化文件。服务停止期间发生的改动不会被监听，重启后如需同步请手动重扫；
- 为防止把整个磁盘或家目录当仓库扫描，登记时会拒绝文件系统根目录和用户主目录；单仓库遍历上限为 50,000 个可索引文件、250,000 个目录条目或 20 秒，超过会中止并提示选择更具体的工程根目录；
- WebSocket 是本地单用户广播通道，不提供鉴权与多租户隔离。

## 开发

```bash
cargo test       # 当前 67 个测试：模块归组、解析、功能接口契约、Java 链路、业务目标、业务故事、JVM 模型、DSH 事件/回合/状态、文件监听回退、增量索引、目录删除、测试断言/命令结果、无变更风险语义
cargo build      # 调试构建
cargo run
```

### 代码分层

`src/` 按职责分层，每个层目录都有自己的 `lib.rs` 作为模块入口：

- `core`：配置、SQLite、模型、事件、Git，不依赖上层；
- `indexing`：扫描、Tree-sitter 解析、模块归组、增量索引、文件监听；
- `frontend`：语言前端，当前是 Java/Spring/MyBatis 语义索引；
- `chain`：统一链路缓存、遍历和证据查询；
- `api`：HTTP、WebSocket、静态页面。

Rust 通常用目录下的 `mod.rs` 作为模块入口；本项目按约定使用 `lib.rs`，由根 `src/lib.rs` 通过 `#[path]` 显式挂载。

```text
src/
  lib.rs            分层入口，汇总 core/indexing/frontend/chain/api
  main.rs           进程启动与依赖装配
  core/
    lib.rs          基础层入口
    config.rs       .env / 环境变量
    db.rs           SQLite schema、迁移、连接池
    model.rs        API 数据模型
    events.rs       WebSocket 广播
    git.rs          本地 Git 统计
  indexing/
    lib.rs          索引层入口
    scan.rs         全量与增量索引
    parser.rs       Tree-sitter 符号 / 导入 / 调用 / 机制
    modules.rs      路径 → 代码模块
    indexer.rs      异步扫描编排与去重
    watch.rs        notify 监听与防抖
  frontend/
    lib.rs          语言前端入口
    brief.rs        工程导读：业务域、表/实体/Mapper、阅读路线
    runtime.rs      运行时装配：启动类、Bean、触发器、Feign、配置键
    schema.rs       表结构：列、主键、实体关系
    story.rs        业务故事：调用树 → 可读阶段
    catalog.rs      业务功能聚类 → 主流程：命名、别名、MQ/表/缓存摘要、接口契约
    java.rs         Java 语义索引、Spring/MyBatis 规则、链路构建
    jvm.rs          JVM class 模型：类层级、方法描述符、字节码调用、行号
  chain/
    lib.rs          链路层入口
    engine.rs       链路缓存、遍历与证据查询
  api/
    lib.rs          接口层入口
    routes.rs       REST / WS / 静态页面
web/
  index.html        页面壳
  src/main.ts       TypeScript 前端入口
  src/style.css     样式源码
  dist/app.js       构建产物（已提交，供 Rust 嵌入）
  dist/style.css    构建产物（已提交）
```

## 安全与隐私

- 默认只监听 `127.0.0.1`，不对外暴露；
- 默认不调用任何模型或远端代码分析服务，无 API Key；
- `.env`、`.env.*`（`.env.example` 除外）、SQLite 文件、`target/` 均已忽略；
- 提交前应检查暂存差异，确保没有密钥、令牌或包含本机绝对路径的索引文件；
- 源码查看接口限制在登记仓库根目录内；
- DSH Hook 入口只接受本地请求，保存归一化摘要而非文件内容；如需跨机使用请自行加反向代理鉴权。