//! 功能模块 → 接口契约 → 实现路径。
//! 所有字段来自已索引的 Java 源码、注解和调用链；未解析的类型会原样显示，不猜测。

use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::frontend::cfg::CfgGraph;
use crate::frontend::flow::FlowGraph;
use crate::frontend::interflow;
use crate::frontend::java::{
    Annotation, ChainEntry, ChainView, JavaClass, JavaField, JavaMethod, JavaParam, JavaProject,
};

#[derive(Debug, Clone, Serialize)]
pub struct ApiCatalog {
    pub modules: Vec<ApiModule>,
    pub entries: usize,
    pub controllers: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ApiModule {
    /// 稳定分组键；重命名不会改变它。
    pub id: String,
    pub name: String,
    pub technical_name: String,
    pub naming_source: String,
    pub category: String,
    pub entries: usize,
    pub controllers: usize,
    pub description: String,
    pub sample_method: String,
    pub sample_path: String,
    pub primary_entry_id: String,
    pub artifacts: ModuleArtifacts,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ModuleArtifacts {
    pub topics: Vec<String>,
    pub tables: Vec<String>,
    pub caches: Vec<String>,
    pub consumers: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ApiModuleDetail {
    pub id: String,
    pub name: String,
    pub technical_name: String,
    pub entries: Vec<ApiContract>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ApiContract {
    pub entry: ChainEntry,
    pub main_flow: MainFlow,
    pub request: RequestContract,
    pub response: ResponseContract,
    pub technologies: Vec<Technology>,
    pub implementation: Vec<ImplementationStep>,
    /// 统一 IR：模块详情用它内嵌调用关系图，也供 Python adapter 复用。
    pub flow: FlowGraph,
    /// 方法级控制流图：菱形判断、循环回边和普通处理节点。
    pub flowchart: CfgGraph,
    /// 从 Controller 入口展开 Service/Mapper 的功能级大图。
    pub feature_flow: CfgGraph,
    pub flowchart_methods: Vec<MethodRef>,
    pub tables: Vec<String>,
    pub side_effects: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct MainFlow {
    pub summary: String,
    pub steps: Vec<MainFlowStep>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MainFlowStep {
    pub role: String,
    pub title: String,
    pub action: String,
    pub detail: String,
    pub input: String,
    pub output: String,
    pub file: String,
    pub line: usize,
    pub evidence: String,
    pub children: Vec<MainFlowChild>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MainFlowChild {
    pub title: String,
    pub detail: String,
    pub file: String,
    pub line: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct RequestContract {
    pub content_type: String,
    pub params: Vec<ApiParam>,
    pub body: Option<SchemaNode>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ApiParam {
    pub name: String,
    pub location: String,
    pub ty: String,
    pub required: bool,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResponseContract {
    pub raw_type: String,
    pub data_type: String,
    pub fields: Vec<SchemaNode>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SchemaNode {
    pub name: String,
    pub ty: String,
    pub required: bool,
    pub notes: String,
    pub children: Vec<SchemaNode>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Technology {
    pub name: String,
    pub evidence: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImplementationStep {
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub evidence: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct MethodRef {
    pub class_fqn: String,
    pub class: String,
    pub method: String,
    pub label: String,
    pub file: String,
    pub line: usize,
}

pub fn catalog(project: &JavaProject, aliases: &HashMap<String, String>) -> ApiCatalog {
    let entries = project.entries();
    let mut groups: BTreeMap<String, Vec<ChainEntry>> = BTreeMap::new();
    for entry in &entries {
        groups
            .entry(module_name(entry))
            .or_default()
            .push(entry.clone());
    }
    let mut modules = groups
        .into_iter()
        .map(|(key, entries)| {
            let controllers: BTreeSet<&str> = entries
                .iter()
                .map(|entry| entry.controller_fqn.as_str())
                .collect();
            let first = entries.first();
            let (inferred, inferred_source) = infer_business_name(&key, &entries);
            let alias = aliases.get(&key).cloned();
            let name = alias.clone().unwrap_or(inferred);
            let naming_source = if alias.is_some() {
                "alias".to_string()
            } else {
                inferred_source.to_string()
            };
            let category = if naming_source == "inferred" || naming_source == "alias" {
                "business"
            } else if key.starts_with("管理后台 - ") {
                "admin"
            } else {
                "technical"
            };
            let artifacts = ModuleArtifacts::default();
            ApiModule {
                id: key.clone(),
                name: name.clone(),
                technical_name: technical_name(&entries),
                naming_source,
                category: category.to_string(),
                entries: entries.len(),
                controllers: controllers.len(),
                description: business_description(&name, &entries),
                sample_method: first
                    .map(|entry| entry.http_method.clone())
                    .unwrap_or_default(),
                sample_path: first.map(|entry| entry.path.clone()).unwrap_or_default(),
                primary_entry_id: first.map(|entry| entry.id.clone()).unwrap_or_default(),
                artifacts,
            }
        })
        .collect::<Vec<_>>();
    modules.sort_by(|left, right| {
        category_rank(&left.category)
            .cmp(&category_rank(&right.category))
            .then(business_rank(&left.name).cmp(&business_rank(&right.name)))
            .then(right.entries.cmp(&left.entries))
            .then(left.name.cmp(&right.name))
    });
    let controllers = entries
        .iter()
        .map(|entry| entry.controller_fqn.as_str())
        .collect::<BTreeSet<_>>()
        .len();
    ApiCatalog {
        modules,
        entries: entries.len(),
        controllers,
    }
}

pub fn detail(project: &JavaProject, key: &str, alias: Option<&str>) -> Option<ApiModuleDetail> {
    let entries = project
        .entries()
        .into_iter()
        .filter(|entry| module_name(entry) == key)
        .collect::<Vec<_>>();
    if entries.is_empty() {
        return None;
    }
    let (inferred, _) = infer_business_name(key, &entries);
    let name = alias
        .filter(|name| !name.trim().is_empty())
        .unwrap_or(&inferred)
        .to_string();
    let entries_for_detail = entries.clone();
    let mut contracts = Vec::new();
    for entry in entries {
        let Some(class) = project
            .classes()
            .find(|class| class.fqn == entry.controller_fqn)
        else {
            continue;
        };
        let Some(method) = class
            .methods
            .iter()
            .find(|method| method.name == entry.method)
        else {
            continue;
        };
        let chain = project.chain(&entry.id);
        let request = request_contract(project, class, method);
        let response = response_contract(project, class, method);
        let technologies = technologies(chain.as_ref(), class, method);
        let implementation = chain.as_ref().map(implementation_steps).unwrap_or_default();
        let flow = chain
            .as_ref()
            .map(FlowGraph::from_chain)
            .unwrap_or_default();
        let flowchart_methods = chain
            .as_ref()
            .map(|chain| method_refs(project, chain, &entry))
            .unwrap_or_default();
        let flowchart = flowchart_methods
            .iter()
            .filter_map(|method| project.method_cfg(&method.class_fqn, &method.method))
            .max_by_key(|cfg| control_flow_score(cfg))
            .filter(|cfg| has_control_flow(cfg))
            .or_else(|| project.method_cfg(&entry.controller_fqn, &entry.method))
            .unwrap_or_default();
        let feature_flow =
            interflow::build_feature_flow(project, &entry.controller_fqn, &entry.method);
        let (tables, side_effects) = chain
            .as_ref()
            .map(|chain| (chain.tables.clone(), chain.side_effects.clone()))
            .unwrap_or_default();
        let main_flow = chain
            .as_ref()
            .map(|chain| build_main_flow(&entry, chain, &request, &response))
            .unwrap_or_default();
        contracts.push(ApiContract {
            entry,
            main_flow,
            request,
            response,
            technologies,
            implementation,
            flow,
            flowchart,
            feature_flow,
            flowchart_methods,
            tables,
            side_effects,
        });
    }
    Some(ApiModuleDetail {
        id: key.to_string(),
        name,
        technical_name: technical_name(&entries_for_detail),
        entries: contracts,
    })
}

fn module_name(entry: &ChainEntry) -> String {
    if let Some(name) = controller_business_name(&entry.controller) {
        return format!("business:{name}");
    }
    if let Some(name) = path_business_name(&entry.path) {
        return format!("business:{name}");
    }
    let feature = entry.feature.trim();
    if !feature.is_empty() {
        feature.to_string()
    } else {
        entry.controller.clone()
    }
}

fn technical_name(entries: &[ChainEntry]) -> String {
    let names = entries
        .iter()
        .map(|entry| {
            let feature = entry.feature.trim();
            if feature.is_empty() {
                entry.controller.as_str()
            } else {
                feature
            }
        })
        .collect::<BTreeSet<_>>();
    names.into_iter().collect::<Vec<_>>().join(" · ")
}

fn category_rank(category: &str) -> u8 {
    match category {
        "business" => 0,
        "admin" => 1,
        _ => 2,
    }
}

fn business_rank(name: &str) -> u8 {
    match name {
        "品牌监测" => 0,
        "账户上下文" => 1,
        "任务处理" => 2,
        "监测结果" => 3,
        "监测报告" => 4,
        "关键词研究" => 5,
        "AI 洞察" => 6,
        "成员与邀请" => 7,
        "对话" => 8,
        _ => 20,
    }
}

fn infer_business_name(key: &str, entries: &[ChainEntry]) -> (String, &'static str) {
    if let Some(name) = key.strip_prefix("business:") {
        return (name.to_string(), "inferred");
    }
    let first = entries.first();
    if let Some(entry) = first {
        if let Some(name) = controller_business_name(&entry.controller) {
            return (name.to_string(), "inferred");
        }
        if let Some(name) = path_business_name(&entry.path) {
            return (name.to_string(), "inferred");
        }
    }
    if let Some(rest) = key.strip_prefix("管理后台 - ") {
        return (format!("后台 · {}", rest.trim()), "tag");
    }
    if key
        .chars()
        .any(|character| ('\u{4e00}'..='\u{9fff}').contains(&character))
    {
        return (key.to_string(), "tag");
    }
    (key.to_string(), "controller")
}

fn controller_business_name(controller: &str) -> Option<&'static str> {
    let controller = controller.strip_suffix("Controller").unwrap_or(controller);
    match controller {
        "AdminMatrix" | "BrandProfile" | "Brand" => Some("品牌监测"),
        "Me" | "AccountContext" => Some("账户上下文"),
        "AiDashboard" => Some("AI 洞察"),
        "KeywordResearch" => Some("关键词研究"),
        "Result" | "Observation" => Some("监测结果"),
        "Report" => Some("监测报告"),
        "Chat" => Some("对话"),
        "Member" | "Invitation" => Some("成员与邀请"),
        "PartnerAdmin" | "Partner" => Some("合作伙伴"),
        "MqAdmin" => Some("消息队列运维"),
        "Setting" => Some("设置管理"),
        "PlatformSetting" => Some("平台配置"),
        "Auth" => Some("认证与设备"),
        "AdminAccount" => Some("后台账号"),
        "Task" | "TaskController" => Some("任务处理"),
        _ => None,
    }
}

fn path_business_name(path: &str) -> Option<&'static str> {
    let path = path.to_ascii_lowercase();
    if path.contains("/account-context") {
        Some("账户上下文")
    } else if path.contains("/brand") {
        Some("品牌监测")
    } else if path.contains("/keyword-research") {
        Some("关键词研究")
    } else if path.contains("/observations") || path.contains("/results") {
        Some("监测结果")
    } else if path.contains("/reports") {
        Some("监测报告")
    } else if path.contains("/ai-dashboard") {
        Some("AI 洞察")
    } else if path.contains("/chat") {
        Some("对话")
    } else if path.contains("/tasks") {
        Some("任务处理")
    } else if path.contains("/invitations") {
        Some("成员与邀请")
    } else {
        None
    }
}

fn business_description(name: &str, entries: &[ChainEntry]) -> String {
    if let Some(text) = match name {
        "品牌监测" => Some("查看品牌矩阵、品牌分页与监测配置"),
        "账户上下文" => Some("读取当前账户、租户与权限上下文"),
        "AI 洞察" => Some("触发 AI 分析并读取洞察看板"),
        "关键词研究" => Some("管理关键词研究任务与结果"),
        "监测结果" => Some("查询各租户的监测结果与观察记录"),
        "监测报告" => Some("生成、查询和下载监测报告"),
        "对话" => Some("读取对话动作、消息与设备状态"),
        "成员与邀请" => Some("管理组织成员和邀请流程"),
        "合作伙伴" => Some("管理平台合作伙伴与授权"),
        "消息队列运维" => Some("查看死信、重试与消息队列状态"),
        "设置管理" => Some("读取和更新当前账号设置"),
        "平台配置" => Some("管理平台级功能权益和配置"),
        "认证与设备" => Some("登录认证与设备会话管理"),
        _ => None,
    } {
        return text.to_string();
    }
    let methods: BTreeSet<&str> = entries
        .iter()
        .map(|entry| entry.http_method.as_str())
        .collect();
    let methods = methods.into_iter().collect::<Vec<_>>().join("/");
    format!(
        "{} 个入口，覆盖 {}；从 {} {} 进入",
        entries.len(),
        if methods.is_empty() { "HTTP" } else { &methods },
        entries
            .first()
            .map(|entry| entry.http_method.as_str())
            .unwrap_or("HTTP"),
        entries
            .first()
            .map(|entry| entry.path.as_str())
            .unwrap_or("")
    )
}

pub fn artifacts_for(project: &JavaProject, key: &str) -> Option<ModuleArtifacts> {
    let entries = project
        .entries()
        .into_iter()
        .filter(|entry| module_name(entry) == key)
        .collect::<Vec<_>>();
    let mut selected = Vec::new();
    if let Some(first) = entries.first() {
        selected.push(first.id.clone());
    }
    if let Some(mutating) = entries.iter().find(|entry| {
        matches!(
            entry.http_method.as_str(),
            "POST" | "PUT" | "PATCH" | "DELETE"
        )
    }) && !selected.contains(&mutating.id)
    {
        selected.push(mutating.id.clone());
    }
    let mut merged = ModuleArtifacts::default();
    for entry_id in selected {
        if let Some(chain) = project.chain(&entry_id) {
            let artifacts = module_artifacts(&chain);
            merge_artifact(&mut merged.topics, artifacts.topics);
            merge_artifact(&mut merged.tables, artifacts.tables);
            merge_artifact(&mut merged.caches, artifacts.caches);
            merge_artifact(&mut merged.consumers, artifacts.consumers);
        }
    }
    if merged.topics.is_empty()
        && merged.tables.is_empty()
        && merged.caches.is_empty()
        && merged.consumers.is_empty()
        && entries.is_empty()
    {
        return None;
    }
    Some(merged)
}

fn merge_artifact(target: &mut Vec<String>, values: Vec<String>) {
    for value in values {
        if !target.contains(&value) && target.len() < 6 {
            target.push(value);
        }
    }
}

fn module_artifacts(chain: &ChainView) -> ModuleArtifacts {
    let mut topics = BTreeSet::new();
    let mut consumers = BTreeSet::new();
    for node in &chain.nodes {
        match node.kind.as_str() {
            "mq" => {
                topics.insert(short_text(&node.label));
            }
            "consumer" => {
                consumers.insert(short_text(&node.label));
            }
            _ => {}
        }
    }
    ModuleArtifacts {
        topics: topics.into_iter().take(4).collect(),
        tables: chain.tables.iter().take(4).cloned().collect(),
        caches: chain
            .side_effects
            .iter()
            .filter(|effect| {
                effect.to_ascii_lowercase().contains("redis") || effect.contains("缓存")
            })
            .take(4)
            .cloned()
            .collect(),
        consumers: consumers.into_iter().take(4).collect(),
    }
}

fn short_text(raw: &str) -> String {
    let text = raw.trim();
    if text.chars().count() <= 56 {
        text.to_string()
    } else {
        format!("{}…", text.chars().take(55).collect::<String>())
    }
}

fn chain_table_access(chain: &ChainView) -> (Vec<String>, Vec<String>) {
    let tables = chain
        .nodes
        .iter()
        .filter(|node| node.kind == "table")
        .map(|node| (node.id.as_str(), node.label.clone()))
        .collect::<HashMap<_, _>>();
    let mut writes = Vec::new();
    let mut reads = Vec::new();
    for edge in &chain.edges {
        let Some(table) = tables.get(edge.to.as_str()) else {
            continue;
        };
        let kind = edge.kind.to_ascii_uppercase();
        if kind.contains("WRITE") {
            if !writes.contains(table) {
                writes.push(table.clone());
            }
        } else if kind.contains("READ") && !reads.contains(table) {
            reads.push(table.clone());
        }
    }
    (writes, reads)
}

fn build_main_flow(
    entry: &ChainEntry,
    chain: &ChainView,
    request: &RequestContract,
    response: &ResponseContract,
) -> MainFlow {
    let stages = &chain.story.stages;
    let mut steps = Vec::new();
    let input = if let Some(body) = &request.body {
        format!("{} · 请求体 {}", request.content_type, body.ty)
    } else {
        format!("{} · {} 个参数", request.content_type, request.params.len())
    };
    steps.push(MainFlowStep {
        role: "entry".to_string(),
        title: "请求入口".to_string(),
        action: format!("{} {}", entry.http_method, entry.path),
        detail: format!("{}.{}", entry.controller, entry.method),
        input,
        output: "进入业务处理".to_string(),
        file: entry.file.clone(),
        line: entry.line,
        evidence: format!("{}:{}", entry.file, entry.line),
        children: Vec::new(),
    });

    let methods = stages
        .iter()
        .filter(|stage| stage.kind == "method")
        .collect::<Vec<_>>();
    if let Some(first) = methods.first() {
        let names = methods
            .iter()
            .take(3)
            .map(|stage| stage.title.as_str())
            .collect::<Vec<_>>()
            .join("、");
        let more = if methods.len() > 3 {
            format!(" 等 {} 个方法", methods.len())
        } else {
            String::new()
        };
        let (file, line) = evidence_location(&first.evidence);
        steps.push(MainFlowStep {
            role: "business".to_string(),
            title: "业务处理".to_string(),
            action: first.title.clone(),
            detail: format!("{}：{}{}", names, first.detail, more),
            input: if request.body.is_some() {
                "请求体".to_string()
            } else {
                "请求参数".to_string()
            },
            output: if first.returns.trim().is_empty() {
                "业务结果".to_string()
            } else {
                first.returns.clone()
            },
            file,
            line,
            evidence: first.evidence.clone(),
            children: methods
                .iter()
                .take(10)
                .map(|stage| stage_child(stage))
                .collect(),
        });
    }

    let messages = stages
        .iter()
        .filter(|stage| stage.kind == "mq")
        .collect::<Vec<_>>();
    if let Some(first) = messages.first() {
        let (file, line) = evidence_location(&first.evidence);
        steps.push(MainFlowStep {
            role: "mq".to_string(),
            title: "发送 MQ".to_string(),
            action: first.title.clone(),
            detail: first.detail.clone(),
            input: "业务处理结果".to_string(),
            output: "消息投递".to_string(),
            file,
            line,
            evidence: first.evidence.clone(),
            children: messages
                .iter()
                .take(8)
                .map(|stage| stage_child(stage))
                .collect(),
        });
    }

    let consumers = stages
        .iter()
        .filter(|stage| stage.kind == "consumer")
        .collect::<Vec<_>>();
    if let Some(first) = consumers.first() {
        let (file, line) = evidence_location(&first.evidence);
        steps.push(MainFlowStep {
            role: "consumer".to_string(),
            title: "消费者处理".to_string(),
            action: first.title.clone(),
            detail: first.detail.clone(),
            input: "消息".to_string(),
            output: "消费结果".to_string(),
            file,
            line,
            evidence: first.evidence.clone(),
            children: consumers
                .iter()
                .take(8)
                .map(|stage| stage_child(stage))
                .collect(),
        });
    } else if !messages.is_empty() {
        steps.push(MainFlowStep {
            role: "consumer".to_string(),
            title: "消费者处理".to_string(),
            action: "未解析到消费者".to_string(),
            detail: "当前仓库只确认到生产端；消费服务、Topic 订阅和落库路径需要接入消费端索引。"
                .to_string(),
            input: "消息".to_string(),
            output: "未确认".to_string(),
            file: String::new(),
            line: 0,
            evidence: String::new(),
            children: Vec::new(),
        });
    }

    let data = stages
        .iter()
        .filter(|stage| stage.kind == "data")
        .collect::<Vec<_>>();
    let (written_tables, read_tables) = chain_table_access(chain);
    if !data.is_empty() || !chain.tables.is_empty() {
        let has_write = !written_tables.is_empty()
            || data.iter().any(|stage| {
                stage.title.contains("写入")
                    || stage.title.contains("新增")
                    || stage.title.contains("更新")
            });
        let has_read =
            !read_tables.is_empty() || data.iter().any(|stage| stage.title.contains("读取"));
        let action = match (has_write, has_read) {
            (true, true) => "读写 MySQL",
            (true, false) => "写 MySQL",
            (false, true) => "读 MySQL",
            (false, false) => "访问 MySQL",
        };
        let mut children = data
            .iter()
            .take(10)
            .map(|stage| stage_child(stage))
            .collect::<Vec<_>>();
        if children.is_empty() {
            for node in chain
                .nodes
                .iter()
                .filter(|node| node.kind == "mapper")
                .take(8)
            {
                children.push(MainFlowChild {
                    title: node.label.clone(),
                    detail: node.detail.clone(),
                    file: node.file.clone(),
                    line: node.line,
                });
            }
        }
        let (file, line) = data
            .first()
            .map(|stage| evidence_location(&stage.evidence))
            .or_else(|| {
                chain
                    .nodes
                    .iter()
                    .find(|node| node.kind == "mapper")
                    .map(|node| (node.file.clone(), node.line))
            })
            .unwrap_or_default();
        let detail = if data.is_empty() {
            let mut parts = Vec::new();
            if !written_tables.is_empty() {
                parts.push(format!("写入：{}", written_tables.join("、")));
            }
            if !read_tables.is_empty() {
                parts.push(format!("读取：{}", read_tables.join("、")));
            }
            if parts.is_empty() {
                format!("访问：{}", chain.tables.join("、"))
            } else {
                parts.join("；")
            }
        } else {
            data.iter()
                .map(|stage| stage.title.as_str())
                .collect::<Vec<_>>()
                .join("；")
        };
        let output = if !written_tables.is_empty() || !read_tables.is_empty() {
            let mut names = BTreeSet::new();
            for table in written_tables.iter().chain(read_tables.iter()) {
                names.insert(table.clone());
            }
            names.into_iter().collect::<Vec<_>>().join("、")
        } else {
            chain.tables.join("、")
        };
        steps.push(MainFlowStep {
            role: "data".to_string(),
            title: "数据库".to_string(),
            action: action.to_string(),
            detail,
            input: "业务结果".to_string(),
            output,
            file,
            line,
            evidence: data
                .first()
                .map(|stage| stage.evidence.clone())
                .unwrap_or_default(),
            children,
        });
    }

    let caches = stages
        .iter()
        .filter(|stage| stage.kind == "cache")
        .collect::<Vec<_>>();
    if let Some(first) = caches.first() {
        let (file, line) = evidence_location(&first.evidence);
        steps.push(MainFlowStep {
            role: "cache".to_string(),
            title: "缓存".to_string(),
            action: "更新 Redis".to_string(),
            detail: first.detail.clone(),
            input: "业务结果".to_string(),
            output: "缓存键".to_string(),
            file,
            line,
            evidence: first.evidence.clone(),
            children: caches
                .iter()
                .take(8)
                .map(|stage| stage_child(stage))
                .collect(),
        });
    }

    steps.push(MainFlowStep {
        role: "response".to_string(),
        title: "流程终止".to_string(),
        action: format!("返回 {}", entry.http_method),
        detail: format!(
            "{} · 读取 {} 张表，写入 {} 张表",
            response.raw_type, chain.story.summary.read_tables, chain.story.summary.write_tables
        ),
        input: "业务处理结果".to_string(),
        output: response.data_type.clone(),
        file: entry.file.clone(),
        line: entry.line,
        evidence: format!("{}:{}", entry.file, entry.line),
        children: Vec::new(),
    });

    MainFlow {
        summary: format!(
            "{} 步 · {} 条消息 · {} 张表",
            steps.len(),
            messages.len(),
            chain.tables.len()
        ),
        steps,
    }
}

fn stage_child(stage: &crate::frontend::story::StoryStage) -> MainFlowChild {
    let (file, line) = evidence_location(&stage.evidence);
    MainFlowChild {
        title: stage.title.clone(),
        detail: stage.detail.clone(),
        file,
        line,
    }
}

fn evidence_location(evidence: &str) -> (String, usize) {
    // 故事阶段可能把多个证据用 `·` / `；` 串在一起，取第一个可解析的 `file:line`。
    for part in evidence.split(['·', '；', ';', '\n']) {
        let part = part.trim();
        if let Some((file, line)) = part.rsplit_once(':')
            && let Ok(line) = line.parse::<usize>()
            && !file.trim().is_empty()
        {
            return (file.trim().to_string(), line);
        }
    }
    (evidence.trim().to_string(), 0)
}

fn method_refs(project: &JavaProject, chain: &ChainView, entry: &ChainEntry) -> Vec<MethodRef> {
    let mut refs = Vec::new();
    let mut seen = HashSet::new();

    if let Some(class) = project
        .classes()
        .find(|class| class.fqn == entry.controller_fqn)
    {
        push_method_ref(
            &mut refs,
            &mut seen,
            &class.fqn,
            &class.simple,
            &entry.method,
            &class.file,
            entry.line,
        );
    }
    for node in &chain.nodes {
        if node.kind != "method" {
            continue;
        }
        for class in project.classes() {
            if class.file != node.file {
                continue;
            }
            for method in &class.methods {
                if method.line != node.line {
                    continue;
                }
                if method.cfg.nodes.is_empty() {
                    continue;
                }
                push_method_ref(
                    &mut refs,
                    &mut seen,
                    &class.fqn,
                    &class.simple,
                    &method.name,
                    &class.file,
                    method.line,
                );
            }
        }
        if seen.len() >= 40 {
            break;
        }
    }
    refs
}

fn push_method_ref(
    refs: &mut Vec<MethodRef>,
    seen: &mut HashSet<String>,
    class_fqn: &str,
    class: &str,
    method: &str,
    file: &str,
    line: usize,
) {
    let key = format!("{class_fqn}::{method}");
    if !seen.insert(key) {
        return;
    }
    refs.push(MethodRef {
        class_fqn: class_fqn.to_string(),
        class: class.to_string(),
        method: method.to_string(),
        label: format!("{class}.{method}"),
        file: file.to_string(),
        line,
    });
}

fn control_flow_score(cfg: &CfgGraph) -> usize {
    cfg.nodes
        .iter()
        .filter(|node| node.kind == "decision")
        .count()
        * 3
        + cfg.nodes.iter().filter(|node| node.kind == "loop").count() * 5
        + cfg
            .nodes
            .iter()
            .filter(|node| node.kind == "switch")
            .count()
            * 2
}

fn has_control_flow(cfg: &CfgGraph) -> bool {
    cfg.nodes
        .iter()
        .any(|node| matches!(node.kind.as_str(), "decision" | "loop" | "switch"))
}

fn implementation_steps(chain: &ChainView) -> Vec<ImplementationStep> {
    // 默认只展示前 8 步，但消息生产/消费和未解析缺口不能因为排在后面被截掉。
    // 先保留前 8 步，再按原顺序补回语义阶段，避免响应被排到 MQ 前面。
    let stages = &chain.story.stages;
    let mut keep: BTreeSet<usize> = (0..8.min(stages.len())).collect();
    for (index, stage) in stages.iter().enumerate() {
        if matches!(stage.kind.as_str(), "mq" | "consumer" | "unresolved") {
            keep.insert(index);
        }
    }
    stages
        .iter()
        .enumerate()
        .filter(|(index, _)| keep.contains(index))
        .take(14)
        .map(|(_, stage)| ImplementationStep {
            kind: stage.kind.clone(),
            title: stage.title.clone(),
            detail: stage.detail.clone(),
            evidence: stage.evidence.clone(),
        })
        .collect()
}

fn request_contract(
    project: &JavaProject,
    class: &JavaClass,
    method: &JavaMethod,
) -> RequestContract {
    let mut params = Vec::new();
    let mut body = None;
    let mut content_type = "无请求体".to_string();
    for param in &method.params {
        let ty = param.ty.trim();
        if ty.is_empty() || ignored_param(ty) {
            continue;
        }
        let base = base_type(ty);
        if has_annotation(&param.annotations, "RequestBody") {
            if body.is_none() {
                body = Some(schema_node(
                    project,
                    ty,
                    &param.annotations,
                    class,
                    "body",
                    0,
                    &mut HashSet::new(),
                ));
                content_type = "application/json".to_string();
            }
            continue;
        }
        if matches!(base.as_str(), "MultipartFile" | "Part") {
            content_type = "multipart/form-data".to_string();
        }
        let (location, required) = param_location(param, &base);
        params.push(ApiParam {
            name: param_name(param),
            location,
            ty: ty.to_string(),
            required,
            notes: annotation_notes(&param.annotations),
        });
    }
    if params.is_empty() && body.is_none() {
        content_type = "无请求体或参数".to_string();
    } else if body.is_none() && content_type == "无请求体" {
        content_type = "query / path / header".to_string();
    }
    let note = if body.is_some() {
        "请求体字段来自 DTO/record；未解析的泛型保留原类型。".to_string()
    } else {
        "参数位置来自 Spring 注解；未标注的简单类型按 query 处理。".to_string()
    };
    RequestContract {
        content_type,
        params,
        body,
        note,
    }
}

fn response_contract(
    project: &JavaProject,
    class: &JavaClass,
    method: &JavaMethod,
) -> ResponseContract {
    let raw_type = method.return_type.trim().to_string();
    if raw_type.is_empty() {
        return ResponseContract {
            raw_type,
            data_type: String::new(),
            fields: Vec::new(),
            note: "没有解析到返回类型。".to_string(),
        };
    }
    let mut current = raw_type.clone();
    let mut notes = Vec::new();
    for _ in 0..5 {
        let base = base_type(&current);
        if matches!(
            base.as_str(),
            "ResponseEntity" | "Mono" | "Flux" | "Optional"
        ) {
            let Some(inner) = generic_arg(&current) else {
                break;
            };
            match base.as_str() {
                "ResponseEntity" => notes.push("HTTP 状态/响应头由 ResponseEntity 控制"),
                "Mono" | "Flux" => notes.push("响应式返回，实际载荷在流中"),
                "Optional" => notes.push("可能为空，前端需要处理 null"),
                _ => {}
            }
            current = inner;
            continue;
        }
        break;
    }
    let base = base_type(&current);
    if matches!(
        base.as_str(),
        "Void" | "void" | "Unit" | "ResponseEntity" | "ApiResponse<Void>"
    ) && generic_arg(&current).is_none()
    {
        return ResponseContract {
            raw_type,
            data_type: String::new(),
            fields: Vec::new(),
            note: "无响应体（Void/204）。".to_string(),
        };
    }
    let inner = generic_arg(&current);
    let wrapper = matches!(
        base.as_str(),
        "ApiResponse" | "CommonResult" | "Result" | "R" | "PageResult" | "IPage" | "Page"
    );
    let mut fields = Vec::new();
    let mut data_type = String::new();
    if wrapper && inner.is_some() {
        data_type = inner.clone().unwrap_or_default();
        if let Some(wrapper_class) = project.resolve_type(&current, class) {
            for field in wrapper_class
                .fields
                .iter()
                .filter(|field| !is_constant(field))
                .take(20)
            {
                let mut node = field_node(project, field, wrapper_class, 0, &mut HashSet::new());
                if field.name == "data" || base_type(&field.ty) == "T" {
                    let inner_node = schema_node(
                        project,
                        &data_type,
                        &[],
                        wrapper_class,
                        "[]",
                        1,
                        &mut HashSet::new(),
                    );
                    node.ty = data_type.clone();
                    node.required = inner_node.required;
                    node.notes = inner_node.notes;
                    node.children = inner_node.children;
                }
                fields.push(node);
            }
        } else {
            fields.push(SchemaNode {
                name: "data".to_string(),
                ty: data_type.clone(),
                required: true,
                notes: "外层响应类未在当前源码解析到".to_string(),
                children: schema_node(
                    project,
                    &data_type,
                    &[],
                    class,
                    "[]",
                    1,
                    &mut HashSet::new(),
                )
                .children,
            });
        }
    } else if matches!(base.as_str(), "String" | "CharSequence") {
        notes.push("文本响应，不是 JSON 对象");
    } else if matches!(base.as_str(), "Map" | "HashMap" | "JSONObject") {
        notes.push("动态键值对象，字段需以实际返回为准");
    } else {
        fields = schema_fields(project, &current, class);
    }
    ResponseContract {
        raw_type,
        data_type,
        fields,
        note: notes.join("；"),
    }
}

fn schema_fields(project: &JavaProject, ty: &str, context: &JavaClass) -> Vec<SchemaNode> {
    let base = base_type(ty);
    if matches!(
        base.as_str(),
        "String" | "Void" | "void" | "int" | "long" | "boolean"
    ) {
        return Vec::new();
    }
    let Some(class) = project.resolve_type(ty, context) else {
        return Vec::new();
    };
    class
        .fields
        .iter()
        .filter(|field| !is_constant(field))
        .take(20)
        .map(|field| field_node(project, field, class, 0, &mut HashSet::new()))
        .collect()
}

fn is_constant(field: &JavaField) -> bool {
    !field.name.is_empty()
        && field.name.chars().all(|character| {
            character.is_ascii_uppercase() || character == '_' || character.is_ascii_digit()
        })
}

fn field_node(
    project: &JavaProject,
    field: &JavaField,
    context: &JavaClass,
    depth: usize,
    seen: &mut HashSet<String>,
) -> SchemaNode {
    let mut node = schema_node(
        project,
        &field.ty,
        &field.annotations,
        context,
        &field.name,
        depth + 1,
        seen,
    );
    node.required = required_from(&field.annotations) || node.required;
    node
}

#[allow(clippy::too_many_arguments)]
fn schema_node(
    project: &JavaProject,
    ty: &str,
    annotations: &[Annotation],
    context: &JavaClass,
    name: &str,
    depth: usize,
    seen: &mut HashSet<String>,
) -> SchemaNode {
    let ty = ty.trim();
    let base = base_type(ty);
    let notes = annotation_notes(annotations);
    let required = required_from(annotations);
    if depth > 3 {
        return SchemaNode {
            name: name.to_string(),
            ty: ty.to_string(),
            required,
            notes: join_notes(notes, "展开到 3 层"),
            children: Vec::new(),
        };
    }
    if let Some(inner) = collection_item(ty) {
        let child = schema_node(project, &inner, &[], context, "[]", depth + 1, seen);
        return SchemaNode {
            name: name.to_string(),
            ty: ty.to_string(),
            required,
            notes: join_notes(notes, "集合"),
            children: vec![child],
        };
    }
    if matches!(base.as_str(), "Map" | "HashMap" | "JSONObject") {
        return SchemaNode {
            name: name.to_string(),
            ty: ty.to_string(),
            required,
            notes: join_notes(notes, "动态键值"),
            children: Vec::new(),
        };
    }
    if is_simple_type(&base) {
        return SchemaNode {
            name: name.to_string(),
            ty: ty.to_string(),
            required,
            notes,
            children: Vec::new(),
        };
    }
    let Some(class) = project.resolve_type(ty, context) else {
        return SchemaNode {
            name: name.to_string(),
            ty: ty.to_string(),
            required,
            notes: join_notes(notes, "未解析类型"),
            children: Vec::new(),
        };
    };
    if class.kind == "enum" {
        return SchemaNode {
            name: name.to_string(),
            ty: class.simple.clone(),
            required,
            notes: join_notes(notes, "枚举"),
            children: Vec::new(),
        };
    }
    if !seen.insert(class.fqn.clone()) {
        return SchemaNode {
            name: name.to_string(),
            ty: class.simple.clone(),
            required,
            notes: join_notes(notes, "递归类型，已截断"),
            children: Vec::new(),
        };
    }
    let children = class
        .fields
        .iter()
        .filter(|field| !is_constant(field))
        .take(20)
        .map(|field| field_node(project, field, class, depth + 1, seen))
        .collect::<Vec<_>>();
    seen.remove(&class.fqn);
    SchemaNode {
        name: name.to_string(),
        ty: if class.simple.is_empty() {
            ty.to_string()
        } else {
            class.simple.clone()
        },
        required,
        notes,
        children,
    }
}

fn technologies(
    chain: Option<&ChainView>,
    class: &JavaClass,
    method: &JavaMethod,
) -> Vec<Technology> {
    let mut out = BTreeMap::<String, String>::new();
    add_tech(
        &mut out,
        "Spring MVC",
        format!("{}:{} · @RestController", class.file, class.line),
    );
    if let Some(chain) = chain {
        if !chain.tables.is_empty() {
            add_tech(
                &mut out,
                "MySQL",
                format!(
                    "{}:{} · {}",
                    class.file,
                    method.line,
                    chain.tables.join(", ")
                ),
            );
        }
        if chain
            .nodes
            .iter()
            .any(|node| matches!(node.kind.as_str(), "mapper" | "repository"))
        {
            add_tech(
                &mut out,
                "MyBatis / Mapper",
                format!("{}:{} · 调用链包含 Mapper", class.file, method.line),
            );
        }
        if chain.nodes.iter().any(|node| node.kind == "cache")
            || chain
                .side_effects
                .iter()
                .any(|effect| effect.contains("Redis"))
        {
            add_tech(
                &mut out,
                "Redis",
                format!("{}:{} · 缓存调用", class.file, method.line),
            );
        }
        if chain.nodes.iter().any(|node| node.kind == "external")
            || chain
                .side_effects
                .iter()
                .any(|effect| effect.contains("外部服务"))
        {
            add_tech(
                &mut out,
                "Feign / 外部服务",
                format!("{}:{} · 外部调用", class.file, method.line),
            );
        }
    }
    for annotation in class.annotations.iter().chain(method.annotations.iter()) {
        match annotation.name.as_str() {
            "Transactional" => add_tech(
                &mut out,
                "Spring 事务",
                format!("{}:{} · @Transactional", class.file, method.line),
            ),
            "Async" => add_tech(
                &mut out,
                "异步执行",
                format!("{}:{} · @Async", class.file, method.line),
            ),
            "PreAuthorize" | "SaCheckPermission" | "Secured" => add_tech(
                &mut out,
                "权限校验",
                format!("{}:{} · @{}", class.file, method.line, annotation.name),
            ),
            "Cacheable" => add_tech(
                &mut out,
                "Spring Cache",
                format!("{}:{} · @Cacheable", class.file, method.line),
            ),
            "Scheduled" => add_tech(
                &mut out,
                "定时任务",
                format!("{}:{} · @Scheduled", class.file, method.line),
            ),
            "RabbitListener" | "KafkaListener" | "RocketMQMessageListener" => add_tech(
                &mut out,
                "消息队列",
                format!("{}:{} · @{}", class.file, method.line, annotation.name),
            ),
            _ => {}
        }
    }
    let mut types = class
        .fields
        .iter()
        .map(|field| field.ty.as_str())
        .collect::<Vec<_>>();
    types.extend(method.locals.iter().map(|local| local.ty.as_str()));
    types.extend(method.params.iter().map(|param| param.ty.as_str()));
    for ty in types {
        let lower = ty.to_ascii_lowercase();
        if lower.contains("redistemplate") || lower.contains("redisclient") {
            add_tech(
                &mut out,
                "Redis",
                format!("{}:{} · 字段/局部变量 {}", class.file, method.line, ty),
            );
        }
        if lower.contains("rabbit")
            || lower.contains("kafka")
            || lower.contains("rocketmq")
            || lower.contains("streambridge")
        {
            add_tech(
                &mut out,
                "消息队列",
                format!("{}:{} · 字段/局部变量 {}", class.file, method.line, ty),
            );
        }
        if lower.contains("mongotemplate") {
            add_tech(
                &mut out,
                "MongoDB",
                format!("{}:{} · 字段/局部变量 {}", class.file, method.line, ty),
            );
        }
        if lower.contains("elasticsearch") || lower.contains("resthighlevelclient") {
            add_tech(
                &mut out,
                "Elasticsearch",
                format!("{}:{} · 字段/局部变量 {}", class.file, method.line, ty),
            );
        }
    }
    let validation = method
        .params
        .iter()
        .flat_map(|param| param.annotations.iter())
        .any(|annotation| {
            matches!(
                annotation.name.as_str(),
                "Valid" | "Validated" | "NotNull" | "NotBlank" | "NotEmpty" | "Size" | "Pattern"
            )
        });
    if validation {
        add_tech(
            &mut out,
            "Bean Validation",
            format!("{}:{} · 参数约束", class.file, method.line),
        );
    }
    out.into_iter()
        .map(|(name, evidence)| Technology { name, evidence })
        .collect()
}

fn add_tech(out: &mut BTreeMap<String, String>, name: &str, evidence: String) {
    out.entry(name.to_string()).or_insert(evidence);
}

fn param_location(param: &JavaParam, base: &str) -> (String, bool) {
    let raw = param
        .annotations
        .iter()
        .map(|annotation| annotation.raw.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let required = !raw.contains("required = false")
        && !raw.contains("required=false")
        && !raw.contains("required = false");
    if has_annotation(&param.annotations, "PathVariable") {
        ("path".to_string(), true)
    } else if has_annotation(&param.annotations, "RequestHeader") {
        ("header".to_string(), required)
    } else if has_annotation(&param.annotations, "CookieValue") {
        ("cookie".to_string(), required)
    } else if has_annotation(&param.annotations, "RequestPart")
        || has_annotation(&param.annotations, "ModelAttribute")
    {
        ("form".to_string(), required)
    } else if has_annotation(&param.annotations, "RequestParam") || is_simple_type(base) {
        ("query".to_string(), required)
    } else {
        ("form".to_string(), required)
    }
}

fn param_name(param: &JavaParam) -> String {
    for annotation in &param.annotations {
        if !matches!(
            annotation.name.as_str(),
            "RequestParam" | "PathVariable" | "RequestHeader" | "CookieValue" | "RequestPart"
        ) {
            continue;
        }
        if let Some(value) = annotation_declared_name(annotation) {
            return value;
        }
    }
    param.name.clone()
}

fn annotation_declared_name(annotation: &Annotation) -> Option<String> {
    let start = annotation.raw.find('(')?;
    let end = annotation.raw.rfind(')')?;
    if end <= start {
        return None;
    }
    let inner = &annotation.raw[start + 1..end];
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;
    let mut quote = false;
    let mut escape = false;
    for character in inner.chars() {
        if escape {
            current.push(character);
            escape = false;
            continue;
        }
        if character == '\\' && quote {
            current.push(character);
            escape = true;
            continue;
        }
        if character == '"' {
            quote = !quote;
            current.push(character);
            continue;
        }
        if !quote {
            match character {
                '(' | '<' | '[' | '{' => depth += 1,
                ')' | '>' | ']' | '}' => depth = depth.saturating_sub(1),
                ',' if depth == 0 => {
                    parts.push(current.trim().to_string());
                    current.clear();
                    continue;
                }
                _ => {}
            }
        }
        current.push(character);
    }
    if !current.trim().is_empty() {
        parts.push(current.trim().to_string());
    }
    for part in parts {
        if let Some(position) = part.find('=') {
            let key = part[..position].trim();
            if key != "value" && key != "name" {
                continue;
            }
            if let Some(value) = quoted_value(&part[position + 1..]) {
                return Some(value);
            }
        } else if let Some(value) = quoted_value(&part) {
            return Some(value);
        }
    }
    None
}

fn quoted_value(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let start = raw.find('"')?;
    let rest = &raw[start + 1..];
    let end = rest.find('"')?;
    let value = &rest[..end];
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

fn annotation_notes(annotations: &[Annotation]) -> String {
    let notes = annotations
        .iter()
        .filter(|annotation| {
            !matches!(
                annotation.name.as_str(),
                "RequestParam"
                    | "PathVariable"
                    | "RequestHeader"
                    | "CookieValue"
                    | "RequestPart"
                    | "ModelAttribute"
                    | "RequestBody"
                    | "Valid"
                    | "Validated"
            )
        })
        .map(|annotation| annotation.raw.trim_start_matches('@').to_string())
        .collect::<Vec<_>>();
    notes.join("; ").chars().take(160).collect()
}

fn required_from(annotations: &[Annotation]) -> bool {
    annotations.iter().any(|annotation| {
        matches!(
            annotation.name.as_str(),
            "NotNull" | "NotBlank" | "NotEmpty"
        )
    })
}

fn has_annotation(annotations: &[Annotation], name: &str) -> bool {
    annotations.iter().any(|annotation| annotation.name == name)
}

fn join_notes(left: String, right: &str) -> String {
    if left.is_empty() {
        right.to_string()
    } else {
        format!("{left}; {right}")
    }
}

fn ignored_param(ty: &str) -> bool {
    matches!(
        base_type(ty).as_str(),
        "HttpServletRequest"
            | "HttpServletResponse"
            | "HttpSession"
            | "Principal"
            | "Authentication"
            | "BindingResult"
            | "Model"
            | "ModelMap"
            | "WebRequest"
            | "ServerHttpRequest"
            | "ServerHttpResponse"
            | "HttpHeaders"
    )
}

fn is_simple_type(ty: &str) -> bool {
    matches!(
        ty,
        "String"
            | "CharSequence"
            | "int"
            | "Integer"
            | "long"
            | "Long"
            | "short"
            | "Short"
            | "byte"
            | "Byte"
            | "float"
            | "Float"
            | "double"
            | "Double"
            | "boolean"
            | "Boolean"
            | "BigDecimal"
            | "BigInteger"
            | "Date"
            | "LocalDate"
            | "LocalDateTime"
            | "LocalTime"
            | "Instant"
            | "UUID"
            | "MultipartFile"
            | "File"
            | "Part"
    )
}

fn base_type(ty: &str) -> String {
    let text = ty.trim();
    let text = text.split('<').next().unwrap_or(text);
    text.trim_end_matches("[]")
        .trim_end_matches("...")
        .trim_start_matches("? extends ")
        .trim()
        .to_string()
}

fn generic_arg(ty: &str) -> Option<String> {
    let start = ty.find('<')?;
    let mut depth = 0usize;
    for (index, character) in ty[start..].char_indices() {
        match character {
            '<' => depth += 1,
            '>' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(ty[start + 1..start + index].trim().to_string());
                }
            }
            _ => {}
        }
    }
    None
}

fn collection_item(ty: &str) -> Option<String> {
    let base = base_type(ty);
    if matches!(
        base.as_str(),
        "List" | "Set" | "Collection" | "Iterable" | "ArrayList" | "HashSet"
    ) {
        return generic_arg(ty);
    }
    if ty.trim().ends_with("[]") {
        return Some(ty.trim().trim_end_matches("[]").to_string());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = r#"
package com.acme.demo;
import org.springframework.web.bind.annotation.*;
import jakarta.validation.Valid;
import jakarta.validation.constraints.NotBlank;
import jakarta.validation.constraints.Size;
import java.util.List;
@Tag(name = "Items")
@RestController
@RequestMapping("/api/demo")
public class DemoController {
    @GetMapping("/items")
    public ApiResponse<ItemResp> list(
            @RequestParam(name = "page", defaultValue = "1") int page,
            @RequestParam(defaultValue = "20") int size,
            @RequestHeader(value = "If-Match", required = false) String etag) {
        return null;
    }
    @PostMapping("/items")
    public ApiResponse<ItemResp> create(@Valid @RequestBody CreateReq request) {
        return null;
    }
    @DeleteMapping("/items/{id}")
    public ResponseEntity<Void> remove(@PathVariable("id") Long id) {
        return ResponseEntity.noContent().build();
    }
}
class ApiResponse<T> {
    private int code;
    private String message;
    private T data;
}
record CreateReq(
        @NotBlank String name,
        @Size(max = 20, message = "备注过长") String note,
        List<ItemLine> lines) {
}
record ItemLine(String sku, int qty) {
}
record ItemResp(String id, String name) {
}
"#;

    #[test]
    fn builds_module_and_api_contracts() {
        let project = JavaProject::from_sources(&[("src/DemoController.java", SOURCE)]);
        let catalog = catalog(&project, &HashMap::new());
        assert_eq!(catalog.modules.len(), 1);
        assert_eq!(catalog.modules[0].name, "Items");
        assert_eq!(catalog.modules[0].entries, 3);
        assert!(!catalog.modules[0].id.is_empty());

        let detail = detail(&project, "Items", None).unwrap();
        assert_eq!(detail.entries.len(), 3);
        assert_eq!(detail.name, "Items");
        let first_flow = &detail.entries[0].main_flow;
        assert_eq!(
            first_flow.steps.first().map(|step| step.role.as_str()),
            Some("entry")
        );
        assert_eq!(
            first_flow.steps.last().map(|step| step.role.as_str()),
            Some("response")
        );
        let create = detail
            .entries
            .iter()
            .find(|entry| entry.entry.method == "create")
            .unwrap();
        assert_eq!(create.request.content_type, "application/json");
        let body = create.request.body.as_ref().unwrap();
        assert!(body.children.iter().any(|field| field.name == "name"
            && field.required
            && field.notes.contains("NotBlank")));
        assert!(
            body.children
                .iter()
                .any(|field| field.name == "note" && field.notes.contains("Size"))
        );
        assert!(
            body.children.iter().any(|field| field.name == "lines"
                && field.children.iter().any(|child| child.name == "[]"))
        );
        assert!(
            create
                .response
                .fields
                .iter()
                .any(|field| field.name == "data"
                    && field.children.iter().any(|child| child.name == "id"))
        );
        assert!(
            create
                .technologies
                .iter()
                .any(|technology| technology.name == "Bean Validation")
        );

        let list = detail
            .entries
            .iter()
            .find(|entry| entry.entry.method == "list")
            .unwrap();
        assert!(
            list.request
                .params
                .iter()
                .any(|param| param.name == "page" && param.location == "query" && param.required)
        );
        assert!(
            list.request
                .params
                .iter()
                .any(|param| param.name == "If-Match"
                    && param.location == "header"
                    && !param.required)
        );

        let remove = detail
            .entries
            .iter()
            .find(|entry| entry.entry.method == "remove")
            .unwrap();
        assert!(remove.response.fields.is_empty());
        assert!(remove.response.note.contains("无响应体"));
    }
}
