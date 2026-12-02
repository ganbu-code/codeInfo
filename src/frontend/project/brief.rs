//! 工程导读：把底层符号/入口压缩成“这个工程有哪些业务域、数据表、从哪读”的结构。
//! 只做事实聚合，不生成业务解释，也不调用 LLM。

use crate::frontend::java::{ChainEntry, JavaClass, JavaProject};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Serialize)]
pub struct Brief {
    pub summary: BriefSummary,
    pub domains: Vec<Domain>,
    pub tables: Vec<TableInfo>,
    pub reading: Vec<Reading>,
    pub applications: Vec<Point>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct BriefSummary {
    pub classes: usize,
    pub routes: usize,
    pub controllers: usize,
    pub services: usize,
    pub mappers: usize,
    pub entities: usize,
    pub tables: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Domain {
    pub feature: String,
    pub package: String,
    pub routes: usize,
    pub controllers: Vec<String>,
    pub entries: Vec<DomainEntry>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DomainEntry {
    pub id: String,
    pub http_method: String,
    pub path: String,
    pub controller: String,
    pub method: String,
    pub file: String,
    pub line: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct TableInfo {
    pub name: String,
    pub entity: String,
    pub mapper: Option<String>,
    pub module: String,
    pub file: String,
    pub line: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Point {
    pub label: String,
    pub detail: String,
    pub file: String,
    pub line: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Reading {
    pub label: String,
    pub detail: String,
    pub target: String,
}

pub fn build(project: &JavaProject) -> Brief {
    let entries = project.entries();
    let classes: Vec<&JavaClass> = project.classes().collect();
    let applications = classes
        .iter()
        .filter(|class| has_annotation(class, "SpringBootApplication"))
        .map(|class| Point {
            label: class.simple.clone(),
            detail: class.fqn.clone(),
            file: class.file.clone(),
            line: class.line,
        })
        .collect::<Vec<_>>();

    let mut domains: BTreeMap<String, Vec<&ChainEntry>> = BTreeMap::new();
    for entry in &entries {
        domains
            .entry(if entry.feature.is_empty() {
                "未分类".to_string()
            } else {
                entry.feature.clone()
            })
            .or_default()
            .push(entry);
    }
    let mut domains = domains
        .into_iter()
        .map(|(feature, entries)| {
            let mut controllers = BTreeSet::new();
            for entry in &entries {
                controllers.insert(entry.controller.clone());
            }
            let package = entries
                .first()
                .and_then(|entry| entry.controller_fqn.rsplit_once('.'))
                .map(|(package, _)| package.to_string())
                .unwrap_or_default();
            let mut entries = entries;
            entries.sort_by(|left, right| left.path.cmp(&right.path));
            Domain {
                feature,
                package,
                routes: entries.len(),
                controllers: controllers.into_iter().collect(),
                entries: entries
                    .into_iter()
                    .take(10)
                    .map(|entry| DomainEntry {
                        id: entry.id.clone(),
                        http_method: entry.http_method.clone(),
                        path: entry.path.clone(),
                        controller: entry.controller.clone(),
                        method: entry.method.clone(),
                        file: entry.file.clone(),
                        line: entry.line,
                    })
                    .collect(),
            }
        })
        .collect::<Vec<_>>();
    domains.sort_by(|left, right| {
        right
            .routes
            .cmp(&left.routes)
            .then(left.feature.cmp(&right.feature))
    });

    let mappers: Vec<&JavaClass> = classes
        .iter()
        .copied()
        .filter(|class| is_mapper(class))
        .collect();
    let tables = classes
        .iter()
        .filter_map(|class| {
            let table = annotation_value(class, "TableName")
                .or_else(|| annotation_value(class, "Table"))?;
            let entity = class.simple.clone();
            let mapper = mappers
                .iter()
                .find(|mapper| {
                    mapper.simple == format!("{entity}Mapper")
                        || mapper
                            .extends
                            .as_deref()
                            .is_some_and(|extends| extends.contains(&entity))
                })
                .map(|mapper| mapper.simple.clone());
            Some(TableInfo {
                name: table,
                entity,
                mapper,
                module: class.file.split('/').next().unwrap_or_default().to_string(),
                file: class.file.clone(),
                line: class.line,
            })
        })
        .collect::<Vec<_>>();
    let tables = {
        let mut tables = tables;
        tables.sort_by(|left, right| left.name.cmp(&right.name));
        tables
    };

    let services = classes
        .iter()
        .filter(|class| has_annotation(class, "Service") || class.simple.ends_with("Service"))
        .count();
    let controllers = entries
        .iter()
        .map(|entry| entry.controller_fqn.as_str())
        .collect::<BTreeSet<_>>()
        .len();
    let summary = BriefSummary {
        classes: classes.len(),
        routes: entries.len(),
        controllers,
        services,
        mappers: mappers.len(),
        entities: tables.len(),
        tables: tables.len(),
    };
    let reading = reading(&summary, &domains, &tables);
    Brief {
        summary,
        domains,
        tables,
        reading,
        applications,
    }
}

fn reading(summary: &BriefSummary, domains: &[Domain], tables: &[TableInfo]) -> Vec<Reading> {
    let first_route = domains
        .first()
        .and_then(|domain| domain.entries.first())
        .map(|entry| {
            format!(
                "{} {} → {}.{}",
                entry.http_method, entry.path, entry.controller, entry.method
            )
        });
    let mut out = vec![Reading {
        label: "先看系统入口".to_string(),
        detail: format!(
            "{} 个 HTTP 入口，分布在 {} 个 Controller；按业务域从高到低展开。",
            summary.routes, summary.controllers
        ),
        target: "entries".to_string(),
    }];
    if let Some(route) = first_route {
        out.push(Reading {
            label: "跟一条完整链路".to_string(),
            detail: format!("从最活跃的业务域开始：{route}"),
            target: domains
                .first()
                .and_then(|domain| domain.entries.first())
                .map(|entry| format!("entry:{}", entry.id))
                .unwrap_or_else(|| "entries".to_string()),
        });
    }
    out.push(Reading {
        label: "再看数据资产".to_string(),
        detail: format!(
            "{} 张表、{} 个实体、{} 个 Mapper；先看表名和实体对应，再回看 Mapper。",
            summary.tables, summary.entities, summary.mappers
        ),
        target: "tables".to_string(),
    });
    if !tables.is_empty() {
        out.push(Reading {
            label: "从表反查代码".to_string(),
            detail: format!(
                "例如 {} ← {}.{}",
                tables[0].name, tables[0].entity, tables[0].module
            ),
            target: "tables".to_string(),
        });
    }
    out.push(Reading {
        label: "需要时再看编译产物".to_string(),
        detail: "JVM 模型独立展示签名、实现类和字节码调用，不混进业务链路。".to_string(),
        target: "jvm".to_string(),
    });
    out
}

fn has_annotation(class: &JavaClass, name: &str) -> bool {
    class
        .annotations
        .iter()
        .any(|annotation| annotation.name == name || annotation.name.ends_with(&format!(".{name}")))
}

fn annotation_value(class: &JavaClass, name: &str) -> Option<String> {
    class
        .annotations
        .iter()
        .find(|annotation| {
            annotation.name == name || annotation.name.ends_with(&format!(".{name}"))
        })
        .and_then(|annotation| annotation.values.first())
        .cloned()
}

fn is_mapper(class: &JavaClass) -> bool {
    has_annotation(class, "Mapper")
        || class.simple.ends_with("Mapper")
        || class
            .extends
            .as_deref()
            .is_some_and(|extends| extends.contains("BaseMapper") || extends.contains("Mapper"))
}
