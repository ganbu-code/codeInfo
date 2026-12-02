//! 方法级控制流图（CFG）。
//!
//! 和调用关系图不同：这里描述一个方法内部“先做什么、条件真假走哪边、循环怎么回边”。
//! 图形语义固定：菱形 = 判断/循环条件，矩形 = 处理，圆角 = 开始/结束，回边 = 循环。

use serde::Serialize;
use std::collections::BTreeMap;
use tree_sitter::Node;

const MAX_NODES: usize = 120;

#[derive(Clone, Debug, Default, Serialize)]
pub struct CfgGraph {
    pub class: String,
    pub method: String,
    pub file: String,
    pub start_line: usize,
    pub nodes: Vec<CfgNode>,
    pub edges: Vec<CfgEdge>,
    /// 是否因为节点预算或递归保护而没有完全展开。
    #[serde(default)]
    pub truncated: bool,
    #[serde(default)]
    pub max_depth: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct CfgNode {
    pub id: String,
    /// start/end/decision/loop/process/call/return/throw/switch/join/break/continue
    pub kind: String,
    pub label: String,
    pub detail: String,
    pub line: usize,
    /// 节点源码文件；跨方法展开后每个节点可能属于不同文件。
    #[serde(default)]
    pub file: String,
    /// 节点所属方法，格式 `class#method`。
    #[serde(default)]
    pub owner: String,
    /// 跨方法展开深度；0 是入口方法。
    #[serde(default)]
    pub depth: usize,
    /// 节点里出现的调用；跨方法展开按它解析 callee。
    #[serde(default)]
    pub calls: Vec<CfgCall>,
    /// 业务动作。由 AST 条件/调用规则生成，技术细节仍保留在 detail。
    #[serde(default)]
    pub business: String,
    /// confirmed / inferred / unresolved。
    #[serde(default)]
    pub certainty: String,
    /// 表名、topic、缓存键、被调目标等可确认的中间件信息。
    #[serde(default)]
    pub artifacts: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct CfgCall {
    pub receiver: Option<String>,
    pub method: String,
    pub line: usize,
    pub args: usize,
    /// 实参源码文本，用于识别表名/topic/缓存键；不执行、不猜测。
    #[serde(default)]
    pub arg_values: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct CfgEdge {
    pub from: String,
    pub to: String,
    pub label: String,
    /// next/true/false/loop/case/exception
    pub kind: String,
}

pub fn build(
    body: Node,
    source: &str,
    file: &str,
    class: &str,
    method: &str,
    start_line: usize,
) -> CfgGraph {
    let mut builder = Builder {
        source,
        nodes: Vec::new(),
        edges: Vec::new(),
        next_id: 1,
        loops: Vec::new(),
        break_targets: Vec::new(),
        end: String::new(),
        exception_end: String::new(),
    };
    let start = builder.add("start", format!("开始 {method}"), String::new(), start_line);
    let end = builder.add(
        "end",
        "结束".to_string(),
        String::new(),
        body.end_position().row + 1,
    );
    let exception_end = builder.add(
        "throw_end",
        "异常结束".to_string(),
        String::new(),
        body.end_position().row + 1,
    );
    builder.end = end.clone();
    builder.exception_end = exception_end;
    let (entry, exits) = builder.statement(body);
    if let Some(entry) = entry {
        builder.edge(start.clone(), entry, String::new(), "next");
    }
    for exit in exits {
        builder.edge(exit, end.clone(), String::new(), "next");
    }
    let owner = format!("{class}#{method}");
    for node in &mut builder.nodes {
        node.owner = owner.clone();
        node.depth = 0;
        node.file = file.to_string();
    }
    CfgGraph {
        class: class.to_string(),
        method: method.to_string(),
        file: file.to_string(),
        start_line,
        nodes: builder.nodes,
        edges: builder.edges,
        truncated: false,
        max_depth: 0,
    }
}

fn branch_reaches(part: &Option<(Option<String>, Vec<String>)>) -> bool {
    match part {
        None => true,
        // 空块/只有注释：条件分支直接落到汇合。
        Some((None, _)) => true,
        // 有入口但没有出口，说明是 return/throw 等终止路径。
        Some((Some(_), exits)) => !exits.is_empty(),
    }
}

struct LoopContext {
    continue_to: String,
}

struct Builder<'a> {
    source: &'a str,
    nodes: Vec<CfgNode>,
    edges: Vec<CfgEdge>,
    next_id: usize,
    loops: Vec<LoopContext>,
    /// switch 的 break 目标；与循环分开，避免 switch 内 break 误连回循环。
    break_targets: Vec<String>,
    end: String,
    exception_end: String,
}

impl<'a> Builder<'a> {
    fn add(&mut self, kind: &str, label: String, detail: String, line: usize) -> String {
        let id = format!("cfg{}", self.next_id);
        self.next_id += 1;
        if self.nodes.len() < MAX_NODES {
            self.nodes.push(CfgNode {
                id: id.clone(),
                kind: kind.to_string(),
                label,
                detail,
                line,
                file: String::new(),
                owner: String::new(),
                depth: 0,
                calls: Vec::new(),
                business: String::new(),
                certainty: "confirmed".to_string(),
                artifacts: BTreeMap::new(),
            });
        }
        id
    }

    fn add_with_calls(
        &mut self,
        kind: &str,
        label: String,
        detail: String,
        line: usize,
        calls: Vec<CfgCall>,
    ) -> String {
        let id = self.add(kind, label, detail, line);
        if let Some(node) = self.nodes.last_mut() {
            if node.id == id {
                node.calls = calls;
            }
        }
        id
    }

    fn edge(&mut self, from: String, to: String, label: String, kind: &str) {
        if self.nodes.len() >= MAX_NODES {
            return;
        }
        if from == to
            || self.edges.iter().any(|edge| {
                edge.from == from && edge.to == to && edge.kind == kind && edge.label == label
            })
        {
            return;
        }
        self.edges.push(CfgEdge {
            from,
            to,
            label,
            kind: kind.to_string(),
        });
    }

    fn statement(&mut self, node: Node) -> (Option<String>, Vec<String>) {
        match node.kind() {
            "block" | "constructor_body" | "switch_block" => self.sequence(node),
            "if_statement" => self.if_statement(node),
            "while_statement" | "do_statement" | "for_statement" | "enhanced_for_statement" => {
                self.loop_statement(node)
            }
            "switch_expression" | "switch_statement" => self.switch_statement(node),
            "return_statement" => {
                let label = format!("return {}", self.text(node, 72));
                let id = self.add_with_calls(
                    "return",
                    label,
                    self.full_text(node),
                    self.line(node),
                    self.calls(node),
                );
                // return 是正常出口，显式连到结束节点；不把 return 当成可继续
                // 向下走的普通语句，避免分支汇合吞掉提前返回。
                self.edge(id.clone(), self.end.clone(), "返回".to_string(), "next");
                (Some(id), Vec::new())
            }
            "throw_statement" => {
                let label = format!("throw {}", self.text(node, 72));
                let id = self.add_with_calls(
                    "throw",
                    label,
                    self.full_text(node),
                    self.line(node),
                    self.calls(node),
                );
                self.edge(
                    id.clone(),
                    self.exception_end.clone(),
                    "异常".to_string(),
                    "exception",
                );
                (Some(id), Vec::new())
            }
            "break_statement" => {
                let id = self.add(
                    "break",
                    "break".to_string(),
                    self.full_text(node),
                    self.line(node),
                );
                if let Some(target) = self.break_targets.last() {
                    self.edge(id.clone(), target.clone(), String::new(), "next");
                }
                (Some(id), Vec::new())
            }
            "continue_statement" => {
                let id = self.add(
                    "continue",
                    "continue".to_string(),
                    self.full_text(node),
                    self.line(node),
                );
                if let Some(context) = self.loops.last() {
                    let target = context.continue_to.clone();
                    self.edge(id.clone(), target, String::new(), "loop");
                }
                (Some(id), Vec::new())
            }
            "try_statement" => self.try_statement(node),
            "synchronized_statement" | "labeled_statement" => {
                let body = self.child(node, "body");
                if let Some(body) = body {
                    self.statement(body)
                } else {
                    let id = self.add(
                        "process",
                        self.text(node, 78),
                        self.full_text(node),
                        self.line(node),
                    );
                    (Some(id.clone()), vec![id])
                }
            }
            "expression_statement" | "local_variable_declaration" | "assert_statement" => {
                let calls = self.calls(node);
                let (kind, label) = if let Some(call) = calls.first() {
                    (
                        "call",
                        format!(
                            "调用 {}.{}",
                            call.receiver.as_deref().unwrap_or(""),
                            call.method
                        )
                        .replace(" .", " "),
                    )
                } else {
                    ("process", self.text(node, 82))
                };
                let id =
                    self.add_with_calls(kind, label, self.full_text(node), self.line(node), calls);
                (Some(id.clone()), vec![id])
            }
            "empty_statement" | "line_comment" | "block_comment" => (None, Vec::new()),
            _ => {
                let id = self.add(
                    "process",
                    self.text(node, 82),
                    self.full_text(node),
                    self.line(node),
                );
                (Some(id.clone()), vec![id])
            }
        }
    }

    fn sequence(&mut self, block: Node) -> (Option<String>, Vec<String>) {
        let mut first = None;
        let mut pending: Vec<String> = Vec::new();
        let mut cursor = block.walk();
        for child in block.named_children(&mut cursor) {
            if matches!(child.kind(), "line_comment" | "block_comment") {
                continue;
            }
            let (entry, exits) = self.statement(child);
            let Some(entry) = entry else {
                continue;
            };
            if first.is_none() {
                first = Some(entry.clone());
            }
            for exit in pending.drain(..) {
                self.edge(exit, entry.clone(), String::new(), "next");
            }
            pending = exits;
        }
        (first, pending)
    }

    fn if_statement(&mut self, node: Node) -> (Option<String>, Vec<String>) {
        let condition = self
            .field_text(node, "condition")
            .unwrap_or_else(|| "条件".to_string());
        let calls = self
            .field(node, "condition")
            .map(|child| self.calls(child))
            .unwrap_or_default();
        let decision = self.add_with_calls(
            "decision",
            format!("if ({})", trim_condition(&condition)),
            format!("if ({})", trim_condition(&condition)),
            self.line(node),
            calls,
        );
        let then_node = self.child(node, "consequence");
        let then_part = then_node.map(|child| self.statement(child));
        let else_node = self.child(node, "alternative");
        let else_part = else_node.map(|child| self.statement(child));
        // 只有确实还能继续执行的路径才需要汇合；两个分支都 return/throw 时，
        // 后面没有可达代码，不能伪造一个汇合节点。
        let then_reaches = branch_reaches(&then_part);
        let else_reaches = branch_reaches(&else_part);
        if !then_reaches && !else_reaches {
            return (Some(decision), Vec::new());
        }
        let join = self.add(
            "join",
            "汇合".to_string(),
            String::new(),
            node.end_position().row + 1,
        );
        // 即使分支以 return/throw 结束，也必须画出“判断 → 该分支第一条语句”
        // 的条件边；只是不再把终止分支接到汇合点。否则菱形会缺一条出边，
        // 看起来像条件只有单分支。
        if let Some((entry, exits)) = then_part {
            if let Some(entry) = entry {
                self.edge(decision.clone(), entry, "是".to_string(), "true");
            } else if then_reaches {
                self.edge(decision.clone(), join.clone(), "是".to_string(), "true");
            }
            if then_reaches {
                for exit in exits {
                    self.edge(exit, join.clone(), String::new(), "next");
                }
            }
        } else if then_reaches {
            self.edge(decision.clone(), join.clone(), "是".to_string(), "true");
        }
        if let Some((entry, exits)) = else_part {
            if let Some(entry) = entry {
                self.edge(decision.clone(), entry, "否".to_string(), "false");
            } else if else_reaches {
                self.edge(decision.clone(), join.clone(), "否".to_string(), "false");
            }
            if else_reaches {
                for exit in exits {
                    self.edge(exit, join.clone(), String::new(), "next");
                }
            }
        } else if else_reaches {
            self.edge(decision.clone(), join.clone(), "否".to_string(), "false");
        }
        (Some(decision), vec![join])
    }

    fn loop_statement(&mut self, node: Node) -> (Option<String>, Vec<String>) {
        let is_do = node.kind() == "do_statement";
        let header = self.loop_header(node);
        let condition = self
            .field_text(node, "condition")
            .unwrap_or_else(|| header.clone());
        let calls = self
            .field(node, "condition")
            .map(|child| self.calls(child))
            .unwrap_or_default();
        if is_do {
            let join = self.add(
                "join",
                "循环结束".to_string(),
                String::new(),
                node.end_position().row + 1,
            );
            let decision = self.add_with_calls(
                "loop",
                format!("do-while ({})", trim_condition(&condition)),
                format!("do-while ({})", trim_condition(&condition)),
                self.line(node),
                calls,
            );
            let body = self.child(node, "body");
            // continue 在 do-while 中跳到条件判断，而不是直接退出循环。
            self.loops.push(LoopContext {
                continue_to: decision.clone(),
            });
            self.break_targets.push(join.clone());
            let body_part = body.map(|body| self.statement(body));
            self.break_targets.pop();
            self.loops.pop();
            let body_entry = body_part.as_ref().and_then(|(entry, _)| entry.clone());
            let body_exits = body_part
                .as_ref()
                .map(|(_, exits)| exits.clone())
                .unwrap_or_default();
            // do-while 先执行循环体，再判断条件；只有循环体确实能继续时
            // 才把回边接到条件判断。
            if body_exits.is_empty() {
                return (body_entry, Vec::new());
            }
            for exit in &body_exits {
                self.edge(exit.clone(), decision.clone(), String::new(), "next");
            }
            if let Some(entry) = &body_entry {
                self.edge(
                    decision.clone(),
                    entry.clone(),
                    "循环体".to_string(),
                    "loop",
                );
            }
            self.edge(decision.clone(), join.clone(), "退出".to_string(), "false");
            return (body_entry.or(Some(decision)), vec![join]);
        }
        let decision = self.add_with_calls(
            "loop",
            format!(
                "{} ({})",
                if is_do { "do-while" } else { "循环" },
                trim_condition(&condition)
            ),
            format!(
                "{} ({})",
                if is_do { "do-while" } else { "循环" },
                trim_condition(&condition)
            ),
            self.line(node),
            calls,
        );
        let join = self.add(
            "join",
            "循环结束".to_string(),
            String::new(),
            node.end_position().row + 1,
        );
        let body = self.child(node, "body");
        self.loops.push(LoopContext {
            continue_to: decision.clone(),
        });
        self.break_targets.push(join.clone());
        let body_part = body.map(|body| self.statement(body));
        self.break_targets.pop();
        self.loops.pop();
        if let Some((entry, exits)) = body_part {
            if let Some(entry) = entry {
                self.edge(decision.clone(), entry, "循环体".to_string(), "true");
            }
            for exit in exits {
                self.edge(exit, decision.clone(), String::new(), "loop");
            }
        }
        self.edge(decision.clone(), join.clone(), "退出".to_string(), "false");
        (Some(decision), vec![join])
    }

    fn switch_statement(&mut self, node: Node) -> (Option<String>, Vec<String>) {
        let condition = self
            .field_text(node, "condition")
            .unwrap_or_else(|| "switch".to_string());
        let decision = self.add(
            "switch",
            format!("switch ({})", trim_condition(&condition)),
            format!("switch ({})", trim_condition(&condition)),
            self.line(node),
        );
        let join = self.add(
            "join",
            "switch 结束".to_string(),
            String::new(),
            node.end_position().row + 1,
        );
        let body = self.child(node, "body");
        let Some(body) = body else {
            self.edge(
                decision.clone(),
                join.clone(),
                "无分支".to_string(),
                "false",
            );
            return (Some(decision), vec![join]);
        };
        self.break_targets.push(join.clone());
        let mut cursor = body.walk();
        let mut cases = 0;
        for child in body.named_children(&mut cursor) {
            match child.kind() {
                "switch_block_statement_group" => {
                    let mut inner = child.walk();
                    let mut label = String::new();
                    let mut statements = Vec::new();
                    for item in child.named_children(&mut inner) {
                        if item.kind() == "switch_label" {
                            label = self.text(item, 90);
                        } else if !matches!(item.kind(), "line_comment" | "block_comment") {
                            statements.push(item);
                        }
                    }
                    let label = if label.is_empty() {
                        "case".to_string()
                    } else {
                        label
                    };
                    let (entry, exits) = self.sequence_nodes(statements);
                    if let Some(entry) = entry {
                        self.edge(decision.clone(), entry, label, "case");
                        for exit in exits {
                            self.edge(exit, join.clone(), String::new(), "next");
                        }
                    } else {
                        self.edge(decision.clone(), join.clone(), label, "case");
                    }
                    cases += 1;
                }
                "switch_rule" => {
                    let mut inner = child.walk();
                    let mut label = String::new();
                    let mut consequence = None;
                    for item in child.named_children(&mut inner) {
                        if item.kind() == "switch_label" {
                            label = self.text(item, 90);
                        } else {
                            consequence = Some(item);
                        }
                    }
                    let label = if label.is_empty() {
                        "case".to_string()
                    } else {
                        label
                    };
                    let (entry, exits) = consequence
                        .map(|item| self.statement(item))
                        .unwrap_or((None, Vec::new()));
                    if let Some(entry) = entry {
                        self.edge(decision.clone(), entry, label, "case");
                        for exit in exits {
                            self.edge(exit, join.clone(), String::new(), "next");
                        }
                    } else {
                        self.edge(decision.clone(), join.clone(), label, "case");
                    }
                    cases += 1;
                }
                _ => {}
            }
        }
        self.break_targets.pop();
        if cases == 0 {
            self.edge(
                decision.clone(),
                join.clone(),
                "无 case".to_string(),
                "false",
            );
        }
        (Some(decision), vec![join])
    }

    fn sequence_nodes(&mut self, nodes: Vec<Node>) -> (Option<String>, Vec<String>) {
        let mut first = None;
        let mut pending: Vec<String> = Vec::new();
        for child in nodes {
            if matches!(child.kind(), "line_comment" | "block_comment") {
                continue;
            }
            let (entry, exits) = self.statement(child);
            let Some(entry) = entry else {
                continue;
            };
            if first.is_none() {
                first = Some(entry.clone());
            }
            for exit in pending.drain(..) {
                self.edge(exit, entry.clone(), String::new(), "next");
            }
            pending = exits;
        }
        (first, pending)
    }

    fn try_statement(&mut self, node: Node) -> (Option<String>, Vec<String>) {
        let try_node = self.add(
            "try",
            "try 执行".to_string(),
            self.full_text(node),
            self.line(node),
        );
        let mut normal_exits = Vec::new();
        if let Some(body) = self.child(node, "body") {
            let (entry, exits) = self.statement(body);
            if let Some(entry) = entry {
                self.edge(try_node.clone(), entry, "try".to_string(), "next");
            }
            normal_exits = exits;
        }
        let mut catch_exits = Vec::new();
        let mut cursor = node.walk();
        let mut finally_node = None;
        for child in node.named_children(&mut cursor) {
            if child.kind() == "catch_clause" {
                let (entry, exits) = child
                    .child_by_field_name("body")
                    .map(|body| self.statement(body))
                    .unwrap_or((None, Vec::new()));
                if let Some(entry) = entry {
                    let label = child
                        .child_by_field_name("catch_formal_parameter")
                        .map(|parameter| self.text(parameter, 70))
                        .unwrap_or_else(|| "catch".to_string());
                    self.edge(
                        try_node.clone(),
                        entry,
                        format!("可能抛出 {label}"),
                        "exception",
                    );
                    catch_exits.extend(exits);
                }
            } else if child.kind() == "finally_clause" {
                finally_node = child
                    .child_by_field_name("body")
                    .or_else(|| self.child(child, "body"));
            }
        }
        let join = self.add(
            "join",
            if finally_node.is_some() {
                "finally 后汇合".to_string()
            } else {
                "try 汇合".to_string()
            },
            String::new(),
            node.end_position().row + 1,
        );
        let mut normal_exits = normal_exits;
        if let Some(finally) = finally_node {
            let (finally_entry, finally_exits) = self.statement(finally);
            if let Some(finally_entry) = finally_entry {
                for exit in normal_exits.drain(..) {
                    self.edge(exit, finally_entry.clone(), "finally".to_string(), "next");
                }
                for exit in catch_exits.drain(..) {
                    self.edge(exit, finally_entry.clone(), "finally".to_string(), "next");
                }
                for exit in finally_exits {
                    self.edge(exit, join.clone(), String::new(), "next");
                }
            }
        } else {
            for exit in normal_exits.drain(..) {
                self.edge(exit, join.clone(), String::new(), "next");
            }
            for exit in catch_exits.drain(..) {
                self.edge(exit, join.clone(), String::new(), "next");
            }
        }
        (Some(try_node), vec![join])
    }

    fn loop_header(&self, node: Node) -> String {
        let text = self.full_text(node);
        text.split('{').next().unwrap_or(&text).trim().to_string()
    }

    fn field_text(&self, node: Node, field: &str) -> Option<String> {
        self.field(node, field)
            .map(|child| self.text(child, 120).trim().to_string())
            .filter(|text| !text.is_empty())
    }

    fn field<'b>(&self, node: Node<'b>, field: &str) -> Option<Node<'b>> {
        node.child_by_field_name(field)
    }

    fn child<'b>(&self, node: Node<'b>, field: &str) -> Option<Node<'b>> {
        if let Some(found) = node.child_by_field_name(field) {
            return Some(found);
        }
        let mut cursor = node.walk();
        let mut found = None;
        for child in node.named_children(&mut cursor) {
            if child.kind() == field {
                found = Some(child);
                break;
            }
        }
        found
    }

    fn calls(&self, node: Node) -> Vec<CfgCall> {
        let mut calls = Vec::new();
        collect_calls(node, self.source, &mut calls);
        calls.truncate(6);
        calls
    }

    fn text(&self, node: Node, limit: usize) -> String {
        let text = node.utf8_text(self.source.as_bytes()).unwrap_or("");
        let text = text
            .split('\n')
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        truncate(&text, limit)
    }

    fn full_text(&self, node: Node) -> String {
        self.text(node, 220)
    }

    fn line(&self, node: Node) -> usize {
        node.start_position().row + 1
    }
}

fn trim_condition(value: &str) -> String {
    truncate(value.trim().trim_start_matches("if").trim(), 80)
}

fn truncate(value: &str, limit: usize) -> String {
    if value.chars().count() <= limit {
        value.to_string()
    } else {
        format!("{}…", value.chars().take(limit).collect::<String>())
    }
}

fn collect_calls(node: Node, source: &str, out: &mut Vec<CfgCall>) {
    if node.kind() == "method_invocation" {
        if let Some(call) = parse_call(node, source) {
            if !out.iter().any(|item| {
                item.method == call.method
                    && item.line == call.line
                    && item.receiver == call.receiver
            }) {
                out.push(call);
            }
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_calls(child, source, out);
    }
}

fn parse_call(node: Node, source: &str) -> Option<CfgCall> {
    let method = node
        .child_by_field_name("name")
        .or_else(|| {
            let mut cursor = node.walk();
            node.named_children(&mut cursor)
                .find(|child| child.kind() == "identifier")
        })
        .and_then(|child| child.utf8_text(source.as_bytes()).ok())?
        .to_string();
    let receiver = node
        .child_by_field_name("object")
        .and_then(|child| child.utf8_text(source.as_bytes()).ok())
        .map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|text| !text.is_empty());
    let arguments = node.child_by_field_name("arguments");
    let args = arguments
        .map(|arguments| arguments.named_child_count())
        .unwrap_or(0);
    let arg_values = arguments
        .map(|arguments| {
            let mut cursor = arguments.walk();
            arguments
                .named_children(&mut cursor)
                .map(|argument| {
                    argument
                        .utf8_text(source.as_bytes())
                        .unwrap_or("")
                        .trim()
                        .to_string()
                })
                .filter(|value| !value.is_empty())
                .collect()
        })
        .unwrap_or_default();
    Some(CfgCall {
        receiver,
        method,
        line: node.start_position().row + 1,
        args,
        arg_values,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(source: &str) -> CfgGraph {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_java::LANGUAGE.into())
            .unwrap();
        let tree = parser.parse(source, None).unwrap();
        let method = tree
            .root_node()
            .descendant_for_byte_range(0, source.len())
            .unwrap();
        // Find the method body inside the parsed compilation unit.
        let mut body = None;
        fn find<'a>(node: Node<'a>, source: &str, body: &mut Option<Node<'a>>) {
            if node.kind() == "method_declaration" {
                *body = node.child_by_field_name("body");
                return;
            }
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                if body.is_none() {
                    find(child, source, body);
                }
            }
        }
        find(method, source, &mut body);
        build(
            body.unwrap(),
            source,
            "Demo.java",
            "com.acme.Demo",
            "run",
            1,
        )
    }

    #[test]
    fn builds_if_and_loop_edges() {
        let graph = parse(
            r#"
            class Demo {
                void run(int n) {
                    if (n > 0) {
                        call(n);
                    } else {
                        fallback();
                    }
                    while (n > 0) {
                        n--;
                    }
                    return;
                }
            }
            "#,
        );
        assert!(graph.nodes.iter().any(|node| node.kind == "decision"));
        assert!(graph.nodes.iter().any(|node| node.kind == "loop"));
        assert!(graph.edges.iter().any(|edge| edge.kind == "false"));
        assert!(graph.edges.iter().any(|edge| edge.kind == "loop"));
        assert!(graph.nodes.iter().any(|node| node.kind == "return"));
    }
}
