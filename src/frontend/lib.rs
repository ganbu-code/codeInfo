//! 语言前端层：把具体语言源码转换成统一代码图所需的事实。
//!
//! 目录按职责分组；根模块继续 re-export 原有模块名，保持
//! `crate::frontend::java` / `crate::frontend::review` 等调用路径稳定。

pub mod code;
pub mod dossier;
pub mod project;
pub mod reviews;

pub use code::{java, jvm, jvm_exec, python};
pub use dossier::ChangeDossier;
pub use project::{activity, brief, catalog, cfg, interflow, runtime, schema, story};
pub use reviews::{commit_review, flow, flowchart, impact, review};
