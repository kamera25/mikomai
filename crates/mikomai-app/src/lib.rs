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
mod attachment_upload;
mod audit;
mod bridge;
mod callback_transport;
mod chat;
mod debug_trace;
mod device;
pub mod error;
mod llm_runtime;
mod model;
pub mod native_execution;
pub mod native_features;
mod native_query;
mod operation_worker;
mod operations;
pub mod owned_bridge;
mod runtime_support;
pub mod scheduling;
mod service;
mod watch;

pub use agent_chat::{mikomai_agent_chat_streaming, mikomai_dispatch_mode};
pub use agent_executor::local_arp_state;
pub use audit::{
    mikomai_agent_task_delete, mikomai_agent_task_delete_all, mikomai_agent_task_history,
    mikomai_agent_task_list, mikomai_operation_audit_list,
};
pub use bridge::{
    mikomai_result_free, MikomaiPlanCallback, MikomaiResult, MikomaiStreamCallback,
    MikomaiToolCallback, MikomaiWatchNotificationCallback,
};
pub use chat::{
    load_local_model, local_model_chat, local_model_chat_with_callback, mikomai_assistant_chat,
    mikomai_assistant_chat_streaming, mikomai_assistant_chat_with_attachments, mikomai_chat,
    mikomai_chat_with_paths,
};
pub use device::{
    mikomai_device_registry_read, mikomai_test_tcp_connection, test_tcp_connection_core,
};
pub use model::{
    mikomai_configure_vision, mikomai_model_cancel, mikomai_model_chat, mikomai_model_load,
    mikomai_model_select_backend, mikomai_model_status, mikomai_set_inference_params,
};
pub use native_query::mikomai_native_query;
pub use operations::{
    mikomai_operation_execute_approved, mikomai_operation_execute_approved_async,
    mikomai_operation_plan_approve, mikomai_operation_plan_begin, mikomai_operation_plan_create,
    mikomai_operation_plan_create_generic, mikomai_operation_plan_finish,
    mikomai_operation_plan_get, MikomaiOperationCompletionCallback,
};
use service::shared_service;
pub use service::MikomaiService;
pub use watch::{
    mikomai_watch_create, mikomai_watch_delete, mikomai_watch_disable, mikomai_watch_enable,
    mikomai_watch_list, mikomai_watch_run_now, mikomai_watch_start, mikomai_watch_stop,
    mikomai_watch_update,
};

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
