//! Mikomai RAG ingestion, OpenConfig tree indexing, copyright-safe IR
//! compression, and IR-based configuration validation crate.

pub mod extract;
pub mod ir;
pub mod lint;
pub mod openconfig;
pub mod openconfig_convert;
pub mod pipeline;
pub mod types;
pub mod validate;

pub use types::*;
