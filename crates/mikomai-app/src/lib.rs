//! Application orchestration and service-owned process state.
//! UniFFI (in `mikomai-bindings`) is the sole exported foreign ABI.
//!
//! Implementation is grouped by responsibility. Re-exports preserve the
//! existing Rust API used by bindings, the CLI and native frontends.

mod agent_chat;
mod agent_executor;
mod agent_planner;
mod agent_reporter;
pub mod api;
mod attachment_upload;
mod audit;
mod chat;
mod chat_ingest;
pub mod credentials;
mod debug_trace;
mod device;
pub mod error;
pub mod graph_port;
mod history;
pub mod intent_dispatcher;
mod llm_runtime;
pub mod model;
pub mod native_execution;
pub mod native_features;
mod native_transport;
mod operation_proposal;
pub mod operation_result;
mod operations;
mod runtime_support;
pub mod scheduling;
mod service;
pub mod snmp_service;
mod sync;
pub mod watch;
pub mod worker_port;

pub use agent_executor::local_arp_state;
pub use chat::{load_local_model, ChatListener};
pub use debug_trace::with_listener as with_debug_listener;
pub use device::test_tcp_connection_core;
pub use llm_runtime::nev_fast_route_for;
pub use service::MikomaiService;

#[cfg(test)]
mod approval_boundary;
#[cfg(test)]
mod test_adapters;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod vision_integration_tests;

pub mod chat_input;

pub mod event_kind;

pub mod event_payload;

pub mod queries;
pub mod run_coordinator;

pub mod connections;
pub mod sessions;
pub mod settings;
