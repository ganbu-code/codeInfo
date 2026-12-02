//! 基础层：配置、数据库、模型、事件和 Git 统计。
//!
//! 子目录按职责分组；根模块继续 re-export，保持
//! `crate::core::db` / `crate::core::git` 等调用路径稳定。

pub mod agent;
pub mod config;
pub mod discover;
pub mod store;
pub mod vcs;

pub use agent::{agent_hook, agent_setup, dsh, dsh_setup};
pub use store::{db, events, model};
pub use vcs::{git, git_map};
