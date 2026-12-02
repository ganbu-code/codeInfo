//! 表结构：从实体字段和 MyBatis-Plus 注解推断列、主键和实体关系。
//! 这是源码视角，不是数据库 DDL，也不连接数据库。

use crate::frontend::java::{Annotation, JavaClass, JavaField, JavaProject};
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, Serialize)]
pub struct TableCatalog {
    pub total: usize,
    pub tables: Vec<TableSchema>,
}

#[derive(Clone, Debug, Serialize)]
pub struct TableSchema {
    pub name: String,
    pub entity: String,
    pub entity_fqn: String,
    pub mapper: Option<String>,
    pub module: String,
    pub file: String,
    pub line: usize,
    pub columns: Vec<Column>,
    pub relations: Vec<Relation>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Column {
    pub name: String,
    pub java_name: String,
    pub java_type: String,
    pub primary_key: bool,
    pub version: bool,
    pub logic_delete: bool,
    pub line: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Relation {
    pub kind: String,
    pub target_table: String,
    pub target_entity: String,
    pub field: String,
    pub confidence: f64,
}

pub fn build(project: &JavaProject) -> TableCatalog {
    let classes: Vec<&JavaClass> = project.classes().collect();
    let schemas: Vec<(&JavaClass, String)> = classes
        .iter()
        .filter_map(|class| {
            let table = annotation_value(class, "TableName")
                .or_else(|| annotation_value(class, "Table"))?;
            Some((*class, table))
        })
        .collect();
    let by_table: std::collections::HashMap<String, String> = schemas
        .iter()
        .map(|(class, table)| (class.simple.clone(), table.clone()))
        .collect();
    let mappers: Vec<&JavaClass> = classes
        .iter()
        .copied()
        .filter(|class| is_mapper(class))
        .collect();
    let tables = schemas
        .into_iter()
        .map(|(entity, name)| build_table(project, entity, name, &mappers, &by_table))
        .collect::<Vec<_>>();
    TableCatalog {
        total: tables.len(),
        tables,
    }
}

fn build_table(
    project: &JavaProject,
    entity: &JavaClass,
    name: String,
    mappers: &[&JavaClass],
    by_table: &std::collections::HashMap<String, String>,
) -> TableSchema {
    let mut columns = Vec::new();
    let mut relations = Vec::new();
    for field in &entity.fields {
        if is_transient_field(field) {
            continue;
        }
        let column = column(field);
        let java_type = clean_type(&field.ty);
        let collection = field.ty.contains('<')
            && (field.ty.contains("List<")
                || field.ty.contains("Set<")
                || field.ty.contains("Collection<"));
        if let Some(target) = project.resolve_type(&java_type, entity)
            && target.fqn != entity.fqn
            && let Some(target_table) = by_table.get(&target.simple)
        {
            relations.push(Relation {
                kind: if collection {
                    "one-to-many"
                } else {
                    "many-to-one"
                }
                .to_string(),
                target_table: target_table.clone(),
                target_entity: target.simple.clone(),
                field: field.name.clone(),
                confidence: 0.75,
            });
        } else if let Some(target) = lookup_entity_by_id(project, entity, &field.name)
            && let Some(target_table) = by_table.get(&target.simple)
            && target.fqn != entity.fqn
        {
            relations.push(Relation {
                kind: "lookup".to_string(),
                target_table: target_table.clone(),
                target_entity: target.simple.clone(),
                field: field.name.clone(),
                confidence: 0.55,
            });
        }
        columns.push(column);
    }
    let mapper = mappers
        .iter()
        .find(|mapper| {
            mapper.simple == format!("{}Mapper", entity.simple)
                || mapper
                    .extends
                    .as_deref()
                    .is_some_and(|extends| extends.contains(&entity.simple))
        })
        .map(|mapper| mapper.simple.clone());
    TableSchema {
        name,
        entity: entity.simple.clone(),
        entity_fqn: entity.fqn.clone(),
        mapper,
        module: entity
            .file
            .split('/')
            .next()
            .unwrap_or_default()
            .to_string(),
        file: entity.file.clone(),
        line: entity.line,
        columns,
        relations: dedupe_relations(relations),
    }
}

fn column(field: &JavaField) -> Column {
    let primary_key = annotation(&field.annotations, "TableId").is_some();
    let explicit = annotation(&field.annotations, "TableId")
        .or_else(|| annotation(&field.annotations, "TableField"))
        .and_then(|annotation| annotation.values.first())
        .filter(|value| !value.is_empty())
        .cloned();
    Column {
        name: explicit.unwrap_or_else(|| snake_case(&field.name)),
        java_name: field.name.clone(),
        java_type: field.ty.clone(),
        primary_key,
        version: annotation(&field.annotations, "Version").is_some(),
        logic_delete: annotation(&field.annotations, "TableLogic").is_some(),
        line: field.line,
    }
}

fn is_transient_field(field: &JavaField) -> bool {
    field.name == "serialVersionUID"
        || field.annotations.iter().any(|annotation| {
            annotation.name == "TableField" && annotation.raw.contains("exist = false")
        })
}

fn lookup_entity_by_id<'a>(
    project: &'a JavaProject,
    context: &JavaClass,
    field: &str,
) -> Option<&'a JavaClass> {
    let stem = field
        .strip_suffix("Id")
        .or_else(|| field.strip_suffix("_id"))?;
    let name = stem
        .split('_')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().collect::<String>() + chars.as_str())
                .unwrap_or_default()
        })
        .collect::<String>();
    for suffix in ["DO", "Entity", "PO"] {
        if let Some(class) = project.resolve_type(&format!("{name}{suffix}"), context) {
            return Some(class);
        }
    }
    project.resolve_type(&name, context)
}

fn annotation<'a>(annotations: &'a [Annotation], name: &str) -> Option<&'a Annotation> {
    annotations
        .iter()
        .find(|annotation| annotation.name == name)
}

fn annotation_value(class: &JavaClass, name: &str) -> Option<String> {
    annotation(&class.annotations, name)
        .and_then(|annotation| annotation.values.first())
        .cloned()
}

fn is_mapper(class: &JavaClass) -> bool {
    annotation(&class.annotations, "Mapper").is_some()
        || class.simple.ends_with("Mapper")
        || class
            .extends
            .as_deref()
            .is_some_and(|extends| extends.contains("BaseMapper") || extends.contains("Mapper"))
}

fn clean_type(raw: &str) -> String {
    let mut text = raw.trim();
    if let Some(position) = text.rfind(char::is_whitespace) {
        text = &text[position + 1..];
    }
    let text = text.split('<').next().unwrap_or(text).trim();
    text.trim_end_matches("[]")
        .trim_end_matches("...")
        .trim_start_matches("? extends ")
        .trim()
        .to_string()
}

fn snake_case(name: &str) -> String {
    let mut out = String::new();
    for (index, character) in name.chars().enumerate() {
        if character.is_uppercase() {
            if index > 0 {
                out.push('_');
            }
            out.extend(character.to_lowercase());
        } else {
            out.push(character);
        }
    }
    out
}

fn dedupe_relations(relations: Vec<Relation>) -> Vec<Relation> {
    let mut seen = BTreeSet::new();
    relations
        .into_iter()
        .filter(|relation| {
            seen.insert((
                relation.target_table.clone(),
                relation.kind.clone(),
                relation.field.clone(),
            ))
        })
        .collect()
}
