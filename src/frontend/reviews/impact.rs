//! 变更影响：当前链路涉及哪些最近改动、有哪些测试可能覆盖。
//! 只用已索引的 changes 和测试源码，不执行测试。

use crate::core::model::Change;
use crate::frontend::java::{ChainEntry, ChainView, JavaProject};
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize)]
pub struct Impact {
    pub entry: ChainEntry,
    pub summary: ImpactSummary,
    pub changed_files: Vec<ChangedFile>,
    pub tests: Vec<TestCase>,
    pub tables: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ImpactSummary {
    pub changed_files: usize,
    pub tests: usize,
    pub tables: usize,
    pub unresolved: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct ChangedFile {
    pub path: String,
    pub module: String,
    pub kind: String,
    pub created_at: String,
    pub symbols: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct TestCase {
    pub class: String,
    pub method: String,
    pub file: String,
    pub line: usize,
    pub reason: String,
}

pub fn build(project: &JavaProject, chain: &ChainView, changes: &[Change]) -> Impact {
    let files: BTreeSet<&str> = chain
        .nodes
        .iter()
        .map(|node| node.file.as_str())
        .filter(|file| !file.is_empty())
        .collect();
    let target_fqns: BTreeSet<&str> = chain
        .nodes
        .iter()
        .filter(|node| matches!(node.kind.as_str(), "method" | "mapper" | "repository"))
        .map(|node| node.detail.as_str())
        .filter(|detail| detail.contains('.'))
        .collect();
    let target_simples: BTreeSet<&str> = target_fqns
        .iter()
        .filter_map(|fqn| fqn.rsplit('.').next())
        .collect();
    let mut changed_files = changes
        .iter()
        .filter(|change| files.contains(change.path.as_str()))
        .map(|change| ChangedFile {
            path: change.path.clone(),
            module: change.module.clone(),
            kind: change.kind.clone(),
            created_at: change.created_at.clone(),
            symbols: change.symbols_added.len()
                + change.symbols_removed.len()
                + change.symbols_changed.len(),
        })
        .collect::<Vec<_>>();
    changed_files.sort_by(|left, right| right.created_at.cmp(&left.created_at));
    changed_files.truncate(50);

    let mut tests = Vec::new();
    for class in project.classes() {
        if !is_test_class(class.file.as_str(), &class.simple) {
            continue;
        }
        let imported = class
            .imports
            .values()
            .any(|fqn| target_fqns.contains(fqn.as_str()));
        let name_match = target_simples.iter().any(|target| {
            class.simple.starts_with(*target)
                || target.starts_with(class.simple.trim_end_matches("Test"))
        });
        if !imported && !name_match {
            continue;
        }
        for method in &class.methods {
            if method
                .annotations
                .iter()
                .any(|annotation| annotation.name == "Test")
            {
                tests.push(TestCase {
                    class: class.simple.clone(),
                    method: method.name.clone(),
                    file: class.file.clone(),
                    line: method.line,
                    reason: if imported {
                        "直接 import 链路类型".to_string()
                    } else {
                        "测试类名与链路类型相近".to_string()
                    },
                });
            }
        }
    }
    tests.sort_by(|left, right| left.file.cmp(&right.file).then(left.line.cmp(&right.line)));
    tests.truncate(80);
    Impact {
        entry: chain.entry.clone(),
        summary: ImpactSummary {
            changed_files: changed_files.len(),
            tests: tests.len(),
            tables: chain.tables.len(),
            unresolved: chain.unresolved.len(),
        },
        changed_files,
        tests,
        tables: chain.tables.clone(),
    }
}

fn is_test_class(file: &str, simple: &str) -> bool {
    file.contains("/src/test/")
        || simple.ends_with("Test")
        || simple.ends_with("Tests")
        || simple.ends_with("IT")
}
