use crate::frontend::cfg::{self, CfgCall, CfgGraph};
use crate::frontend::jvm::{JvmAnnotation, JvmCall, JvmProject, param_count};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;
use tree_sitter::{Node, Parser};

#[derive(Clone, Debug, Default, Serialize)]
pub struct ChainEntry {
    pub id: String,
    pub http_method: String,
    pub path: String,
    pub controller: String,
    pub controller_fqn: String,
    pub method: String,
    pub file: String,
    pub line: usize,
    pub feature: String,
    pub business_goal: String,
    /// 入口安全/事务/租户策略；来自 Controller 类和方法注解。
    #[serde(default)]
    pub policy: EntryPolicy,
}

#[derive(Clone, Debug, Default)]
pub struct ReverseReachability {
    pub entries: Vec<ChainEntry>,
    pub complete: bool,
    pub unresolved: Vec<String>,
    pub changed: BTreeSet<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ChainNode {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub detail: String,
    pub file: String,
    pub line: usize,
    pub confidence: f64,
    pub status: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct JvmInfo {
    pub signature: String,
    pub descriptor: String,
    pub class_file: String,
    pub line: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct ChainEdge {
    pub from: String,
    pub to: String,
    pub kind: String,
    pub evidence: String,
    pub confidence: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct ChainView {
    pub entry: ChainEntry,
    pub nodes: Vec<ChainNode>,
    pub edges: Vec<ChainEdge>,
    pub tables: Vec<String>,
    pub side_effects: Vec<String>,
    pub unresolved: Vec<String>,
    /// 节点 id -> JVM 编译后证据。
    pub jvm: BTreeMap<String, JvmInfo>,
    /// 本次链路构建时加载的 JVM class 数量；0 表示没有编译产物。
    pub jvm_classes: usize,
    /// 方法签名、分支等业务故事所需信息。
    pub method_info: BTreeMap<String, MethodInfo>,
    /// 业务故事：把原始调用树压成可读阶段。
    pub story: crate::frontend::story::Story,
}

#[derive(Clone, Debug, Default)]
pub struct JavaProject {
    classes: HashMap<String, JavaClass>,
    simple_index: HashMap<String, Vec<String>>,
    /// 源码中的 extends/implements 关系；不依赖编译产物。
    type_relations: Vec<TypeRelation>,
    pub jvm: Arc<JvmProject>,
    /// 索引根目录；测试断言等需要回读方法源码时使用。`from_sources` 的
    /// 单元测试没有真实目录，此时为空。
    pub root: PathBuf,
}

#[derive(Clone, Debug, Default)]
pub struct JavaClass {
    pub fqn: String,
    pub simple: String,
    pub package: String,
    pub file: String,
    pub line: usize,
    pub kind: String,
    pub annotations: Vec<Annotation>,
    pub extends: Option<String>,
    pub implements: Vec<String>,
    pub fields: Vec<JavaField>,
    pub methods: Vec<JavaMethod>,
    pub imports: HashMap<String, String>,
    pub wildcard_imports: Vec<String>,
    /// 源码文件 mtime（Unix 毫秒）；测试构造的虚拟源码为 None。
    pub modified: Option<u64>,
    /// class 早于源码：本次没有合并字节码注解，避免幽灵入口。
    pub bytecode_stale: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Annotation {
    pub name: String,
    pub values: Vec<String>,
    pub raw: String,
    /// 注解值是否由 class 文件补全或确认；源码解析仍保留原始 raw。
    pub from_bytecode: bool,
}

/// 入口级策略。只声明代码里能确认的注解事实；网关/Nacos 是否真正放行
/// 仍属于外部配置，不在这里伪造结论。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct EntryPolicy {
    /// permit_all / guarded / unknown。
    pub auth: String,
    pub auth_evidence: Vec<String>,
    /// @PreAuthorize/@Secured/@RequiresPermissions 的表达式或权限值。
    pub permissions: Vec<String>,
    pub transactional: bool,
    pub transaction_evidence: Vec<String>,
    /// rollbackFor 中声明的异常类，例如 `Exception`。
    pub rollback_for: Vec<String>,
    pub tenant_ignore: bool,
    /// class 早于源码时为 true：字节码注解没有参与本次判定。
    pub bytecode_stale: bool,
    /// 字节码过期时的说明，供 Agent/界面展示。
    pub bytecode_note: Option<String>,
    /// Controller 类和方法上的注解原文，供 Agent 二次判断。
    pub annotations: Vec<Annotation>,
}

#[derive(Clone, Debug, Default)]
pub struct JavaField {
    pub name: String,
    pub ty: String,
    pub annotations: Vec<Annotation>,
    pub line: usize,
    /// 字段初始化表达式；用于解析 `static final String TOPIC = "..."`。
    pub value: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct JavaParam {
    pub name: String,
    pub ty: String,
    pub annotations: Vec<Annotation>,
}

#[derive(Clone, Debug, Default)]
pub struct JavaMethod {
    pub name: String,
    pub params: Vec<JavaParam>,
    pub locals: Vec<JavaParam>,
    pub annotations: Vec<Annotation>,
    pub line: usize,
    pub end_line: usize,
    pub return_type: String,
    pub branches: Vec<JavaBranch>,
    pub calls: Vec<JavaCall>,
    /// 方法级控制流图；用于标准流程图，不参与调用链节点生成。
    pub cfg: CfgGraph,
}

#[derive(Clone, Debug, Default)]
pub struct JavaCall {
    pub receiver: Option<String>,
    pub method: String,
    pub line: usize,
    pub args: usize,
    /// 实参的源码文本；字符串字面量会去掉引号，供 topic/消息体识别使用。
    pub arg_values: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct JavaBranch {
    pub kind: String,
    pub text: String,
    pub line: usize,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct MethodInfo {
    pub params: Vec<String>,
    pub returns: String,
    pub branches: Vec<JavaBranch>,
}

#[derive(Clone, Debug)]
pub struct TypeRelation {
    pub parent: String,
    pub child: String,
    /// implements | extends
    pub relation: String,
    pub file: String,
    pub line: usize,
    pub evidence: String,
}

/// 静态证据等级。不要用 0.92/0.88 这类伪精确小数：它们既不可校准，
/// 也会让调用方误以为存在概率模型。证据本身放在 `confidence_evidence`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    #[default]
    Low,
    Medium,
    High,
}

impl Confidence {
    pub fn label(self) -> &'static str {
        match self {
            Self::High => "高",
            Self::Medium => "中",
            Self::Low => "低",
        }
    }

    /// 仅用于旧 ChainNode/ChainEdge 的数值区间；对外展示一律用 label。
    pub fn weight(self) -> f64 {
        match self {
            Self::High => 0.9,
            Self::Medium => 0.7,
            Self::Low => 0.5,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ImplementationCandidate {
    pub class_fqn: String,
    pub evidence: String,
    pub relation: String,
    pub confidence: Confidence,
    /// 支撑该等级的全部证据；grade 不再在第一个命中处提前返回。
    pub confidence_evidence: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct CfgTarget {
    /// method | mapper | repository | external
    pub kind: String,
    pub class_fqn: String,
    pub class: String,
    pub method: String,
    pub file: String,
    pub line: usize,
    pub table: Option<String>,
    /// 为什么认为这个目标是可执行实现；跨接口关系不能伪装成运行事实。
    pub evidence: String,
    pub relation: String,
    pub confidence: Confidence,
    pub inferred: bool,
}

#[derive(Clone, Debug, Default)]
pub struct CfgResolution {
    pub targets: Vec<CfgTarget>,
    /// 接口/实现边界无法消歧时保留原因，前端显示“实现目标未解析”。
    pub unresolved: Option<String>,
    pub ambiguous: bool,
}

impl JavaProject {
    pub fn from_paths(root: &Path, files: &[String]) -> Self {
        let mut project = Self {
            root: root.to_path_buf(),
            ..Self::default()
        };
        for file in files {
            let path = root.join(file);
            let Ok(source) = std::fs::read_to_string(&path) else {
                continue;
            };
            for mut class in parse_java_file(file, &source) {
                class.modified = modified_millis(&path);
                project.insert(class);
            }
        }
        project.jvm = JvmProject::from_root(root);
        project.merge_jvm_annotations();
        project.rebuild_index();
        project
    }

    #[cfg(test)]
    pub(crate) fn from_sources(sources: &[(&str, &str)]) -> Self {
        let mut project = Self::default();
        for (file, source) in sources {
            for class in parse_java_file(file, source) {
                project.insert(class);
            }
        }
        project.rebuild_index();
        project
    }

    fn insert(&mut self, class: JavaClass) {
        self.classes.insert(class.fqn.clone(), class);
    }

    /// 用编译后的注解事实补全源码注解。源码负责 raw/路径语义，字节码负责
    /// 常量、运行时保留注解和编译后仍存在的声明；两边都保留，避免单向覆盖。
    fn merge_jvm_annotations(&mut self) {
        let jvm = Arc::clone(&self.jvm);
        for class in self.classes.values_mut() {
            let Some(jvm_class) = jvm.class(&class.fqn) else {
                continue;
            };
            if class_bytecode_is_stale(class.modified, jvm_class.modified) {
                class.bytecode_stale = true;
                continue;
            }
            merge_annotations(&mut class.annotations, &jvm_class.annotations);
            for field in &mut class.fields {
                if let Some(jvm_field) = jvm_class
                    .fields
                    .iter()
                    .find(|jvm_field| jvm_field.name == field.name)
                {
                    merge_annotations(&mut field.annotations, &jvm_field.annotations);
                }
            }
            for method in &mut class.methods {
                let param_len = method.params.len();
                for jvm_method in jvm_class.methods.iter().filter(|jvm_method| {
                    jvm_method.name == method.name
                        && param_count(&jvm_method.descriptor) == param_len
                }) {
                    merge_annotations(&mut method.annotations, &jvm_method.annotations);
                    for (param, annotations) in
                        method.params.iter_mut().zip(&jvm_method.param_annotations)
                    {
                        merge_annotations(&mut param.annotations, annotations);
                    }
                }
            }
        }
    }

    fn rebuild_index(&mut self) {
        self.simple_index.clear();
        for class in self.classes.values() {
            self.simple_index
                .entry(class.simple.clone())
                .or_default()
                .push(class.fqn.clone());
        }
        for values in self.simple_index.values_mut() {
            values.sort();
            values.dedup();
        }
        let mut relations = Vec::new();
        for class in self.classes.values() {
            let mut raws: Vec<(String, &str)> = Vec::new();
            if let Some(parent) = &class.extends {
                raws.push((parent.clone(), "extends"));
            }
            for parent in &class.implements {
                raws.push((parent.clone(), "implements"));
            }
            for (raw, relation) in raws {
                let Some(parent) = self.resolve_type(&raw, class) else {
                    continue;
                };
                if parent.fqn == class.fqn {
                    continue;
                }
                relations.push(TypeRelation {
                    parent: parent.fqn.clone(),
                    child: class.fqn.clone(),
                    relation: relation.to_string(),
                    file: class.file.clone(),
                    line: class.line,
                    evidence: format!(
                        "{}:{} · {} {} {}",
                        class.file, class.line, class.simple, relation, raw
                    ),
                });
            }
        }
        self.type_relations = relations;
    }

    pub fn classes(&self) -> impl Iterator<Item = &JavaClass> {
        self.classes.values()
    }

    pub fn class(&self, fqn: &str) -> Option<&JavaClass> {
        self.classes.get(fqn)
    }

    pub fn method_cfg(&self, class_fqn: &str, method_name: &str) -> Option<CfgGraph> {
        self.classes
            .get(class_fqn)?
            .methods
            .iter()
            .find(|method| method.name == method_name)
            .map(|method| method.cfg.clone())
            .filter(|cfg| !cfg.nodes.is_empty())
    }

    /// 按方法声明行精确定位重载方法。Java 允许同名不同参，流程图展开必须
    /// 用目标声明行区分，否则 `run(turn, context)` 会错误展开成
    /// `run(turn, context, checkpoint)`，甚至被当成递归而截断。
    pub fn method_cfg_at(
        &self,
        class_fqn: &str,
        method_name: &str,
        line: usize,
    ) -> Option<CfgGraph> {
        self.classes
            .get(class_fqn)?
            .methods
            .iter()
            .find(|method| method.name == method_name && (line == 0 || method.line == line))
            .map(|method| method.cfg.clone())
            .filter(|cfg| !cfg.nodes.is_empty())
    }

    /// 源码类型关系中的全部实现/子类候选，按 BFS 传递处理接口继承。
    /// 不依赖 `.class`；同一个子类只保留最短证据路径。
    pub fn implementation_candidates(&self, parent_fqn: &str) -> Vec<ImplementationCandidate> {
        let mut queue = vec![(parent_fqn.to_string(), Vec::<TypeRelation>::new())];
        let mut seen = BTreeSet::new();
        seen.insert(parent_fqn.to_string());
        let mut found: BTreeMap<String, ImplementationCandidate> = BTreeMap::new();
        while let Some((current, path)) = queue.pop() {
            for relation in self
                .type_relations
                .iter()
                .filter(|relation| relation.parent == current)
            {
                let Some(child) = self.classes.get(&relation.child) else {
                    continue;
                };
                let mut next_path = path.clone();
                next_path.push(relation.clone());
                if child.kind != "interface" {
                    let evidence = next_path
                        .iter()
                        .map(|edge| edge.evidence.clone())
                        .collect::<Vec<_>>()
                        .join(" → ");
                    let confidence = if next_path.len() == 1 {
                        Confidence::Medium
                    } else {
                        Confidence::Low
                    };
                    found
                        .entry(child.fqn.clone())
                        .and_modify(|existing| {
                            if next_path.len() < existing.evidence.matches('→').count() + 1 {
                                existing.evidence = evidence.clone();
                                existing.confidence = confidence;
                            }
                        })
                        .or_insert_with(|| ImplementationCandidate {
                            class_fqn: child.fqn.clone(),
                            evidence: evidence.clone(),
                            relation: relation.relation.clone(),
                            confidence,
                            confidence_evidence: vec![evidence.clone()],
                        });
                }
                if seen.insert(child.fqn.clone()) {
                    queue.push((child.fqn.clone(), next_path));
                }
            }
        }
        let mut out = found.into_values().collect::<Vec<_>>();
        out.sort_by(|left, right| left.class_fqn.cmp(&right.class_fqn));
        out
    }

    /// 接口/父类型的候选实现，附带实例化或 Spring Bean 证据。
    ///
    /// `new` 和 Bean 注解只用于提高置信度，不做硬过滤：Spring 代理、反射和
    /// 条件装配都可能绕过静态实例化，多个候选必须继续保留。
    fn dispatch_candidates(&self, parent_fqn: &str) -> Vec<ImplementationCandidate> {
        let mut candidates = self.implementation_candidates(parent_fqn);
        for implementation in self.jvm.implementations(parent_fqn) {
            if candidates
                .iter()
                .any(|candidate| candidate.class_fqn == implementation.name)
            {
                continue;
            }
            if self.classes.contains_key(&implementation.name) {
                candidates.push(ImplementationCandidate {
                    class_fqn: implementation.name.clone(),
                    evidence: format!("JVM .class 索引 {}", implementation.class_file),
                    relation: "jvm_implements".to_string(),
                    confidence: Confidence::Low,
                    confidence_evidence: vec![format!(
                        "JVM .class 索引 {}",
                        implementation.class_file
                    )],
                });
            }
        }
        for candidate in &mut candidates {
            self.grade_implementation(candidate);
        }
        candidates.sort_by(|left, right| {
            right
                .confidence
                .cmp(&left.confidence)
                .then_with(|| left.class_fqn.cmp(&right.class_fqn))
        });
        candidates
    }

    /// `@Bean` 方法声明的返回类型也是可注入候选；它没有类级注解，
    /// 但比“仅类型关系”强。返回接口时仍要靠 `new`/其他证据定位实现。
    fn bean_method_evidence(&self, class_fqn: &str) -> Option<String> {
        for owner in self.classes.values() {
            for method in &owner.methods {
                if !method
                    .annotations
                    .iter()
                    .any(|annotation| annotation.name == "Bean")
                {
                    continue;
                }
                let Some(returned) = self.resolve_type(&method.return_type, owner) else {
                    continue;
                };
                if returned.fqn == class_fqn {
                    return Some(format!(
                        "@Bean {}() · {}:{}",
                        method.name, owner.file, method.line
                    ));
                }
            }
        }
        None
    }

    fn grade_implementation(&self, candidate: &mut ImplementationCandidate) {
        let Some(class) = self.classes.get(&candidate.class_fqn) else {
            return;
        };
        let mut signals = Vec::new();
        if let Some(site) = self.jvm.allocation_evidence(&candidate.class_fqn) {
            signals.push(format!("JVM 实例化 {site}"));
        }
        if let Some(bean) = self.bean_method_evidence(&candidate.class_fqn) {
            signals.push(bean);
        }
        if let Some(bean) = spring_bean_annotation(class) {
            signals.push(format!("Spring Bean @{bean}"));
        }
        if signals.is_empty() {
            let direct = candidate.evidence.matches('→').count() == 0;
            candidate.confidence = if direct {
                Confidence::Medium
            } else {
                Confidence::Low
            };
            signals.push("仅类型关系，未找到实例化证据".to_string());
        } else {
            candidate.confidence = Confidence::High;
        }
        candidate.evidence = format!("{} · {}", candidate.evidence, signals.join(" · "));
        candidate.confidence_evidence = signals;
    }

    /// 在类及其父类中按方法名、参数数量和可推断的实参类型匹配。
    /// 同名同参的候选会全部返回，由调用方标记歧义，不静默挑第一个。
    fn method_matches(
        &self,
        class: &JavaClass,
        name: &str,
        args: usize,
        arg_values: &[String],
    ) -> Vec<(&JavaClass, &JavaMethod)> {
        let mut queue = vec![class.fqn.clone()];
        let mut seen = BTreeSet::new();
        while let Some(current) = queue.pop() {
            if !seen.insert(current.clone()) {
                continue;
            }
            let Some(current_class) = self.classes.get(&current) else {
                continue;
            };
            let mut matches = current_class
                .methods
                .iter()
                .filter(|method| method.name == name && method_arity_matches(method, args))
                .filter(|method| method_score(method, arg_values) >= 0)
                .collect::<Vec<_>>();
            if !matches.is_empty() {
                matches.sort_by_key(|method| std::cmp::Reverse(method_score(method, arg_values)));
                return matches
                    .into_iter()
                    .map(|method| (current_class, method))
                    .collect();
            }
            for relation in &self.type_relations {
                if relation.child == current {
                    queue.push(relation.parent.clone());
                }
            }
        }
        Vec::new()
    }

    fn target_for_method(
        &self,
        class: &JavaClass,
        method: &JavaMethod,
        evidence: String,
        relation: &str,
        confidence: Confidence,
        inferred: bool,
    ) -> CfgTarget {
        CfgTarget {
            kind: "method".to_string(),
            class_fqn: class.fqn.clone(),
            class: class.simple.clone(),
            method: method.name.clone(),
            file: class.file.clone(),
            line: method.line,
            table: None,
            evidence,
            relation: relation.to_string(),
            confidence,
            inferred,
        }
    }

    /// 把 CFG 调用节点解析为“所有有证据的目标”。
    ///
    /// 1. 先按源码 `implements/extends` 找接口实现；
    /// 2. 再按方法名、参数数量和可推断实参类型匹配；
    /// 3. 多实现/多重重载全部返回，并标记 ambiguous；
    /// 4. `.class` 只在源码缺少候选时补充，不作为唯一依据。
    pub fn cfg_targets(&self, class_fqn: &str, method_name: &str, call: &CfgCall) -> CfgResolution {
        let mut resolution = CfgResolution::default();
        let Some(owner) = self.classes.get(class_fqn) else {
            return resolution;
        };
        let Some(owner_method) = owner
            .methods
            .iter()
            .find(|method| method.name == method_name)
        else {
            return resolution;
        };
        let Some(type_ref) = receiver_type(self, owner, owner_method, call.receiver.as_deref())
        else {
            // receiver 是静态导入、链式表达式或 JDK 调用时，不属于本仓库的
            // 接口/实现边界。这里不制造“未解析实现”节点，避免把
            // `StrUtil.blankToDefault`、`Objects.equals` 误报成业务链路断裂。
            return resolution;
        };
        let Some(class) = type_ref
            .resolved
            .as_ref()
            .and_then(|fqn| self.classes.get(fqn))
        else {
            // 同上的外部依赖边界：没有源码就没有可验证实现，交给整体
            // 影响覆盖度说明，而不是把每个工具类调用都标红。
            return resolution;
        };
        let direct_evidence = format!(
            "{}:{} · {}.{}",
            owner.file,
            call.line,
            type_ref
                .receiver
                .as_deref()
                .unwrap_or(owner.simple.as_str()),
            call.method
        );

        if is_mapper(class) {
            resolution.targets.push(CfgTarget {
                kind: "mapper".to_string(),
                class_fqn: class.fqn.clone(),
                class: class.simple.clone(),
                method: call.method.clone(),
                file: class.file.clone(),
                line: class.line,
                table: self.table_for_mapper(class).map(|table| table.name),
                evidence: format!("{direct_evidence} · Mapper 类型"),
                relation: "mapper".to_string(),
                confidence: Confidence::High,
                inferred: false,
            });
            return resolution;
        }
        if is_repository(class) {
            resolution.targets.push(CfgTarget {
                kind: "repository".to_string(),
                class_fqn: class.fqn.clone(),
                class: class.simple.clone(),
                method: call.method.clone(),
                file: class.file.clone(),
                line: class.line,
                table: self.table_for_mapper(class).map(|table| table.name),
                evidence: format!("{direct_evidence} · Repository 类型"),
                relation: "repository".to_string(),
                confidence: Confidence::High,
                inferred: false,
            });
            return resolution;
        }
        if is_feign(class) {
            resolution.targets.push(CfgTarget {
                kind: "external".to_string(),
                class_fqn: class.fqn.clone(),
                class: class.simple.clone(),
                method: call.method.clone(),
                file: class.file.clone(),
                line: class.line,
                table: None,
                evidence: format!("{direct_evidence} · Feign 接口"),
                relation: "feign".to_string(),
                confidence: Confidence::Medium,
                inferred: true,
            });
            return resolution;
        }

        if class.kind == "interface" {
            let candidates = self.dispatch_candidates(&class.fqn);
            let mut missing_methods = Vec::new();
            let mut seen_targets = BTreeSet::new();
            for candidate in &candidates {
                let Some(implementation) = self.classes.get(&candidate.class_fqn) else {
                    continue;
                };
                let matches =
                    self.method_matches(implementation, &call.method, call.args, &call.arg_values);
                if matches.is_empty() {
                    missing_methods.push(implementation.simple.clone());
                    continue;
                }
                for (method_owner, method) in matches {
                    let key = format!("{}#{}@{}", method_owner.fqn, method.name, method.line);
                    if !seen_targets.insert(key) {
                        continue;
                    }
                    resolution.targets.push(self.target_for_method(
                        method_owner,
                        method,
                        format!(
                            "{} · 接口 {} → 实现 {} · {}",
                            candidate.evidence,
                            class.simple,
                            implementation.simple,
                            candidate.relation
                        ),
                        &candidate.relation,
                        candidate.confidence,
                        true,
                    ));
                }
            }
            resolution.ambiguous = resolution.targets.len() > 1
                || resolution
                    .targets
                    .iter()
                    .map(|target| target.class_fqn.as_str())
                    .collect::<BTreeSet<_>>()
                    .len()
                    > 1;
            if resolution.targets.is_empty() {
                resolution.unresolved = Some(if candidates.is_empty() {
                    format!(
                        "接口 {}#{} 未找到源码实现（implements/extends）；快照也可能没有 .class",
                        class.simple, call.method
                    )
                } else {
                    format!(
                        "接口 {}#{} 有 {} 个实现候选，但没有匹配 {}({}) 的可执行方法：{}",
                        class.simple,
                        call.method,
                        candidates.len(),
                        call.method,
                        call.args,
                        missing_methods.join("、")
                    )
                });
            }
            return resolution;
        }

        if !is_service(class)
            && !is_controller(class)
            && !is_component(class)
            && class.fqn != owner.fqn
        {
            return resolution;
        }
        let matches = self.method_matches(class, &call.method, call.args, &call.arg_values);
        if matches.is_empty() {
            // 未限定 receiver 的 `success(...)` / `exception(...)` 是静态导入
            // 或继承来的工具方法，不在当前类体内；这不是业务实现断链。
            let unqualified = call
                .receiver
                .as_deref()
                .map(|receiver| receiver.trim().is_empty() || receiver.trim() == "this")
                .unwrap_or(true);
            if unqualified && class.fqn == owner.fqn {
                return resolution;
            }
            resolution.unresolved = Some(format!(
                "{}#{} 的方法签名未解析：没有匹配 {}({}) 的方法",
                class.simple, call.method, call.method, call.args
            ));
            return resolution;
        }
        for (method_owner, method) in matches {
            resolution.targets.push(self.target_for_method(
                method_owner,
                method,
                format!("{direct_evidence} · 源码方法签名"),
                "source_method",
                Confidence::High,
                false,
            ));
        }
        resolution.ambiguous = resolution.targets.len() > 1;
        if resolution.ambiguous {
            for target in &mut resolution.targets {
                target.confidence = Confidence::Low;
                target.inferred = true;
            }
        }
        resolution
    }

    /// 兼容旧调用：只有唯一目标时返回，歧义/未解析返回 None。
    pub fn cfg_target(
        &self,
        class_fqn: &str,
        method_name: &str,
        call: &CfgCall,
    ) -> Option<CfgTarget> {
        let resolution = self.cfg_targets(class_fqn, method_name, call);
        if resolution.targets.len() == 1 {
            resolution.targets.into_iter().next()
        } else {
            None
        }
    }

    /// 从变更方法反向查找能到达 HTTP Controller 的调用者。
    ///
    /// 只对与当前 frontier 同名的方法调用做解析，避免为整个仓库的每条
    /// 调用都重建一次调用图；返回所有命中的入口以及未能消歧的边界。
    pub fn reverse_entrypoints(&self, changed: &BTreeSet<String>) -> ReverseReachability {
        let entries = self.entries();
        let mut entry_map: BTreeMap<(String, String), ChainEntry> = BTreeMap::new();
        for entry in &entries {
            entry_map.insert(
                (entry.controller_fqn.clone(), entry.method.clone()),
                entry.clone(),
            );
        }
        let mut queue = Vec::new();
        let mut seen = BTreeSet::new();
        let mut unresolved = BTreeSet::new();
        for key in changed {
            if let Some(canonical) = self.canonical_method_key(key) {
                if seen.insert(canonical.clone()) {
                    queue.push(canonical);
                }
            } else {
                unresolved.insert(format!("变更符号 `{key}` 未映射到当前源码类"));
            }
        }
        let changed_keys = seen.clone();
        let mut reached = BTreeSet::new();
        while let Some(key) = queue.pop() {
            let Some((_class_fqn, method_name)) = key.rsplit_once('#') else {
                continue;
            };
            for class in self.classes.values() {
                for method in &class.methods {
                    let caller_key = format!("{}#{}", class.fqn, method.name);
                    if caller_key == key {
                        continue;
                    }
                    for cfg_node in &method.cfg.nodes {
                        for call in &cfg_node.calls {
                            if call.method != method_name {
                                continue;
                            }
                            let resolution = self.cfg_targets(&class.fqn, &method.name, call);
                            let matches_key = resolution.targets.iter().any(|target| {
                                format!("{}#{}", target.class_fqn, target.method) == key
                            });
                            if !matches_key {
                                if resolution.targets.is_empty()
                                    && let Some(reason) = &resolution.unresolved
                                {
                                    unresolved.insert(reason.clone());
                                }
                                continue;
                            }
                            if seen.insert(caller_key.clone()) {
                                queue.push(caller_key.clone());
                            }
                            if let Some(entry) =
                                entry_map.get(&(class.fqn.clone(), method.name.clone()))
                            {
                                reached.insert(entry.id.clone());
                            }
                            break;
                        }
                    }
                }
            }
        }
        for key in &changed_keys {
            let Some((class_fqn, method_name)) = key.rsplit_once('#') else {
                continue;
            };
            if let Some(entry) = entry_map.get(&(class_fqn.to_string(), method_name.to_string())) {
                reached.insert(entry.id.clone());
            }
        }
        let mut reached_entries = entries
            .into_iter()
            .filter(|entry| reached.contains(&entry.id))
            .collect::<Vec<_>>();
        reached_entries.sort_by(|left, right| left.id.cmp(&right.id));
        ReverseReachability {
            entries: reached_entries,
            complete: unresolved.is_empty(),
            unresolved: unresolved.into_iter().collect(),
            changed: changed_keys,
        }
    }

    fn canonical_method_key(&self, key: &str) -> Option<String> {
        let (class, method) = key.split_once('#')?;
        if class.is_empty() || method.is_empty() {
            return None;
        }
        if self.classes.contains_key(class) {
            return Some(format!("{class}#{method}"));
        }
        let simple = class.rsplit('.').next().unwrap_or(class);
        let fqns = self.simple_index.get(simple)?;
        if fqns.len() == 1 {
            Some(format!("{}#{method}", fqns[0]))
        } else {
            None
        }
    }

    pub fn entries(&self) -> Vec<ChainEntry> {
        let mut out = Vec::new();
        for class in self.classes.values() {
            if !is_controller(class) {
                continue;
            }
            let prefix = annotation(&class.annotations, "RequestMapping")
                .and_then(|ann| ann.values.first())
                .cloned()
                .unwrap_or_default();
            let feature = annotation(&class.annotations, "Tag")
                .and_then(|ann| ann.values.first())
                .cloned()
                .unwrap_or_else(|| {
                    class
                        .simple
                        .strip_suffix("Controller")
                        .unwrap_or(&class.simple)
                        .to_string()
                });
            for method in &class.methods {
                let Some((mapping, http_method)) = mapping_for_method(method) else {
                    continue;
                };
                let path = annotation(&method.annotations, mapping)
                    .and_then(|ann| ann.values.first())
                    .cloned()
                    .unwrap_or_default();
                let path = join_path(&prefix, &path);
                if method.name.ends_with("404") && path.contains("/**") {
                    continue;
                }
                out.push(ChainEntry {
                    id: format!("{} {}::{}", http_method, path, class.fqn),
                    http_method: http_method.to_string(),
                    path,
                    controller: class.simple.clone(),
                    controller_fqn: class.fqn.clone(),
                    method: method.name.clone(),
                    file: class.file.clone(),
                    line: method.line,
                    feature: feature.clone(),
                    business_goal: crate::frontend::story::goal_for_method(&method.name),
                    policy: entry_policy(class, method),
                });
            }
        }
        out.sort_by(|left, right| {
            left.path
                .cmp(&right.path)
                .then(left.http_method.cmp(&right.http_method))
                .then(left.controller.cmp(&right.controller))
        });
        out
    }

    pub fn chain(&self, entry_id: &str) -> Option<ChainView> {
        let entry = self
            .entries()
            .into_iter()
            .find(|item| item.id == entry_id)?;
        let class = self.classes.get(&entry.controller_fqn)?;
        let method = class
            .methods
            .iter()
            .find(|item| item.name == entry.method)?;
        let mut builder = ChainBuilder::new(self, entry.clone());
        builder.build(class, method);
        Some(builder.finish())
    }

    pub fn resolve_type(&self, raw: &str, context: &JavaClass) -> Option<&JavaClass> {
        let name = clean_type(raw);
        if name.is_empty() {
            return None;
        }
        if name.contains('.') {
            if let Some(class) = self.classes.get(&name) {
                return Some(class);
            }
            let same_package = format!("{}.{}", context.package, name);
            if let Some(class) = self.classes.get(&same_package) {
                return Some(class);
            }
            // 嵌套类型（例如 OtpService.IssuedChallenge）在索引里可能只保留
            // 外层类名作为前缀，按后缀唯一匹配，避免落到同名简单类上。
            if let Some(class) = self.resolve_qualified_suffix(&name) {
                return Some(class);
            }
            let simple = name.rsplit('.').next().unwrap_or(&name);
            return self.resolve_simple(simple, context);
        }
        self.resolve_simple(&name, context)
    }

    fn resolve_qualified_suffix(&self, name: &str) -> Option<&JavaClass> {
        let suffix = format!(".{name}");
        let candidates = self
            .classes
            .iter()
            .filter(|(fqn, _)| fqn.as_str() == name || fqn.ends_with(&suffix))
            .map(|(_, class)| class)
            .collect::<Vec<_>>();
        if candidates.len() == 1 {
            return candidates.first().copied();
        }
        None
    }

    fn resolve_simple(&self, name: &str, context: &JavaClass) -> Option<&JavaClass> {
        if let Some(fqn) = context.imports.get(name)
            && let Some(class) = self.classes.get(fqn)
        {
            return Some(class);
        }
        let same_package = format!("{}.{}", context.package, name);
        if let Some(class) = self.classes.get(&same_package) {
            return Some(class);
        }
        for package in &context.wildcard_imports {
            let fqn = format!("{package}.{name}");
            if let Some(class) = self.classes.get(&fqn) {
                return Some(class);
            }
        }
        let candidates = self.simple_index.get(name)?;
        if candidates.len() == 1 {
            return self.classes.get(&candidates[0]);
        }
        candidates.iter().find_map(|fqn| {
            self.classes
                .get(fqn)
                .filter(|class| class.package == context.package)
        })
    }

    fn mapper_entity(&self, class: &JavaClass) -> Option<String> {
        let mut raw = class.extends.as_deref();
        if raw.is_none() {
            raw = class
                .implements
                .iter()
                .find(|item| generic_args(item).is_some())
                .map(String::as_str);
        }
        generic_args(raw?)
    }

    fn table_for_mapper(&self, class: &JavaClass) -> Option<TableRef> {
        let entity = self.mapper_entity(class)?;
        if let Some(entity_class) = self.resolve_type(&entity, class) {
            let table = table_annotation(entity_class)
                .unwrap_or_else(|| snake_case(&strip_entity_suffix(&entity_class.simple)));
            return Some(TableRef {
                name: table,
                file: entity_class.file.clone(),
                line: entity_class.line,
            });
        }
        Some(TableRef {
            name: snake_case(&strip_entity_suffix(
                entity.rsplit('.').next().unwrap_or(&entity),
            )),
            file: class.file.clone(),
            line: class.line,
        })
    }

    fn method_for<'a>(
        &'a self,
        class: &'a JavaClass,
        name: &str,
        args: usize,
    ) -> Option<&'a JavaMethod> {
        class
            .methods
            .iter()
            .find(|method| method.name == name && method.params.len() == args)
            .or_else(|| class.methods.iter().find(|method| method.name == name))
    }

    /// 解析字符串字面量或类常量引用，例如 `GeoMqTopics.MONITOR_POOL_EXECUTE`。
    pub fn resolve_constant(&self, context: &JavaClass, expression: &str) -> Option<String> {
        let expression = expression.trim();
        if expression.is_empty() {
            return None;
        }
        if expression.starts_with('"') || expression.starts_with('\'') {
            return Some(decode_string_literal(expression));
        }
        if expression.starts_with("${") {
            return Some(expression.to_string());
        }
        if expression.contains('+') || expression.contains('(') {
            return None;
        }
        let (owner, field_name) = match expression.rsplit_once('.') {
            Some((owner, field)) => (Some(owner), field),
            None => (None, expression),
        };
        let class = match owner {
            Some(owner) => self.resolve_type(owner, context)?,
            None => context,
        };
        let field = class.fields.iter().find(|field| field.name == field_name)?;
        let value = field.value.as_deref()?;
        if value == expression {
            return None;
        }
        self.resolve_constant(class, value)
    }

    /// 扫描项目里的 MQ 监听注解，返回可与其他证据连接的消费者。
    pub fn mq_consumers(&self) -> Vec<MqConsumer> {
        let mut consumers = Vec::new();
        for class in self.classes.values() {
            for annotation in &class.annotations {
                if !is_listener_annotation(&annotation.name) {
                    continue;
                }
                let method = class
                    .methods
                    .iter()
                    .find(|method| {
                        matches!(
                            method.name.as_str(),
                            "onMessage" | "consume" | "handleMessage" | "receive"
                        )
                    })
                    .or_else(|| class.methods.first());
                consumers.push(MqConsumer {
                    fqn: class.fqn.clone(),
                    class: class.simple.clone(),
                    method: method.map(|method| method.name.clone()).unwrap_or_default(),
                    file: class.file.clone(),
                    line: method.map(|method| method.line).unwrap_or(class.line),
                    topic: annotation_topic(self, class, annotation),
                    group: annotation_group(self, class, annotation),
                    annotation: annotation.name.clone(),
                });
            }
            for method in &class.methods {
                for annotation in &method.annotations {
                    if !is_listener_annotation(&annotation.name) {
                        continue;
                    }
                    consumers.push(MqConsumer {
                        fqn: class.fqn.clone(),
                        class: class.simple.clone(),
                        method: method.name.clone(),
                        file: class.file.clone(),
                        line: method.line,
                        topic: annotation_topic(self, class, annotation),
                        group: annotation_group(self, class, annotation),
                        annotation: annotation.name.clone(),
                    });
                }
            }
        }
        consumers.sort_by(|left, right| {
            left.file
                .cmp(&right.file)
                .then(left.line.cmp(&right.line))
                .then(left.method.cmp(&right.method))
        });
        consumers.dedup_by(|left, right| {
            left.fqn == right.fqn
                && left.method == right.method
                && left.annotation == right.annotation
        });
        consumers
    }
}

struct TableRef {
    name: String,
    file: String,
    line: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct MqConsumer {
    pub fqn: String,
    pub class: String,
    pub method: String,
    pub file: String,
    pub line: usize,
    pub topic: String,
    pub group: String,
    pub annotation: String,
}

#[derive(Clone, Debug)]
struct MqProduced {
    node_id: String,
    topic: String,
}

struct ChainBuilder<'a> {
    project: &'a JavaProject,
    entry: ChainEntry,
    nodes: BTreeMap<String, ChainNode>,
    edges: Vec<ChainEdge>,
    edge_keys: HashSet<(String, String, String)>,
    tables: BTreeSet<String>,
    side_effects: BTreeSet<String>,
    unresolved: BTreeSet<String>,
    jvm: BTreeMap<String, JvmInfo>,
    method_info: BTreeMap<String, MethodInfo>,
    mq_produced: Vec<MqProduced>,
    visited: HashSet<String>,
    stack: HashSet<String>,
}

impl<'a> ChainBuilder<'a> {
    fn new(project: &'a JavaProject, entry: ChainEntry) -> Self {
        Self {
            project,
            entry,
            nodes: BTreeMap::new(),
            edges: Vec::new(),
            edge_keys: HashSet::new(),
            tables: BTreeSet::new(),
            side_effects: BTreeSet::new(),
            unresolved: BTreeSet::new(),
            jvm: BTreeMap::new(),
            method_info: BTreeMap::new(),
            mq_produced: Vec::new(),
            visited: HashSet::new(),
            stack: HashSet::new(),
        }
    }

    fn build(&mut self, class: &JavaClass, method: &JavaMethod) {
        let entry_node = "entry".to_string();
        self.add_node(ChainNode {
            id: entry_node.clone(),
            kind: "entry".to_string(),
            label: format!("{} {}", self.entry.http_method, self.entry.path),
            detail: format!(
                "{} · {}#{}",
                self.entry.feature, self.entry.controller, self.entry.method
            ),
            file: self.entry.file.clone(),
            line: self.entry.line,
            confidence: 1.0,
            status: "resolved".to_string(),
        });
        self.record_jvm(&entry_node, class, &method.name, method.params.len());
        self.visit_method(class, method, 0, Some((&entry_node, "ENTRY")));
    }

    fn visit_method(
        &mut self,
        class: &JavaClass,
        method: &JavaMethod,
        depth: usize,
        parent: Option<(&str, &str)>,
    ) {
        self.visit_method_with_confidence(class, method, depth, parent, None, Confidence::High);
    }

    #[allow(clippy::too_many_arguments)]
    fn visit_method_with_confidence(
        &mut self,
        class: &JavaClass,
        method: &JavaMethod,
        depth: usize,
        parent: Option<(&str, &str)>,
        relation_evidence: Option<&str>,
        confidence: Confidence,
    ) {
        if depth > 8 || self.nodes.len() > 320 {
            return;
        }
        let id = method_node_id(&class.fqn, &method.name);
        let line = if method.line > 0 {
            method.line
        } else {
            self.project
                .jvm
                .method(&class.fqn, &method.name, method.params.len())
                .map(|jvm| jvm.line)
                .unwrap_or(0)
        };
        self.record_jvm(&id, class, &method.name, method.params.len());
        self.method_info
            .entry(id.clone())
            .or_insert_with(|| MethodInfo {
                params: method
                    .params
                    .iter()
                    .map(|param| format!("{}: {}", param.name, param.ty))
                    .collect(),
                returns: method.return_type.clone(),
                branches: method.branches.clone(),
            });
        self.add_node(ChainNode {
            id: id.clone(),
            kind: "method".to_string(),
            label: format!("{}.{}", class.simple, method.name),
            detail: relation_evidence
                .map(|evidence| format!("{} · {}", class.fqn, evidence))
                .unwrap_or_else(|| class.fqn.clone()),
            file: class.file.clone(),
            line,
            confidence: confidence.weight(),
            status: "resolved".to_string(),
        });
        if let Some((from, kind)) = parent {
            self.add_edge(
                from,
                &id,
                kind,
                relation_evidence
                    .map(|evidence| format!("{}:{} · {}", class.file, line, evidence))
                    .unwrap_or_else(|| format!("{}:{}", class.file, line)),
                confidence.weight(),
            );
        }
        if !self.visited.insert(id.clone()) {
            return;
        }
        self.stack.insert(id.clone());
        let jvm_calls = self
            .project
            .jvm
            .method(&class.fqn, &method.name, method.params.len())
            .map(|method| method.calls.clone())
            .unwrap_or_default();
        for call in &method.calls {
            let Some(type_ref) =
                receiver_type(self.project, class, method, call.receiver.as_deref())
            else {
                continue;
            };
            let jvm_call = jvm_calls.iter().find(|jvm_call| {
                jvm_call.name == call.method && param_count(&jvm_call.descriptor) == call.args
            });
            self.visit_call(class, &id, &type_ref, call, jvm_call, method, depth + 1);
        }
        self.stack.remove(&id);
    }

    #[allow(clippy::too_many_arguments)]
    fn visit_call(
        &mut self,
        current_class: &JavaClass,
        current_id: &str,
        type_ref: &TypeRef,
        call: &JavaCall,
        jvm_call: Option<&JvmCall>,
        method: &JavaMethod,
        depth: usize,
    ) {
        let mut evidence = format!(
            "{}:{} · {}.{}",
            current_class.file,
            call.line,
            type_ref
                .receiver
                .as_deref()
                .unwrap_or(current_class.simple.as_str()),
            call.method
        );
        if let Some(jvm_call) = jvm_call {
            evidence.push_str(&format!(
                " · JVM {} {}:{}{}",
                jvm_call.opcode, jvm_call.owner, jvm_call.name, jvm_call.descriptor
            ));
        }

        if self.add_mq_producer(current_class, current_id, type_ref, call, method) {
            return;
        }

        if is_redis_type(&type_ref.raw) {
            if !matches!(
                call.method.as_str(),
                "opsForValue" | "opsForHash" | "opsForList" | "opsForSet"
            ) {
                let effect = format!("Redis {}", call.method);
                self.side_effects.insert(effect.clone());
                let node_id = format!("cache:{}", call.method);
                self.add_node(ChainNode {
                    id: node_id.clone(),
                    kind: "cache".to_string(),
                    label: effect,
                    detail: format!("缓存操作 · {}", type_ref.raw),
                    file: current_class.file.clone(),
                    line: call.line,
                    confidence: 0.85,
                    status: "resolved".to_string(),
                });
                self.add_edge(current_id, &node_id, "CACHES", evidence, 0.85);
            }
            return;
        }

        if type_ref
            .receiver
            .as_deref()
            .is_some_and(|receiver| receiver.contains(')'))
        {
            return;
        }
        let Some(class) = type_ref
            .resolved
            .as_ref()
            .and_then(|fqn| self.project.classes.get(fqn))
        else {
            return;
        };

        if is_mapper(class) {
            self.add_mapper(current_class, current_id, class, call, &evidence);
            return;
        }
        if is_repository(class) {
            self.add_repository(current_class, current_id, class, call, &evidence);
            return;
        }
        if is_feign(class) {
            let effect = format!("外部服务 {}", class.simple);
            self.side_effects.insert(effect.clone());
            let node_id = format!("external:{}", class.fqn);
            self.add_node(ChainNode {
                id: node_id.clone(),
                kind: "external".to_string(),
                label: effect,
                detail: class.fqn.clone(),
                file: class.file.clone(),
                line: class.line,
                confidence: 0.8,
                status: "resolved".to_string(),
            });
            self.add_edge(current_id, &node_id, "EXTERNAL", evidence, 0.8);
            return;
        }

        if class.kind == "interface" {
            // 保留显式接口节点：调用链应显示 Controller → 接口声明 → 实现，
            // 而不是把实现直接挂到 Controller 上。
            let interface_line = class
                .methods
                .iter()
                .find(|method| method.name == call.method)
                .map(|method| method.line)
                .unwrap_or(class.line);
            let interface_id = method_node_id(&class.fqn, &call.method);
            self.add_node(ChainNode {
                id: interface_id.clone(),
                kind: "method".to_string(),
                label: format!("{}.{}", class.simple, call.method),
                detail: format!("接口声明 · {}:{}", class.file, interface_line),
                file: class.file.clone(),
                line: interface_line,
                confidence: 0.9,
                status: "resolved".to_string(),
            });
            self.add_edge(
                current_id,
                &interface_id,
                "CALL_INTERFACE",
                evidence.clone(),
                0.72,
            );
            let implementations = self.project.dispatch_candidates(&class.fqn);
            let mut dispatched = false;
            let mut missing = Vec::new();
            for candidate in implementations {
                let implementation = candidate.class_fqn;
                let evidence = candidate.evidence;
                let confidence = candidate.confidence;
                let Some(implementation_class) = self.project.classes.get(&implementation) else {
                    continue;
                };
                let matches = self.project.method_matches(
                    implementation_class,
                    &call.method,
                    call.args,
                    &call.arg_values,
                );
                if matches.is_empty() {
                    missing.push(implementation_class.simple.clone());
                    continue;
                }
                for (target_owner, target) in matches {
                    self.unresolved
                        .remove(&format!("{}.{}", class.simple, call.method));
                    self.visit_method_with_confidence(
                        target_owner,
                        target,
                        depth,
                        Some((&interface_id, "CALL_IMPL")),
                        Some(evidence.as_str()),
                        confidence,
                    );
                    if let Some((_, node)) = self.nodes.iter_mut().find(|(_, node)| {
                        node.id == method_node_id(&target_owner.fqn, &target.name)
                    }) {
                        node.detail = format!(
                            "{} · 接口 {} 的实现依据：{}",
                            target_owner.fqn, class.simple, evidence
                        );
                    }
                    dispatched = true;
                }
            }
            if dispatched {
                return;
            }
            let reason = if missing.is_empty() {
                format!(
                    "接口 {}#{} 未找到源码 implements/extends 实现或 .class 证据",
                    class.simple, call.method
                )
            } else {
                format!(
                    "接口 {}#{} 的实现候选（{}）没有匹配 {}({}) 的方法",
                    class.simple,
                    call.method,
                    missing.join("、"),
                    call.method,
                    call.args
                )
            };
            self.unresolved
                .insert(format!("{}#{} 实现未解析", class.simple, call.method));
            let node_id = format!("unresolved:{}#{}", class.fqn, call.method);
            self.add_node(ChainNode {
                id: node_id.clone(),
                kind: "unresolved".to_string(),
                label: format!("实现目标未解析 · {}.{}", class.simple, call.method),
                detail: reason,
                file: class.file.clone(),
                line: call.line,
                confidence: 0.0,
                status: "unresolved".to_string(),
            });
            self.add_edge(current_id, &node_id, "UNRESOLVED", evidence, 0.0);
            return;
        }

        let Some(target) = self.project.method_for(class, &call.method, call.args) else {
            let unqualified = call
                .receiver
                .as_deref()
                .map(|receiver| receiver.trim().is_empty() || receiver.trim() == "this")
                .unwrap_or(true);
            if unqualified && class.fqn == current_class.fqn {
                return;
            }
            if class.kind != "record"
                && (is_service(class) || is_controller(class) || is_component(class))
            {
                let label = format!("{}.{}", class.simple, call.method);
                self.unresolved.insert(label.clone());
                let node_id = format!("unresolved:{}#{}", class.fqn, call.method);
                self.add_node(ChainNode {
                    id: node_id.clone(),
                    kind: "unresolved".to_string(),
                    label,
                    detail: "方法未在当前源码中解析到".to_string(),
                    file: class.file.clone(),
                    line: call.line,
                    confidence: 0.0,
                    status: "unresolved".to_string(),
                });
                self.add_edge(current_id, &node_id, "UNRESOLVED", evidence, 0.0);
            }
            return;
        };

        if !is_service(class)
            && !is_controller(class)
            && !is_component(class)
            && class.fqn != current_class.fqn
        {
            return;
        }

        let target_id = method_node_id(&class.fqn, &target.name);
        self.add_edge(current_id, &target_id, "CALL", evidence, 0.9);
        self.visit_method(class, target, depth, Some((current_id, "CALL")));
    }

    fn add_mapper(
        &mut self,
        _current_class: &JavaClass,
        current_id: &str,
        mapper: &JavaClass,
        call: &JavaCall,
        evidence: &str,
    ) {
        let table = self.project.table_for_mapper(mapper);
        let mapper_line = mapper
            .methods
            .iter()
            .find(|method| method.name == call.method)
            .map(|method| method.line)
            .unwrap_or(mapper.line);
        let mapper_id = format!("mapper:{}#{}", mapper.fqn, call.method);
        let label = format!("{}.{}", mapper.simple, call.method);
        self.add_node(ChainNode {
            id: mapper_id.clone(),
            kind: "mapper".to_string(),
            label,
            detail: table
                .as_ref()
                .map(|table| format!("Mapper → {}", table.name))
                .unwrap_or_else(|| "Mapper（表名未解析）".to_string()),
            file: mapper.file.clone(),
            line: mapper_line,
            confidence: 0.9,
            status: "resolved".to_string(),
        });
        self.record_jvm(&mapper_id, mapper, &call.method, call.args);
        self.add_edge(current_id, &mapper_id, "CALL", evidence.to_string(), 0.9);
        if let Some(table) = table {
            self.tables.insert(table.name.clone());
            let table_id = format!("table:{}", table.name);
            self.add_node(ChainNode {
                id: table_id.clone(),
                kind: "table".to_string(),
                label: table.name,
                detail: "数据库表".to_string(),
                file: table.file,
                line: table.line,
                confidence: 0.9,
                status: "resolved".to_string(),
            });
            let kind = if mapper_method_writes(mapper, &call.method) {
                "WRITES"
            } else {
                "READS"
            };
            self.add_edge(&mapper_id, &table_id, kind, evidence.to_string(), 0.9);
        } else {
            let label = format!("{}.{} 的表名未解析", mapper.simple, call.method);
            self.unresolved.insert(label.clone());
        }
    }

    fn add_repository(
        &mut self,
        _current_class: &JavaClass,
        current_id: &str,
        repository: &JavaClass,
        call: &JavaCall,
        evidence: &str,
    ) {
        let table = self.project.table_for_mapper(repository);
        let repo_line = repository
            .methods
            .iter()
            .find(|method| method.name == call.method)
            .map(|method| method.line)
            .unwrap_or(repository.line);
        let repo_id = format!("repository:{}#{}", repository.fqn, call.method);
        let label = format!("{}.{}", repository.simple, call.method);
        self.add_node(ChainNode {
            id: repo_id.clone(),
            kind: "repository".to_string(),
            label,
            detail: table
                .as_ref()
                .map(|table| format!("Repository → {}", table.name))
                .unwrap_or_else(|| "Repository（表名未解析）".to_string()),
            file: repository.file.clone(),
            line: repo_line,
            confidence: 0.85,
            status: "resolved".to_string(),
        });
        self.record_jvm(&repo_id, repository, &call.method, call.args);
        self.add_edge(current_id, &repo_id, "CALL", evidence.to_string(), 0.85);
        if let Some(table) = table {
            self.tables.insert(table.name.clone());
            let table_id = format!("table:{}", table.name);
            self.add_node(ChainNode {
                id: table_id.clone(),
                kind: "table".to_string(),
                label: table.name,
                detail: "数据库表".to_string(),
                file: table.file,
                line: table.line,
                confidence: 0.85,
                status: "resolved".to_string(),
            });
            let kind = if mapper_method_writes(repository, &call.method) {
                "WRITES"
            } else {
                "READS"
            };
            self.add_edge(&repo_id, &table_id, kind, evidence.to_string(), 0.85);
        }
    }

    fn add_mq_producer(
        &mut self,
        current_class: &JavaClass,
        current_id: &str,
        type_ref: &TypeRef,
        call: &JavaCall,
        method: &JavaMethod,
    ) -> bool {
        let template = is_mq_template(&type_ref.raw);
        let direct = template || is_mq_producer_class(&type_ref.raw, &call.method);
        let outbox = is_outbox_service(&type_ref.raw) && call.method == "publish";
        if !direct && !outbox {
            return false;
        }
        // 自定义 Producer 已经产出 topic 语义节点；内部 RocketMQTemplate 调用
        // 不需要再生成一个“topic 未解析”的重复节点。
        let producer_impl = current_class.simple.to_ascii_lowercase();
        if template && (producer_impl.contains("producer") || producer_impl.contains("outbox")) {
            return true;
        }
        let aggregate = call
            .arg_values
            .first()
            .map(|value| display_value(value))
            .unwrap_or_default();
        let event_type = call
            .arg_values
            .get(2)
            .map(|value| display_value(value))
            .unwrap_or_default();
        let topic = if outbox {
            String::new()
        } else {
            call.arg_values
                .first()
                .and_then(|value| self.project.resolve_constant(current_class, value))
                .unwrap_or_default()
        };
        let payload_arg = if outbox {
            call.arg_values.get(3).or_else(|| call.arg_values.get(1))
        } else if call.arg_values.len() > 1 {
            call.arg_values.last()
        } else {
            call.arg_values.first()
        };
        let message = payload_arg
            .map(|value| message_type(value, method))
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "未解析".to_string());
        let label = if outbox {
            "发布 Outbox 事件".to_string()
        } else if topic.is_empty() {
            format!("发送 MQ · {}", call.method)
        } else {
            format!("发送 {}", topic)
        };
        let detail = if outbox {
            format!(
                "topic: 未解析（由 Outbox 投递时决定） · 聚合: {} · 事件类型: {} · 载荷: {} · {}.{}",
                if aggregate.is_empty() {
                    "未解析"
                } else {
                    &aggregate
                },
                if event_type.is_empty() {
                    "未解析"
                } else {
                    &event_type
                },
                message,
                type_ref.raw,
                call.method
            )
        } else {
            format!(
                "topic: {} · 消息体: {} · {}.{}",
                if topic.is_empty() {
                    "未解析"
                } else {
                    &topic
                },
                message,
                type_ref.raw,
                call.method
            )
        };
        let node_id = format!("mq:{}:{}:{}", current_class.file, call.line, call.method);
        self.add_node(ChainNode {
            id: node_id.clone(),
            kind: "mq".to_string(),
            label,
            detail,
            file: current_class.file.clone(),
            line: call.line,
            confidence: if topic.is_empty() { 0.62 } else { 0.86 },
            status: "resolved".to_string(),
        });
        self.add_edge(
            current_id,
            &node_id,
            "PUBLISHES",
            format!(
                "{}:{} · {}.{} · {}",
                current_class.file,
                call.line,
                type_ref.raw,
                call.method,
                if topic.is_empty() {
                    "topic 未解析"
                } else {
                    &topic
                }
            ),
            if topic.is_empty() { 0.62 } else { 0.86 },
        );
        self.side_effects.insert(if outbox {
            format!(
                "Outbox 事件 {}",
                if event_type.is_empty() {
                    "未解析"
                } else {
                    &event_type
                }
            )
        } else if topic.is_empty() {
            "MQ 生产（topic 待确认）".to_string()
        } else {
            format!("MQ 生产 {topic}")
        });
        if !topic.is_empty() {
            self.mq_produced.push(MqProduced { node_id, topic });
        }
        // 自定义 Producer/Outbox 继续解析内部实现；框架 Template 直接是叶子节点。
        !direct
    }

    fn attach_mq_consumers(&mut self) {
        if self.mq_produced.is_empty() {
            return;
        }
        let consumers = self.project.mq_consumers();
        let mut gaps = HashSet::new();
        let produced = std::mem::take(&mut self.mq_produced);
        for item in produced {
            let matched: Vec<&MqConsumer> = consumers
                .iter()
                .filter(|consumer| consumer.topic == item.topic)
                .collect();
            if matched.is_empty() {
                if !gaps.insert(item.topic.clone()) {
                    continue;
                }
                let node_id = format!("consumer_gap:{}", item.topic);
                self.unresolved.insert(format!(
                    "消费者未解析 · topic {} · 当前仓库没有匹配的监听注解",
                    item.topic
                ));
                self.add_node(ChainNode {
                    id: node_id.clone(),
                    kind: "consumer_gap".to_string(),
                    label: "消费者未解析".to_string(),
                    detail: format!(
                        "topic: {} · 当前仓库未找到 @KafkaListener/@RocketMQMessageListener 等监听注解",
                        item.topic
                    ),
                    file: String::new(),
                    line: 0,
                    confidence: 0.35,
                    status: "unresolved".to_string(),
                });
                self.add_edge(
                    &item.node_id,
                    &node_id,
                    "CONSUMES",
                    format!("topic {} · 消费者跨仓库或未接入索引", item.topic),
                    0.35,
                );
                continue;
            }
            for consumer in matched {
                let node_id = format!(
                    "consumer:{}:{}:{}",
                    consumer.fqn, consumer.method, item.topic
                );
                self.add_node(ChainNode {
                    id: node_id.clone(),
                    kind: "consumer".to_string(),
                    label: format!("消费 {}", item.topic),
                    detail: format!(
                        "topic: {} · group: {} · {}#{} · @{}",
                        item.topic,
                        if consumer.group.is_empty() {
                            "未解析"
                        } else {
                            &consumer.group
                        },
                        consumer.class,
                        consumer.method,
                        consumer.annotation
                    ),
                    file: consumer.file.clone(),
                    line: consumer.line,
                    confidence: 0.85,
                    status: "resolved".to_string(),
                });
                self.add_edge(
                    &item.node_id,
                    &node_id,
                    "CONSUMES",
                    format!(
                        "topic {} · {}:{} · @{}",
                        item.topic, consumer.file, consumer.line, consumer.annotation
                    ),
                    0.85,
                );
            }
        }
    }

    fn record_jvm(&mut self, id: &str, class: &JavaClass, method: &str, args: usize) {
        let info = self
            .project
            .jvm
            .method(&class.fqn, method, args)
            .map(|jvm| JvmInfo {
                signature: jvm.signature.clone(),
                descriptor: jvm.descriptor.clone(),
                class_file: self
                    .project
                    .jvm
                    .class(&class.fqn)
                    .map(|class| class.class_file.clone())
                    .unwrap_or_default(),
                line: jvm.line,
            });
        if let Some(info) = info {
            self.jvm.insert(id.to_string(), info);
        }
    }

    fn add_node(&mut self, node: ChainNode) {
        self.nodes.entry(node.id.clone()).or_insert(node);
    }

    fn add_edge(&mut self, from: &str, to: &str, kind: &str, evidence: String, confidence: f64) {
        let key = (from.to_string(), to.to_string(), kind.to_string());
        if !self.edge_keys.insert(key) {
            return;
        }
        self.edges.push(ChainEdge {
            from: from.to_string(),
            to: to.to_string(),
            kind: kind.to_string(),
            evidence,
            confidence,
        });
    }

    fn finish(mut self) -> ChainView {
        self.attach_mq_consumers();
        let entry = self.entry;
        let nodes: Vec<ChainNode> = self.nodes.into_values().collect();
        let edges = self.edges;
        // `tables` 只说明触达了哪张表，真正有副作用的写操作还要汇总到
        // `side_effects`，否则调用方容易把只读链路和写链路混为一谈。
        for edge in &edges {
            if edge.kind == "WRITES"
                && let Some(node) = nodes.iter().find(|node| node.id == edge.to)
            {
                self.side_effects.insert(format!("写表 {}", node.label));
            }
        }
        let method_info = self.method_info;
        let story = crate::frontend::story::build(&entry, &nodes, &edges, &method_info);
        ChainView {
            entry,
            nodes,
            edges,
            tables: self.tables.into_iter().collect(),
            side_effects: self.side_effects.into_iter().collect(),
            unresolved: self.unresolved.into_iter().collect(),
            jvm: self.jvm,
            jvm_classes: self.project.jvm.len(),
            method_info,
            story,
        }
    }
}

fn method_arity_matches(method: &JavaMethod, args: usize) -> bool {
    if method.params.len() == args {
        return true;
    }
    method
        .params
        .last()
        .is_some_and(|param| param.ty.contains("...") && args + 1 >= method.params.len())
}

fn arg_kind(value: &str) -> Option<&'static str> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    if value == "null" {
        return Some("null");
    }
    if (value.starts_with('"') && value.ends_with('"'))
        || (value.starts_with('\'') && value.ends_with('\''))
    {
        return Some("string");
    }
    if value == "true" || value == "false" {
        return Some("boolean");
    }
    if value.parse::<i64>().is_ok() || value.parse::<f64>().is_ok() {
        return Some("number");
    }
    if value.starts_with("new ") {
        return Some("object");
    }
    None
}

fn param_accepts(param: &str, kind: &str) -> bool {
    let param = clean_type(param).to_ascii_lowercase();
    match kind {
        "null" => true,
        "string" => param.contains("string") || param.contains("charsequence") || param == "object",
        "boolean" => {
            param == "boolean" || param == "bool" || param.contains("boolean") || param == "object"
        }
        "number" => {
            param.contains("int")
                || param.contains("long")
                || param.contains("double")
                || param.contains("float")
                || param.contains("short")
                || param.contains("byte")
                || param.contains("number")
                || param == "object"
        }
        "object" => param == "object" || param.contains('.') || !param.is_empty(),
        _ => true,
    }
}

fn method_score(method: &JavaMethod, arg_values: &[String]) -> i32 {
    let mut score = 0;
    for (index, value) in arg_values.iter().enumerate() {
        let Some(param) = method.params.get(index) else {
            break;
        };
        if let Some(kind) = arg_kind(value) {
            score += if param_accepts(&param.ty, kind) {
                2
            } else {
                -3
            };
        }
    }
    score
}

struct TypeRef {
    raw: String,
    receiver: Option<String>,
    resolved: Option<String>,
}

fn receiver_type(
    project: &JavaProject,
    class: &JavaClass,
    method: &JavaMethod,
    receiver: Option<&str>,
) -> Option<TypeRef> {
    let Some(receiver) = receiver else {
        return Some(TypeRef {
            raw: class.fqn.clone(),
            receiver: None,
            resolved: Some(class.fqn.clone()),
        });
    };
    let mut text = receiver.trim();
    if text.is_empty() || text == "this" {
        return Some(TypeRef {
            raw: class.fqn.clone(),
            receiver: None,
            resolved: Some(class.fqn.clone()),
        });
    }
    if let Some(rest) = text.strip_prefix("this.") {
        text = rest;
    }
    if let Some(rest) = text.strip_prefix("new ") {
        let raw = clean_type(rest);
        let resolved = project
            .resolve_type(&raw, class)
            .map(|item| item.fqn.clone());
        return Some(TypeRef {
            raw,
            receiver: Some(receiver.to_string()),
            resolved,
        });
    }
    let head = text.split(['.', '(']).next().unwrap_or(text).trim();
    if head == "super" {
        let raw = class.extends.clone()?;
        let resolved = project
            .resolve_type(&raw, class)
            .map(|item| item.fqn.clone());
        return Some(TypeRef {
            raw,
            receiver: Some(receiver.to_string()),
            resolved,
        });
    }
    if let Some(param) = method.params.iter().find(|param| param.name == head) {
        return Some(TypeRef {
            raw: param.ty.clone(),
            receiver: Some(receiver.to_string()),
            resolved: project
                .resolve_type(&param.ty, class)
                .map(|item| item.fqn.clone()),
        });
    }
    if let Some(local) = method.locals.iter().rev().find(|local| local.name == head) {
        return Some(TypeRef {
            raw: local.ty.clone(),
            receiver: Some(receiver.to_string()),
            resolved: project
                .resolve_type(&local.ty, class)
                .map(|item| item.fqn.clone()),
        });
    }
    if let Some(field) = class.fields.iter().find(|field| field.name == head) {
        return Some(TypeRef {
            raw: field.ty.clone(),
            receiver: Some(receiver.to_string()),
            resolved: project
                .resolve_type(&field.ty, class)
                .map(|item| item.fqn.clone()),
        });
    }
    if let Some(target) = project.resolve_simple(head, class) {
        return Some(TypeRef {
            raw: head.to_string(),
            receiver: Some(receiver.to_string()),
            resolved: Some(target.fqn.clone()),
        });
    }
    Some(TypeRef {
        raw: head.to_string(),
        receiver: Some(receiver.to_string()),
        resolved: None,
    })
}

fn is_listener_annotation(name: &str) -> bool {
    matches!(
        name,
        "KafkaListener"
            | "RocketMQMessageListener"
            | "RabbitListener"
            | "JmsListener"
            | "StreamListener"
    )
}

fn annotation_topic(project: &JavaProject, class: &JavaClass, annotation: &Annotation) -> String {
    for key in ["topic", "topics", "queue", "queues", "destination"] {
        if let Some(expression) = annotation_value_expression(&annotation.raw, key) {
            if let Some(value) = project.resolve_constant(class, &expression) {
                return value;
            }
            return display_value(&expression);
        }
    }
    annotation.values.first().cloned().unwrap_or_default()
}

fn annotation_group(project: &JavaProject, class: &JavaClass, annotation: &Annotation) -> String {
    for key in ["consumerGroup", "groupId", "group", "containerGroup"] {
        if let Some(expression) = annotation_value_expression(&annotation.raw, key) {
            if let Some(value) = project.resolve_constant(class, &expression) {
                return value;
            }
            return display_value(&expression);
        }
    }
    String::new()
}

fn annotation_value_expression(raw: &str, key: &str) -> Option<String> {
    let mut search_from = 0usize;
    while let Some(relative) = raw[search_from..].find(key) {
        let position = search_from + relative;
        let before = raw[..position].chars().next_back();
        if before.is_some_and(|ch| ch.is_alphanumeric() || ch == '_') {
            search_from = position + key.len();
            continue;
        }
        let rest = raw[position + key.len()..].trim_start();
        let Some(rest) = rest.strip_prefix('=') else {
            search_from = position + key.len();
            continue;
        };
        let rest = rest.trim_start();
        let rest = rest.strip_prefix('{').unwrap_or(rest).trim_start();
        let end = rest
            .char_indices()
            .find(|(_, ch)| matches!(ch, ',' | ')' | '}'))
            .map(|(index, _)| index)
            .unwrap_or(rest.len());
        let expression = rest[..end].trim();
        if !expression.is_empty() {
            return Some(expression.to_string());
        }
        search_from = position + key.len();
    }
    None
}

fn parse_java_file(file: &str, source: &str) -> Vec<JavaClass> {
    let mut parser = Parser::new();
    let language: tree_sitter::Language = tree_sitter_java::LANGUAGE.into();
    if parser.set_language(&language).is_err() {
        return Vec::new();
    }
    let Some(tree) = parser.parse(source, None) else {
        return Vec::new();
    };
    let root = tree.root_node();
    let package = root
        .children(&mut root.walk())
        .find(|node| node.kind() == "package_declaration")
        .and_then(|node| node.utf8_text(source.as_bytes()).ok())
        .map(|text| {
            text.trim()
                .trim_start_matches("package")
                .trim()
                .trim_end_matches(';')
                .trim()
                .to_string()
        })
        .unwrap_or_default();
    let imports = parse_imports(root, source);
    let mut classes = Vec::new();
    collect_classes(root, source, file, &package, &imports, None, &mut classes);
    classes
}

fn collect_classes(
    node: Node,
    source: &str,
    file: &str,
    package: &str,
    imports: &(HashMap<String, String>, Vec<String>),
    parent: Option<&str>,
    out: &mut Vec<JavaClass>,
) {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if is_class_node(child.kind()) {
            let class = parse_class(child, source, file, package, imports, parent);
            let fqn = class.fqn.clone();
            out.push(class);
            collect_classes(child, source, file, package, imports, Some(&fqn), out);
        } else {
            collect_classes(child, source, file, package, imports, parent, out);
        }
    }
}

fn parse_class(
    node: Node,
    source: &str,
    file: &str,
    package: &str,
    imports: &(HashMap<String, String>, Vec<String>),
    parent: Option<&str>,
) -> JavaClass {
    let simple = node
        .child_by_field_name("name")
        .and_then(|child| child.utf8_text(source.as_bytes()).ok())
        .unwrap_or("<anonymous>")
        .to_string();
    let fqn = if let Some(parent) = parent {
        format!("{parent}.{simple}")
    } else if package.is_empty() {
        simple.clone()
    } else {
        format!("{package}.{simple}")
    };
    let mut class = JavaClass {
        fqn,
        simple,
        package: package.to_string(),
        file: file.to_string(),
        line: node.start_position().row + 1,
        kind: class_kind(node.kind()),
        annotations: direct_annotations(node, source),
        extends: None,
        implements: Vec::new(),
        fields: Vec::new(),
        methods: Vec::new(),
        imports: imports.0.clone(),
        wildcard_imports: imports.1.clone(),
        modified: None,
        bytecode_stale: false,
    };
    let (extends, implements) = relations(node, source, &class.kind);
    class.extends = extends;
    class.implements = implements;

    if node.kind() == "record_declaration"
        && let Some(params) = node.child_by_field_name("parameters")
    {
        for param in parse_formal_params(params, source) {
            class.fields.push(JavaField {
                name: param.name,
                ty: param.ty,
                annotations: param.annotations,
                line: node.start_position().row + 1,
                value: None,
            });
        }
    }
    let Some(body) = node
        .child_by_field_name("body")
        .or_else(|| find_child(node, "class_body"))
    else {
        return class;
    };
    let mut cursor = body.walk();
    for child in body.named_children(&mut cursor) {
        match child.kind() {
            "field_declaration" => parse_field(child, source, &mut class.fields),
            "method_declaration" | "constructor_declaration" => {
                if let Some(method) = parse_method(child, source, file, &class.fqn) {
                    class.methods.push(method);
                }
            }
            _ => {}
        }
    }
    class
}

fn parse_field(node: Node, source: &str, out: &mut Vec<JavaField>) {
    let Some(type_node) = node.child_by_field_name("type") else {
        return;
    };
    let ty = type_node
        .utf8_text(source.as_bytes())
        .unwrap_or("")
        .trim()
        .to_string();
    if ty.is_empty() {
        return;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() != "variable_declarator" {
            continue;
        }
        let name = child
            .child_by_field_name("name")
            .and_then(|name| name.utf8_text(source.as_bytes()).ok())
            .unwrap_or("")
            .to_string();
        if !name.is_empty() {
            out.push(JavaField {
                name,
                ty: ty.clone(),
                annotations: direct_annotations(node, source),
                line: node.start_position().row + 1,
                value: child
                    .child_by_field_name("value")
                    .map(|value| expression_text(value, source)),
            });
        }
    }
}

fn parse_method(node: Node, source: &str, file: &str, class_fqn: &str) -> Option<JavaMethod> {
    let name = node
        .child_by_field_name("name")
        .and_then(|name| name.utf8_text(source.as_bytes()).ok())?
        .to_string();
    let mut method = JavaMethod {
        name,
        annotations: direct_annotations(node, source),
        line: node.start_position().row + 1,
        end_line: node.end_position().row + 1,
        return_type: node
            .child_by_field_name("type")
            .and_then(|node| node.utf8_text(source.as_bytes()).ok())
            .unwrap_or("")
            .trim()
            .to_string(),
        ..JavaMethod::default()
    };
    if let Some(params) = node.child_by_field_name("parameters") {
        method.params = parse_formal_params(params, source);
    }
    if let Some(body) = node.child_by_field_name("body") {
        collect_locals(body, source, &mut method.locals);
        collect_branches(body, source, &mut method.branches);
        collect_calls(body, source, &mut method.calls);
        method.cfg = cfg::build(body, source, file, class_fqn, &method.name, method.line);
    }
    Some(method)
}

fn parse_formal_params(params: Node, source: &str) -> Vec<JavaParam> {
    let mut out = Vec::new();
    let mut cursor = params.walk();
    for child in params.named_children(&mut cursor) {
        if !matches!(child.kind(), "formal_parameter" | "spread_parameter") {
            continue;
        }
        let ty = child
            .child_by_field_name("type")
            .and_then(|node| node.utf8_text(source.as_bytes()).ok())
            .unwrap_or("")
            .trim()
            .to_string();
        let name = child
            .child_by_field_name("name")
            .and_then(|node| node.utf8_text(source.as_bytes()).ok())
            .unwrap_or("")
            .to_string();
        if !name.is_empty() {
            out.push(JavaParam {
                name,
                ty,
                annotations: direct_annotations(child, source),
            });
        }
    }
    out
}

fn collect_branches(node: Node, source: &str, out: &mut Vec<JavaBranch>) {
    if out.len() >= 12 {
        return;
    }
    let kind = match node.kind() {
        "if_statement" => Some("if"),
        "switch_expression" | "switch_statement" => Some("switch"),
        "for_statement" | "enhanced_for_statement" | "while_statement" | "do_statement" => {
            Some("loop")
        }
        "catch_clause" => Some("catch"),
        _ => None,
    };
    if let Some(kind) = kind {
        let text = node
            .utf8_text(source.as_bytes())
            .unwrap_or("")
            .split('{')
            .next()
            .unwrap_or("")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let text = text.chars().take(160).collect::<String>();
        out.push(JavaBranch {
            kind: kind.to_string(),
            text,
            line: node.start_position().row + 1,
        });
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_branches(child, source, out);
    }
}

fn collect_locals(node: Node, source: &str, out: &mut Vec<JavaParam>) {
    if node.kind() == "local_variable_declaration" {
        let ty = node
            .child_by_field_name("type")
            .and_then(|node| node.utf8_text(source.as_bytes()).ok())
            .unwrap_or("")
            .trim()
            .to_string();
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if child.kind() == "variable_declarator"
                && let Some(name) = child.child_by_field_name("name")
                && let Ok(name) = name.utf8_text(source.as_bytes())
            {
                out.push(JavaParam {
                    name: name.to_string(),
                    ty: ty.clone(),
                    annotations: Vec::new(),
                });
            }
        }
    }
    if node.kind() == "enhanced_for_statement" {
        let ty = node
            .child_by_field_name("type")
            .and_then(|node| node.utf8_text(source.as_bytes()).ok())
            .unwrap_or("")
            .trim()
            .to_string();
        if let Some(name) = node.child_by_field_name("name")
            && let Ok(name) = name.utf8_text(source.as_bytes())
        {
            out.push(JavaParam {
                name: name.to_string(),
                ty,
                annotations: Vec::new(),
            });
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_locals(child, source, out);
    }
}

fn collect_calls(node: Node, source: &str, out: &mut Vec<JavaCall>) {
    if node.kind() == "method_invocation" {
        let method = node
            .child_by_field_name("name")
            .and_then(|name| name.utf8_text(source.as_bytes()).ok())
            .unwrap_or("")
            .to_string();
        if !method.is_empty() {
            let arguments = node.child_by_field_name("arguments");
            let arg_values: Vec<String> = arguments
                .map(|arguments| {
                    let mut cursor = arguments.walk();
                    arguments
                        .named_children(&mut cursor)
                        .map(|argument| expression_text(argument, source))
                        .filter(|value| !value.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            out.push(JavaCall {
                receiver: node
                    .child_by_field_name("object")
                    .and_then(|object| object.utf8_text(source.as_bytes()).ok())
                    .map(|text| text.trim().to_string()),
                method,
                line: node.start_position().row + 1,
                args: arguments
                    .map(|arguments| arguments.named_child_count())
                    .unwrap_or(0),
                arg_values,
            });
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_calls(child, source, out);
    }
}

fn expression_text(node: Node, source: &str) -> String {
    node.utf8_text(source.as_bytes())
        .unwrap_or("")
        .trim()
        .chars()
        .take(240)
        .collect()
}

fn decode_string_literal(raw: &str) -> String {
    let value = raw.trim();
    let value = value
        .strip_prefix("\"\"\"")
        .and_then(|text| text.strip_suffix("\"\"\""))
        .or_else(|| {
            value
                .strip_prefix('"')
                .and_then(|text| text.strip_suffix('"'))
        })
        .or_else(|| {
            value
                .strip_prefix('\'')
                .and_then(|text| text.strip_suffix('\''))
        })
        .unwrap_or(value);
    value
        .replace("\\\"", "\"")
        .replace("\\\\", "\\")
        .replace("\\n", "\n")
        .replace("\\t", "\t")
        .chars()
        .take(240)
        .collect()
}

fn parse_imports(root: Node, source: &str) -> (HashMap<String, String>, Vec<String>) {
    let mut imports = HashMap::new();
    let mut wildcards = Vec::new();
    let mut cursor = root.walk();
    for child in root.named_children(&mut cursor) {
        if child.kind() != "import_declaration" {
            continue;
        }
        let Ok(text) = child.utf8_text(source.as_bytes()) else {
            continue;
        };
        let text = text
            .trim()
            .trim_start_matches("import")
            .trim()
            .trim_start_matches("static")
            .trim()
            .trim_end_matches(';')
            .trim();
        if let Some(package) = text.strip_suffix(".*") {
            wildcards.push(package.to_string());
        } else if let Some((_, simple)) = text.rsplit_once('.') {
            imports.insert(simple.to_string(), text.to_string());
        }
    }
    (imports, wildcards)
}

fn direct_annotations(node: Node, source: &str) -> Vec<Annotation> {
    let mut out = Vec::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if matches!(child.kind(), "annotation" | "marker_annotation") {
            out.push(parse_annotation(child, source));
            continue;
        }
        if child.kind() == "modifiers" {
            let mut modifiers = child.walk();
            for annotation in child.named_children(&mut modifiers) {
                if matches!(annotation.kind(), "annotation" | "marker_annotation") {
                    out.push(parse_annotation(annotation, source));
                }
            }
        }
    }
    out
}

fn merge_annotations(target: &mut Vec<Annotation>, bytecode: &[JvmAnnotation]) {
    for fact in bytecode {
        let name = fact.simple_name();
        if let Some(existing) = target.iter_mut().find(|annotation| annotation.name == name) {
            if existing.values.is_empty() {
                existing.values = fact.values.clone();
            }
            existing.from_bytecode = true;
        } else {
            target.push(Annotation {
                name: name.to_string(),
                values: fact.values.clone(),
                raw: fact.raw.clone(),
                from_bytecode: true,
            });
        }
    }
}

fn parse_annotation(node: Node, source: &str) -> Annotation {
    let raw = node
        .utf8_text(source.as_bytes())
        .unwrap_or("")
        .trim()
        .to_string();
    let name = raw
        .trim_start_matches('@')
        .split(|character: char| character == '(' || character.is_whitespace())
        .next()
        .unwrap_or("")
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_string();
    let mut values = Vec::new();
    collect_string_values(node, source, &mut values);
    Annotation {
        name,
        values,
        raw,
        from_bytecode: false,
    }
}

fn collect_string_values(node: Node, source: &str, out: &mut Vec<String>) {
    if node.kind() == "string_literal" {
        let text = node.utf8_text(source.as_bytes()).unwrap_or("");
        let value = text
            .trim()
            .trim_matches('"')
            .replace("\\\"", "\"")
            .replace("\\\\", "\\");
        if !value.is_empty() {
            out.push(value);
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_string_values(child, source, out);
    }
}

fn relations(node: Node, source: &str, kind: &str) -> (Option<String>, Vec<String>) {
    let mut extends = node
        .child_by_field_name("superclass")
        .and_then(|node| node.utf8_text(source.as_bytes()).ok())
        .map(|text| text.trim().to_string());
    let mut implements = Vec::new();
    if let Some(interfaces) = node.child_by_field_name("super_interfaces")
        && let Ok(text) = interfaces.utf8_text(source.as_bytes())
    {
        implements = split_types(text.trim().trim_start_matches("implements"));
    }
    if kind == "interface"
        && let Some(interfaces) = node.child_by_field_name("extends_interfaces")
        && let Ok(text) = interfaces.utf8_text(source.as_bytes())
    {
        extends = Some(text.trim().trim_start_matches("extends").trim().to_string());
    }
    if extends.is_none() && implements.is_empty() {
        let text = node.utf8_text(source.as_bytes()).unwrap_or("");
        let header = text.split('{').next().unwrap_or(text);
        if let Some(position) = header.find(" extends ") {
            let rest = &header[position + 9..];
            let end = rest.find(" implements ").unwrap_or(rest.len());
            extends = Some(rest[..end].trim().to_string());
        }
        if let Some(position) = header.find(" implements ") {
            implements = split_types(header[position + 12..].trim());
        }
    }
    (extends, implements)
}

fn mapping_for_method(method: &JavaMethod) -> Option<(&'static str, &'static str)> {
    for annotation in &method.annotations {
        let mapping = match annotation.name.as_str() {
            "GetMapping" => Some(("GetMapping", "GET")),
            "PostMapping" => Some(("PostMapping", "POST")),
            "PutMapping" => Some(("PutMapping", "PUT")),
            "DeleteMapping" => Some(("DeleteMapping", "DELETE")),
            "PatchMapping" => Some(("PatchMapping", "PATCH")),
            "RequestMapping" => Some(("RequestMapping", http_method_from_raw(&annotation.raw))),
            _ => None,
        };
        if let Some(value) = mapping {
            return Some(value);
        }
    }
    None
}

fn http_method_from_raw(raw: &str) -> &'static str {
    for (needle, method) in [
        ("RequestMethod.GET", "GET"),
        ("RequestMethod.POST", "POST"),
        ("RequestMethod.PUT", "PUT"),
        ("RequestMethod.DELETE", "DELETE"),
        ("RequestMethod.PATCH", "PATCH"),
    ] {
        if raw.contains(needle) {
            return method;
        }
    }
    "ANY"
}

fn annotation<'a>(annotations: &'a [Annotation], name: &str) -> Option<&'a Annotation> {
    annotations
        .iter()
        .find(|annotation| annotation.name == name)
}

fn table_annotation(class: &JavaClass) -> Option<String> {
    annotation(&class.annotations, "TableName")
        .or_else(|| annotation(&class.annotations, "Table"))
        .and_then(|annotation| annotation.values.first())
        .cloned()
}

fn spring_bean_annotation(class: &JavaClass) -> Option<&str> {
    class
        .annotations
        .iter()
        .find(|annotation| {
            matches!(
                annotation.name.as_str(),
                "Service"
                    | "Component"
                    | "Repository"
                    | "Controller"
                    | "RestController"
                    | "Configuration"
            )
        })
        .map(|annotation| annotation.name.as_str())
}

/// 计算入口策略。方法级安全注解优先于类级；事务/租户注解分别合并。
fn entry_policy(class: &JavaClass, method: &JavaMethod) -> EntryPolicy {
    let security_names = [
        "PermitAll",
        "PreAuthorize",
        "PostAuthorize",
        "Secured",
        "RolesAllowed",
        "RequiresPermissions",
        "RequiresRoles",
        "RequiresAuthentication",
        "Anonymous",
        "IgnoreAuth",
    ];
    let is_security = |annotation: &&Annotation| security_names.contains(&annotation.name.as_str());
    let method_security = method
        .annotations
        .iter()
        .filter(is_security)
        .cloned()
        .collect::<Vec<_>>();
    let class_security = class
        .annotations
        .iter()
        .filter(is_security)
        .cloned()
        .collect::<Vec<_>>();
    let effective = if method_security.is_empty() {
        &class_security
    } else {
        &method_security
    };
    let permit_all = effective
        .iter()
        .any(|annotation| annotation.name == "PermitAll" || annotation.name == "Anonymous");
    let guarded = effective.iter().any(|annotation| {
        matches!(
            annotation.name.as_str(),
            "PreAuthorize"
                | "PostAuthorize"
                | "Secured"
                | "RolesAllowed"
                | "RequiresPermissions"
                | "RequiresRoles"
                | "RequiresAuthentication"
                | "IgnoreAuth"
        )
    });
    let auth = if permit_all {
        "permit_all"
    } else if guarded {
        "guarded"
    } else {
        "unknown"
    };
    let auth_evidence = effective
        .iter()
        .map(|annotation| annotation.raw.clone())
        .collect::<Vec<_>>();
    let mut permissions = Vec::new();
    for annotation in effective {
        if annotation.name == "PreAuthorize" || annotation.name == "PostAuthorize" {
            permissions.extend(annotation.values.clone());
            if annotation.values.is_empty() && !annotation.raw.is_empty() {
                permissions.push(annotation.raw.clone());
            }
        } else {
            permissions.extend(annotation.values.clone());
        }
    }
    permissions.sort();
    permissions.dedup();

    let method_transaction = method
        .annotations
        .iter()
        .find(|annotation| annotation.name == "Transactional")
        .cloned();
    let class_transaction = class
        .annotations
        .iter()
        .find(|annotation| annotation.name == "Transactional")
        .cloned();
    let transaction = method_transaction.or(class_transaction);
    let mut transaction_evidence = Vec::new();
    let mut rollback_for = Vec::new();
    if let Some(annotation) = &transaction {
        transaction_evidence.push(annotation.raw.clone());
        rollback_for = rollback_for_from_raw(&annotation.raw);
    }

    let tenant_ignore = class
        .annotations
        .iter()
        .chain(method.annotations.iter())
        .any(|annotation| annotation.name == "TenantIgnore");

    let mut annotations = class.annotations.clone();
    annotations.extend(method.annotations.clone());
    EntryPolicy {
        auth: auth.to_string(),
        auth_evidence,
        permissions,
        transactional: transaction.is_some(),
        transaction_evidence,
        rollback_for,
        tenant_ignore,
        bytecode_stale: class.bytecode_stale,
        bytecode_note: class
            .bytecode_stale
            .then(|| "class 早于源码，未合并字节码注解；入口与鉴权结论仅基于源码".to_string()),
        annotations,
    }
}

fn rollback_for_from_raw(raw: &str) -> Vec<String> {
    let Some(start) = raw.find("rollbackFor") else {
        return Vec::new();
    };
    let tail = &raw[start..];
    let Some(eq) = tail.find('=') else {
        return Vec::new();
    };
    tail[eq + 1..]
        .trim_start_matches(|character: char| character.is_whitespace() || character == '{')
        .trim_end_matches(|character: char| {
            character.is_whitespace() || character == '}' || character == ')' || character == ','
        })
        .split(',')
        .map(|value| {
            value
                .trim()
                .trim_matches(|character: char| character == '"' || character == '\'')
                .trim_end_matches(".class")
                .rsplit('.')
                .next()
                .unwrap_or(value)
                .to_string()
        })
        .filter(|value| !value.is_empty())
        .collect()
}

fn modified_millis(path: &Path) -> Option<u64> {
    std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as u64)
}

fn class_bytecode_is_stale(source: Option<u64>, bytecode: Option<u64>) -> bool {
    matches!((source, bytecode), (Some(source), Some(bytecode)) if bytecode < source)
}

fn is_controller(class: &JavaClass) -> bool {
    class
        .annotations
        .iter()
        .any(|annotation| matches!(annotation.name.as_str(), "RestController" | "Controller"))
}

fn is_service(class: &JavaClass) -> bool {
    class
        .annotations
        .iter()
        .any(|annotation| matches!(annotation.name.as_str(), "Service" | "Component"))
        || class.simple.ends_with("Service")
}

fn is_component(class: &JavaClass) -> bool {
    class.annotations.iter().any(|annotation| {
        matches!(
            annotation.name.as_str(),
            "Component" | "Configuration" | "Service" | "RestController" | "Controller"
        )
    })
}

fn is_mapper(class: &JavaClass) -> bool {
    class
        .annotations
        .iter()
        .any(|annotation| annotation.name == "Mapper")
        || class.simple.ends_with("Mapper")
        || relation_contains(class, "BaseMapper")
        || relation_contains(class, "Mapper")
}

fn is_repository(class: &JavaClass) -> bool {
    class.simple.ends_with("Repository")
        || relation_contains(class, "Repository")
        || relation_contains(class, "JpaRepository")
}

fn is_feign(class: &JavaClass) -> bool {
    class
        .annotations
        .iter()
        .any(|annotation| annotation.name == "FeignClient")
}

fn relation_contains(class: &JavaClass, needle: &str) -> bool {
    class
        .extends
        .as_deref()
        .is_some_and(|text| text.contains(needle))
        || class.implements.iter().any(|text| text.contains(needle))
}

fn is_redis_type(raw: &str) -> bool {
    let raw = clean_type(raw);
    raw.contains("RedisTemplate") || raw.contains("RedisClient") || raw == "RedisConnection"
}

fn is_mq_template(raw: &str) -> bool {
    let raw = clean_type(raw).to_ascii_lowercase();
    [
        "rocketmqtemplate",
        "kafkatemplate",
        "rabbittemplate",
        "jmstemplate",
        "streambridge",
        "kafkaproducer",
        "rocketmqproducer",
        "mqtemplate",
    ]
    .iter()
    .any(|needle| raw.contains(needle))
}

fn is_mq_producer_class(raw: &str, method: &str) -> bool {
    let raw = clean_type(raw).to_ascii_lowercase();
    let method = method.to_ascii_lowercase();
    let producer = raw.contains("producer")
        || raw.contains("mqservice")
        || raw.contains("messagepublisher")
        || raw.contains("eventpublisher");
    producer
        && [
            "send",
            "publish",
            "convertandsend",
            "synctopic",
            "asyncsend",
            "sendoneway",
        ]
        .iter()
        .any(|needle| method.contains(needle))
}

fn is_outbox_service(raw: &str) -> bool {
    clean_type(raw).to_ascii_lowercase().contains("outbox")
}

fn display_value(expression: &str) -> String {
    let expression = expression.trim();
    if expression.starts_with('"') || expression.starts_with('\'') {
        return decode_string_literal(expression);
    }
    expression.chars().take(80).collect()
}

fn message_type(expression: &str, method: &JavaMethod) -> String {
    let expression = expression.trim();
    if expression.starts_with('"') || expression.starts_with('\'') {
        return "String".to_string();
    }
    if let Some(rest) = expression.strip_prefix("new ") {
        let ty = rest.split(['(', '<', '[']).next().unwrap_or(rest).trim();
        return ty.rsplit('.').next().unwrap_or(ty).to_string();
    }
    if let Some((owner, _)) = expression.split_once('.') {
        let owner = owner.trim();
        if let Some(ty) = local_type(method, owner) {
            return ty;
        }
        if !owner.is_empty() {
            return owner.rsplit('.').next().unwrap_or(owner).to_string();
        }
    }
    if let Some(ty) = local_type(method, expression) {
        return ty;
    }
    expression
        .split(['(', ')'])
        .next()
        .unwrap_or("")
        .trim()
        .chars()
        .take(80)
        .collect()
}

fn local_type(method: &JavaMethod, name: &str) -> Option<String> {
    method
        .locals
        .iter()
        .chain(method.params.iter())
        .find(|param| param.name == name)
        .map(|param| {
            let ty = clean_type(&param.ty);
            ty.rsplit('.').next().unwrap_or(&ty).to_string()
        })
        .filter(|ty| !ty.is_empty())
}

fn is_write_method(method: &str) -> bool {
    let method = method.to_ascii_lowercase();
    // 读动词优先：`selectIdForUpdateByPhone` 是 `SELECT ... FOR UPDATE`
    // 加锁读，不能因为包含 `update` 子串就判成写表。
    if [
        "select", "get", "find", "query", "list", "count", "exists", "page", "load", "read",
    ]
    .iter()
    .any(|prefix| method.starts_with(prefix))
    {
        return false;
    }
    [
        "insert", "update", "delete", "save", "remove", "create", "write", "set",
    ]
    .iter()
    .any(|needle| method.contains(needle))
}

fn mapper_method_writes(mapper: &JavaClass, method_name: &str) -> bool {
    let Some(method) = mapper
        .methods
        .iter()
        .find(|method| method.name == method_name)
    else {
        return is_write_method(method_name);
    };
    let has = |name: &str| {
        method
            .annotations
            .iter()
            .any(|annotation| annotation.name == name)
    };
    if has("Insert") || has("Update") || has("Delete") {
        return true;
    }
    if has("Select") {
        // `SELECT ... FOR UPDATE` 是加锁读，不是写。
        return false;
    }
    is_write_method(method_name)
}

fn method_node_id(fqn: &str, method: &str) -> String {
    format!("m:{fqn}#{method}")
}

fn join_path(prefix: &str, path: &str) -> String {
    let joined = if prefix.is_empty() {
        path.to_string()
    } else if path.is_empty() {
        prefix.to_string()
    } else {
        format!(
            "{}/{}",
            prefix.trim_end_matches('/'),
            path.trim_start_matches('/')
        )
    };
    if joined.is_empty() {
        "/".to_string()
    } else if joined.starts_with('/') {
        joined
    } else {
        format!("/{joined}")
    }
}

fn split_types(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;
    for character in text.chars() {
        match character {
            '<' => {
                depth += 1;
                current.push(character);
            }
            '>' => {
                depth = depth.saturating_sub(1);
                current.push(character);
            }
            ',' if depth == 0 => {
                if !current.trim().is_empty() {
                    out.push(current.trim().to_string());
                }
                current.clear();
            }
            _ => current.push(character),
        }
    }
    if !current.trim().is_empty() {
        out.push(current.trim().to_string());
    }
    out
}

fn generic_args(raw: &str) -> Option<String> {
    let start = raw.find('<')?;
    let mut depth = 0usize;
    for (index, character) in raw[start..].char_indices() {
        match character {
            '<' => depth += 1,
            '>' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    let args = &raw[start + 1..start + index];
                    return split_types(args).into_iter().next();
                }
            }
            _ => {}
        }
    }
    None
}

fn clean_type(raw: &str) -> String {
    let mut text = raw.trim();
    for prefix in ["final ", "volatile ", "transient "] {
        text = text.strip_prefix(prefix).unwrap_or(text);
    }
    // 泛型内部的逗号空格是类型的一部分（例如 Map<String, Object>），
    // 不能按“最后一个空格”截断，否则会把 Map 解析成 Object>>。
    let text = text.split('<').next().unwrap_or(text).trim();
    text.trim_end_matches("[]")
        .trim_end_matches("...")
        .trim_start_matches("? extends ")
        .trim()
        .to_string()
}

fn strip_entity_suffix(name: &str) -> String {
    for suffix in ["DO", "Entity", "PO", "DTO"] {
        if let Some(stripped) = name.strip_suffix(suffix)
            && !stripped.is_empty()
        {
            return stripped.to_string();
        }
    }
    name.to_string()
}

fn snake_case(name: &str) -> String {
    let mut out = String::new();
    for (index, character) in name.chars().enumerate() {
        if character.is_uppercase() {
            if index > 0 {
                out.push('_');
            }
            out.push(character.to_ascii_lowercase());
        } else {
            out.push(character);
        }
    }
    out
}

fn is_class_node(kind: &str) -> bool {
    matches!(
        kind,
        "class_declaration" | "interface_declaration" | "enum_declaration" | "record_declaration"
    )
}

fn class_kind(kind: &str) -> String {
    match kind {
        "interface_declaration" => "interface",
        "enum_declaration" => "enum",
        "record_declaration" => "record",
        _ => "class",
    }
    .to_string()
}

fn find_child<'a>(node: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .find(|child| child.kind() == kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_policy_reads_security_transaction_and_tenant_annotations() {
        let class = JavaClass {
            fqn: "com.acme.DemoController".to_string(),
            simple: "DemoController".to_string(),
            annotations: vec![annotation("RestController"), annotation("RequestMapping")],
            ..JavaClass::default()
        };
        let method = JavaMethod {
            name: "create".to_string(),
            annotations: vec![
                annotation("PermitAll"),
                Annotation {
                    name: "Transactional".to_string(),
                    raw: "@Transactional(rollbackFor = Exception.class)".to_string(),
                    ..Annotation::default()
                },
                annotation("TenantIgnore"),
            ],
            ..JavaMethod::default()
        };
        let policy = entry_policy(&class, &method);
        assert_eq!(policy.auth, "permit_all");
        assert!(policy.transactional);
        assert_eq!(policy.rollback_for, vec!["Exception"]);
        assert!(policy.tenant_ignore);
        assert!(
            policy
                .auth_evidence
                .iter()
                .any(|raw| raw.contains("PermitAll"))
        );
    }

    #[test]
    fn entry_policy_prefers_method_security_over_class_security() {
        let class = JavaClass {
            annotations: vec![annotation("PermitAll")],
            ..JavaClass::default()
        };
        let method = JavaMethod {
            annotations: vec![Annotation {
                name: "PreAuthorize".to_string(),
                values: vec!["hasAuthority('admin')".to_string()],
                raw: "@PreAuthorize(\"hasAuthority('admin')\")".to_string(),
                ..Annotation::default()
            }],
            ..JavaMethod::default()
        };
        let policy = entry_policy(&class, &method);
        assert_eq!(policy.auth, "guarded");
        assert!(
            policy
                .permissions
                .iter()
                .any(|value| value.contains("admin"))
        );
    }

    fn annotation(name: &str) -> Annotation {
        Annotation {
            name: name.to_string(),
            raw: format!("@{name}"),
            ..Annotation::default()
        }
    }

    const CONTROLLER: &str = r#"
package com.acme.demo.controller;
import com.acme.demo.service.DemoService;
import org.springframework.web.bind.annotation.*;
@RestController
@RequestMapping("/demo")
public class DemoController {
    private final DemoService demoService;
    public DemoController(DemoService demoService) { this.demoService = demoService; }
    @GetMapping("/stats")
    public String stats(@RequestParam String tenantId) {
        return demoService.stats(tenantId);
    }
    @PostMapping("/save")
    public String save(@RequestParam String id) {
        return demoService.save(id);
    }
}
"#;

    const SERVICE: &str = r#"
package com.acme.demo.service;
import com.acme.demo.dal.DemoMapper;
import org.springframework.stereotype.Service;
@Service
public class DemoService {
    private final DemoMapper demoMapper;
    private final StringRedisTemplate redisTemplate;
    public DemoService(DemoMapper demoMapper, StringRedisTemplate redisTemplate) {
        this.demoMapper = demoMapper;
        this.redisTemplate = redisTemplate;
    }
    public String stats(String tenantId) {
        String cached = redisTemplate.opsForValue().get("demo:" + tenantId);
        return demoMapper.selectList(null).toString();
    }
    public String save(String id) {
        demoMapper.updateById(id);
        demoMapper.touch(Long.valueOf(id));
        return "ok";
    }
}
"#;

    const MAPPER: &str = r#"
package com.acme.demo.dal;
import com.acme.demo.dataobject.DemoDO;
import org.apache.ibatis.annotations.Mapper;
import org.apache.ibatis.annotations.Update;
@Mapper
public interface DemoMapper extends BaseMapper<DemoDO> {
    @Update("UPDATE demo_record SET touched = 1 WHERE id = #{id}")
    int touch(Long id);
}
"#;

    const ENTITY: &str = r#"
package com.acme.demo.dataobject;
import com.baomidou.mybatisplus.annotation.TableName;
@TableName("demo_record")
public class DemoDO {
    private Long id;
}
"#;

    #[test]
    fn builds_spring_chain_to_table_and_redis() {
        let project = JavaProject::from_sources(&[
            ("src/DemoController.java", CONTROLLER),
            ("src/DemoService.java", SERVICE),
            ("src/DemoMapper.java", MAPPER),
            ("src/DemoDO.java", ENTITY),
        ]);
        let entries = project.entries();
        assert_eq!(entries.len(), 2);
        let stats = entries
            .iter()
            .find(|entry| entry.path == "/demo/stats")
            .unwrap();
        let chain = project.chain(&stats.id).unwrap();
        assert!(chain.tables.iter().any(|table| table == "demo_record"));
        assert!(
            chain
                .side_effects
                .iter()
                .any(|effect| effect.contains("Redis"))
        );
        assert!(
            chain
                .nodes
                .iter()
                .any(|node| node.label == "DemoService.stats")
        );
        assert!(
            chain
                .nodes
                .iter()
                .any(|node| node.label == "DemoMapper.selectList")
        );
    }

    #[test]
    fn classifies_locking_select_as_read_and_reports_table_writes() {
        assert!(!is_write_method("selectIdForUpdateByPhone"));
        assert!(!is_write_method("getAccounts"));
        assert!(is_write_method("updateById"));
        assert!(is_write_method("insertEvent"));
        assert!(is_write_method("applySet"));

        let project = JavaProject::from_sources(&[
            ("src/DemoController.java", CONTROLLER),
            ("src/DemoService.java", SERVICE),
            ("src/DemoMapper.java", MAPPER),
            ("src/DemoDO.java", ENTITY),
        ]);
        let entries = project.entries();
        let save = entries
            .iter()
            .find(|entry| entry.path == "/demo/save")
            .unwrap();
        let chain = project.chain(&save.id).unwrap();
        assert!(chain.tables.iter().any(|table| table == "demo_record"));
        assert!(
            chain
                .side_effects
                .iter()
                .any(|effect| effect == "写表 demo_record"),
            "写表应汇总到 side_effects: {:?}",
            chain.side_effects
        );
        assert!(
            chain
                .edges
                .iter()
                .any(|edge| edge.kind == "WRITES" && edge.to == "table:demo_record")
        );
    }

    #[test]
    fn ignores_404_fallback_routes() {
        let source = r#"
package com.acme.demo;
import org.springframework.web.bind.annotation.*;
@RestController
@RequestMapping("/admin-api/ai/**")
public class DefaultController {
    @RequestMapping
    public String ai404() { return "not found"; }
}
"#;
        let project = JavaProject::from_sources(&[("src/DefaultController.java", source)]);
        assert!(project.entries().is_empty());
    }

    #[test]
    fn connects_mq_producer_and_consumer_by_topic_constant() {
        let topics = r#"
package com.acme.demo.mq;
public final class DemoTopics {
    public static final String RESULT = "geo_task_result_demo";
    public static final String GROUP = "geo_java_result_demo_cg";
}
"#;
        let controller = r#"
package com.acme.demo;
import org.springframework.web.bind.annotation.*;
@RestController
public class DemoController {
    private final DemoService service;
    @PostMapping("/demo/send")
    public String send() { return service.send("1"); }
}
"#;
        let service = r#"
package com.acme.demo;
import org.springframework.stereotype.Service;
import org.springframework.kafka.core.KafkaTemplate;
@Service
public class DemoService {
    private final KafkaTemplate<String, String> kafkaTemplate;
    public String send(String id) {
        kafkaTemplate.send(DemoTopics.RESULT, id);
        return id;
    }
}
"#;
        let consumer = r#"
package com.acme.demo.mq;
import org.apache.rocketmq.spring.annotation.RocketMQMessageListener;
@RocketMQMessageListener(topic = DemoTopics.RESULT, consumerGroup = DemoTopics.GROUP)
public class DemoResultConsumer {
    public void onMessage(String message) { }
}
"#;
        let project = JavaProject::from_sources(&[
            ("src/DemoController.java", controller),
            ("src/DemoService.java", service),
            ("src/mq/DemoTopics.java", topics),
            ("src/mq/DemoResultConsumer.java", consumer),
        ]);
        let entry = project.entries().into_iter().next().unwrap();
        let chain = project.chain(&entry.id).unwrap();
        let producer = chain
            .nodes
            .iter()
            .find(|node| node.kind == "mq")
            .expect("mq producer");
        assert!(
            producer.label.contains("geo_task_result_demo"),
            "{}",
            producer.detail
        );
        assert!(
            producer.detail.contains("消息体: String"),
            "{}",
            producer.detail
        );
        let consumer = chain
            .nodes
            .iter()
            .find(|node| node.kind == "consumer")
            .expect("mq consumer");
        assert!(consumer.label.contains("geo_task_result_demo"));
        assert!(
            consumer.detail.contains("geo_java_result_demo_cg"),
            "{}",
            consumer.detail
        );
        assert!(chain.edges.iter().any(|edge| edge.kind == "PUBLISHES"));
        assert!(chain.edges.iter().any(|edge| edge.kind == "CONSUMES"));
    }

    #[test]
    fn ranks_spring_impl_above_subtype() {
        let source = r#"
package demo;

import org.springframework.stereotype.Service;

interface DemoService { String run(); }

@Service
class SpringImpl implements DemoService {
    public String run() { return "spring"; }
}

class PlainImpl implements DemoService {
    public String run() { return "plain"; }
}
"#;
        let project = JavaProject::from_sources(&[("src/Demo.java", source)]);
        let candidates = project.dispatch_candidates("demo.DemoService");
        let spring = candidates
            .iter()
            .find(|candidate| candidate.class_fqn == "demo.SpringImpl")
            .expect("spring impl");
        let plain = candidates
            .iter()
            .find(|candidate| candidate.class_fqn == "demo.PlainImpl")
            .expect("plain impl");
        assert_eq!(spring.confidence, Confidence::High);
        assert!(spring.evidence.contains("@Service"));
        assert_eq!(plain.confidence, Confidence::Medium);
        assert!(plain.evidence.contains("仅类型关系"));
        assert!(spring.confidence > plain.confidence);
    }

    #[test]
    fn ranks_bean_method_return_type() {
        let source = r#"
package demo;

import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;

interface DemoService { String run(); }

class PlainImpl implements DemoService {
    public String run() { return "plain"; }
}

@Configuration
class Config {
    @Bean
    PlainImpl service() { return new PlainImpl(); }
}
"#;
        let project = JavaProject::from_sources(&[("src/Demo.java", source)]);
        let candidates = project.dispatch_candidates("demo.DemoService");
        let bean = candidates
            .iter()
            .find(|candidate| candidate.class_fqn == "demo.PlainImpl")
            .expect("bean impl");
        assert_eq!(bean.confidence, Confidence::High);
        assert!(bean.evidence.contains("@Bean service()"));
    }

    #[test]
    fn ranks_allocated_impl_with_jvm_evidence() {
        let dir = tempfile::tempdir().unwrap();
        let files = [
            (
                "src/annotations/Service.java",
                r#"package annotations; public @interface Service {}"#,
            ),
            (
                "src/annotations/Bean.java",
                r#"package annotations; public @interface Bean {}"#,
            ),
            (
                "src/annotations/Configuration.java",
                r#"package annotations; public @interface Configuration {}"#,
            ),
            (
                "src/Service.java",
                r#"package demo; public interface Service { String run(); }"#,
            ),
            (
                "src/A.java",
                r#"package demo; import annotations.Service; @Service class A implements demo.Service { public String run() { return "a"; } }"#,
            ),
            (
                "src/B.java",
                r#"package demo; class B implements Service { public String run() { return "b"; } }"#,
            ),
            (
                "src/Config.java",
                r#"package demo; import annotations.Bean; import annotations.Configuration; @Configuration class Config { @Bean A a() { return new A(); } }"#,
            ),
            (
                "src/Use.java",
                r#"package demo; public class Use { private final Service service = new A(); public String call() { return service.run(); } }"#,
            ),
        ];
        std::fs::create_dir_all(dir.path().join("src/annotations")).unwrap();
        for (path, source) in files {
            std::fs::write(dir.path().join(path), source).unwrap();
        }
        let compiled = std::process::Command::new("javac")
            .current_dir(dir.path())
            .args([
                "-d",
                "classes",
                "src/annotations/Service.java",
                "src/annotations/Bean.java",
                "src/annotations/Configuration.java",
                "src/Service.java",
                "src/A.java",
                "src/B.java",
                "src/Config.java",
                "src/Use.java",
            ])
            .status();
        let Ok(status) = compiled else {
            eprintln!("skip: javac not available");
            return;
        };
        if !status.success() {
            eprintln!("skip: javac failed");
            return;
        }

        let project = JavaProject::from_paths(
            dir.path(),
            &[
                "src/annotations/Service.java".to_string(),
                "src/annotations/Bean.java".to_string(),
                "src/annotations/Configuration.java".to_string(),
                "src/Service.java".to_string(),
                "src/A.java".to_string(),
                "src/B.java".to_string(),
                "src/Config.java".to_string(),
                "src/Use.java".to_string(),
            ],
        );
        let candidates = project.dispatch_candidates("demo.Service");
        let allocated = candidates
            .iter()
            .find(|candidate| candidate.class_fqn == "demo.A")
            .expect("allocated impl");
        let plain = candidates
            .iter()
            .find(|candidate| candidate.class_fqn == "demo.B")
            .expect("plain impl");
        assert_eq!(allocated.confidence, Confidence::High);
        assert!(allocated.evidence.contains("JVM 实例化"));
        assert!(allocated.evidence.contains("@Bean"));
        assert!(allocated.evidence.contains("@Service"));
        assert!(
            allocated
                .confidence_evidence
                .iter()
                .any(|signal| signal.contains("JVM 实例化"))
        );
        assert!(
            allocated
                .confidence_evidence
                .iter()
                .any(|signal| signal.contains("@Bean"))
        );
        assert_eq!(plain.confidence, Confidence::Medium);
        assert!(allocated.confidence > plain.confidence);
    }

    #[test]
    fn merges_runtime_annotations_from_class_files() {
        let dir = tempfile::tempdir().unwrap();
        let source = r#"
package demo;

import java.lang.annotation.*;

@Retention(RetentionPolicy.RUNTIME)
@interface RestController {}

@Retention(RetentionPolicy.RUNTIME)
@interface RequestMapping {
    String[] value() default {};
}

@Retention(RetentionPolicy.RUNTIME)
@Target(ElementType.PARAMETER)
@interface Mark {
    String value();
}

@RestController
@RequestMapping("/api")
public class Demo {
    private static final String PATH = "/hello";

    @RequestMapping(PATH)
    public String hello(@Mark("p") String name) { return "ok"; }
}
"#;
        std::fs::create_dir_all(dir.path().join("src")).unwrap();
        std::fs::write(dir.path().join("src/Demo.java"), source).unwrap();
        let compiled = std::process::Command::new("javac")
            .current_dir(dir.path())
            .args(["-d", "classes", "src/Demo.java"])
            .status();
        let Ok(status) = compiled else {
            eprintln!("skip: javac not available");
            return;
        };
        if !status.success() {
            eprintln!("skip: javac failed");
            return;
        }

        let project = JavaProject::from_paths(dir.path(), &["src/Demo.java".to_string()]);
        let class = project.class("demo.Demo").expect("class");
        assert!(
            class
                .annotations
                .iter()
                .any(|annotation| annotation.name == "RestController" && annotation.from_bytecode)
        );
        let method = class
            .methods
            .iter()
            .find(|method| method.name == "hello")
            .expect("hello");
        let mapping = method
            .annotations
            .iter()
            .find(|annotation| annotation.name == "RequestMapping")
            .expect("mapping");
        assert_eq!(mapping.values, vec!["/hello"]);
        assert!(mapping.from_bytecode);
        let param = method.params.first().expect("parameter");
        let mark = param
            .annotations
            .iter()
            .find(|annotation| annotation.name == "Mark")
            .expect("parameter annotation");
        assert_eq!(mark.values, vec!["p"]);
        assert!(mark.from_bytecode);

        let entry = project
            .entries()
            .into_iter()
            .find(|entry| entry.method == "hello")
            .expect("entry");
        assert_eq!(entry.path, "/api/hello");
    }

    #[test]
    fn stale_class_does_not_create_ghost_entry() {
        let dir = tempfile::tempdir().unwrap();
        let source = r#"
package demo;

import java.lang.annotation.*;

@Retention(RetentionPolicy.RUNTIME)
@interface RestController {}

@Retention(RetentionPolicy.RUNTIME)
@interface RequestMapping {
    String[] value() default {};
}

@RestController
@RequestMapping("/api")
public class Demo {
    @RequestMapping("/hello")
    public String hello() { return "ok"; }
}
"#;
        std::fs::create_dir_all(dir.path().join("src")).unwrap();
        let source_path = dir.path().join("src/Demo.java");
        std::fs::write(&source_path, source).unwrap();
        let compiled = std::process::Command::new("javac")
            .current_dir(dir.path())
            .args(["-d", "classes", "src/Demo.java"])
            .status();
        let Ok(status) = compiled else {
            eprintln!("skip: javac not available");
            return;
        };
        if !status.success() {
            eprintln!("skip: javac failed");
            return;
        }

        // 源码删除入口注解，但不重新编译；class 里仍有旧 @RequestMapping。
        let updated = r#"
package demo;

import java.lang.annotation.*;

@Retention(RetentionPolicy.RUNTIME)
@interface RestController {}

@Retention(RetentionPolicy.RUNTIME)
@interface RequestMapping {
    String[] value() default {};
}

@RestController
public class Demo {
    public String hello() { return "ok"; }
}
"#;
        std::fs::write(&source_path, updated).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&source_path)
            .unwrap()
            .set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(5))
            .unwrap();

        let project = JavaProject::from_paths(dir.path(), &["src/Demo.java".to_string()]);
        let class = project.class("demo.Demo").expect("class");
        assert!(class.bytecode_stale);
        assert!(
            !class
                .annotations
                .iter()
                .any(|annotation| annotation.name == "RequestMapping")
        );
        let method = class
            .methods
            .iter()
            .find(|method| method.name == "hello")
            .expect("hello");
        assert!(
            !method
                .annotations
                .iter()
                .any(|annotation| annotation.name == "RequestMapping")
        );
        assert!(
            project.entries().is_empty(),
            "源码已删除入口，旧 class 不能继续制造幽灵入口"
        );
    }

    #[test]
    fn groups_paths_and_methods() {
        let project = JavaProject::from_sources(&[("src/DemoController.java", CONTROLLER)]);
        let entries = project.entries();
        assert_eq!(entries.len(), 2);
        let get = entries
            .iter()
            .find(|entry| entry.http_method == "GET")
            .expect("GET entry");
        assert_eq!(get.path, "/demo/stats");
        assert_eq!(get.feature, "Demo");
    }
}
