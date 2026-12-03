//! JVM 模型：直接读取编译后的 `.class`，为 Java 链路提供类型、方法描述符、
//! 字节码调用和源码行号证据。
//!
//! 这一层不替代 Java 源码前端：源码负责注解、字段和业务语义，JVM 模型负责
//! 编译后才确定的类层级、接口实现和方法签名。

use cafebabe::ClassAccessFlags;
use cafebabe::attributes::{
    Annotation as CafeAnnotation, AnnotationElementValue, AttributeData, AttributeInfo,
};
use cafebabe::bytecode::Opcode;
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use serde::Serialize;
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, UNIX_EPOCH};

#[derive(Clone, Debug, Default)]
pub struct JvmProject {
    classes: HashMap<String, JvmClass>,
}

#[derive(Clone, Debug, Default)]
pub struct JvmClass {
    /// JVM 内部名转成点号后的名字；嵌套类 `Outer$Inner` 统一为 `Outer.Inner`。
    pub name: String,
    pub super_name: Option<String>,
    pub interfaces: Vec<String>,
    /// 相对于仓库根目录的 class 文件路径，例如 `module/target/classes/...class`。
    pub class_file: String,
    /// class 文件 mtime（Unix 毫秒）；用于识别“class 早于源码”。
    pub modified: Option<u64>,
    pub is_interface: bool,
    pub annotations: Vec<JvmAnnotation>,
    pub methods: Vec<JvmMethod>,
    pub fields: Vec<JvmField>,
    /// `<init>` / `<clinit>` 中的 `new` 证据；不进入方法列表，避免污染 JVM 浏览。
    pub initializer_allocations: Vec<JvmAllocation>,
}

#[derive(Clone, Debug, Default)]
pub struct JvmMethod {
    pub name: String,
    /// JVM 方法描述符，例如 `(Ljava/lang/String;I)V`。
    pub descriptor: String,
    /// 给界面展示的可读签名，例如 `(String, int): void`。
    pub signature: String,
    pub line: usize,
    pub is_static: bool,
    pub max_stack: u16,
    pub max_locals: u16,
    pub annotations: Vec<JvmAnnotation>,
    /// 按形参下标保存的运行时参数注解；源码解析仍负责参数类型和默认值。
    pub param_annotations: Vec<Vec<JvmAnnotation>>,
    pub calls: Vec<JvmCall>,
    pub allocations: Vec<JvmAllocation>,
    pub field_accesses: Vec<JvmFieldAccess>,
}

#[derive(Clone, Debug, Default)]
pub struct JvmAllocation {
    pub class_name: String,
    pub line: usize,
    pub opcode: String,
}

#[derive(Clone, Debug, Default)]
pub struct JvmFieldAccess {
    pub owner: String,
    pub name: String,
    pub descriptor: String,
    pub line: usize,
    pub opcode: String,
}

#[derive(Clone, Debug, Default)]
pub struct JvmCall {
    pub owner: String,
    pub name: String,
    pub descriptor: String,
    pub line: usize,
    pub opcode: String,
}

#[derive(Clone, Debug, Default)]
pub struct JvmField {
    pub name: String,
    pub descriptor: String,
    pub signature: String,
    pub annotations: Vec<JvmAnnotation>,
}

/// 编译后注解事实。`name` 使用全限定名，`values` 只保留字符串字面量，
/// 避免把 `method=RequestMethod.GET` 之类枚举值误当成路径。
#[derive(Clone, Debug, Default, Serialize)]
pub struct JvmAnnotation {
    pub name: String,
    pub values: Vec<String>,
    pub raw: String,
    /// 这些注解来自 class 文件；源码侧可能是同名注解，但合并证据由 JavaProject 负责。
    pub from_bytecode: bool,
}

impl JvmAnnotation {
    pub fn simple_name(&self) -> &str {
        self.name.rsplit('.').next().unwrap_or(&self.name)
    }
}

/// JVM 模型的结构计数；用于分析器指标页，不代表运行时性能。
#[derive(Clone, Debug, Default, Serialize)]
pub struct JvmModelStats {
    pub classes: usize,
    pub methods: usize,
    pub fields: usize,
    pub calls: usize,
    pub allocations: usize,
    pub annotations: usize,
    pub bytecode_annotations: usize,
}

/// 进程内 JVM 缓存的真实计数。命中率随访问模式变化，不是基准测试结果。
#[derive(Clone, Debug, Default, Serialize)]
pub struct JvmCacheStats {
    pub entries: usize,
    pub max_entries: usize,
    pub bytes: usize,
    pub max_bytes: usize,
    pub hits: u64,
    pub misses: u64,
    pub scans: u64,
    pub evictions: u64,
    pub model: JvmModelStats,
}

struct CachedJvm {
    fingerprint: u64,
    project: Arc<JvmProject>,
    /// watcher 收到 class 变更后置 true；为 None 时不允许走快路径。
    dirty: Arc<AtomicBool>,
    watcher: Option<RecommendedWatcher>,
    verified_at: Instant,
    approx_bytes: usize,
}

const CACHE_TRUST_TTL: Duration = Duration::from_secs(60);
const DEFAULT_CACHE_ENTRIES: usize = 3;
const DEFAULT_CACHE_BYTES: usize = 512 * 1024 * 1024;

struct JvmCache {
    entries: HashMap<PathBuf, CachedJvm>,
    lru: VecDeque<PathBuf>,
    bytes: usize,
    max_entries: usize,
    max_bytes: usize,
    hits: u64,
    misses: u64,
    scans: u64,
    evictions: u64,
}

impl JvmCache {
    fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            entries: HashMap::new(),
            lru: VecDeque::new(),
            bytes: 0,
            max_entries: max_entries.max(1),
            max_bytes: max_bytes.max(1),
            hits: 0,
            misses: 0,
            scans: 0,
            evictions: 0,
        }
    }

    fn from_env() -> Self {
        let entries = std::env::var("CODEINFO_JVM_CACHE_ENTRIES")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(DEFAULT_CACHE_ENTRIES);
        let megabytes = std::env::var("CODEINFO_JVM_CACHE_MB")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(DEFAULT_CACHE_BYTES / (1024 * 1024));
        Self::new(entries, megabytes.saturating_mul(1024 * 1024))
    }

    fn get(&mut self, key: &Path) -> Option<&CachedJvm> {
        if !self.entries.contains_key(key) {
            return None;
        }
        self.touch(key);
        self.entries.get(key)
    }

    fn insert(&mut self, key: PathBuf, value: CachedJvm) {
        if let Some(old) = self.entries.remove(&key) {
            self.bytes = self.bytes.saturating_sub(old.approx_bytes);
            self.lru.retain(|item| item != &key);
        }
        self.bytes = self.bytes.saturating_add(value.approx_bytes);
        self.lru.push_back(key.clone());
        self.entries.insert(key, value);
        self.evict();
    }

    fn touch(&mut self, key: &Path) {
        if let Some(position) = self.lru.iter().position(|item| item == key) {
            self.lru.remove(position);
        }
        self.lru.push_back(key.to_path_buf());
    }

    fn evict(&mut self) {
        while self.entries.len() > self.max_entries || self.bytes > self.max_bytes {
            let Some(key) = self.lru.pop_front() else {
                break;
            };
            if let Some(removed) = self.entries.remove(&key) {
                self.bytes = self.bytes.saturating_sub(removed.approx_bytes);
                self.evictions += 1;
            }
        }
    }
}

/// 返回当前进程内 JVM 缓存的真实统计。命中率是访问模式指标，不是 benchmark。
pub fn cache_stats() -> JvmCacheStats {
    let cache = JVM_CACHE.get_or_init(|| Mutex::new(JvmCache::from_env()));
    let cache = match cache.lock() {
        Ok(cache) => cache,
        Err(_) => return JvmCacheStats::default(),
    };
    let mut stats = JvmCacheStats {
        entries: cache.entries.len(),
        max_entries: cache.max_entries,
        bytes: cache.bytes,
        max_bytes: cache.max_bytes,
        hits: cache.hits,
        misses: cache.misses,
        scans: cache.scans,
        evictions: cache.evictions,
        model: JvmModelStats::default(),
    };
    for cached in cache.entries.values() {
        let model = cached.project.stats();
        stats.model.classes += model.classes;
        stats.model.methods += model.methods;
        stats.model.fields += model.fields;
        stats.model.calls += model.calls;
        stats.model.allocations += model.allocations;
        stats.model.annotations += model.annotations;
        stats.model.bytecode_annotations += model.bytecode_annotations;
    }
    stats
}

static JVM_CACHE: OnceLock<Mutex<JvmCache>> = OnceLock::new();

impl JvmProject {
    /// 给 LRU 的保守内存估算。用于避免把几百 MB 的 JvmProject 无限期留在进程里；
    /// 不追求精确，但字符串、集合容量和结构体本身都要计入。
    pub fn estimated_bytes(&self) -> usize {
        let mut total = std::mem::size_of::<Self>();
        for class in self.classes.values() {
            total = total.saturating_add(std::mem::size_of::<JvmClass>());
            total = total.saturating_add(class.name.len());
            total = total.saturating_add(class.class_file.len());
            total = total.saturating_add(class.annotations.capacity() * 96);
            total =
                total.saturating_add(class.methods.capacity() * std::mem::size_of::<JvmMethod>());
            total = total.saturating_add(class.fields.capacity() * std::mem::size_of::<JvmField>());
            for method in &class.methods {
                total = total.saturating_add(method.name.len());
                total = total.saturating_add(method.descriptor.len());
                total = total.saturating_add(method.signature.len());
                total =
                    total.saturating_add(method.calls.capacity() * std::mem::size_of::<JvmCall>());
                total = total.saturating_add(
                    method.allocations.capacity() * std::mem::size_of::<JvmAllocation>(),
                );
                total = total.saturating_add(
                    method.field_accesses.capacity() * std::mem::size_of::<JvmFieldAccess>(),
                );
            }
        }
        total
    }

    pub fn stats(&self) -> JvmModelStats {
        let mut stats = JvmModelStats {
            classes: self.classes.len(),
            ..JvmModelStats::default()
        };
        for class in self.classes.values() {
            stats.methods += class.methods.len();
            stats.fields += class.fields.len();
            stats.annotations += class.annotations.len();
            for annotation in &class.annotations {
                if annotation.from_bytecode {
                    stats.bytecode_annotations += 1;
                }
            }
            for field in &class.fields {
                stats.annotations += field.annotations.len();
                stats.bytecode_annotations += field
                    .annotations
                    .iter()
                    .filter(|annotation| annotation.from_bytecode)
                    .count();
            }
            for method in &class.methods {
                stats.calls += method.calls.len();
                stats.allocations += method.allocations.len();
                stats.annotations += method.annotations.len();
                stats.bytecode_annotations += method
                    .annotations
                    .iter()
                    .filter(|annotation| annotation.from_bytecode)
                    .count();
                for annotations in &method.param_annotations {
                    stats.annotations += annotations.len();
                    stats.bytecode_annotations += annotations
                        .iter()
                        .filter(|annotation| annotation.from_bytecode)
                        .count();
                }
            }
        }
        stats
    }

    /// 扫描仓库内所有 `.class`。没有编译产物时返回空模型，链路会自动回退到源码。
    ///
    /// 同一个仓库的 class 快照（路径、大小、mtime）不变时复用上次解析结果；
    /// class 产物变化会改变指纹，从而触发重新解析。
    pub fn from_root(root: &Path) -> Arc<Self> {
        let key = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        let cache = JVM_CACHE.get_or_init(|| Mutex::new(JvmCache::from_env()));

        // 快路径：watcher 活着、未标脏、且在信任窗口内，不扫描 class 树。
        let trusted = {
            let mut cache = match cache.lock() {
                Ok(cache) => cache,
                Err(_) => return Arc::new(Self::default()),
            };
            match cache.get(&key) {
                Some(cached)
                    if cached.watcher.is_some()
                        && !cached.dirty.load(Ordering::Relaxed)
                        && cached.verified_at.elapsed() < CACHE_TRUST_TTL =>
                {
                    let project = Arc::clone(&cached.project);
                    cache.hits += 1;
                    Some(project)
                }
                _ => None,
            }
        };
        if let Some(project) = trusted {
            return project;
        }

        let files = collect_class_files(root);
        let fingerprint = class_fingerprint(root, &files);
        let unchanged = {
            let mut cache = match cache.lock() {
                Ok(cache) => cache,
                Err(_) => return Arc::new(Self::default()),
            };
            match cache.get(&key) {
                Some(cached)
                    if cached.watcher.is_some()
                        && !cached.dirty.load(Ordering::Relaxed)
                        && cached.fingerprint == fingerprint =>
                {
                    let project = Arc::clone(&cached.project);
                    cache.hits += 1;
                    Some(project)
                }
                _ => None,
            }
        };
        if let Some(project) = unchanged {
            return project;
        }

        if let Ok(mut cache) = cache.lock() {
            cache.misses += 1;
            cache.scans += 1;
        }

        let mut project = Self::default();
        for path in &files {
            let Ok(bytes) = std::fs::read(path) else {
                continue;
            };
            let Some(class) = parse_class_robust(&bytes) else {
                continue;
            };
            let relative = path
                .strip_prefix(root)
                .unwrap_or(path)
                .to_string_lossy()
                .replace('\\', "/");
            let Some(mut parsed) = build_class(&class, &relative) else {
                continue;
            };
            parsed.modified = std::fs::metadata(path)
                .and_then(|metadata| metadata.modified())
                .ok()
                .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_millis() as u64);
            project.insert(parsed, relative.contains("test-classes"));
        }
        let project = Arc::new(project);
        let dirty = Arc::new(AtomicBool::new(false));
        let watcher = start_class_watcher(&class_watch_roots(root, &files), Arc::clone(&dirty));
        if let Ok(mut cache) = cache.lock() {
            cache.insert(
                key,
                CachedJvm {
                    fingerprint,
                    project: Arc::clone(&project),
                    dirty,
                    watcher,
                    verified_at: Instant::now(),
                    approx_bytes: project.estimated_bytes(),
                },
            );
        }
        project
    }

    pub fn class(&self, fqn: &str) -> Option<&JvmClass> {
        self.classes.get(&normalize_class_name(fqn))
    }

    pub fn method(&self, class: &str, name: &str, args: usize) -> Option<&JvmMethod> {
        let class = self.class(class)?;
        class
            .methods
            .iter()
            .find(|method| method.name == name && param_count(&method.descriptor) == args)
            .or_else(|| class.methods.iter().find(|method| method.name == name))
    }

    /// 找到接口/父类型的所有具体实现类。用于补全 Spring 接口注入和 MyBatis/Service 分派。
    pub fn implementations(&self, parent: &str) -> Vec<&JvmClass> {
        let parent = normalize_class_name(parent);
        let mut out: Vec<&JvmClass> = self
            .classes
            .values()
            .filter(|class| {
                !class.is_interface && class.name != parent && self.is_subtype(&class.name, &parent)
            })
            .collect();
        out.sort_by(|left, right| left.name.cmp(&right.name));
        out
    }

    /// 返回第一个可读的 `new` 实例化证据，用于接口分派候选分级。
    /// 只证明“代码里出现过 new”，不证明 Spring 代理或反射不会走别的实现。
    pub fn allocation_evidence(&self, class_name: &str) -> Option<String> {
        let target = normalize_class_name(class_name);
        let simple = target.rsplit('.').next().unwrap_or(&target);
        let mut sites = Vec::new();
        for class in self.classes.values() {
            for method in &class.methods {
                for allocation in &method.allocations {
                    if allocation.class_name == target {
                        sites.push((
                            class.class_file.clone(),
                            allocation.line,
                            method.name.clone(),
                        ));
                    }
                }
            }
            for allocation in &class.initializer_allocations {
                if allocation.class_name == target {
                    sites.push((
                        class.class_file.clone(),
                        allocation.line,
                        "initializer".to_string(),
                    ));
                }
            }
        }
        sites.sort();
        sites
            .first()
            .map(|(file, line, method)| format!("{file}:{line} · {method} new {simple}"))
    }

    pub fn is_subtype(&self, child: &str, parent: &str) -> bool {
        let mut visiting = HashSet::new();
        self.is_subtype_inner(
            &normalize_class_name(child),
            &normalize_class_name(parent),
            &mut visiting,
        )
    }

    /// 遍历全部已加载的 class；调用方负责排序/分页，避免在 JVM 层绑定 UI 语义。
    pub fn classes(&self) -> impl Iterator<Item = &JvmClass> {
        self.classes.values()
    }

    pub fn len(&self) -> usize {
        self.classes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.classes.is_empty()
    }

    fn is_subtype_inner(&self, child: &str, parent: &str, visiting: &mut HashSet<String>) -> bool {
        if child == parent {
            return true;
        }
        if !visiting.insert(child.to_string()) {
            return false;
        }
        let Some(class) = self.classes.get(child) else {
            return false;
        };
        if class
            .super_name
            .as_deref()
            .is_some_and(|super_name| self.is_subtype_inner(super_name, parent, visiting))
        {
            return true;
        }
        let result = class
            .interfaces
            .iter()
            .any(|interface| self.is_subtype_inner(interface, parent, visiting));
        visiting.remove(child);
        result
    }

    fn insert(&mut self, class: JvmClass, is_test: bool) {
        if let Some(existing) = self.classes.get(&class.name) {
            // 同一个类可能同时出现在 classes 和 test-classes，优先保留主代码。
            let existing_is_test = existing.class_file.contains("test-classes");
            if existing_is_test && !is_test {
                // 用主代码替换测试产物。
            } else {
                return;
            }
        }
        self.classes.insert(class.name.clone(), class);
    }
}

fn annotations_from_attributes(attributes: &[AttributeInfo<'_>]) -> Vec<JvmAnnotation> {
    let mut out = Vec::new();
    for attribute in attributes {
        let annotations = match &attribute.data {
            AttributeData::RuntimeVisibleAnnotations(annotations)
            | AttributeData::RuntimeInvisibleAnnotations(annotations) => annotations,
            _ => continue,
        };
        for annotation in annotations {
            let converted = jvm_annotation(annotation);
            if !out
                .iter()
                .any(|existing: &JvmAnnotation| existing.name == converted.name)
            {
                out.push(converted);
            }
        }
    }
    out
}

fn parameter_annotations_from_attributes(
    attributes: &[AttributeInfo<'_>],
    count: usize,
) -> Vec<Vec<JvmAnnotation>> {
    let mut out = vec![Vec::new(); count];
    for attribute in attributes {
        let annotations = match &attribute.data {
            AttributeData::RuntimeVisibleParameterAnnotations(annotations)
            | AttributeData::RuntimeInvisibleParameterAnnotations(annotations) => annotations,
            _ => continue,
        };
        for (index, parameter) in annotations.iter().enumerate() {
            let Some(target) = out.get_mut(index) else {
                break;
            };
            for annotation in &parameter.annotations {
                let converted = jvm_annotation(annotation);
                if !target
                    .iter()
                    .any(|existing: &JvmAnnotation| existing.name == converted.name)
                {
                    target.push(converted);
                }
            }
        }
    }
    out
}

fn jvm_annotation(annotation: &CafeAnnotation<'_>) -> JvmAnnotation {
    let name = annotation_type_name(&annotation.type_descriptor.to_string());
    let simple = name.rsplit('.').next().unwrap_or(&name);
    let mut values = Vec::new();
    let mut parts = Vec::new();
    for element in &annotation.elements {
        let value = annotation_value_text(&element.value);
        parts.push(format!("{}={value}", element.name));
        collect_annotation_string_values(&element.value, &mut values);
    }
    let raw = if parts.is_empty() {
        format!("@{simple}")
    } else {
        format!("@{simple}({})", parts.join(", "))
    };
    JvmAnnotation {
        name,
        values,
        raw,
        from_bytecode: true,
    }
}

fn annotation_type_name(descriptor: &str) -> String {
    let raw = descriptor
        .strip_prefix('L')
        .and_then(|value| value.strip_suffix(';'))
        .unwrap_or(descriptor);
    normalize_class_name(raw)
}

fn annotation_value_text(value: &AnnotationElementValue<'_>) -> String {
    match value {
        AnnotationElementValue::ByteConstant(value)
        | AnnotationElementValue::IntConstant(value)
        | AnnotationElementValue::ShortConstant(value) => value.to_string(),
        AnnotationElementValue::CharConstant(value) => char::from_u32(*value as u32)
            .map(|value| value.to_string())
            .unwrap_or_else(|| value.to_string()),
        AnnotationElementValue::DoubleConstant(value) => value.to_string(),
        AnnotationElementValue::FloatConstant(value) => value.to_string(),
        AnnotationElementValue::LongConstant(value) => value.to_string(),
        AnnotationElementValue::BooleanConstant(value) => (*value != 0).to_string(),
        AnnotationElementValue::StringConstant(value) => value.to_string(),
        AnnotationElementValue::EnumConstant {
            type_name,
            const_name,
        } => {
            let type_name = annotation_type_name(&type_name.to_string());
            let simple = type_name.rsplit('.').next().unwrap_or(&type_name);
            format!("{simple}.{const_name}")
        }
        AnnotationElementValue::ClassLiteral { class_name } => {
            normalize_class_name(class_name.as_ref())
        }
        AnnotationElementValue::AnnotationValue(annotation) => {
            let nested = jvm_annotation(annotation);
            nested.raw
        }
        AnnotationElementValue::ArrayValue(values) => values
            .iter()
            .map(annotation_value_text)
            .collect::<Vec<_>>()
            .join(", "),
    }
}

fn collect_annotation_string_values(value: &AnnotationElementValue<'_>, out: &mut Vec<String>) {
    match value {
        AnnotationElementValue::StringConstant(value) => out.push(value.to_string()),
        AnnotationElementValue::ArrayValue(values) => {
            for value in values {
                collect_annotation_string_values(value, out);
            }
        }
        _ => {}
    }
}

fn parse_class_robust(bytes: &[u8]) -> Option<cafebabe::ClassFile<'_>> {
    cafebabe::parse_class(bytes).ok().or_else(|| {
        // 个别方法可能包含当前解析器不认识的字节码；至少保留类层级和方法签名。
        let mut options = cafebabe::ParseOptions::default();
        options.parse_bytecode(false);
        cafebabe::parse_class_with_options(bytes, &options).ok()
    })
}

fn build_class(class: &cafebabe::ClassFile<'_>, class_file: &str) -> Option<JvmClass> {
    let name = normalize_class_name(&class.this_class.to_string());
    if name.is_empty() {
        return None;
    }
    let super_name = class
        .super_class
        .as_ref()
        .map(|name| name.to_string())
        .filter(|name| name != "java/lang/Object")
        .map(|name| normalize_class_name(&name));
    let interfaces = class
        .interfaces
        .iter()
        .map(|name| normalize_class_name(&name.to_string()))
        .collect::<Vec<_>>();
    let fields = class
        .fields
        .iter()
        .map(|field| JvmField {
            name: field.name.to_string(),
            descriptor: field.descriptor.to_string(),
            signature: descriptor_to_signature(&field.descriptor.to_string()),
            annotations: annotations_from_attributes(&field.attributes),
        })
        .collect();
    let methods = class
        .methods
        .iter()
        .filter_map(parse_method)
        .collect::<Vec<_>>();
    let initializer_allocations = class
        .methods
        .iter()
        .filter(|method| matches!(method.name.as_ref(), "<init>" | "<clinit>"))
        .flat_map(parse_initializer_allocations)
        .collect();
    Some(JvmClass {
        name,
        super_name,
        interfaces,
        class_file: class_file.to_string(),
        modified: None,
        is_interface: class.access_flags.contains(ClassAccessFlags::INTERFACE),
        annotations: annotations_from_attributes(&class.attributes),
        methods,
        fields,
        initializer_allocations,
    })
}

fn parse_method(method: &cafebabe::MethodInfo<'_>) -> Option<JvmMethod> {
    let name = method.name.to_string();
    if name == "<clinit>" || name == "<init>" {
        return None;
    }
    let descriptor = method.descriptor.to_string();
    let mut calls = Vec::new();
    let mut allocations = Vec::new();
    let mut field_accesses = Vec::new();
    let mut max_stack = 0;
    let mut max_locals = 0;
    let mut line = 0usize;
    for attribute in &method.attributes {
        let AttributeData::Code(code) = &attribute.data else {
            continue;
        };
        let mut line_table: Vec<(u16, u16)> = code
            .attributes
            .iter()
            .find_map(|attribute| match &attribute.data {
                AttributeData::LineNumberTable(entries) => Some(
                    entries
                        .iter()
                        .map(|entry| (entry.start_pc, entry.line_number))
                        .collect(),
                ),
                _ => None,
            })
            .unwrap_or_default();
        line_table.sort_unstable();
        if line == 0
            && let Some((_, first)) = line_table.first()
        {
            line = usize::from(*first);
        }
        max_stack = code.max_stack;
        max_locals = code.max_locals;
        let Some(bytecode) = &code.bytecode else {
            continue;
        };
        for (pc, opcode) in &bytecode.opcodes {
            let at_line = line_for_pc(&line_table, *pc);
            if let Opcode::New(class_name) = opcode {
                allocations.push(JvmAllocation {
                    class_name: normalize_class_name(class_name.as_ref()),
                    line: at_line,
                    opcode: "new".to_string(),
                });
            }
            match opcode {
                Opcode::Invokevirtual(reference) => {
                    push_call(&mut calls, reference, "virtual", at_line);
                }
                Opcode::Invokespecial(reference) => {
                    push_call(&mut calls, reference, "special", at_line);
                }
                Opcode::Invokestatic(reference) => {
                    push_call(&mut calls, reference, "static", at_line);
                }
                Opcode::Invokeinterface(reference, _) => {
                    push_call(&mut calls, reference, "interface", at_line);
                }
                Opcode::Getfield(reference) => {
                    push_field(&mut field_accesses, reference, "getfield", at_line)
                }
                Opcode::Getstatic(reference) => {
                    push_field(&mut field_accesses, reference, "getstatic", at_line)
                }
                Opcode::Putfield(reference) => {
                    push_field(&mut field_accesses, reference, "putfield", at_line)
                }
                Opcode::Putstatic(reference) => {
                    push_field(&mut field_accesses, reference, "putstatic", at_line)
                }
                _ => {}
            }
        }
    }
    let param_annotations =
        parameter_annotations_from_attributes(&method.attributes, param_count(&descriptor));
    Some(JvmMethod {
        name,
        signature: descriptor_to_signature(&descriptor),
        descriptor,
        line,
        is_static: method
            .access_flags
            .contains(cafebabe::MethodAccessFlags::STATIC),
        max_stack,
        max_locals,
        annotations: annotations_from_attributes(&method.attributes),
        param_annotations,
        calls,
        allocations,
        field_accesses,
    })
}

fn parse_initializer_allocations(method: &cafebabe::MethodInfo<'_>) -> Vec<JvmAllocation> {
    let mut allocations = Vec::new();
    for attribute in &method.attributes {
        let AttributeData::Code(code) = &attribute.data else {
            continue;
        };
        let mut line_table: Vec<(u16, u16)> = code
            .attributes
            .iter()
            .find_map(|attribute| match &attribute.data {
                AttributeData::LineNumberTable(entries) => Some(
                    entries
                        .iter()
                        .map(|entry| (entry.start_pc, entry.line_number))
                        .collect(),
                ),
                _ => None,
            })
            .unwrap_or_default();
        line_table.sort_unstable();
        let Some(bytecode) = &code.bytecode else {
            continue;
        };
        for (pc, opcode) in &bytecode.opcodes {
            if let Opcode::New(class_name) = opcode {
                allocations.push(JvmAllocation {
                    class_name: normalize_class_name(class_name.as_ref()),
                    line: line_for_pc(&line_table, *pc),
                    opcode: "new".to_string(),
                });
            }
        }
    }
    allocations
}

fn push_call(
    calls: &mut Vec<JvmCall>,
    reference: &cafebabe::constant_pool::MemberRef<'_>,
    kind: &str,
    line: usize,
) {
    let name = reference.name_and_type.name.to_string();
    if name.starts_with('<') {
        return;
    }
    calls.push(JvmCall {
        owner: normalize_class_name(reference.class_name.as_ref()),
        name,
        descriptor: reference.name_and_type.descriptor.to_string(),
        line,
        opcode: kind.to_string(),
    });
}

fn push_field(
    fields: &mut Vec<JvmFieldAccess>,
    reference: &cafebabe::constant_pool::MemberRef<'_>,
    opcode: &str,
    line: usize,
) {
    fields.push(JvmFieldAccess {
        owner: normalize_class_name(reference.class_name.as_ref()),
        name: reference.name_and_type.name.to_string(),
        descriptor: reference.name_and_type.descriptor.to_string(),
        line,
        opcode: opcode.to_string(),
    });
}

fn line_for_pc(line_table: &[(u16, u16)], pc: usize) -> usize {
    line_table
        .iter()
        .rev()
        .find(|(start, _)| usize::from(*start) <= pc)
        .map(|(_, line)| usize::from(*line))
        .unwrap_or(0)
}

fn class_fingerprint(root: &Path, files: &[PathBuf]) -> u64 {
    let mut hasher = DefaultHasher::new();
    files.len().hash(&mut hasher);
    for path in files {
        path.strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .hash(&mut hasher);
        if let Ok(metadata) = std::fs::metadata(path) {
            metadata.len().hash(&mut hasher);
            let modified = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_nanos())
                .unwrap_or_default();
            modified.hash(&mut hasher);
        }
    }
    hasher.finish()
}

fn class_watch_roots(root: &Path, files: &[PathBuf]) -> Vec<PathBuf> {
    let mut roots = BTreeSet::new();
    for path in files {
        let relative = path.strip_prefix(root).unwrap_or(path);
        let mut prefix = PathBuf::new();
        let mut watched = None;
        for component in relative.components() {
            let name = component.as_os_str().to_string_lossy();
            prefix.push(component);
            if matches!(name.as_ref(), "target" | "build" | "out" | "bin") {
                watched = Some(root.join(&prefix));
                break;
            }
        }
        if let Some(path) = watched.or_else(|| path.parent().map(Path::to_path_buf)) {
            roots.insert(path);
        }
    }
    roots.into_iter().collect()
}

fn start_class_watcher(roots: &[PathBuf], dirty: Arc<AtomicBool>) -> Option<RecommendedWatcher> {
    if roots.is_empty() {
        return None;
    }
    let mut watcher = notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
        if let Ok(event) = result
            && event.paths.iter().any(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "class")
            })
        {
            dirty.store(true, Ordering::Relaxed);
        }
    })
    .ok()?;
    for root in roots {
        watcher.watch(root, RecursiveMode::Recursive).ok()?;
    }
    Some(watcher)
}

#[cfg(test)]
static CLASS_SCAN_COUNTS: OnceLock<Mutex<HashMap<PathBuf, usize>>> = OnceLock::new();

#[cfg(test)]
fn note_class_scan(root: &Path) {
    let counts = CLASS_SCAN_COUNTS.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(mut counts) = counts.lock() {
        *counts.entry(root.to_path_buf()).or_default() += 1;
    }
}

#[cfg(test)]
fn class_scan_count(root: &Path) -> usize {
    CLASS_SCAN_COUNTS
        .get()
        .and_then(|counts| counts.lock().ok())
        .and_then(|counts| counts.get(root).copied())
        .unwrap_or(0)
}

fn collect_class_files(root: &Path) -> Vec<PathBuf> {
    #[cfg(test)]
    note_class_scan(root);
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(directory) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if path.is_dir() {
                if matches!(
                    name.as_ref(),
                    ".git" | ".idea" | ".gradle" | "node_modules" | ".mvn"
                ) {
                    continue;
                }
                stack.push(path);
            } else if path
                .extension()
                .is_some_and(|extension| extension == "class")
            {
                out.push(path);
                if out.len() >= 100_000 {
                    return out;
                }
            }
        }
    }
    out.sort();
    out
}

fn normalize_class_name(raw: &str) -> String {
    raw.replace(['/', '$'], ".")
}

pub(crate) fn param_count(descriptor: &str) -> usize {
    descriptor
        .strip_prefix('(')
        .and_then(|rest| rest.split_once(')'))
        .map(|(params, _)| descriptor_types(params).len())
        .unwrap_or(0)
}

fn descriptor_to_signature(descriptor: &str) -> String {
    if let Some((params, returns)) = descriptor
        .strip_prefix('(')
        .and_then(|rest| rest.split_once(')'))
    {
        let params = descriptor_types(params)
            .into_iter()
            .map(type_name)
            .collect::<Vec<_>>()
            .join(", ");
        format!("({params}): {}", type_name(returns))
    } else {
        type_name(descriptor)
    }
}

fn descriptor_types(mut text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    while !text.is_empty() {
        let Some(end) = type_end(text) else {
            break;
        };
        out.push(&text[..end]);
        text = &text[end..];
    }
    out
}

fn type_end(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    if bytes[0] == b'[' {
        return type_end(&text[1..]).map(|end| end + 1);
    }
    if bytes[0] == b'L' {
        return text.find(';').map(|end| end + 1);
    }
    Some(1)
}

fn type_name(text: &str) -> String {
    if let Some(inner) = text.strip_prefix('[') {
        return format!("{}[]", type_name(inner));
    }
    match text {
        "V" => "void".to_string(),
        "Z" => "boolean".to_string(),
        "B" => "byte".to_string(),
        "C" => "char".to_string(),
        "S" => "short".to_string(),
        "I" => "int".to_string(),
        "J" => "long".to_string(),
        "F" => "float".to_string(),
        "D" => "double".to_string(),
        value if value.starts_with('L') && value.ends_with(';') => {
            let name = value[1..value.len() - 1].replace('/', ".");
            name.strip_prefix("java.lang.").unwrap_or(&name).to_string()
        }
        value => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_method_descriptors() {
        assert_eq!(
            descriptor_to_signature("(Ljava/lang/String;I)V"),
            "(String, int): void"
        );
        assert_eq!(
            descriptor_to_signature("([Ljava/lang/String;)Ljava/util/List;"),
            "(String[]): java.util.List"
        );
        assert_eq!(param_count("(Ljava/lang/String;I)V"), 2);
        assert_eq!(param_count("()V"), 0);
    }

    #[test]
    fn normalizes_nested_class_names() {
        assert_eq!(
            normalize_class_name("com/acme/Outer$Inner"),
            "com.acme.Outer.Inner"
        );
    }

    #[test]
    fn finds_allocation_evidence() {
        let mut project = JvmProject::default();
        project.classes.insert(
            "com.acme.Impl".to_string(),
            JvmClass {
                name: "com.acme.Impl".to_string(),
                class_file: "target/classes/com/acme/Impl.class".to_string(),
                methods: vec![JvmMethod {
                    name: "build".to_string(),
                    allocations: vec![JvmAllocation {
                        class_name: "com.acme.Impl".to_string(),
                        line: 42,
                        opcode: "new".to_string(),
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            },
        );
        assert_eq!(
            project.allocation_evidence("com.acme.Impl").as_deref(),
            Some("target/classes/com/acme/Impl.class:42 · build new Impl")
        );
    }

    #[test]
    fn finds_initializer_allocation_evidence() {
        let mut project = JvmProject::default();
        project.classes.insert(
            "com.acme.Impl".to_string(),
            JvmClass {
                name: "com.acme.Impl".to_string(),
                class_file: "target/classes/com/acme/Impl.class".to_string(),
                initializer_allocations: vec![JvmAllocation {
                    class_name: "com.acme.Impl".to_string(),
                    line: 7,
                    opcode: "new".to_string(),
                }],
                ..Default::default()
            },
        );
        assert_eq!(
            project.allocation_evidence("com.acme.Impl").as_deref(),
            Some("target/classes/com/acme/Impl.class:7 · initializer new Impl")
        );
    }

    #[test]
    fn normalizes_annotation_descriptors() {
        assert_eq!(
            annotation_type_name("Lorg/springframework/web/bind/annotation/RequestMapping;"),
            "org.springframework.web.bind.annotation.RequestMapping"
        );
        let annotation = JvmAnnotation {
            name: "org.springframework.web.bind.annotation.RequestMapping".to_string(),
            ..Default::default()
        };
        assert_eq!(annotation.simple_name(), "RequestMapping");
    }

    #[test]
    fn keeps_only_annotation_string_values() {
        let value = AnnotationElementValue::ArrayValue(vec![
            AnnotationElementValue::StringConstant(std::borrow::Cow::Borrowed("/api/v1")),
            AnnotationElementValue::BooleanConstant(1),
        ]);
        let mut values = Vec::new();
        collect_annotation_string_values(&value, &mut values);
        assert_eq!(values, vec!["/api/v1"]);
        assert_eq!(
            annotation_value_text(&AnnotationElementValue::StringConstant(
                std::borrow::Cow::Borrowed("/api/v1")
            )),
            "/api/v1"
        );
    }

    #[test]
    fn caches_same_class_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Demo.class"), b"not a class").unwrap();
        let first = JvmProject::from_root(dir.path());
        let second = JvmProject::from_root(dir.path());
        assert!(Arc::ptr_eq(&first, &second));
    }

    #[test]
    fn resolves_interface_implementations() {
        let mut project = JvmProject::default();
        for (name, super_name, interfaces) in [
            ("com.acme.Service", None, vec![]),
            ("com.acme.ServiceImpl", None, vec!["com.acme.Service"]),
            ("com.acme.Child", Some("com.acme.ServiceImpl"), vec![]),
        ] {
            project.classes.insert(
                name.to_string(),
                JvmClass {
                    name: name.to_string(),
                    super_name: super_name.map(str::to_string),
                    interfaces: interfaces.into_iter().map(str::to_string).collect(),
                    ..Default::default()
                },
            );
        }
        let implementations = project.implementations("com.acme.Service");
        assert_eq!(
            implementations
                .iter()
                .map(|class| class.name.as_str())
                .collect::<Vec<_>>(),
            vec!["com.acme.Child", "com.acme.ServiceImpl"]
        );
    }
    fn cached_project(bytes: usize) -> CachedJvm {
        CachedJvm {
            fingerprint: 0,
            project: Arc::new(JvmProject::default()),
            dirty: Arc::new(AtomicBool::new(false)),
            watcher: None,
            verified_at: Instant::now(),
            approx_bytes: bytes,
        }
    }

    #[test]
    fn lru_evicts_least_recently_used_entry() {
        let mut cache = JvmCache::new(2, 1024);
        cache.insert(PathBuf::from("/repo/a"), cached_project(10));
        cache.insert(PathBuf::from("/repo/b"), cached_project(10));
        assert!(cache.get(Path::new("/repo/a")).is_some());
        cache.insert(PathBuf::from("/repo/c"), cached_project(10));
        assert!(cache.get(Path::new("/repo/a")).is_some());
        assert!(cache.get(Path::new("/repo/c")).is_some());
        assert!(cache.get(Path::new("/repo/b")).is_none());
    }

    #[test]
    fn lru_evicts_when_byte_budget_is_exceeded() {
        let mut cache = JvmCache::new(10, 50);
        cache.insert(PathBuf::from("/repo/a"), cached_project(40));
        cache.insert(PathBuf::from("/repo/b"), cached_project(20));
        assert!(cache.get(Path::new("/repo/a")).is_none());
        assert!(cache.get(Path::new("/repo/b")).is_some());
        assert!(cache.bytes <= 50);
    }

    #[test]
    fn cache_hit_does_not_rescan_class_tree_with_watcher() {
        let dir = tempfile::tempdir().unwrap();
        let classes = dir.path().join("target/classes/demo");
        std::fs::create_dir_all(&classes).unwrap();
        // 内容不重要；这里验证的是扫描次数与缓存快路径。
        std::fs::write(classes.join("Demo.class"), b"not-a-real-class").unwrap();

        let root = dir.path();
        let first = JvmProject::from_root(root);
        assert_eq!(class_scan_count(root), 1);
        let second = JvmProject::from_root(root);
        assert_eq!(class_scan_count(root), 1, "缓存命中时不应再遍历 class 树");
        assert!(Arc::ptr_eq(&first, &second));
    }

    #[test]
    fn class_change_marks_cache_dirty_and_rescans() {
        let dir = tempfile::tempdir().unwrap();
        let classes = dir.path().join("target/classes/demo");
        std::fs::create_dir_all(&classes).unwrap();
        let class_path = classes.join("Demo.class");
        std::fs::write(&class_path, b"first").unwrap();
        let root = dir.path();
        let _ = JvmProject::from_root(root);
        assert_eq!(class_scan_count(root), 1);

        std::fs::write(&class_path, b"second").unwrap();
        let mut rescanned = false;
        for _ in 0..50 {
            std::thread::sleep(std::time::Duration::from_millis(20));
            let _ = JvmProject::from_root(root);
            if class_scan_count(root) >= 2 {
                rescanned = true;
                break;
            }
        }
        assert!(rescanned, "class 变更后 watcher 应把缓存标脏并触发重扫");
    }

    #[test]
    fn class_watch_roots_prefer_build_directories() {
        let root = Path::new("/repo");
        let files = vec![
            PathBuf::from("/repo/module/target/classes/demo/A.class"),
            PathBuf::from("/repo/module/build/classes/java/main/demo/B.class"),
        ];
        let roots = class_watch_roots(root, &files);
        assert!(roots.contains(&PathBuf::from("/repo/module/target")));
        assert!(roots.contains(&PathBuf::from("/repo/module/build")));
    }
}
