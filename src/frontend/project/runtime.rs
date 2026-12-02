//! 运行时装配：从源码注解和配置文件提取“谁启动、装配了什么、有哪些触发器和外部客户端”。
//! 配置只输出键名，不输出值，避免把密码/token 带进前端。

use crate::frontend::java::{Annotation, JavaClass, JavaMethod, JavaProject};
use ignore::WalkBuilder;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Clone, Debug, Default, Serialize)]
pub struct RuntimeView {
    pub summary: RuntimeSummary,
    pub apps: Vec<Point>,
    pub configurations: Vec<Configuration>,
    pub beans: Vec<Bean>,
    pub scheduled: Vec<Trigger>,
    pub listeners: Vec<Trigger>,
    pub feign: Vec<Client>,
    pub middlewares: Vec<Middleware>,
    pub configs: Vec<ConfigFile>,
    pub groups: Vec<ConfigGroup>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct RuntimeSummary {
    pub apps: usize,
    pub configurations: usize,
    pub beans: usize,
    pub scheduled: usize,
    pub listeners: usize,
    pub feign: usize,
    pub config_files: usize,
    pub config_keys: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Point {
    pub label: String,
    pub detail: String,
    pub file: String,
    pub line: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Configuration {
    pub name: String,
    pub file: String,
    pub line: usize,
    pub beans: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Bean {
    pub name: String,
    pub owner: String,
    pub detail: String,
    pub file: String,
    pub line: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Trigger {
    pub label: String,
    pub detail: String,
    pub file: String,
    pub line: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Client {
    pub name: String,
    pub target: String,
    pub file: String,
    pub line: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Middleware {
    pub name: String,
    pub kind: String,
    pub status: String,
    pub usages: usize,
    pub detail: String,
    pub evidence: Vec<Evidence>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Evidence {
    pub label: String,
    pub file: String,
    pub line: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct ConfigFile {
    pub path: String,
    pub profile: String,
    pub groups: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ConfigGroup {
    pub prefix: String,
    pub keys: Vec<String>,
    pub files: Vec<String>,
}

pub fn build(project: &JavaProject, root: &Path) -> RuntimeView {
    let (configs, groups) = scan_configs(root);
    let config_keys: BTreeSet<String> = groups
        .iter()
        .flat_map(|group| group.keys.iter().cloned())
        .collect();
    let mut apps = Vec::new();
    let mut configurations = Vec::new();
    let mut beans = Vec::new();
    let mut scheduled = Vec::new();
    let mut listeners = Vec::new();
    let mut feign = Vec::new();

    for class in project.classes() {
        if has_annotation(class, "SpringBootApplication") {
            apps.push(Point {
                label: class.simple.clone(),
                detail: class.fqn.clone(),
                file: class.file.clone(),
                line: class.line,
            });
        }
        if has_annotation(class, "Configuration") {
            let count = class
                .methods
                .iter()
                .filter(|method| has_method_annotation(method, "Bean"))
                .count();
            configurations.push(Configuration {
                name: class.simple.clone(),
                file: class.file.clone(),
                line: class.line,
                beans: count,
            });
        }
        if has_annotation(class, "FeignClient") {
            let target =
                annotation_value(class, "FeignClient").unwrap_or_else(|| class.simple.clone());
            feign.push(Client {
                name: class.simple.clone(),
                target,
                file: class.file.clone(),
                line: class.line,
            });
        }
        for method in &class.methods {
            if has_method_annotation(method, "Bean") {
                let name =
                    method_annotation_value(method, "Bean").unwrap_or_else(|| method.name.clone());
                beans.push(Bean {
                    name,
                    owner: class.simple.clone(),
                    detail: format!("{}.{}", class.simple, method.name),
                    file: class.file.clone(),
                    line: method.line,
                });
            }
            if has_method_annotation(method, "Scheduled") {
                scheduled.push(Trigger {
                    label: format!("{}.{}", class.simple, method.name),
                    detail: annotation_raw(method, "Scheduled").unwrap_or_default(),
                    file: class.file.clone(),
                    line: method.line,
                });
            }
            for annotation_name in [
                "RabbitListener",
                "KafkaListener",
                "JmsListener",
                "RocketMQMessageListener",
                "StreamListener",
            ] {
                if has_method_annotation(method, annotation_name) {
                    listeners.push(Trigger {
                        label: format!("{}.{}", class.simple, method.name),
                        detail: annotation_raw(method, annotation_name).unwrap_or_default(),
                        file: class.file.clone(),
                        line: method.line,
                    });
                }
            }
        }
    }

    configurations.sort_by(|left, right| {
        right
            .beans
            .cmp(&left.beans)
            .then(left.name.cmp(&right.name))
    });
    let middlewares = build_middlewares(project, &config_keys);
    let config_keys = groups.iter().map(|group| group.keys.len()).sum();
    let summary = RuntimeSummary {
        apps: apps.len(),
        configurations: configurations.len(),
        beans: beans.len(),
        scheduled: scheduled.len(),
        listeners: listeners.len(),
        feign: feign.len(),
        config_files: configs.len(),
        config_keys,
    };
    RuntimeView {
        summary,
        apps,
        configurations,
        beans,
        scheduled,
        listeners,
        feign,
        middlewares,
        configs,
        groups,
    }
}

fn has_annotation(class: &JavaClass, name: &str) -> bool {
    class
        .annotations
        .iter()
        .any(|annotation| annotation.name == name)
}

fn has_method_annotation(method: &JavaMethod, name: &str) -> bool {
    method
        .annotations
        .iter()
        .any(|annotation| annotation.name == name)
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

fn method_annotation_value(method: &JavaMethod, name: &str) -> Option<String> {
    annotation(&method.annotations, name)
        .and_then(|annotation| annotation.values.first())
        .cloned()
}

fn annotation_raw(method: &JavaMethod, name: &str) -> Option<String> {
    annotation(&method.annotations, name).map(|annotation| annotation.raw.clone())
}

fn build_middlewares(project: &JavaProject, config_keys: &BTreeSet<String>) -> Vec<Middleware> {
    let mut mysql_evidence = Vec::new();
    let mut redis_evidence = Vec::new();
    let mut rabbit_evidence = Vec::new();
    let mut kafka_evidence = Vec::new();
    let mut rocketmq_evidence = Vec::new();
    for class in project.classes() {
        if is_mapper(class) {
            mysql_evidence.push(Evidence {
                label: format!("Mapper {}", class.simple),
                file: class.file.clone(),
                line: class.line,
            });
        }
        for field in &class.fields {
            let ty = &field.ty;
            if ty.contains("RedisTemplate")
                || ty.contains("RedissonClient")
                || ty.contains("RedisConnectionFactory")
            {
                redis_evidence.push(Evidence {
                    label: format!("{}.{}", class.simple, field.name),
                    file: class.file.clone(),
                    line: field.line,
                });
            }
            if ty.contains("RabbitTemplate") {
                rabbit_evidence.push(Evidence {
                    label: format!("{}.{}", class.simple, field.name),
                    file: class.file.clone(),
                    line: field.line,
                });
            }
            if ty.contains("KafkaTemplate") {
                kafka_evidence.push(Evidence {
                    label: format!("{}.{}", class.simple, field.name),
                    file: class.file.clone(),
                    line: field.line,
                });
            }
            if ty.contains("RocketMQTemplate") {
                rocketmq_evidence.push(Evidence {
                    label: format!("{}.{}", class.simple, field.name),
                    file: class.file.clone(),
                    line: field.line,
                });
            }
        }
        for method in &class.methods {
            for annotation in &method.annotations {
                let target = match annotation.name.as_str() {
                    "Cacheable" | "CacheEvict" | "CachePut" => Some(&mut redis_evidence),
                    "RabbitListener" => Some(&mut rabbit_evidence),
                    "KafkaListener" => Some(&mut kafka_evidence),
                    "RocketMQMessageListener" => Some(&mut rocketmq_evidence),
                    _ => None,
                };
                if let Some(target) = target {
                    target.push(Evidence {
                        label: format!("{}.{} @{}", class.simple, method.name, annotation.name),
                        file: class.file.clone(),
                        line: method.line,
                    });
                }
            }
        }
    }
    vec![
        middleware(
            "MySQL / MyBatis",
            "database",
            &["spring.datasource", "spring.shardingsphere", "mybatis"],
            mysql_evidence,
            config_keys,
        ),
        middleware(
            "Redis",
            "cache",
            &["spring.data.redis", "spring.redis", "spring.cache"],
            redis_evidence,
            config_keys,
        ),
        middleware(
            "RabbitMQ",
            "mq",
            &["spring.rabbitmq"],
            rabbit_evidence,
            config_keys,
        ),
        middleware(
            "Kafka",
            "mq",
            &["spring.kafka"],
            kafka_evidence,
            config_keys,
        ),
        middleware(
            "RocketMQ",
            "mq",
            &["rocketmq"],
            rocketmq_evidence,
            config_keys,
        ),
    ]
}

fn middleware(
    name: &str,
    kind: &str,
    config_prefixes: &[&str],
    mut evidence: Vec<Evidence>,
    config_keys: &BTreeSet<String>,
) -> Middleware {
    let configured: Vec<String> = config_keys
        .iter()
        .filter(|key| config_prefixes.iter().any(|prefix| key.starts_with(prefix)))
        .take(3)
        .cloned()
        .collect();
    let code = !evidence.is_empty();
    let status = match (code, configured.is_empty()) {
        (true, false) => "in_use",
        (true, true) => "code_only",
        (false, false) => "config_only",
        (false, true) => "absent",
    };
    let usages = evidence.len();
    evidence.sort_by(|left, right| left.file.cmp(&right.file).then(left.line.cmp(&right.line)));
    evidence.truncate(6);
    for key in configured {
        evidence.push(Evidence {
            label: format!("配置键 {key}"),
            file: "配置文件".to_string(),
            line: 0,
        });
    }
    let detail = match status {
        "in_use" => format!("{usages} 处代码使用，配置文件有对应键"),
        "code_only" => format!("{usages} 处代码使用，未找到对应配置键"),
        "config_only" => "有配置键，但源码中未找到直接使用点".to_string(),
        _ => "未发现配置或代码使用".to_string(),
    };
    Middleware {
        name: name.to_string(),
        kind: kind.to_string(),
        status: status.to_string(),
        usages,
        detail,
        evidence,
    }
}

fn is_mapper(class: &JavaClass) -> bool {
    class
        .annotations
        .iter()
        .any(|annotation| annotation.name == "Mapper")
        || class.simple.ends_with("Mapper")
        || class
            .extends
            .as_deref()
            .is_some_and(|extends| extends.contains("BaseMapper") || extends.contains("Mapper"))
}

fn scan_configs(root: &Path) -> (Vec<ConfigFile>, Vec<ConfigGroup>) {
    let mut files = Vec::new();
    let mut group_keys: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut group_files: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let walker = WalkBuilder::new(root)
        .standard_filters(true)
        .max_depth(Some(12))
        .build();
    for entry in walker.flatten() {
        if files.len() >= 240 {
            break;
        }
        let path = entry.path();
        if !entry
            .file_type()
            .is_some_and(|file_type| file_type.is_file())
        {
            continue;
        }
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if !is_config_name(name) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        let relative = path
            .strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        let profile = config_profile(name);
        let keys = if name.ends_with(".properties") {
            properties_keys(&text)
        } else {
            yaml_keys(&text)
        };
        let mut groups = BTreeSet::new();
        for key in &keys {
            let group = config_group(key);
            groups.insert(group.clone());
            group_keys
                .entry(group.clone())
                .or_default()
                .insert(key.clone());
            group_files
                .entry(group)
                .or_default()
                .insert(relative.clone());
        }
        files.push(ConfigFile {
            path: relative,
            profile,
            groups: groups.into_iter().collect(),
        });
    }
    files.sort_by(|left, right| left.path.cmp(&right.path));
    let groups = group_keys
        .into_iter()
        .map(|(prefix, keys)| ConfigGroup {
            files: group_files
                .remove(&prefix)
                .map(|files| files.into_iter().collect())
                .unwrap_or_default(),
            prefix,
            keys: keys.into_iter().take(30).collect(),
        })
        .collect();
    (files, groups)
}

fn is_config_name(name: &str) -> bool {
    (name.starts_with("application") || name.starts_with("bootstrap"))
        && (name.ends_with(".yml") || name.ends_with(".yaml") || name.ends_with(".properties"))
}

fn config_profile(name: &str) -> String {
    let stem = name
        .trim_end_matches(".properties")
        .trim_end_matches(".yaml")
        .trim_end_matches(".yml");
    stem.split_once('-')
        .map(|(_, profile)| profile.to_string())
        .unwrap_or_else(|| "default".to_string())
}

fn config_group(key: &str) -> String {
    let parts: Vec<&str> = key.split('.').filter(|part| !part.is_empty()).collect();
    parts.iter().take(2).copied().collect::<Vec<_>>().join(".")
}

fn yaml_keys(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut stack: Vec<(usize, String)> = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed == "---"
            || trimmed.starts_with('-')
        {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        let Some((key, _value)) = trimmed.split_once(':') else {
            continue;
        };
        let key = key.trim().trim_matches('"').trim_matches('\'');
        if key.is_empty() || key.contains(' ') {
            continue;
        }
        while stack.last().is_some_and(|(level, _)| *level >= indent) {
            stack.pop();
        }
        stack.push((indent, key.to_string()));
        let full = stack
            .iter()
            .map(|(_, key)| key.as_str())
            .collect::<Vec<_>>()
            .join(".");
        if !full.is_empty() {
            out.insert(full);
        }
    }
    out
}

fn properties_keys(text: &str) -> BTreeSet<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#') && !line.starts_with('!'))
        .filter_map(|line| line.split_once('=').or_else(|| line.split_once(':')))
        .map(|(key, _)| key.trim().to_string())
        .filter(|key| !key.is_empty())
        .collect()
}
