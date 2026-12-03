//! codeInfo 的分层入口。
//!
//! 每一层目录都有自己的 `lib.rs` 作为模块入口，`main.rs` 只负责进程启动。

#[path = "core/lib.rs"]
pub mod core;

#[path = "indexing/lib.rs"]
pub mod indexing;

#[path = "frontend/lib.rs"]
pub mod frontend;

#[path = "chain/lib.rs"]
pub mod chain;

#[path = "api/lib.rs"]
pub mod api;

#[path = "mcp/lib.rs"]
pub mod mcp;
