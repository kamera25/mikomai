//! Infrastructure adapters for persistence, knowledge, inference, and devices.
pub mod arp_state;
pub mod embedding_gemma2;
pub mod headless;
pub mod inference;
pub mod interface_state;
pub mod knowledge;
pub mod portable_device;
pub mod portable_graph;
pub mod portable_rag;
pub mod portable_watch;
pub mod router_canonicalization;
pub mod router_schema;
pub mod router_state;
pub mod transfer;

pub mod attachments;
pub mod local_llama;

#[cfg(target_os = "macos")]
pub use mikomai_llm_apple as apple;

pub mod device_worker;
pub mod secrets;

#[cfg(unix)]
mod store_broker;

pub mod state;

pub mod host_network;

pub mod watch_owner;
