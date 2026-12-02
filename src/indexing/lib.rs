//! 索引层：文件扫描、语法解析、模块归组、增量索引和文件监听。

pub mod indexer;
pub mod modules;
pub mod parser;
pub mod scan;
pub mod watch;
