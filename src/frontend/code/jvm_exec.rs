//! JVM 执行推演：不启动 JVM，也不读取运行时；只根据链路和 `.class` 字节码，
//! 推演「调用某个方法时」栈帧、堆对象和元空间类元数据的结构化变化。
//!
//! 这里刻意不猜测对象字段值、数组长度和分支走向；这些未知量由 `notes` 明确标出。

use crate::frontend::java::{ChainEdge, ChainEntry, ChainNode, ChainView};
use crate::frontend::jvm::{JvmClass, JvmMethod, JvmProject};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;

const MAX_STEPS: usize = 220;
const MAX_DEPTH: usize = 12;

#[derive(Clone, Debug, Serialize)]
pub struct JvmTrace {
    pub entry: ChainEntry,
    pub notes: Vec<String>,
    pub summary: TraceSummary,
    pub steps: Vec<TraceStep>,
    pub frames: Vec<TraceFrame>,
    pub objects: Vec<TraceObject>,
    pub metaspace: Vec<TraceClass>,
    pub truncated: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct TraceSummary {
    pub steps: usize,
    pub max_depth: usize,
    pub frames: usize,
    pub heap_objects: usize,
    pub metaspace_classes: usize,
    pub class_bytes: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct TraceStep {
    pub seq: usize,
    pub kind: String,
    pub depth: usize,
    pub method: Option<String>,
    pub class_name: Option<String>,
    pub detail: String,
    pub line: usize,
    pub stack_depth: usize,
    pub heap_count: usize,
    pub metaspace_count: usize,
    pub frame_id: Option<String>,
    pub object_id: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct TraceFrame {
    pub id: String,
    pub node_id: String,
    pub class: String,
    pub method: String,
    pub signature: String,
    pub descriptor: String,
    pub file: String,
    pub line: usize,
    pub depth: usize,
    pub pushed_at: usize,
    pub popped_at: usize,
    pub is_static: bool,
    pub max_stack: u16,
    pub max_locals: u16,
    pub slots: Vec<TraceSlot>,
    pub allocations: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct TraceSlot {
    pub name: String,
    pub descriptor: String,
    pub slot: u16,
    pub width: u16,
}

#[derive(Clone, Debug, Serialize)]
pub struct TraceObject {
    pub id: String,
    pub class: String,
    pub allocated_at: usize,
    pub line: usize,
    pub frame_id: String,
    pub fields: Vec<TraceObjectField>,
}

#[derive(Clone, Debug, Serialize)]
pub struct TraceObjectField {
    pub name: String,
    pub descriptor: String,
    pub signature: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct TraceClass {
    pub name: String,
    pub class_file: String,
    pub loaded_at: usize,
    pub methods: usize,
    pub fields: usize,
    pub class_bytes: u64,
}

pub fn build(chain: &ChainView, jvm: &JvmProject, root: &Path) -> JvmTrace {
    let mut edges: HashMap<String, Vec<&ChainEdge>> = HashMap::new();
    for edge in &chain.edges {
        edges.entry(edge.from.clone()).or_default().push(edge);
    }
    let mut builder = Builder {
        chain,
        jvm,
        root,
        edges,
        steps: Vec::new(),
        frames: Vec::new(),
        objects: Vec::new(),
        metaspace: Vec::new(),
        active: HashMap::new(),
        loaded: HashSet::new(),
        max_depth: 0,
        truncated: false,
        notes: Vec::new(),
    };
    let root_id = chain
        .edges
        .iter()
        .find(|edge| edge.from == "entry" && edge.kind == "ENTRY")
        .map(|edge| edge.to.clone())
        .or_else(|| {
            Some(format!(
                "m:{}#{}",
                chain.entry.controller_fqn, chain.entry.method
            ))
        });
    if let Some(root_id) = root_id {
        builder.visit(&root_id, 1);
    } else {
        builder
            .notes
            .push("没有找到入口方法，无法生成执行推演。".to_string());
    }
    builder.finish(chain)
}

struct Builder<'a> {
    chain: &'a ChainView,
    jvm: &'a JvmProject,
    root: &'a Path,
    edges: HashMap<String, Vec<&'a ChainEdge>>,
    steps: Vec<TraceStep>,
    frames: Vec<TraceFrame>,
    objects: Vec<TraceObject>,
    metaspace: Vec<TraceClass>,
    active: HashMap<String, usize>,
    loaded: HashSet<String>,
    max_depth: usize,
    truncated: bool,
    notes: Vec<String>,
}

impl<'a> Builder<'a> {
    fn finish(mut self, chain: &ChainView) -> JvmTrace {
        let class_bytes = self.metaspace.iter().map(|class| class.class_bytes).sum();
        self.notes = vec![
            "基于 .class 字节码和功能链路的静态推演，不执行方法，也不读取 JVM 运行时。".to_string(),
            "栈帧按调用边展开；循环和分支只展开一次，重复调用会再次入栈。".to_string(),
            "堆对象来自 new 指令；字段值是默认值/未知，对象大小、数组长度和 GC 回收不计算。"
                .to_string(),
            "field_write 只表示预计会写哪个字段，不推导真实字段值。".to_string(),
        ];
        if self.truncated {
            self.notes.push(format!(
                "推演达到上限（{} 步 / 深度 {}），后续调用未展开。",
                MAX_STEPS, MAX_DEPTH
            ));
        }
        JvmTrace {
            entry: chain.entry.clone(),
            notes: self.notes,
            summary: TraceSummary {
                steps: self.steps.len(),
                max_depth: self.max_depth,
                frames: self.frames.len(),
                heap_objects: self.objects.len(),
                metaspace_classes: self.metaspace.len(),
                class_bytes,
            },
            steps: self.steps,
            frames: self.frames,
            objects: self.objects,
            metaspace: self.metaspace,
            truncated: self.truncated,
        }
    }

    fn visit(&mut self, node_id: &str, depth: usize) {
        if self.truncated || self.steps.len() >= MAX_STEPS || depth > MAX_DEPTH {
            self.truncated = true;
            return;
        }
        let Some(node) = self.chain.nodes.iter().find(|node| node.id == node_id) else {
            return;
        };
        if node.kind != "method" {
            self.side_effect(node, depth);
            return;
        }
        let Some((class_name, method_name)) = parse_method_node(&node.id) else {
            return;
        };
        if self.active.contains_key(&node.id) {
            self.emit(
                "cycle",
                depth,
                Some(format!("{class_name}.{method_name}")),
                Some(class_name.to_string()),
                "检测到递归/环，未重复展开".to_string(),
                node.line,
                None,
                None,
            );
            return;
        }
        let info = self.chain.jvm.get(&node.id);
        let args = info
            .map(|info| descriptor_arg_count(&info.descriptor))
            .unwrap_or(0);
        let method = self.jvm.method(class_name, method_name, args).or_else(|| {
            self.jvm.class(class_name).and_then(|class| {
                class
                    .methods
                    .iter()
                    .find(|method| method.name == method_name)
            })
        });
        let Some(method) = method else {
            self.emit(
                "unresolved",
                depth,
                Some(format!("{class_name}.{method_name}")),
                Some(class_name.to_string()),
                format!("{}#{} 没有找到对应字节码方法", class_name, method_name),
                node.line,
                None,
                None,
            );
            return;
        };
        let frame_id = format!("f{}", self.frames.len() + 1);
        self.ensure_class(class_name, node.line);
        let pushed_at = self.steps.len() + 1;
        let frame = TraceFrame {
            id: frame_id.clone(),
            node_id: node.id.clone(),
            class: class_name.to_string(),
            method: method.name.clone(),
            signature: info
                .map(|info| info.signature.clone())
                .unwrap_or_else(|| method.signature.clone()),
            descriptor: method.descriptor.clone(),
            file: node.file.clone(),
            line: if node.line > 0 {
                node.line
            } else {
                method.line
            },
            depth,
            pushed_at,
            popped_at: 0,
            is_static: method.is_static,
            max_stack: method.max_stack,
            max_locals: method.max_locals,
            slots: frame_slots(class_name, method),
            allocations: Vec::new(),
        };
        self.frames.push(frame);
        self.active.insert(node.id.clone(), self.frames.len() - 1);
        self.max_depth = self.max_depth.max(depth);
        self.emit(
            "push",
            depth,
            Some(format!("{class_name}.{}", method.name)),
            Some(class_name.to_string()),
            format!("压入栈帧，局部变量槽 {}", method.max_locals),
            node.line,
            Some(frame_id.clone()),
            None,
        );

        for allocation in &method.allocations {
            self.ensure_class(&allocation.class_name, allocation.line);
            let object_id = format!("o{}", self.objects.len() + 1);
            let object = self.objects_for(&allocation.class_name, &object_id, &frame_id);
            self.objects.push(TraceObject {
                id: object_id.clone(),
                class: allocation.class_name.clone(),
                allocated_at: self.steps.len() + 1,
                line: allocation.line,
                frame_id: frame_id.clone(),
                fields: object,
            });
            if let Some(frame) = self.frames.last_mut() {
                frame.allocations.push(object_id.clone());
            }
            self.emit(
                "allocate",
                depth,
                None,
                Some(allocation.class_name.clone()),
                format!(
                    "预计分配 {} 对象（{}）",
                    allocation.class_name, allocation.opcode
                ),
                allocation.line,
                Some(frame_id.clone()),
                Some(object_id),
            );
        }

        for access in &method.field_accesses {
            if !matches!(access.opcode.as_str(), "putfield" | "putstatic") {
                continue;
            }
            self.ensure_class(&access.owner, access.line);
            self.emit(
                "field_write",
                depth,
                Some(format!("{class_name}.{}", method.name)),
                Some(access.owner.clone()),
                format!(
                    "预计写入 {}.{} {}（{}）",
                    access.owner, access.name, access.descriptor, access.opcode
                ),
                access.line,
                Some(frame_id.clone()),
                None,
            );
        }

        let outgoing = self.edges.get(node_id).cloned().unwrap_or_default();
        for edge in outgoing {
            if self.steps.len() >= MAX_STEPS {
                self.truncated = true;
                break;
            }
            if matches!(
                edge.kind.as_str(),
                "CALL" | "CALL_IMPL" | "CALL_INTERFACE" | "ENTRY"
            ) {
                self.visit(&edge.to, depth + 1);
            } else {
                if let Some(target) = self.chain.nodes.iter().find(|node| node.id == edge.to) {
                    self.side_effect(target, depth);
                }
            }
        }

        if let Some(index) = self.active.remove(node_id)
            && let Some(frame) = self.frames.get_mut(index)
        {
            frame.popped_at = self.steps.len() + 1;
        }
        self.emit(
            "pop",
            depth,
            Some(format!("{class_name}.{}", method.name)),
            Some(class_name.to_string()),
            "弹出栈帧，局部变量与操作数栈释放".to_string(),
            node.line,
            Some(frame_id),
            None,
        );
    }

    fn objects_for(
        &self,
        class_name: &str,
        _object_id: &str,
        _frame_id: &str,
    ) -> Vec<TraceObjectField> {
        self.jvm
            .class(class_name)
            .map(|class| {
                class
                    .fields
                    .iter()
                    .map(|field| TraceObjectField {
                        name: field.name.clone(),
                        descriptor: field.descriptor.clone(),
                        signature: field.signature.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn ensure_class(&mut self, class_name: &str, line: usize) {
        if class_name.is_empty() || !self.loaded.insert(class_name.to_string()) {
            return;
        }
        let class = self.jvm.class(class_name);
        let (class_file, methods, fields, bytes) = match class {
            Some(class) => (
                class.class_file.clone(),
                class.methods.len(),
                class.fields.len(),
                self.class_bytes(class),
            ),
            None => (String::new(), 0, 0, 0),
        };
        let loaded_at = self.steps.len() + 1;
        self.metaspace.push(TraceClass {
            name: class_name.to_string(),
            class_file,
            loaded_at,
            methods,
            fields,
            class_bytes: bytes,
        });
        self.emit(
            "class_load",
            self.active.len(),
            None,
            Some(class_name.to_string()),
            format!("类元数据进入元空间：{} 个方法 / {} 个字段", methods, fields),
            line,
            None,
            None,
        );
    }

    fn class_bytes(&self, class: &JvmClass) -> u64 {
        if class.class_file.is_empty() {
            return 0;
        }
        std::fs::metadata(self.root.join(&class.class_file))
            .map(|meta| meta.len())
            .unwrap_or(0)
    }

    fn side_effect(&mut self, node: &ChainNode, depth: usize) {
        let kind = match node.kind.as_str() {
            "table" => "table",
            "cache" => "cache",
            "external" => "external",
            "unresolved" => "unresolved",
            _ => "side_effect",
        };
        self.emit(
            kind,
            depth,
            None,
            None,
            node.detail.clone(),
            node.line,
            None,
            None,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn emit(
        &mut self,
        kind: &str,
        depth: usize,
        method: Option<String>,
        class_name: Option<String>,
        detail: String,
        line: usize,
        frame_id: Option<String>,
        object_id: Option<String>,
    ) {
        self.steps.push(TraceStep {
            seq: self.steps.len() + 1,
            kind: kind.to_string(),
            depth,
            method,
            class_name,
            detail,
            line,
            stack_depth: self.active.len(),
            heap_count: self.objects.len(),
            metaspace_count: self.metaspace.len(),
            frame_id,
            object_id,
        });
    }
}

fn parse_method_node(id: &str) -> Option<(&str, &str)> {
    let rest = id.strip_prefix("m:")?;
    let (class_name, method_name) = rest.rsplit_once('#')?;
    Some((class_name, method_name))
}

fn descriptor_arg_count(descriptor: &str) -> usize {
    descriptor_params(descriptor).len()
}

fn descriptor_params(descriptor: &str) -> Vec<String> {
    let Some(start) = descriptor.find('(') else {
        return Vec::new();
    };
    let Some(end) = descriptor[start..].find(')').map(|offset| start + offset) else {
        return Vec::new();
    };
    let inner = &descriptor[start + 1..end];
    let mut out = Vec::new();
    let bytes = inner.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let start = index;
        while bytes.get(index) == Some(&b'[') {
            index += 1;
        }
        match bytes.get(index) {
            Some(b'L') => {
                if let Some(end) = inner[index..].find(';') {
                    index += end + 1;
                } else {
                    break;
                }
            }
            Some(_) => index += 1,
            None => break,
        }
        out.push(inner[start..index].to_string());
    }
    out
}

fn frame_slots(class_name: &str, method: &JvmMethod) -> Vec<TraceSlot> {
    let mut slots = Vec::new();
    let mut index = 0u16;
    if !method.is_static {
        slots.push(TraceSlot {
            name: "this".to_string(),
            descriptor: class_name.to_string(),
            slot: index,
            width: 1,
        });
        index += 1;
    }
    for (position, descriptor) in descriptor_params(&method.descriptor).iter().enumerate() {
        let width = if descriptor == "J" || descriptor == "D" {
            2
        } else {
            1
        };
        slots.push(TraceSlot {
            name: format!("arg{position}"),
            descriptor: descriptor.clone(),
            slot: index,
            width,
        });
        index += width;
    }
    slots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_method_node_id() {
        assert_eq!(
            parse_method_node("m:com.example.Foo#bar"),
            Some(("com.example.Foo", "bar"))
        );
        assert_eq!(parse_method_node("entry"), None);
    }

    #[test]
    fn counts_descriptor_arguments() {
        assert_eq!(descriptor_arg_count("(Ljava/lang/String;I)V"), 2);
        assert_eq!(
            descriptor_arg_count("([Ljava/lang/String;J)Ljava/lang/Object;"),
            2
        );
        assert_eq!(descriptor_arg_count("()V"), 0);
    }

    #[test]
    fn slot_layout_starts_with_this_for_instance_methods() {
        let method = JvmMethod {
            descriptor: "(Ljava/lang/String;I)V".to_string(),
            ..JvmMethod::default()
        };
        let slots = frame_slots("com.example.Foo", &method);
        assert_eq!(slots[0].name, "this");
        assert_eq!(slots[1].name, "arg0");
        assert_eq!(slots[2].slot, 2);
    }
}
