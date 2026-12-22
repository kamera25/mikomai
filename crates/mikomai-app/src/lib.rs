//! Application orchestration and service-owned process state.
//! The `mikomai_*` Rust functions retain the legacy bridge contract during the
//! owned compatibility facade; UniFFI is the sole exported foreign ABI.
//!
//! Implementation is grouped by responsibility. Re-exports preserve the
//! existing Rust API used by bindings, the CLI and native frontends.

mod agent_chat;
mod agent_executor;
mod agent_planner;
mod agent_reporter;
pub mod api;
pub mod credentials;
mod attachment_upload;
mod audit;
mod history;
mod bridge;
mod callback_transport;
mod chat;
mod debug_trace;
mod device;
pub mod error;
mod llm_runtime;
pub mod model;
pub mod native_execution;
pub mod native_features;
mod operations;
mod operation_proposal;
pub mod operation_result;
mod owned_bridge;
mod runtime_support;
pub mod scheduling;
mod service;
mod sync;
pub mod watch;

pub use agent_chat::mikomai_agent_chat_streaming;
pub use agent_executor::local_arp_state;
pub use bridge::{
    mikomai_result_free, MikomaiResult, MikomaiStreamCallback,
    MikomaiToolCallback,
};
pub use chat::{load_local_model, ChatListener};
pub use debug_trace::with_listener as with_debug_listener;
pub use device::test_tcp_connection_core;
pub use llm_runtime::nev_fast_route;
use service::shared_service;
pub use service::MikomaiService;

#[cfg(test)]
mod approval_boundary;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod vision_integration_tests;

pub mod chat_input;

pub mod event_kind;

pub mod event_payload;

pub mod queries;

pub mod connections;
pub mod sessions;
pub mod settings;
