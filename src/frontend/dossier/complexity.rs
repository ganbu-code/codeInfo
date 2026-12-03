//! 改动方法的静态复杂度画像。
//!
//! 这不是运行时测量，也不声称能推断所有算法复杂度。这里只做可解释的
//! 结构计数：循环嵌套、对数型循环、分配点、集合写入、递归调用、IO/DB 调用
//! 和锁。所有结论都带 `status=inferred`、低置信标记和源码行证据；没有方法
//! 可分析时返回 unknown。

use crate::frontend::cfg;
use crate::frontend::reviews::review::{ReviewChangeSymbol, ReviewFile};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use tree_sitter::{Node, Parser};

use super::types::{
    AggregatePerformance, Complexity, DossierEvidence, MethodPerformance, PerformanceProfile,
    RuntimeMeasurement, StaticMetrics,
};

pub fn build(root: &Path, sha: Option<&str>, files: &[ReviewFile]) -> PerformanceProfile {
    let mut cache = BTreeMap::<String, Option<String>>::new();
    let mut methods = Vec::new();
    for file in files {
        for symbol in file
            .change_symbols
            .iter()
            .filter(|symbol| symbol.kind == "method" && symbol.change != "removed")
        {
            let source = cache
                .entry(file.path.clone())
                .or_insert_with(|| read_target_source(root, sha, &file.path));
            let Some(source) = source.as_deref() else {
                continue;
            };
            if let Some(profile) = profile_method(source, file, symbol) {
                methods.push(profile);
            }
        }
    }
    let aggregate = aggregate(&methods);
    PerformanceProfile {
        scope: if methods.is_empty() {
            "unavailable".to_string()
        } else {
            "changed_methods".to_string()
        },
        methods,
        aggregate,
        runtime: RuntimeMeasurement {
            status: "not_measured".to_string(),
            reason: "尚未启用隔离运行器；不提供估算的 CPU、峰值 RSS 或 GC 数字。".to_string(),
            metrics: Vec::new(),
        },
    }
}

fn read_target_source(root: &Path, sha: Option<&str>, path: &str) -> Option<String> {
    if let Some(sha) = sha {
        let spec = format!("{sha}:{path}");
        let output = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["show", &spec])
            .output()
            .ok()?;
        if output.status.success() {
            return Some(String::from_utf8_lossy(&output.stdout).to_string());
        }
    }
    std::fs::read_to_string(root.join(path)).ok()
}

fn profile_method(
    source: &str,
    file: &ReviewFile,
    symbol: &ReviewChangeSymbol,
) -> Option<MethodPerformance> {
    let lines = source.lines().collect::<Vec<_>>();
    if symbol.start_line == 0 || symbol.end_line < symbol.start_line {
        return None;
    }
    let start = symbol.start_line.saturating_sub(1).min(lines.len());
    let end = symbol.end_line.min(lines.len());
    if start >= end {
        return None;
    }
    let code = lines[start..end].join("\n");
    let method_name = symbol
        .name
        .rsplit_once('#')
        .map(|(_, method)| method)
        .unwrap_or(symbol.name.as_str());
    if !file.language.eq_ignore_ascii_case("java") {
        let reason = format!(
            "{} 暂未实现 AST 复杂度分析；只对 Java 方法给出推断",
            if file.language.is_empty() {
                "该语言"
            } else {
                &file.language
            }
        );
        return Some(MethodPerformance {
            name: symbol.name.clone(),
            file: file.path.clone(),
            change: symbol.change.clone(),
            start_line: symbol.start_line,
            end_line: symbol.end_line,
            time: Complexity::unknown(reason.clone()),
            space: Complexity::unknown(reason),
            metrics: StaticMetrics::default(),
            evidence: vec![DossierEvidence {
                kind: "source".to_string(),
                path: file.path.clone(),
                line: symbol.start_line,
                detail: "非 Java 方法，复杂度标记 unknown".to_string(),
            }],
        });
    }
    let analysis = analyze_source(&code, method_name, symbol.start_line);
    let (mut time, mut space) = (estimate_time(&analysis), estimate_space(&analysis));
    apply_cfg_cross_check(&analysis, &mut time, &mut space);
    let mut evidence = analysis.evidence.clone();
    for item in &mut evidence {
        if item.path.is_empty() {
            item.path = file.path.clone();
        }
    }
    evidence.push(DossierEvidence {
        kind: "source".to_string(),
        path: file.path.clone(),
        line: symbol.start_line,
        detail: format!(
            "{} · {}–{} 行",
            symbol.name, symbol.start_line, symbol.end_line
        ),
    });
    Some(MethodPerformance {
        name: symbol.name.clone(),
        file: file.path.clone(),
        change: symbol.change.clone(),
        start_line: symbol.start_line,
        end_line: symbol.end_line,
        time,
        space,
        metrics: analysis.metrics,
        evidence,
    })
}

#[derive(Debug, Clone)]
struct CfgSummary {
    nodes: usize,
    edges: usize,
    decisions: usize,
    loops: usize,
    cyclomatic: usize,
    truncated: bool,
    first_decision_line: usize,
    first_loop_line: usize,
}

#[derive(Debug, Default)]
struct Analysis {
    metrics: StaticMetrics,
    log_loops: usize,
    allocations_in_loop: usize,
    collection_writes_in_loop: usize,
    cfg: Option<CfgSummary>,
    evidence: Vec<DossierEvidence>,
}

fn analyze_source(code: &str, method_name: &str, base_line: usize) -> Analysis {
    if let Some(analysis) = analyze_java_ast(code, method_name, base_line) {
        return analysis;
    }
    let mut analysis = analyze_source_lines(code, method_name, base_line);
    analysis.evidence.push(DossierEvidence {
        kind: "source".to_string(),
        path: String::new(),
        line: base_line,
        detail: "Java AST 解析失败，已退回行级扫描；结论置信度降低".to_string(),
    });
    analysis
}

/// 用 tree-sitter Java AST 统计循环、分支、分配、调用和递归。
/// 行号以传入的 `base_line` 为基准，便于和 diff/源码定位对齐。
fn analyze_java_ast(code: &str, method_name: &str, base_line: usize) -> Option<Analysis> {
    let language: tree_sitter::Language = tree_sitter_java::LANGUAGE.into();
    let attempts = [
        format!("class __CodeInfoProbe {{\n{code}\n}}"),
        format!("class __CodeInfoProbe {{ void __probe() {{\n{code}\n}} }}"),
    ];
    for wrapped in attempts {
        let mut parser = Parser::new();
        if parser.set_language(&language).is_err() {
            return None;
        }
        let Some(tree) = parser.parse(&wrapped, None) else {
            continue;
        };
        let root = tree.root_node();
        let Some(method) = find_method_node(root) else {
            continue;
        };
        let code_start_row = method.start_position().row;
        let mut visitor = AstComplexity {
            source: &wrapped,
            base_line,
            code_start_row,
            method_name,
            analysis: Analysis::default(),
        };
        visitor.walk(method, 0);
        visitor.analysis.metrics.lines = code.lines().count();
        if let Some(cfg) = summarize_cfg(method, &wrapped, base_line, code_start_row, method_name) {
            visitor.analysis.metrics.cfg_nodes = cfg.nodes;
            visitor.analysis.metrics.cfg_edges = cfg.edges;
            visitor.analysis.metrics.cfg_decisions = cfg.decisions;
            visitor.analysis.metrics.cfg_loops = cfg.loops;
            visitor.analysis.metrics.cfg_cyclomatic = cfg.cyclomatic;
            visitor.analysis.evidence.push(DossierEvidence {
                kind: "cfg".to_string(),
                path: String::new(),
                line: cfg
                    .first_decision_line
                    .max(cfg.first_loop_line)
                    .max(base_line),
                detail: format!(
                    "CFG 交叉校验：{} 节点 / {} 边 / {} 决策 / {} 循环回边 / 圈复杂度 {}{}",
                    cfg.nodes,
                    cfg.edges,
                    cfg.decisions,
                    cfg.loops,
                    cfg.cyclomatic,
                    if cfg.truncated {
                        "（节点预算截断）"
                    } else {
                        ""
                    }
                ),
            });
            visitor.analysis.cfg = Some(cfg);
        }
        return Some(visitor.analysis);
    }
    None
}

fn find_method_node(node: Node) -> Option<Node> {
    if matches!(
        node.kind(),
        "method_declaration" | "constructor_declaration"
    ) {
        return Some(node);
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if let Some(found) = find_method_node(child) {
            return Some(found);
        }
    }
    None
}

fn summarize_cfg(
    method: Node,
    source: &str,
    base_line: usize,
    code_start_row: usize,
    method_name: &str,
) -> Option<CfgSummary> {
    let body = method.child_by_field_name("body")?;
    let graph = cfg::build(body, source, "", "__CodeInfoProbe", method_name, base_line);
    let adjust = |line: usize| base_line + line.saturating_sub(1).saturating_sub(code_start_row);
    let decisions = graph
        .nodes
        .iter()
        .filter(|node| node.kind == "decision" || node.kind == "switch")
        .count();
    let loops = graph
        .nodes
        .iter()
        .filter(|node| node.kind == "loop")
        .count();
    let first_decision_line = graph
        .nodes
        .iter()
        .find(|node| node.kind == "decision" || node.kind == "switch")
        .map(|node| adjust(node.line))
        .unwrap_or(base_line);
    let first_loop_line = graph
        .nodes
        .iter()
        .find(|node| node.kind == "loop")
        .map(|node| adjust(node.line))
        .unwrap_or(base_line);
    Some(CfgSummary {
        nodes: graph.nodes.len(),
        edges: graph.edges.len(),
        decisions,
        loops,
        cyclomatic: 1 + decisions + loops,
        truncated: graph.truncated,
        first_decision_line,
        first_loop_line,
    })
}

fn apply_cfg_cross_check(analysis: &Analysis, time: &mut Complexity, space: &mut Complexity) {
    let Some(cfg) = &analysis.cfg else {
        time.basis.push(
            "未生成 CFG（Java AST 未解析出方法体或解析失败），结论只来自 AST/行级结构".to_string(),
        );
        space
            .basis
            .push("未生成 CFG，空间结论只来自 AST/行级结构".to_string());
        return;
    };
    let summary = format!(
        "CFG 交叉校验：{} 个决策节点、{} 个循环回边、圈复杂度 {}",
        cfg.decisions, cfg.loops, cfg.cyclomatic
    );
    time.basis.push(summary.clone());
    space.basis.push(summary);
    if cfg.loops != analysis.metrics.loops {
        let mismatch = format!(
            "CFG 循环数 {} 与 AST 循环数 {} 不一致，已降低置信度",
            cfg.loops, analysis.metrics.loops
        );
        time.basis.push(mismatch.clone());
        space.basis.push(mismatch);
        time.confidence = "low".to_string();
        space.confidence = "low".to_string();
    }
    if cfg.truncated {
        time.basis
            .push("CFG 节点预算截断，复杂度是下界".to_string());
        space
            .basis
            .push("CFG 节点预算截断，空间结论是下界".to_string());
    }
}

struct AstComplexity<'a> {
    source: &'a str,
    base_line: usize,
    code_start_row: usize,
    method_name: &'a str,
    analysis: Analysis,
}

impl AstComplexity<'_> {
    fn line(&self, node: Node) -> usize {
        self.base_line
            + node
                .start_position()
                .row
                .saturating_sub(self.code_start_row)
    }

    fn text(&self, node: Node) -> String {
        node.utf8_text(self.source.as_bytes())
            .unwrap_or_default()
            .to_string()
    }

    fn walk(&mut self, node: Node, loop_depth: usize) {
        let kind = node.kind();
        let mut child_loop_depth = loop_depth;
        match kind {
            "for_statement" | "enhanced_for_statement" | "while_statement" | "do_statement" => {
                self.analysis.metrics.loops += 1;
                let depth = loop_depth + 1;
                self.analysis.metrics.max_loop_depth =
                    self.analysis.metrics.max_loop_depth.max(depth);
                let text = self.text(node);
                let compact = text.replace([' ', '\n', '\t'], "");
                let log_loop = compact.contains("*=2")
                    || compact.contains("/=2")
                    || compact.contains("<<=1")
                    || compact.contains(">>=1");
                if log_loop {
                    self.analysis.log_loops += 1;
                }
                self.analysis.evidence.push(DossierEvidence {
                    kind: "source".to_string(),
                    path: String::new(),
                    line: self.line(node),
                    detail: format!(
                        "AST 循环节点 {}；嵌套深度 {}；{}",
                        if kind == "enhanced_for_statement" {
                            "enhanced-for"
                        } else {
                            kind
                        },
                        depth,
                        if log_loop {
                            "对数型步进"
                        } else {
                            "线性/未知步进"
                        }
                    ),
                });
                child_loop_depth = depth;
            }
            "if_statement" | "switch_expression" | "catch_clause" | "ternary_expression" => {
                self.analysis.metrics.branches += 1;
            }
            "object_creation_expression" => {
                self.analysis.metrics.allocation_sites += 1;
                if loop_depth > 0 {
                    self.analysis.allocations_in_loop += 1;
                    self.analysis.metrics.allocations_in_loop += 1;
                }
                self.analysis.evidence.push(DossierEvidence {
                    kind: "source".to_string(),
                    path: String::new(),
                    line: self.line(node),
                    detail: if loop_depth > 0 {
                        "AST 分配点在循环内".to_string()
                    } else {
                        "AST 分配点".to_string()
                    },
                });
            }
            "method_invocation" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|name| self.text(name))
                    .unwrap_or_default();
                let text = self.text(node);
                let lower = text.to_ascii_lowercase();
                if name == self.method_name {
                    self.analysis.metrics.recursive_calls += 1;
                    self.analysis.evidence.push(DossierEvidence {
                        kind: "source".to_string(),
                        path: String::new(),
                        line: self.line(node),
                        detail: format!("AST 自调用 {name}（递归）"),
                    });
                }
                if matches!(
                    name.as_str(),
                    "add" | "put" | "append" | "addAll" | "push" | "set"
                ) {
                    self.analysis.metrics.collection_writes += 1;
                    if loop_depth > 0 {
                        self.analysis.collection_writes_in_loop += 1;
                    }
                }
                if matches!(name.as_str(), "collect" | "toList" | "StringBuilder") {
                    self.analysis.metrics.allocation_sites += 1;
                    if loop_depth > 0 {
                        self.analysis.allocations_in_loop += 1;
                        self.analysis.metrics.allocations_in_loop += 1;
                    }
                }
                if is_db_call(&lower) {
                    self.analysis.metrics.db_calls += 1;
                    self.analysis.evidence.push(DossierEvidence {
                        kind: "source".to_string(),
                        path: String::new(),
                        line: self.line(node),
                        detail: format!("AST 调用 {} · DB/仓储候选", name),
                    });
                }
                if is_io_call(&lower) {
                    self.analysis.metrics.io_calls += 1;
                    self.analysis.evidence.push(DossierEvidence {
                        kind: "source".to_string(),
                        path: String::new(),
                        line: self.line(node),
                        detail: format!("AST 调用 {} · IO/外部调用候选", name),
                    });
                }
                if matches!(name.as_str(), "lock" | "tryLock") {
                    self.analysis.metrics.locks += 1;
                }
            }
            "synchronized_statement" => {
                self.analysis.metrics.locks += 1;
            }
            _ => {}
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            self.walk(child, child_loop_depth);
        }
    }
}

fn analyze_source_lines(code: &str, method_name: &str, base_line: usize) -> Analysis {
    let mut analysis = Analysis::default();
    let mut brace_depth = 0usize;
    let mut active_loops = Vec::<usize>::new();
    let mut loop_lines = Vec::new();
    let mut allocation_lines = Vec::new();
    let mut db_lines = Vec::new();
    let mut io_lines = Vec::new();

    for (offset, raw) in code.lines().enumerate() {
        let line_no = base_line + offset;
        let line = strip_comment(raw);
        let lower = line.to_ascii_lowercase();
        let is_loop = line.contains("for (")
            || line.contains("for(")
            || line.contains("while (")
            || line.contains("while(")
            || line.contains("do {");
        if is_loop {
            analysis.metrics.loops += 1;
            loop_lines.push(line_no);
            let nesting = active_loops.len() + 1;
            analysis.metrics.max_loop_depth = analysis.metrics.max_loop_depth.max(nesting);
            if is_log_loop(&line) {
                analysis.log_loops += 1;
            }
            if line.contains('{') {
                active_loops.push(brace_depth);
            }
        }

        if line.contains("if (")
            || line.contains("if(")
            || line.contains("case ")
            || line.contains("catch (")
        {
            analysis.metrics.branches += 1;
        }
        if line.contains("new ")
            || line.contains(".collect(")
            || line.contains(".toList(")
            || line.contains("StringBuilder")
        {
            analysis.metrics.allocation_sites += 1;
            allocation_lines.push(line_no);
            if !active_loops.is_empty() {
                analysis.allocations_in_loop += 1;
            }
        }
        if line.contains(".add(")
            || line.contains(".put(")
            || line.contains(".append(")
            || line.contains(".addAll(")
        {
            analysis.metrics.collection_writes += 1;
            if !active_loops.is_empty() {
                analysis.collection_writes_in_loop += 1;
            }
        }
        if is_db_call(&lower) {
            analysis.metrics.db_calls += 1;
            db_lines.push(line_no);
        }
        if is_io_call(&lower) {
            analysis.metrics.io_calls += 1;
            io_lines.push(line_no);
        }
        if lower.contains("synchronized")
            || lower.contains(".lock(")
            || lower.contains("@transactional")
        {
            analysis.metrics.locks += 1;
        }

        let opens = line.matches('{').count();
        let closes = line.matches('}').count();
        brace_depth = brace_depth.saturating_add(opens).saturating_sub(closes);
        while active_loops.last().is_some_and(|base| brace_depth <= *base) {
            active_loops.pop();
        }
    }

    let self_calls = code.matches(&format!("{method_name}(")).count();
    analysis.metrics.recursive_calls = self_calls.saturating_sub(1);
    analysis.metrics.lines = code.lines().count();
    analysis.metrics.allocations_in_loop = analysis.allocations_in_loop;

    if analysis.metrics.max_loop_depth > 0 {
        analysis.evidence.push(DossierEvidence {
            kind: "source".to_string(),
            path: String::new(),
            line: loop_lines.first().copied().unwrap_or(base_line),
            detail: format!(
                "静态检测到 {} 个循环，最大嵌套 {} 层",
                analysis.metrics.loops, analysis.metrics.max_loop_depth
            ),
        });
    }
    if let Some(line) = allocation_lines.first() {
        analysis.evidence.push(DossierEvidence {
            kind: "source".to_string(),
            path: String::new(),
            line: *line,
            detail: format!("检测到 {} 个分配点", analysis.metrics.allocation_sites),
        });
    }
    if let Some(line) = db_lines.first() {
        analysis.evidence.push(DossierEvidence {
            kind: "source".to_string(),
            path: String::new(),
            line: *line,
            detail: format!("检测到 {} 个 DB 调用点", analysis.metrics.db_calls),
        });
    }
    if let Some(line) = io_lines.first() {
        analysis.evidence.push(DossierEvidence {
            kind: "source".to_string(),
            path: String::new(),
            line: *line,
            detail: format!("检测到 {} 个 IO/外部调用点", analysis.metrics.io_calls),
        });
    }
    if analysis.metrics.recursive_calls > 0 {
        analysis.evidence.push(DossierEvidence {
            kind: "source".to_string(),
            path: String::new(),
            line: base_line,
            detail: format!(
                "检测到 {} 个自调用（递归）",
                analysis.metrics.recursive_calls
            ),
        });
    }
    analysis
}

fn estimate_time(analysis: &Analysis) -> Complexity {
    let metrics = &analysis.metrics;
    if metrics.recursive_calls > 0 {
        let (class, rank) = if metrics.recursive_calls >= 2 {
            ("O(2^n)", 7)
        } else {
            ("O(n)", 3)
        };
        return Complexity {
            class: class.to_string(),
            status: "inferred".to_string(),
            confidence: "low".to_string(),
            basis: vec![format!(
                "递归调用 {} 次；指数/线性上界需要人工确认",
                metrics.recursive_calls
            )],
            rank,
        };
    }
    if metrics.max_loop_depth == 0 {
        return Complexity {
            class: "O(1)".to_string(),
            status: "inferred".to_string(),
            confidence: "medium".to_string(),
            basis: vec!["方法体内未检测到循环或递归".to_string()],
            rank: 1,
        };
    }
    let log_loops = analysis.log_loops.min(metrics.max_loop_depth);
    let linear = metrics.max_loop_depth.saturating_sub(log_loops);
    let (class, rank) = if linear == 0 {
        ("O(log n)", 2)
    } else if linear == 1 && log_loops > 0 {
        ("O(n log n)", 4)
    } else if linear == 1 {
        ("O(n)", 3)
    } else if linear == 2 {
        ("O(n²)", 5)
    } else if linear == 3 {
        ("O(n³)", 6)
    } else {
        ("O(n^k)", 6)
    };
    let mut basis = vec![format!(
        "最大循环嵌套 {} 层，其中对数型循环 {} 个",
        metrics.max_loop_depth, log_loops
    )];
    if log_loops > 0 {
        basis.push("检测到 i *= 2 / i /= 2 / i <<= 1 等对数型步进".to_string());
    }
    Complexity {
        class: class.to_string(),
        status: "inferred".to_string(),
        confidence: "low".to_string(),
        basis,
        rank,
    }
}

fn estimate_space(analysis: &Analysis) -> Complexity {
    let metrics = &analysis.metrics;
    if metrics.recursive_calls > 0 {
        return Complexity {
            class: "O(n)".to_string(),
            status: "inferred".to_string(),
            confidence: "low".to_string(),
            basis: vec!["递归调用需要栈空间；深度未运行测量".to_string()],
            rank: 3,
        };
    }
    if analysis.allocations_in_loop > 0 && metrics.max_loop_depth >= 2 {
        return Complexity {
            class: "O(n²)".to_string(),
            status: "inferred".to_string(),
            confidence: "low".to_string(),
            basis: vec!["嵌套循环内检测到分配点".to_string()],
            rank: 5,
        };
    }
    if analysis.allocations_in_loop > 0 || analysis.collection_writes_in_loop > 0 {
        return Complexity {
            class: "O(n)".to_string(),
            status: "inferred".to_string(),
            confidence: "low".to_string(),
            basis: vec!["循环内检测到分配或集合增长".to_string()],
            rank: 3,
        };
    }
    Complexity {
        class: "O(1)".to_string(),
        status: "inferred".to_string(),
        confidence: "low".to_string(),
        basis: vec!["未检测到循环内分配或递归；容器输入规模未计入".to_string()],
        rank: 1,
    }
}

fn aggregate(methods: &[MethodPerformance]) -> AggregatePerformance {
    if methods.is_empty() {
        return AggregatePerformance {
            time_complexity: "unknown".to_string(),
            space_complexity: "unknown".to_string(),
            confidence: "low".to_string(),
            changed_methods: 0,
            ..AggregatePerformance::default()
        };
    }
    let time = methods
        .iter()
        .map(|method| &method.time)
        .max_by_key(|complexity| complexity.rank)
        .expect("methods is not empty");
    let space = methods
        .iter()
        .map(|method| &method.space)
        .max_by_key(|complexity| complexity.rank)
        .expect("methods is not empty");
    let metrics = methods
        .iter()
        .fold(StaticMetrics::default(), |mut total, method| {
            total.lines += method.metrics.lines;
            total.loops += method.metrics.loops;
            total.max_loop_depth = total.max_loop_depth.max(method.metrics.max_loop_depth);
            total.branches += method.metrics.branches;
            total.allocation_sites += method.metrics.allocation_sites;
            total.allocations_in_loop += method.metrics.allocations_in_loop;
            total.collection_writes += method.metrics.collection_writes;
            total.io_calls += method.metrics.io_calls;
            total.db_calls += method.metrics.db_calls;
            total.locks += method.metrics.locks;
            total.recursive_calls += method.metrics.recursive_calls;
            total.cfg_nodes += method.metrics.cfg_nodes;
            total.cfg_edges += method.metrics.cfg_edges;
            total.cfg_decisions += method.metrics.cfg_decisions;
            total.cfg_loops += method.metrics.cfg_loops;
            total.cfg_cyclomatic = total.cfg_cyclomatic.max(method.metrics.cfg_cyclomatic);
            total
        });
    AggregatePerformance {
        time_complexity: time.class.clone(),
        space_complexity: space.class.clone(),
        confidence: if methods
            .iter()
            .any(|method| method.time.confidence == "low" || method.space.confidence == "low")
        {
            "low".to_string()
        } else {
            "medium".to_string()
        },
        changed_methods: methods.len(),
        lines: metrics.lines,
        loops: metrics.loops,
        max_loop_depth: metrics.max_loop_depth,
        allocations: metrics.allocation_sites,
        allocations_in_loop: metrics.allocations_in_loop,
        collection_writes: metrics.collection_writes,
        io_calls: metrics.io_calls,
        db_calls: metrics.db_calls,
        locks: metrics.locks,
        recursive_calls: metrics.recursive_calls,
        cfg_nodes: metrics.cfg_nodes,
        cfg_edges: metrics.cfg_edges,
        cfg_decisions: metrics.cfg_decisions,
        cfg_loops: metrics.cfg_loops,
        cfg_cyclomatic: metrics.cfg_cyclomatic,
    }
}

fn is_log_loop(line: &str) -> bool {
    let compact = line.replace(' ', "");
    compact.contains("*=2")
        || compact.contains("/=2")
        || compact.contains("<<=1")
        || compact.contains(">>=1")
        || compact.contains("i*=2")
}

fn is_db_call(lower: &str) -> bool {
    lower.contains("selectlist")
        || lower.contains("selectone")
        || lower.contains("selectbyid")
        || lower.contains("mapper.")
        || lower.contains("repository.")
        || lower.contains("jdbc")
        || lower.contains("sqlsession")
        || lower.contains(".insert(")
        || lower.contains(".update(")
        || lower.contains(".delete(")
}

fn is_io_call(lower: &str) -> bool {
    lower.contains("files.")
        || lower.contains("inputstream")
        || lower.contains("outputstream")
        || lower.contains("resttemplate")
        || lower.contains("webclient")
        || lower.contains("feign")
        || lower.contains("redis")
        || lower.contains("kafka")
}

fn strip_comment(line: &str) -> String {
    line.split("//").next().unwrap_or(line).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_loop_and_allocation_is_quadratic_space() {
        let code = r#"
for (int i = 0; i < n; i++) {
    for (int j = 0; j < n; j++) {
        list.add(new Item());
    }
}
"#;
        let analysis = analyze_source(code, "build", 10);
        let time = estimate_time(&analysis);
        let space = estimate_space(&analysis);
        assert_eq!(time.class, "O(n²)");
        assert_eq!(space.class, "O(n²)");
        assert_eq!(analysis.metrics.max_loop_depth, 2);
    }

    #[test]
    fn logarithmic_loop_is_detected() {
        let code = r#"
for (int i = 1; i < n; i *= 2) {
    total += i;
}
"#;
        let analysis = analyze_source(code, "sum", 1);
        assert_eq!(estimate_time(&analysis).class, "O(log n)");
    }

    #[test]
    fn recursion_is_marked_low_confidence() {
        let code = r#"
int walk(int n) {
    return walk(n - 1);
}
"#;
        let analysis = analyze_source(code, "walk", 1);
        let time = estimate_time(&analysis);
        assert_eq!(time.class, "O(n)");
        assert_eq!(time.confidence, "low");
    }

    #[test]
    fn ast_handles_loop_header_split_across_lines() {
        let code = r#"
void walk(int[] rows) {
    for (
        int i = 0;
        i < rows.length;
        i++
    ) {
        total += rows[i];
    }
}
"#;
        let analysis = analyze_source(code, "walk", 1);
        assert_eq!(analysis.metrics.loops, 1, "{:?}", analysis.evidence);
        assert!(
            analysis
                .evidence
                .iter()
                .any(|item| item.detail.contains("AST 循环节点"))
        );
    }

    #[test]
    fn ast_counts_branches_and_nested_loops() {
        let code = r#"
void walk(int n) {
    for (int i = 0; i < n; i++) {
        if (i > 0) {
            for (int j = 0; j < n; j++) {
                list.add(new Item());
            }
        }
    }
}
"#;
        let analysis = analyze_source(code, "walk", 1);
        assert_eq!(analysis.metrics.max_loop_depth, 2);
        assert!(analysis.metrics.branches >= 1);
        assert_eq!(analysis.metrics.allocations_in_loop, 1);
        let cfg = analysis.cfg.as_ref().expect("CFG should be built");
        assert_eq!(cfg.loops, 2);
        assert_eq!(cfg.decisions, 1);
        assert!(cfg.nodes > 2 && cfg.edges > 2);
        assert!(cfg.cyclomatic >= 4);
    }

    #[test]
    fn cfg_cross_check_is_part_of_complexity_basis() {
        let code = r#"
void walk(int n) {
    for (int i = 0; i < n; i++) {
        if (i > 0) {
            total++;
        }
    }
}
"#;
        let analysis = analyze_source(code, "walk", 1);
        let (mut time, mut space) = (estimate_time(&analysis), estimate_space(&analysis));
        apply_cfg_cross_check(&analysis, &mut time, &mut space);
        assert!(time.basis.iter().any(|item| item.contains("CFG 交叉校验")));
        assert!(space.basis.iter().any(|item| item.contains("CFG 交叉校验")));
    }
}
