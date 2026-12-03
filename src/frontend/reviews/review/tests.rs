use super::*;

use crate::frontend::java::ChainEntry;

fn project_with_sources(sources: &[(&str, &str)]) -> (tempfile::TempDir, JavaProject) {
    let root = tempfile::tempdir().unwrap();
    for (file, source) in sources {
        let path = root.path().join(file);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&path, source).unwrap();
    }
    let files = sources
        .iter()
        .map(|(file, _)| (*file).to_string())
        .collect::<Vec<_>>();
    let project = JavaProject::from_paths(root.path(), &files);
    (root, project)
}

#[test]
fn adds_async_answer_handoff_from_future_calls() {
    let (_root, project) = project_with_sources(&[
        (
            "src/DemoController.java",
            r#"
package com.acme.demo;
@RestController
public class DemoController {
    private final DemoService service;
    public DemoController(DemoService service) { this.service = service; }
    @PostMapping("/answers")
    public Boolean answerQuestion() {
        service.require("run", 1L);
        return service.answer("run", "q", java.util.List.of(), null);
    }
}
"#,
        ),
        (
            "src/DemoService.java",
            r#"
package com.acme.demo;
@Service
public class DemoService {
    private final Map<String, Pending> pending = new ConcurrentHashMap<>();
    private record Pending(String runId, CompletableFuture<Map<String, Object>> future) {}
    public Object require(String runId, Long accountId) { return null; }
    public Map<String, Object> ask(String runId, String questionId) {
        CompletableFuture<Map<String, Object>> future = new CompletableFuture<>();
        pending.put(questionId, new Pending(runId, future));
        try { return future.get(1, java.util.concurrent.TimeUnit.SECONDS); }
        catch (Exception ex) { return null; }
    }
    public boolean answer(String runId, String questionId, List<String> selected, String custom) {
        Pending item = pending.get(questionId);
        Map<String, Object> payload = new HashMap<>();
        item.future().complete(payload);
        return true;
    }
}
"#,
        ),
    ]);
    let entry = project
        .entries()
        .into_iter()
        .find(|entry| entry.path == "/answers")
        .unwrap();
    let chain = project.chain(&entry.id).unwrap();
    let mut graph = graph_from_chain(&chain);
    enrich_review_graph(&mut graph, &project, &chain);
    let by_kind = |kind: &str| graph.nodes.iter().find(|node| node.kind == kind);
    assert!(
        by_kind("async_complete").is_some(),
        "missing complete node: {:?}",
        graph.nodes.iter().map(|n| &n.title).collect::<Vec<_>>()
    );
    assert!(by_kind("async_wait").is_some());
    assert!(by_kind("agent").is_some());
    assert!(graph.edges.iter().any(|edge| {
        edge.kind == "SIGNAL"
            && edge.title == "异步唤醒"
            && edge.certainty == "confirmed"
            && edge.evidence.contains("共享容器 pending")
    }));
    let require = graph
        .nodes
        .iter()
        .find(|node| node.symbol.ends_with(".require"))
        .unwrap();
    assert_eq!(require.business, "校验对话轮次归属");
    assert!(!require.code.is_empty());
    let answer = graph
        .nodes
        .iter()
        .find(|node| node.kind == "method" && node.symbol.ends_with(".answer"))
        .unwrap();
    assert!(
        answer
            .signals
            .iter()
            .any(|signal| signal.label == "异步唤醒")
    );
    assert!(
        !answer
            .signals
            .iter()
            .any(|signal| signal.label == "异步等待")
    );
    let wait = by_kind("async_wait").unwrap();
    assert!(wait.signals.iter().any(|signal| signal.label == "异步等待"));
    assert!(wait.signals.iter().any(|signal| signal.label == "并发容器"));
    let mut steps: Vec<ReviewFlowStep> = Vec::new();
    enrich_flow_steps(&mut steps, &graph);
    assert!(steps.iter().any(|step| !step.code.is_empty()));
}

#[test]
fn separates_http_lifecycle_from_agent_resume() {
    let mut graph = ReviewGraph::default();
    for (id, kind, title) in [
        ("entry", "entry", "接收答案"),
        ("require", "method", "校验 run"),
        ("answer", "method", "提交答案"),
        ("complete", "async_complete", "完成等待信号"),
        ("wait", "async_wait", "等待答案返回"),
        ("tool", "async_tool", "回填工具结果"),
        ("agent", "agent", "Agent 继续执行"),
        ("response", "response", "返回接口响应"),
    ] {
        graph.nodes.push(ReviewGraphNode {
            id: id.to_string(),
            kind: kind.to_string(),
            title: title.to_string(),
            business: title.to_string(),
            ..ReviewGraphNode::default()
        });
    }
    graph.edges.push(ReviewGraphEdge {
        id: "e-signal".to_string(),
        from: "complete".to_string(),
        to: "wait".to_string(),
        kind: "SIGNAL".to_string(),
        title: "异步唤醒".to_string(),
        certainty: "confirmed".to_string(),
        evidence: "共享容器 pending + 关联键 questionId".to_string(),
        ..ReviewGraphEdge::default()
    });
    let steps = graph
        .nodes
        .iter()
        .map(|node| ReviewFlowStep {
            phase: node.kind.clone(),
            kind: node.kind.clone(),
            title: node.title.clone(),
            detail: String::new(),
            evidence: String::new(),
            risk: false,
            code: Vec::new(),
            signals: Vec::new(),
            node_id: node.id.clone(),
        })
        .collect::<Vec<_>>();
    let (branches, handoffs) = build_flow_branches(&steps, &graph);
    let http = branches
        .iter()
        .find(|branch| branch.kind == "http")
        .unwrap();
    let agent = branches
        .iter()
        .find(|branch| branch.kind == "agent")
        .unwrap();
    assert_eq!(
        http.steps
            .iter()
            .map(|step| step.title.as_str())
            .collect::<Vec<_>>(),
        vec![
            "接收答案",
            "校验 run",
            "提交答案",
            "完成等待信号",
            "返回接口响应"
        ]
    );
    assert_eq!(
        agent
            .steps
            .iter()
            .map(|step| step.title.as_str())
            .collect::<Vec<_>>(),
        vec!["等待答案返回", "回填工具结果", "Agent 继续执行"]
    );
    assert_eq!(handoffs.len(), 1);
    assert_eq!(handoffs[0].from_node, "complete");
    assert_eq!(handoffs[0].to_node, "wait");
    assert_eq!(handoffs[0].certainty, "confirmed");
}

#[test]
fn no_signal_does_not_invent_agent_branch() {
    let mut graph = ReviewGraph::default();
    for (id, kind, title) in [
        ("entry", "entry", "接收答案"),
        ("wait", "async_wait", "等待答案返回"),
        ("agent", "agent", "Agent 继续执行"),
        ("response", "response", "返回接口响应"),
    ] {
        graph.nodes.push(ReviewGraphNode {
            id: id.to_string(),
            kind: kind.to_string(),
            title: title.to_string(),
            business: title.to_string(),
            ..ReviewGraphNode::default()
        });
    }
    let steps = graph
        .nodes
        .iter()
        .map(|node| ReviewFlowStep {
            phase: node.kind.clone(),
            kind: node.kind.clone(),
            title: node.title.clone(),
            detail: String::new(),
            evidence: String::new(),
            risk: false,
            code: Vec::new(),
            signals: Vec::new(),
            node_id: node.id.clone(),
        })
        .collect::<Vec<_>>();
    let (branches, handoffs) = build_flow_branches(&steps, &graph);
    assert_eq!(branches.len(), 1);
    assert_eq!(branches[0].kind, "other");
    assert!(!branches.iter().any(|branch| branch.kind == "agent"));
    assert!(handoffs.is_empty());
}

#[test]
fn weak_future_pair_is_marked_inferred() {
    let (_root, project) = project_with_sources(&[
        (
            "src/WeakController.java",
            r#"
package com.acme.weak;
@RestController
public class WeakController {
    private final WeakService service;
    public WeakController(WeakService service) { this.service = service; }
    @PostMapping("/weak")
    public Object weak() {
        service.waitForAnswer();
        service.finish();
        return null;
    }
}
"#,
        ),
        (
            "src/WeakService.java",
            r#"
package com.acme.weak;
@Service
public class WeakService {
    public Object waitForAnswer() {
        CompletableFuture<Object> future = new CompletableFuture<>();
        try { return future.get(); } catch (Exception ex) { return null; }
    }
    public void finish() {
        CompletableFuture<Object> future = new CompletableFuture<>();
        future.complete("ok");
    }
}
"#,
        ),
    ]);
    let entry = project
        .entries()
        .into_iter()
        .find(|entry| entry.path == "/weak")
        .unwrap();
    let chain = project.chain(&entry.id).unwrap();
    let mut graph = graph_from_chain(&chain);
    enrich_review_graph(&mut graph, &project, &chain);
    let edge = graph
        .edges
        .iter()
        .find(|edge| edge.kind == "SIGNAL" && edge.to.contains("async:wait"))
        .expect("weak wait edge");
    assert_eq!(edge.title, "可能异步唤醒");
    assert_eq!(edge.certainty, "inferred");
    assert!(!edge.evidence.contains("共享容器 pending"));
}

#[test]
fn marks_local_lock_and_redis_watchdog_from_source() {
    let (_root, project) = project_with_sources(&[(
        "src/TaskTimeoutWatchdogJob.java",
        r#"
package com.acme;
@Component
public class TaskTimeoutWatchdogJob {
    private final StringRedisTemplate redisTemplate;
    @Scheduled(fixedDelay = 1000)
    public synchronized void scan() {
        Boolean acquired = redisTemplate.opsForValue().setIfAbsent("geo:task:watchdog:lock", "1");
        if (Boolean.TRUE.equals(acquired)) {
            return;
        }
    }
}
"#,
    )]);
    let class = project.class("com.acme.TaskTimeoutWatchdogJob").unwrap();
    let method = class
        .methods
        .iter()
        .find(|method| method.name == "scan")
        .unwrap();
    let signals = detect_signals(&project, class, method);
    let labels = signals
        .iter()
        .map(|signal| signal.label.as_str())
        .collect::<Vec<_>>();
    assert!(labels.contains(&"锁"), "{labels:?}");
    assert!(labels.contains(&"Redis 看门狗"), "{labels:?}");
    assert!(labels.contains(&"Redis 锁"), "{labels:?}");
}

#[test]
fn graph_titles_cover_http_table_mq_consumer_and_redis() {
    let chain = ChainView {
        entry: ChainEntry {
            id: "entry".to_string(),
            http_method: "POST".to_string(),
            path: "/api/jiance".to_string(),
            controller: "JianceController".to_string(),
            controller_fqn: "com.acme.JianceController".to_string(),
            method: "create".to_string(),
            file: "src/JianceController.java".to_string(),
            line: 42,
            feature: "监测任务".to_string(),
            business_goal: "创建监测任务".to_string(),
            policy: Default::default(),
        },
        nodes: vec![
            ChainNode {
                id: "entry".to_string(),
                kind: "entry".to_string(),
                label: "POST /api/jiance".to_string(),
                detail: "JianceController#create".to_string(),
                file: "src/JianceController.java".to_string(),
                line: 42,
                confidence: 0.99,
                status: "resolved".to_string(),
            },
            ChainNode {
                id: "method".to_string(),
                kind: "method".to_string(),
                label: "JianceService#create".to_string(),
                detail: "JianceService#create".to_string(),
                file: "src/JianceService.java".to_string(),
                line: 18,
                confidence: 0.9,
                status: "resolved".to_string(),
            },
            ChainNode {
                id: "table".to_string(),
                kind: "table".to_string(),
                label: "brand_monitor_result".to_string(),
                detail: "insert".to_string(),
                file: "src/JianceMapper.java".to_string(),
                line: 9,
                confidence: 0.9,
                status: "resolved".to_string(),
            },
            ChainNode {
                id: "mq".to_string(),
                kind: "mq".to_string(),
                label: "发送监测结果".to_string(),
                detail: "topic: brand.monitor · 消息体: MonitorResult".to_string(),
                file: "src/JianceService.java".to_string(),
                line: 31,
                confidence: 0.9,
                status: "resolved".to_string(),
            },
            ChainNode {
                id: "consumer".to_string(),
                kind: "consumer".to_string(),
                label: "消费 BrandMonitorConsumer".to_string(),
                detail: "BrandMonitorConsumer#onMessage · topic: brand.monitor".to_string(),
                file: "src/BrandMonitorConsumer.java".to_string(),
                line: 12,
                confidence: 0.9,
                status: "resolved".to_string(),
            },
            ChainNode {
                id: "cache".to_string(),
                kind: "cache".to_string(),
                label: "Redis GET".to_string(),
                detail: "brand:monitor:1".to_string(),
                file: "src/JianceService.java".to_string(),
                line: 40,
                confidence: 0.9,
                status: "resolved".to_string(),
            },
        ],
        edges: vec![
            ChainEdge {
                from: "entry".to_string(),
                to: "method".to_string(),
                kind: "CALL".to_string(),
                evidence: "src/JianceController.java:45 · service.create".to_string(),
                confidence: 0.9,
            },
            ChainEdge {
                from: "method".to_string(),
                to: "table".to_string(),
                kind: "WRITES".to_string(),
                evidence: "src/JianceService.java:27 · mapper.insert".to_string(),
                confidence: 0.9,
            },
            ChainEdge {
                from: "method".to_string(),
                to: "mq".to_string(),
                kind: "PUBLISHES".to_string(),
                evidence: "src/JianceService.java:31 · mq.send".to_string(),
                confidence: 0.9,
            },
            ChainEdge {
                from: "method".to_string(),
                to: "cache".to_string(),
                kind: "CACHES".to_string(),
                evidence: "src/JianceService.java:40 · redis.get".to_string(),
                confidence: 0.9,
            },
        ],
        tables: vec!["brand_monitor_result".to_string()],
        side_effects: vec!["MQ brand.monitor".to_string()],
        unresolved: Vec::new(),
        jvm: BTreeMap::new(),
        jvm_classes: 0,
        method_info: BTreeMap::new(),
        story: crate::frontend::story::Story::default(),
    };
    let graph = graph_from_chain(&chain);
    let titles = graph
        .nodes
        .iter()
        .map(|node| node.title.as_str())
        .collect::<Vec<_>>();
    assert!(titles.contains(&"POST /api/jiance · 创建监测任务"));
    assert!(titles.contains(&"写入 MySQL · brand_monitor_result"));
    assert!(titles.contains(&"发送 MQ · topic: brand.monitor"));
    assert!(titles.contains(&"消费者 · BrandMonitorConsumer"));
    assert!(titles.contains(&"Redis GET · brand:monitor:1"));
    let mq = graph.nodes.iter().find(|node| node.kind == "mq").unwrap();
    assert_eq!(
        mq.artifacts.get("topic").map(String::as_str),
        Some("brand.monitor")
    );
    assert_eq!(
        mq.id,
        "mq:src/JianceService.java:发送监测结果:brand.monitor"
    );
    assert!(graph.edges.iter().any(|edge| edge.title == "发送消息"));
    assert!(graph.edges.iter().any(|edge| edge.title == "写入数据"));
}

#[test]
fn diff_counts_and_marks_changes() {
    let (patch, added, deleted, truncated) = diff_patch("a\nb\n", "a\nc\n");
    assert_eq!(added, 1);
    assert_eq!(deleted, 1);
    assert!(!truncated);
    assert!(patch.contains("+c"));
    assert!(patch.contains("-b"));
}

#[test]
fn rejects_escaping_paths() {
    assert!(!safe_relative("../secret"));
    assert!(!safe_relative("/etc/passwd"));
    assert!(!safe_relative("a/../../b"));
    assert!(safe_relative("src/main/java/A.java"));
}

#[test]
fn binary_detection_handles_utf8() {
    assert!(!is_binary(b"hello\n"));
    assert!(is_binary(b"a\0b"));
}

#[test]
fn policy_risk_flags_permit_all_write_entry() {
    let policy = crate::frontend::java::EntryPolicy {
        auth: "permit_all".to_string(),
        auth_evidence: vec!["@PermitAll".to_string()],
        ..Default::default()
    };
    let risk = policy_risk("entry-1", "/api/write", "POST", &policy, true)
        .expect("permit_all + write should produce a risk");
    assert_eq!(risk.level, "high");
    assert!(risk.detail.contains("POST /api/write"));
    assert!(
        policy_risk("entry-1", "/api/read", "GET", &policy, false).is_none(),
        "无写操作的 GET 不应制造写风险"
    );
}
