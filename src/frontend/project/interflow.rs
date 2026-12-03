//! 跨方法功能流程图。
//!
//! 从入口方法的 CFG 出发，把调用节点内联成被调方法的 CFG；Service 再继续
//! 展开 Mapper。为避免递归和节点爆炸，设置了深度、重复次数和总节点预算，
//! 未展开的调用节点会保留在图上，不会被伪造。

use std::collections::{BTreeSet, HashMap};

use crate::frontend::cfg::{CfgEdge, CfgGraph, CfgNode};
use crate::frontend::java::{CfgResolution, CfgTarget, JavaProject};

const MAX_NODES: usize = 280;
/// 业务流程图直接展示在审阅右栏，半屏宽度下超过一百个节点就失去可读性；
/// 超出预算时截断并明确标记“流程信息不完整”，而不是继续堆满画布。
const MAX_BUSINESS_NODES: usize = 110;
const MAX_DEPTH: usize = 2;
/// 本次提交直接修改的方法允许越过普通深度限制，否则 Controller 深处的
/// Service/Agent 变更不会出现在业务流程图里。只对命中变更的方法定向展开，
/// 不把所有调用都展开，避免图爆炸。
const MAX_FOCUS_DEPTH: usize = 5;
const MAX_FOCUS_NODES: usize = 280;
const MAX_REPEAT: usize = 2;

pub fn build_feature_flow(project: &JavaProject, class_fqn: &str, method_name: &str) -> CfgGraph {
    build_flow(project, class_fqn, method_name, false, &BTreeSet::new())
}

/// 审阅专用的业务流程展开：不只展开“会访问 Mapper 的 Service”，
/// 还展开 Controller 直接调用的业务方法，让 if/else、循环和中间件操作
/// 出现在真实执行路径上。节点预算仍由 Builder 控制。
pub fn build_business_flow(project: &JavaProject, class_fqn: &str, method_name: &str) -> CfgGraph {
    build_flow(project, class_fqn, method_name, true, &BTreeSet::new())
}

/// 提交审阅专用：在普通业务展开的基础上，强制展开本次提交修改的方法，
/// 让非 Controller 文件里的条件和分支真实出现在流程图中。
pub fn build_business_flow_focus(
    project: &JavaProject,
    class_fqn: &str,
    method_name: &str,
    focus: &BTreeSet<String>,
) -> CfgGraph {
    build_flow(project, class_fqn, method_name, true, focus)
}

fn build_flow(
    project: &JavaProject,
    class_fqn: &str,
    method_name: &str,
    aggressive: bool,
    focus: &BTreeSet<String>,
) -> CfgGraph {
    let Some(template) = project.method_cfg_at(class_fqn, method_name, 0) else {
        return CfgGraph {
            class: class_fqn.to_string(),
            method: method_name.to_string(),
            ..CfgGraph::default()
        };
    };
    let start_line = template.start_line;
    let file = template.file.clone();
    let mut builder = Builder {
        project,
        nodes: Vec::new(),
        edges: Vec::new(),
        next_id: 1,
        stack: Vec::new(),
        expanded: HashMap::new(),
        truncated: false,
        max_depth: 0,
        aggressive,
        focus: focus.clone(),
        focus_path: HashMap::new(),
    };
    let root = builder.expand_method(class_fqn, method_name, 0, 0, true);
    if root.is_none() {
        builder.truncated = true;
    }
    CfgGraph {
        class: class_fqn.to_string(),
        method: method_name.to_string(),
        file,
        start_line,
        nodes: builder.nodes,
        edges: builder.edges,
        truncated: builder.truncated,
        max_depth: builder.max_depth,
    }
}

struct Expansion {
    entry: String,
    exits: Vec<String>,
}

struct Builder<'a> {
    project: &'a JavaProject,
    nodes: Vec<CfgNode>,
    edges: Vec<CfgEdge>,
    next_id: usize,
    stack: Vec<String>,
    expanded: HashMap<String, usize>,
    truncated: bool,
    max_depth: usize,
    aggressive: bool,
    focus: BTreeSet<String>,
    focus_path: HashMap<String, bool>,
}

impl<'a> Builder<'a> {
    fn expand_method(
        &mut self,
        class_fqn: &str,
        method_name: &str,
        method_line: usize,
        depth: usize,
        connect_returns: bool,
    ) -> Option<Expansion> {
        let key = format!("{class_fqn}#{method_name}@{method_line}");
        if self.stack.iter().any(|item| item == &key) {
            self.truncated = true;
            return None;
        }
        let focused = self.is_focus(class_fqn, method_name);
        let near_focus = focused || self.path_to_focus(class_fqn, method_name, method_line);
        let max_depth = if near_focus {
            MAX_FOCUS_DEPTH
        } else {
            MAX_DEPTH
        };
        if depth > max_depth {
            self.truncated = true;
            return None;
        }
        let template = self
            .project
            .method_cfg_at(class_fqn, method_name, method_line)
            .or_else(|| self.project.method_cfg(class_fqn, method_name))?;
        if depth > 0 {
            let count = self.expanded.get(&key).copied().unwrap_or(0);
            if count >= MAX_REPEAT {
                self.truncated = true;
                return None;
            }
            let budget = if near_focus {
                MAX_FOCUS_NODES
            } else if self.aggressive {
                MAX_BUSINESS_NODES
            } else {
                MAX_NODES
            };
            if self.nodes.len() + template.nodes.len() > budget {
                self.truncated = true;
                return None;
            }
        }
        self.expanded.insert(
            key.clone(),
            self.expanded.get(&key).copied().unwrap_or(0) + 1,
        );
        self.stack.push(key);
        self.max_depth = self.max_depth.max(depth);

        let mut replacements: HashMap<String, (String, Vec<String>)> = HashMap::new();
        for node in &template.nodes {
            let replacement = self.expand_node(node, class_fqn, method_name, depth);
            replacements.insert(node.id.clone(), replacement);
        }
        for edge in &template.edges {
            let Some((_, from_exits)) = replacements.get(&edge.from) else {
                continue;
            };
            let Some((to_entry, _)) = replacements.get(&edge.to) else {
                continue;
            };
            for from in from_exits {
                self.edge(
                    from.clone(),
                    to_entry.clone(),
                    edge.label.clone(),
                    &edge.kind,
                );
            }
        }

        let start = template
            .nodes
            .iter()
            .find(|node| node.kind == "start")
            .or_else(|| template.nodes.first())?;
        let entry = replacements.get(&start.id)?.0.clone();
        let end = template
            .nodes
            .iter()
            .find(|node| node.kind == "end")
            .and_then(|node| replacements.get(&node.id))
            .map(|(entry, _)| entry.clone());
        let mut exits = Vec::new();
        for node in &template.nodes {
            if !matches!(node.kind.as_str(), "return" | "end") {
                continue;
            }
            if let Some((_, node_exits)) = replacements.get(&node.id) {
                exits.extend(node_exits.iter().cloned());
            }
        }
        exits.sort();
        exits.dedup();

        if connect_returns && let Some(end) = end {
            for exit in exits.clone() {
                if exit != end {
                    self.edge(exit, end.clone(), String::new(), "next");
                }
            }
            exits = vec![end];
        }
        self.stack.pop();
        Some(Expansion { entry, exits })
    }

    fn expand_node(
        &mut self,
        node: &CfgNode,
        class_fqn: &str,
        method_name: &str,
        depth: usize,
    ) -> (String, Vec<String>) {
        // 一个 CFG 节点可能包含多个调用；优先采用能解析出目标的调用。
        // 没有目标但存在接口/实现边界原因时，保留未解析节点，而不是静默跳过。
        let mut selected: Option<(&crate::frontend::cfg::CfgCall, CfgResolution)> = None;
        for call in &node.calls {
            let resolution = self.project.cfg_targets(class_fqn, method_name, call);
            if !resolution.targets.is_empty() {
                selected = Some((call, resolution));
                break;
            }
            if selected.is_none() && resolution.unresolved.is_some() {
                selected = Some((call, resolution));
            }
        }
        let Some((call, resolution)) = selected else {
            return self.clone_plain(node, class_fqn, method_name, depth);
        };
        if resolution.targets.is_empty() {
            return self.expand_unresolved(
                node,
                class_fqn,
                method_name,
                depth,
                call,
                resolution
                    .unresolved
                    .unwrap_or_else(|| "实现目标未解析".to_string()),
            );
        }
        if resolution.targets.len() == 1 {
            return self.expand_single_target(
                node,
                class_fqn,
                method_name,
                depth,
                call,
                &resolution.targets[0],
                resolution.ambiguous,
            );
        }
        self.expand_many_targets(
            node,
            class_fqn,
            method_name,
            depth,
            call,
            &resolution.targets,
            resolution.ambiguous,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn expand_single_target(
        &mut self,
        node: &CfgNode,
        class_fqn: &str,
        method_name: &str,
        depth: usize,
        _call: &crate::frontend::cfg::CfgCall,
        target: &CfgTarget,
        ambiguous: bool,
    ) -> (String, Vec<String>) {
        let inferred = target.inferred || ambiguous;
        match target.kind.as_str() {
            "method" => {
                if !self.can_expand(target, depth) {
                    return self.clone_plain(node, class_fqn, method_name, depth);
                }
                let Some(callee) = self.expand_method(
                    &target.class_fqn,
                    &target.method,
                    target.line,
                    depth + 1,
                    false,
                ) else {
                    return self.clone_plain(node, class_fqn, method_name, depth);
                };
                let call_id = self.add_node(
                    "call",
                    format!("调用 {}.{}", target.class, target.method),
                    format!(
                        "{} · {} · 置信度 {}",
                        target.evidence,
                        target.relation,
                        target.confidence.label()
                    ),
                    node.line,
                    &target.file,
                    class_fqn,
                    method_name,
                    depth,
                    node.calls.clone(),
                );
                self.mark_node(&call_id, inferred, target);
                self.edge(
                    call_id.clone(),
                    callee.entry.clone(),
                    target.method.clone(),
                    if inferred { "call_inferred" } else { "call" },
                );
                if node.kind == "call" {
                    return (call_id, callee.exits);
                }
                let (post, post_exits) =
                    self.clone_plain_after_call(node, class_fqn, method_name, depth);
                for exit in callee.exits {
                    self.edge(exit, post.clone(), String::new(), "next");
                }
                (call_id, post_exits)
            }
            "mapper" | "repository" => {
                let label = format!("Mapper {}.{}", target.class, target.method);
                let detail = target
                    .table
                    .as_deref()
                    .map(|table| format!("{} → {} · {}", target.kind, table, target.evidence))
                    .unwrap_or_else(|| format!("{}（表名未解析）", target.kind));
                let mapper_id = self.add_node(
                    "mapper",
                    label,
                    detail,
                    node.line,
                    &target.file,
                    class_fqn,
                    method_name,
                    depth,
                    Vec::new(),
                );
                self.mark_node(&mapper_id, inferred, target);
                if let Some(table) = &target.table {
                    let table_id = self.add_node(
                        "table",
                        table.clone(),
                        "数据库表".to_string(),
                        node.line,
                        &target.file,
                        class_fqn,
                        method_name,
                        depth,
                        Vec::new(),
                    );
                    self.edge(mapper_id.clone(), table_id, String::new(), "read");
                }
                if node.kind == "call" {
                    return (mapper_id.clone(), vec![mapper_id]);
                }
                let (post, post_exits) =
                    self.clone_plain_after_call(node, class_fqn, method_name, depth);
                self.edge(mapper_id.clone(), post, String::new(), "next");
                (mapper_id, post_exits)
            }
            "external" => {
                let external_id = self.add_node(
                    "external",
                    format!("外部服务 {}.{}", target.class, target.method),
                    format!("{} · {}", target.evidence, target.relation),
                    node.line,
                    &target.file,
                    class_fqn,
                    method_name,
                    depth,
                    Vec::new(),
                );
                self.mark_node(&external_id, true, target);
                if node.kind == "call" {
                    return (external_id.clone(), vec![external_id]);
                }
                let (post, post_exits) =
                    self.clone_plain_after_call(node, class_fqn, method_name, depth);
                self.edge(external_id.clone(), post.clone(), String::new(), "next");
                (external_id, post_exits)
            }
            _ => self.clone_plain(node, class_fqn, method_name, depth),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn expand_many_targets(
        &mut self,
        node: &CfgNode,
        class_fqn: &str,
        method_name: &str,
        depth: usize,
        call: &crate::frontend::cfg::CfgCall,
        targets: &[CfgTarget],
        ambiguous: bool,
    ) -> (String, Vec<String>) {
        let receiver = call.receiver.as_deref().unwrap_or("this");
        let dispatch_id = self.add_node(
            "call",
            format!("接口分派 {}.{}", receiver, call.method),
            format!(
                "{} 个有证据的候选实现；{}；静态推断，运行时由注入/配置选择",
                targets.len(),
                if ambiguous {
                    "存在歧义"
                } else {
                    "无歧义"
                }
            ),
            node.line,
            &node.file,
            class_fqn,
            method_name,
            depth,
            node.calls.clone(),
        );
        self.mark_certainty(&dispatch_id, "inferred");
        let mut exits = Vec::new();
        for (index, target) in targets.iter().enumerate() {
            let candidate_id = self.add_node(
                "call",
                format!(
                    "候选 {} · 调用 {}.{}",
                    index + 1,
                    target.class,
                    target.method
                ),
                format!(
                    "{} · {} · 置信度 {}",
                    target.evidence,
                    target.relation,
                    target.confidence.label()
                ),
                target.line,
                &target.file,
                class_fqn,
                method_name,
                depth,
                Vec::new(),
            );
            self.mark_node(&candidate_id, true, target);
            self.edge(
                dispatch_id.clone(),
                candidate_id.clone(),
                format!("{}#{}", target.class, target.method),
                "dispatch_inferred",
            );
            if target.kind == "method"
                && self.can_expand(target, depth)
                && let Some(callee) = self.expand_method(
                    &target.class_fqn,
                    &target.method,
                    target.line,
                    depth + 1,
                    false,
                )
            {
                self.edge(
                    candidate_id.clone(),
                    callee.entry.clone(),
                    target.method.clone(),
                    "call_inferred",
                );
                exits.extend(callee.exits);
            } else {
                exits.push(candidate_id);
            }
        }
        exits.sort();
        exits.dedup();
        if node.kind == "call" {
            return (dispatch_id, exits);
        }
        let (post, post_exits) = self.clone_plain_after_call(node, class_fqn, method_name, depth);
        for exit in exits {
            self.edge(exit, post.clone(), String::new(), "next");
        }
        (dispatch_id, post_exits)
    }

    fn expand_unresolved(
        &mut self,
        node: &CfgNode,
        class_fqn: &str,
        method_name: &str,
        depth: usize,
        call: &crate::frontend::cfg::CfgCall,
        reason: String,
    ) -> (String, Vec<String>) {
        let id = self.add_node(
            "call",
            format!(
                "实现目标未解析 · {}.{}",
                call.receiver.as_deref().unwrap_or("this"),
                call.method
            ),
            reason,
            node.line,
            &node.file,
            class_fqn,
            method_name,
            depth,
            node.calls.clone(),
        );
        self.mark_certainty(&id, "unresolved");
        if node.kind == "call" {
            // 未解析调用仍然是调用点；保留出口，后续数据/中间件副作用不能因此丢失。
            return (id.clone(), vec![id]);
        }
        let (post, post_exits) = self.clone_plain_after_call(node, class_fqn, method_name, depth);
        self.edge(id.clone(), post, String::new(), "next");
        (id, post_exits)
    }

    fn mark_certainty(&mut self, id: &str, certainty: &str) {
        if let Some(node) = self.nodes.iter_mut().find(|node| node.id == id) {
            node.certainty = certainty.to_string();
        }
    }

    fn mark_node(&mut self, id: &str, inferred: bool, target: &CfgTarget) {
        if let Some(node) = self.nodes.iter_mut().find(|node| node.id == id) {
            node.certainty = if inferred {
                "inferred".to_string()
            } else {
                "confirmed".to_string()
            };
            node.artifacts
                .insert("relation".to_string(), target.relation.clone());
            node.artifacts.insert(
                "confidence".to_string(),
                target.confidence.label().to_string(),
            );
            node.artifacts
                .insert("relation_evidence".to_string(), target.evidence.clone());
        }
    }

    fn has_mapper_call(&self, target: &CfgTarget) -> bool {
        let Some(cfg) = self
            .project
            .method_cfg_at(&target.class_fqn, &target.method, target.line)
        else {
            return false;
        };
        cfg.nodes
            .iter()
            .flat_map(|node| node.calls.iter())
            .any(|call| {
                self.project
                    .cfg_targets(&target.class_fqn, &target.method, call)
                    .targets
                    .iter()
                    .any(|target| matches!(target.kind.as_str(), "mapper" | "repository"))
            })
    }

    fn has_business_effect(&self, target: &CfgTarget) -> bool {
        let Some(cfg) = self
            .project
            .method_cfg_at(&target.class_fqn, &target.method, target.line)
        else {
            return false;
        };
        cfg.nodes.iter().any(|node| {
            matches!(
                node.kind.as_str(),
                "decision" | "loop" | "switch" | "try" | "mapper" | "table" | "external"
            ) || node.calls.iter().any(|call| {
                self.project
                    .cfg_targets(&target.class_fqn, &target.method, call)
                    .targets
                    .iter()
                    .any(|target| {
                        matches!(target.kind.as_str(), "mapper" | "repository" | "external")
                    })
                    || middleware_hint(call)
            })
        })
    }

    /// 判断这个方法是否在“通往变更方法”的路径上。非 Controller 的变更
    /// 可能在 3~5 层深处，普通业务展开只走 2 层，到不了它；这里只给
    /// 这条路径上的方法放宽深度，不扩散到无关分支。
    fn path_to_focus(&mut self, class_fqn: &str, method_name: &str, method_line: usize) -> bool {
        self.path_to_focus_inner(class_fqn, method_name, method_line, &mut BTreeSet::new(), 0)
    }

    fn path_to_focus_inner(
        &mut self,
        class_fqn: &str,
        method_name: &str,
        method_line: usize,
        seen: &mut BTreeSet<String>,
        depth: usize,
    ) -> bool {
        let key = format!("{class_fqn}#{method_name}@{method_line}");
        if let Some(cached) = self.focus_path.get(&key) {
            return *cached;
        }
        if depth > MAX_FOCUS_DEPTH || !seen.insert(key.clone()) {
            return false;
        }
        let cfg = self
            .project
            .method_cfg_at(class_fqn, method_name, method_line)
            .or_else(|| self.project.method_cfg(class_fqn, method_name));
        let Some(cfg) = cfg else {
            seen.remove(&key);
            self.focus_path.insert(key, false);
            return false;
        };
        let mut found = false;
        'nodes: for node in &cfg.nodes {
            for call in &node.calls {
                for target in self
                    .project
                    .cfg_targets(class_fqn, method_name, call)
                    .targets
                {
                    if self.is_focus(&target.class_fqn, &target.method)
                        || self.path_to_focus_inner(
                            &target.class_fqn,
                            &target.method,
                            target.line,
                            seen,
                            depth + 1,
                        )
                    {
                        found = true;
                        break 'nodes;
                    }
                }
            }
        }
        seen.remove(&key);
        self.focus_path.insert(key, found);
        found
    }

    fn is_focus(&self, class_fqn: &str, method_name: &str) -> bool {
        let class = class_fqn.rsplit('.').next().unwrap_or(class_fqn);
        self.focus.contains(&format!("{class}#{method_name}"))
    }

    fn can_expand(&mut self, target: &CfgTarget, depth: usize) -> bool {
        let key = format!("{}#{}@{}", target.class_fqn, target.method, target.line);
        let focused = self.is_focus(&target.class_fqn, &target.method);
        let near_focus =
            focused || self.path_to_focus(&target.class_fqn, &target.method, target.line);
        let target_depth = depth + 1;
        if near_focus {
            if target_depth > MAX_FOCUS_DEPTH {
                self.truncated = true;
                return false;
            }
        } else if target_depth > MAX_DEPTH {
            self.truncated = true;
            return false;
        }
        // 目录页保持旧策略：到 Service 层只展开“直接访问 Mapper”的方法。
        // 审阅页需要业务控制流，因此允许继续展开有控制流/中间件效果的
        // Service/Component；纯 helper 仍受深度、预算和重复次数限制。
        if !near_focus && !self.aggressive && depth >= 1 && !self.has_mapper_call(target) {
            self.truncated = true;
            return false;
        }
        if !near_focus && self.aggressive && depth >= 2 && !self.has_business_effect(target) {
            self.truncated = true;
            return false;
        }
        if self.stack.iter().any(|item| item == &key) {
            self.truncated = true;
            return false;
        }
        if self.expanded.get(&key).copied().unwrap_or(0) >= MAX_REPEAT {
            self.truncated = true;
            return false;
        }
        let size = self
            .project
            .method_cfg_at(&target.class_fqn, &target.method, target.line)
            .map(|cfg| cfg.nodes.len())
            .unwrap_or(0);
        if depth > 0 && self.nodes.len() + size > MAX_NODES {
            self.truncated = true;
            return false;
        }
        true
    }

    fn clone_plain(
        &mut self,
        node: &CfgNode,
        class_fqn: &str,
        method_name: &str,
        depth: usize,
    ) -> (String, Vec<String>) {
        let label = if node.kind == "start" && depth > 0 {
            format!("进入 {}", short_method(class_fqn, method_name))
        } else if node.kind == "end" && depth > 0 {
            format!("返回 {}", short_method(class_fqn, method_name))
        } else {
            node.label.clone()
        };
        let id = self.add_node(
            &node.kind,
            label,
            node.detail.clone(),
            node.line,
            &node.file,
            class_fqn,
            method_name,
            depth,
            node.calls.clone(),
        );
        let exits = if node.kind == "throw" {
            Vec::new()
        } else {
            vec![id.clone()]
        };
        (id, exits)
    }

    fn clone_plain_after_call(
        &mut self,
        node: &CfgNode,
        class_fqn: &str,
        method_name: &str,
        depth: usize,
    ) -> (String, Vec<String>) {
        let id = self.add_node(
            &node.kind,
            node.label.clone(),
            node.detail.clone(),
            node.line,
            &node.file,
            class_fqn,
            method_name,
            depth,
            Vec::new(),
        );
        let exits = if node.kind == "throw" {
            Vec::new()
        } else {
            vec![id.clone()]
        };
        (id, exits)
    }

    #[allow(clippy::too_many_arguments)]
    fn add_node(
        &mut self,
        kind: &str,
        label: String,
        detail: String,
        line: usize,
        file: &str,
        class_fqn: &str,
        method_name: &str,
        depth: usize,
        calls: Vec<crate::frontend::cfg::CfgCall>,
    ) -> String {
        let id = format!("f{}", self.next_id);
        self.next_id += 1;
        if self.nodes.len() < MAX_NODES {
            self.nodes.push(CfgNode {
                id: id.clone(),
                kind: kind.to_string(),
                label,
                detail,
                line,
                file: file.to_string(),
                owner: format!("{class_fqn}#{method_name}"),
                depth,
                calls,
                business: String::new(),
                certainty: "confirmed".to_string(),
                artifacts: Default::default(),
            });
        } else {
            self.truncated = true;
        }
        id
    }

    #[allow(clippy::too_many_arguments)]
    fn edge(&mut self, from: String, to: String, label: String, kind: &str) {
        if from == to {
            return;
        }
        if self.edges.iter().any(|edge| {
            edge.from == from && edge.to == to && edge.kind == kind && edge.label == label
        }) {
            return;
        }
        self.edges.push(CfgEdge {
            from,
            to,
            label,
            kind: kind.to_string(),
        });
    }
}

fn middleware_hint(call: &crate::frontend::cfg::CfgCall) -> bool {
    let receiver = call.receiver.as_deref().unwrap_or("").to_ascii_lowercase();
    let method = call.method.to_ascii_lowercase();
    receiver.contains("redis")
        || receiver.contains("cache")
        || receiver.contains("kafka")
        || receiver.contains("rocket")
        || receiver.contains("rabbit")
        || receiver.contains("amqp")
        || receiver.contains("template")
        || matches!(
            method.as_str(),
            "send" | "publish" | "convertandsend" | "sendmessage" | "syncsend"
        )
}

fn short_method(class_fqn: &str, method: &str) -> String {
    let class = class_fqn.rsplit('.').next().unwrap_or(class_fqn);
    format!("{class}.{method}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_controller_into_service_and_mapper() {
        let project = JavaProject::from_sources(&[(
            "src/Demo.java",
            r#"
            package demo;
            @RestController
            class DemoController {
                private DemoService demoService;
                @GetMapping("/demo")
                public String get() {
                    return demoService.load();
                }
            }
            @Service
            class DemoService {
                private DemoMapper demoMapper;
                public String load() {
                    if (demoMapper.count() > 0) {
                        return "hit";
                    }
                    while (true) {
                        break;
                    }
                    return "miss";
                }
            }
            @Mapper
            interface DemoMapper {
                int count();
            }
            "#,
        )]);
        let graph = build_feature_flow(&project, "demo.DemoController", "get");
        assert!(
            graph
                .nodes
                .iter()
                .any(|node| node.owner.contains("DemoService"))
        );
        assert!(graph.nodes.iter().any(|node| node.kind == "mapper"));
        assert!(graph.nodes.iter().any(|node| node.kind == "decision"));
        assert!(graph.nodes.iter().any(|node| node.kind == "loop"));
    }
}
