//! Typed synchronous queries; no operation-name or JSON RPC envelope.
pub use crate::audit::{AgentTaskStatus, AgentTaskSummary};
use crate::error::{AppError, ErrorCode};
pub use crate::history::{
    AgentHistory, AgentHistoryEvent, AgentHistoryPayload, OperationAuditRecord,
};
pub use mikomai_core::DispatchMode;
pub use mikomai_core::{OperationClass, OperationStatus};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct OperationPlanRecord {
    pub id: String,
    pub plan_hash: String,
    pub tool_id: String,
    pub target: Option<String>,
    pub rationale: String,
    pub status: OperationStatus,
    pub operation_class: OperationClass,
    pub args: crate::event_payload::StructuredValue,
}
impl From<mikomai_core::OperationPlan> for OperationPlanRecord {
    fn from(plan: mikomai_core::OperationPlan) -> Self {
        Self {
            id: plan.id.to_string(),
            plan_hash: plan.plan_hash,
            tool_id: plan.tool_id,
            target: plan.target,
            rationale: plan.rationale,
            status: plan.status,
            operation_class: plan.operation_class,
            args: plan.args.into(),
        }
    }
}
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModelPresetRecord {
    pub id: String,
    pub name: String,
    pub repo: String,
    pub filename: String,
    pub mmproj_filename: Option<String>,
    pub mtp_filename: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCatalogRecord {
    pub device_types: Vec<String>,
    pub aliases: HashMap<String, String>,
}
#[derive(Clone)]
pub enum Query {
    LoadWatches,
    OperationPlan {
        plan_id: String,
    },
    AgentTasks,
    AgentHistory {
        task_id: String,
    },
    OperationAudit,
    Dispatch {
        message: String,
        device_names: Vec<String>,
    },
    ModelStatus,
    LoadSettings,
    LoadSessions,
    EditSessions {
        state: crate::sessions::SessionStateRecord,
        edit: crate::sessions::SessionEdit,
        now: f64,
    },
    LoadConnections,
    ConnectionPolicy {
        connection: crate::connections::ConnectionRecord,
        base: String,
    },
    SelectConnectionType {
        connection: crate::connections::ConnectionRecord,
        kind: String,
    },
    ApplyCredentialFlags {
        connection: crate::connections::ConnectionRecord,
        password_present: Option<bool>,
        enable_present: Option<bool>,
    },
    SaveConnectionInList {
        connection: crate::connections::ConnectionRecord,
        connections: Vec<crate::connections::ConnectionRecord>,
    },
    RemoveConnectionFromList {
        id: String,
        connections: Vec<crate::connections::ConnectionRecord>,
    },
    Task {
        task_id: String,
    },
    ModelPresets,
    DeviceCatalog,
    CanonicalDeviceId {
        value: String,
    },
    PublicIp {
        value: String,
    },
    ConfigCommand {
        device_type: String,
    },
    VersionCommand {
        device_type: String,
    },
    SuggestHosts {
        query: String,
        available_hosts: Vec<mikomai_core::ui_policy::HostSuggestionEntry>,
        recent_ips: Vec<String>,
        localhost_label: String,
        past_ips_label: String,
    },
    UpdateRecentHosts {
        hosts: Vec<String>,
        current: Vec<String>,
        limit: u32,
    },
    SelectHistoryIndices {
        entries: Vec<mikomai_core::ui_policy::HistoryTurnInput>,
        turn_limit: u32,
    },
    ExtractRecentHosts {
        text: String,
    },
    FactIntentGraph {
        include_invalid: bool,
        limit: u32,
        run_filter_id: Option<String>,
    },
    FactHistory {
        fact_type: String,
        subject_id: String,
        dedup_key: String,
        limit: u32,
    },
    SnapshotHistory {
        device_id: Option<String>,
        source_kind: String,
        raw_command: Option<String>,
        limit: u32,
    },
    ListMibs,
}
pub enum QueryResponse {
    Watches {
        definitions: Vec<mikomai_core::watch::WatchDefinition>,
    },
    OperationPlan {
        record: OperationPlanRecord,
    },
    AgentHistory {
        history: AgentHistory,
    },
    OperationAudit {
        records: Vec<OperationAuditRecord>,
    },
    AgentTasks {
        tasks: Vec<AgentTaskSummary>,
    },
    Dispatch {
        mode: DispatchMode,
    },
    ModelStatus {
        status: crate::model::ModelStatusRecord,
    },
    Settings {
        settings: Option<crate::settings::SettingsRecord>,
    },
    Sessions {
        state: Option<crate::sessions::SessionStateRecord>,
    },
    Connections {
        connections: Vec<crate::connections::ConnectionRecord>,
    },
    ConnectionPolicy {
        policy: crate::connections::ConnectionPolicy,
    },
    Connection {
        connection: crate::connections::ConnectionRecord,
    },
    Task {
        snapshot: crate::api::Snapshot,
    },
    ModelPresets {
        presets: Vec<ModelPresetRecord>,
    },
    DeviceCatalog {
        catalog: DeviceCatalogRecord,
    },
    CanonicalDeviceId {
        value: String,
    },
    PublicIp {
        is_global: bool,
    },
    ConfigCommand {
        command: String,
    },
    VersionCommand {
        command: String,
    },
    HostSuggestions {
        suggestions: Vec<mikomai_core::ui_policy::HostSuggestionEntry>,
    },
    RecentHosts {
        hosts: Vec<String>,
    },
    HistoryIndices {
        indices: Vec<u32>,
    },
    ExtractedHosts {
        hosts: Vec<String>,
    },
    FactIntentGraph {
        graph: mikomai_core::domain::fact_intent::FactIntentGraphSnapshot,
    },
    FactHistory {
        entries: Vec<mikomai_core::domain::fact_intent::FactHistoryEntry>,
    },
    SnapshotHistory {
        entries: Vec<mikomai_core::domain::fact_intent::SnapshotHistoryEntry>,
    },
    Mibs {
        modules: Vec<mikomai_core::mib::MibModuleRecord>,
    },
}
pub(crate) fn evaluate(query: Query) -> Result<QueryResponse, AppError> {
    use crate::native_features as policy;
    use Query as Q;
    use QueryResponse as R;
    let package_error =
        |e: serde_json::Error| AppError::internal(format!("invalid packaged policy data: {e}"));
    Ok(match query {
        Q::LoadWatches => {
            return Err(AppError::internal(
                "watch queries require the service owner",
            ))
        }
        Q::OperationPlan { .. } | Q::AgentHistory { .. } | Q::OperationAudit => {
            return Err(AppError::internal("history query requires its Engine"))
        }
        Q::AgentTasks => return Err(AppError::internal("agent tasks query requires its Engine")),
        Q::Dispatch {
            message,
            device_names,
        } => R::Dispatch {
            mode: mikomai_core::dispatch::select_dispatch_mode_for_devices(&message, &device_names),
        },
        Q::ModelStatus => return Err(AppError::internal("model query requires its Engine")),
        Q::LoadSettings => return Err(AppError::internal("settings query requires its Engine")),
        Q::LoadSessions => return Err(AppError::internal("sessions query requires its Engine")),
        Q::EditSessions { state, edit, now } => {
            if !now.is_finite() {
                return Err(AppError::new(
                    ErrorCode::InvalidInput,
                    false,
                    "invalid timestamp",
                ));
            }
            R::Sessions {
                state: Some(state.edit(edit, now)),
            }
        }
        Q::LoadConnections => {
            return Err(AppError::internal("connections query requires its Engine"))
        }
        Q::ConnectionPolicy { connection, base } => R::ConnectionPolicy {
            policy: connection.policy(&base),
        },
        Q::SelectConnectionType { connection, kind } => R::Connection {
            connection: connection.select_type(kind),
        },
        Q::ApplyCredentialFlags {
            mut connection,
            password_present,
            enable_present,
        } => {
            if let Some(present) = password_present {
                connection.has_password = present;
            }
            if let Some(present) = enable_present {
                connection.has_enable_password = present;
            }
            R::Connection { connection }
        }
        Q::SaveConnectionInList {
            connection,
            mut connections,
        } => {
            if let Some(issue) = connection.issue() {
                return Err(AppError::new(ErrorCode::InvalidInput, false, issue.message));
            }
            if let Some(index) = connections
                .iter()
                .position(|c| crate::connections::same_id(&c.id, &connection.id))
            {
                connections[index] = connection;
            } else {
                connections.push(connection);
            }
            R::Connections { connections }
        }
        Q::RemoveConnectionFromList {
            id,
            mut connections,
        } => {
            connections.retain(|c| !crate::connections::same_id(&c.id, &id));
            R::Connections { connections }
        }
        Q::Task { .. } => return Err(AppError::internal("task query requires its Engine")),
        Q::ModelPresets => R::ModelPresets {
            presets: serde_json::from_str(include_str!("model_presets.json"))
                .map_err(package_error)?,
        },
        Q::DeviceCatalog => R::DeviceCatalog {
            catalog: serde_json::from_str(include_str!("device_catalog.json"))
                .map_err(package_error)?,
        },
        Q::CanonicalDeviceId { value } => R::CanonicalDeviceId {
            value: policy::canonical_device_id(&value),
        },
        Q::PublicIp { value } => R::PublicIp {
            is_global: policy::public_ip(&value),
        },
        Q::ConfigCommand { device_type } => R::ConfigCommand {
            command: crate::native_execution::show_config(
                &serde_json::json!({"deviceType":policy::canonical_device_id(&device_type)}),
            )
            .into(),
        },
        Q::VersionCommand { device_type } => R::VersionCommand {
            command: if policy::canonical_device_id(&device_type)
                .to_ascii_lowercase()
                .contains("yamaha")
            {
                "show environment".into()
            } else {
                "show version".into()
            },
        },
        Q::SuggestHosts {
            query,
            available_hosts,
            recent_ips,
            localhost_label,
            past_ips_label,
        } => R::HostSuggestions {
            suggestions: mikomai_core::ui_policy::suggest_hosts(
                &query,
                &available_hosts,
                &recent_ips,
                &localhost_label,
                &past_ips_label,
            ),
        },
        Q::UpdateRecentHosts {
            hosts,
            current,
            limit,
        } => R::RecentHosts {
            hosts: mikomai_core::ui_policy::update_recent_hosts(&hosts, &current, limit as usize),
        },
        Q::SelectHistoryIndices {
            entries,
            turn_limit,
        } => R::HistoryIndices {
            indices: mikomai_core::ui_policy::select_history_turn_indices(
                &entries,
                turn_limit as usize,
            ),
        },
        Q::ExtractRecentHosts { text } => R::ExtractedHosts {
            hosts: mikomai_core::ui_policy::extract_recent_host_candidates(&text),
        },
        Q::FactIntentGraph { .. } => {
            return Err(AppError::internal(
                "fact/intent graph query requires its Engine",
            ))
        }
        Q::FactHistory { .. } => {
            return Err(AppError::internal("fact history query requires its Engine"))
        }
        Q::SnapshotHistory { .. } => {
            return Err(AppError::internal(
                "snapshot history query requires its Engine",
            ))
        }
        Q::ListMibs => return Err(AppError::internal("MIB list query requires its Engine")),
    })
}
pub use mikomai_core::ui_policy::{HistoryTurnInput, HostSuggestionEntry};
