//! Infrastructure adapters for persistence, knowledge, inference, and devices.
pub mod arp_state;
pub mod device;
pub mod doc_ingest;
pub mod embedding_gemma2;
pub mod error;
pub mod fact_pipeline;
pub mod graph;
pub mod headless;
pub mod inference;
pub mod interface_state;
pub mod knowledge;
pub mod ports;
pub mod rag;
pub mod router_canonicalization;
pub mod router_schema;
pub mod router_state;
pub mod transfer;
pub mod watch;

pub mod attachments;

#[cfg(target_os = "macos")]
pub use mikomai_llm_apple as apple;

pub mod device_worker;
pub mod secrets;

pub mod state;

pub mod host_network;

pub mod watch_owner;
