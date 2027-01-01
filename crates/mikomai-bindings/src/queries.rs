// Typed query inputs, responses, audit records, and history payloads.
#[derive(uniffi::Record)]
pub struct ModelPresetRecord {
    pub id: String,
    pub name: String,
    pub repo: String,
    pub filename: String,
    pub mmproj_filename: Option<String>,
    pub mtp_filename: Option<String>,
}
impl From<mikomai_app::queries::ModelPresetRecord> for ModelPresetRecord {
    fn from(v: mikomai_app::queries::ModelPresetRecord) -> Self {
        Self {
            id: v.id,
            name: v.name,
            repo: v.repo,
            filename: v.filename,
            mmproj_filename: v.mmproj_filename,
            mtp_filename: v.mtp_filename,
        }
    }
}
impl From<ModelPresetRecord> for mikomai_app::queries::ModelPresetRecord {
    fn from(v: ModelPresetRecord) -> Self {
        Self {
            id: v.id,
            name: v.name,
            repo: v.repo,
            filename: v.filename,
            mmproj_filename: v.mmproj_filename,
            mtp_filename: v.mtp_filename,
        }
    }
}
#[derive(uniffi::Record)]
pub struct DeviceCatalogRecord {
    pub device_types: Vec<String>,
    pub aliases: HashMap<String, String>,
}
impl From<mikomai_app::queries::DeviceCatalogRecord> for DeviceCatalogRecord {
    fn from(v: mikomai_app::queries::DeviceCatalogRecord) -> Self {
        Self {
            device_types: v.device_types,
            aliases: v.aliases,
        }
    }
}
impl From<DeviceCatalogRecord> for mikomai_app::queries::DeviceCatalogRecord {
    fn from(v: DeviceCatalogRecord) -> Self {
        Self {
            device_types: v.device_types,
            aliases: v.aliases,
        }
    }
}
#[derive(uniffi::Record)]
pub struct PingSpec {
    pub host: String,
    pub size: Option<i64>,
    pub count: Option<i64>,
    pub df: Option<bool>,
}
impl From<mikomai_app::queries::PingSpec> for PingSpec {
    fn from(v: mikomai_app::queries::PingSpec) -> Self {
        Self {
            host: v.host,
            size: v.size,
            count: v.count,
            df: v.df,
        }
    }
}
impl From<PingSpec> for mikomai_app::queries::PingSpec {
    fn from(v: PingSpec) -> Self {
        Self {
            host: v.host,
            size: v.size,
            count: v.count,
            df: v.df,
        }
    }
}
#[derive(uniffi::Record)]
pub struct DeviceAddressRecord {
    pub id: String,
    pub source_id: Option<String>,
    pub name: String,
    pub host: String,
}
impl From<mikomai_app::queries::DeviceAddressRecord> for DeviceAddressRecord {
    fn from(v: mikomai_app::queries::DeviceAddressRecord) -> Self {
        Self {
            id: v.id,
            source_id: v.source_id,
            name: v.name,
            host: v.host,
        }
    }
}
impl From<DeviceAddressRecord> for mikomai_app::queries::DeviceAddressRecord {
    fn from(v: DeviceAddressRecord) -> Self {
        Self {
            id: v.id,
            source_id: v.source_id,
            name: v.name,
            host: v.host,
        }
    }
}
#[derive(uniffi::Record)]
pub struct DeviceOutputError {
    pub kind: DeviceOutputErrorKind,
    pub detail: String,
}
impl From<mikomai_app::queries::DeviceOutputError> for DeviceOutputError {
    fn from(v: mikomai_app::queries::DeviceOutputError) -> Self {
        Self {
            kind: v.kind.into(),
            detail: v.detail,
        }
    }
}
impl From<DeviceOutputError> for mikomai_app::queries::DeviceOutputError {
    fn from(v: DeviceOutputError) -> Self {
        Self {
            kind: v.kind.into(),
            detail: v.detail,
        }
    }
}
#[derive(uniffi::Enum)]
pub enum DeviceOutputErrorKind {
    InvalidInput,
    IncompleteCommand,
    AmbiguousCommand,
    SyntaxError,
    NetmikoError,
    DeviceError,
}
impl From<mikomai_app::queries::DeviceOutputErrorKind> for DeviceOutputErrorKind {
    fn from(v: mikomai_app::queries::DeviceOutputErrorKind) -> Self {
        use mikomai_app::queries::DeviceOutputErrorKind as V;
        match v {
            V::InvalidInput => Self::InvalidInput,
            V::IncompleteCommand => Self::IncompleteCommand,
            V::AmbiguousCommand => Self::AmbiguousCommand,
            V::SyntaxError => Self::SyntaxError,
            V::NetmikoError => Self::NetmikoError,
            V::DeviceError => Self::DeviceError,
        }
    }
}
impl From<DeviceOutputErrorKind> for mikomai_app::queries::DeviceOutputErrorKind {
    fn from(v: DeviceOutputErrorKind) -> Self {
        use DeviceOutputErrorKind as V;
        match v {
            V::InvalidInput => Self::InvalidInput,
            V::IncompleteCommand => Self::IncompleteCommand,
            V::AmbiguousCommand => Self::AmbiguousCommand,
            V::SyntaxError => Self::SyntaxError,
            V::NetmikoError => Self::NetmikoError,
            V::DeviceError => Self::DeviceError,
        }
    }
}
#[derive(uniffi::Enum)]
pub enum HostResolution {
    Resolved { host: String },
    Ambiguous,
    MissingAddress,
    InvalidAddress,
}
impl From<mikomai_app::queries::HostResolution> for HostResolution {
    fn from(v: mikomai_app::queries::HostResolution) -> Self {
        use mikomai_app::queries::HostResolution as V;
        match v {
            V::Resolved { host } => Self::Resolved { host },
            V::Ambiguous => Self::Ambiguous,
            V::MissingAddress => Self::MissingAddress,
            V::InvalidAddress => Self::InvalidAddress,
        }
    }
}
impl From<HostResolution> for mikomai_app::queries::HostResolution {
    fn from(v: HostResolution) -> Self {
        use HostResolution as V;
        match v {
            V::Resolved { host } => Self::Resolved { host },
            V::Ambiguous => Self::Ambiguous,
            V::MissingAddress => Self::MissingAddress,
            V::InvalidAddress => Self::InvalidAddress,
        }
    }
}
#[derive(uniffi::Enum)]
pub enum RouteScope {
    Default,
    Destination,
    Table,
}
impl From<RouteScope> for mikomai_app::queries::RouteScope {
    fn from(v: RouteScope) -> Self {
        match v {
            RouteScope::Default => Self::Default,
            RouteScope::Destination => Self::Destination,
            RouteScope::Table => Self::Table,
        }
    }
}
#[derive(uniffi::Enum)]
pub enum HostNetworkRequest {
    Neighbors,
    Routes {
        scope: RouteScope,
        destination: Option<String>,
    },
}
impl From<HostNetworkRequest> for mikomai_app::queries::HostNetworkRequest {
    fn from(v: HostNetworkRequest) -> Self {
        match v {
            HostNetworkRequest::Neighbors => Self::Neighbors,
            HostNetworkRequest::Routes { scope, destination } => Self::Routes {
                scope: scope.into(),
                destination,
            },
        }
    }
}
#[derive(uniffi::Record)]
pub struct HostNetworkObservation {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
    pub command: String,
    pub succeeded: bool,
}
impl From<mikomai_app::queries::HostNetworkObservation> for HostNetworkObservation {
    fn from(v: mikomai_app::queries::HostNetworkObservation) -> Self {
        Self {
            stdout: v.stdout,
            stderr: v.stderr,
            exit_code: v.exit_code,
            command: v.command,
            succeeded: v.succeeded,
        }
    }
}
#[derive(uniffi::Enum)]
pub enum AgentHistoryPayload {
    Started {
        goal: Option<String>,
    },
    GoalSet {
        goal: Option<String>,
    },
    Decision {
        action_type: Option<String>,
        objective: Option<String>,
        reasons: Vec<String>,
        parameters: Option<StructuredValue>,
    },
    Action {
        tool: Option<String>,
        target: Option<String>,
        parameters: Option<StructuredValue>,
    },
    Result {
        tool: Option<String>,
        success: Option<bool>,
        error: Option<String>,
        output: Option<String>,
        data: StructuredValue,
    },
    Observation {
        output: Option<String>,
        data: StructuredValue,
    },
    State {
        status: AgentTaskStatus,
        status_label: Option<String>,
        progress: Option<AgentProgress>,
        data: StructuredValue,
    },
    Approval {
        message: Option<String>,
    },
    Finished {
        answer: Option<String>,
        error: Option<String>,
    },
    Other {
        name: String,
        detail: Option<String>,
        data: StructuredValue,
    },
}
impl From<mikomai_app::queries::AgentHistoryPayload> for AgentHistoryPayload {
    fn from(v: mikomai_app::queries::AgentHistoryPayload) -> Self {
        use mikomai_app::queries::AgentHistoryPayload as V;
        match v {
            V::Started { goal } => Self::Started { goal },
            V::GoalSet { goal } => Self::GoalSet { goal },
            V::Decision {
                action_type,
                objective,
                reasons,
                parameters,
            } => Self::Decision {
                action_type,
                objective,
                reasons,
                parameters: parameters.map(Into::into),
            },
            V::Action {
                tool,
                target,
                parameters,
            } => Self::Action {
                tool,
                target,
                parameters: parameters.map(Into::into),
            },
            V::Result {
                tool,
                success,
                error,
                output,
                data,
            } => Self::Result {
                tool,
                success,
                error,
                output,
                data: data.into(),
            },
            V::Observation { output, data } => Self::Observation {
                output,
                data: data.into(),
            },
            V::State {
                status,
                status_label,
                progress,
                data,
            } => Self::State {
                status: status.into(),
                status_label,
                progress: progress.map(Into::into),
                data: data.into(),
            },
            V::Approval { message } => Self::Approval { message },
            V::Finished { answer, error } => Self::Finished {
                answer,
                error,
            },
            V::Other { name, detail, data } => Self::Other {
                name,
                detail,
                data: data.into(),
            },
        }
    }
}
#[derive(uniffi::Record)]
pub struct AgentHistoryEvent {
    pub timestamp: Option<String>,
    pub payload: AgentHistoryPayload,
}
impl From<mikomai_app::queries::AgentHistoryEvent> for AgentHistoryEvent {
    fn from(v: mikomai_app::queries::AgentHistoryEvent) -> Self {
        Self {
            timestamp: v.timestamp,
            payload: v.payload.into(),
        }
    }
}
#[derive(uniffi::Record)]
pub struct AgentHistory {
    pub summary: AgentTaskSummary,
    pub initial_prompt: String,
    pub events: Vec<AgentHistoryEvent>,
    pub deterministic_steps: Vec<TaskStep>,
    pub can_register_task: bool,
}
impl From<mikomai_app::queries::AgentHistory> for AgentHistory {
    fn from(v: mikomai_app::queries::AgentHistory) -> Self {
        Self {
            summary: v.summary.into(),
            initial_prompt: v.initial_prompt,
            events: v.events.into_iter().map(Into::into).collect(),
            deterministic_steps: v.deterministic_steps.into_iter().map(Into::into).collect(),
            can_register_task: v.can_register_task,
        }
    }
}
impl From<mikomai_app::queries::AgentTaskStatus> for AgentTaskStatus {
    fn from(v: mikomai_app::queries::AgentTaskStatus) -> Self {
        use mikomai_app::queries::AgentTaskStatus as S;
        match v {
            S::Pending => Self::Pending,
            S::Running => Self::Running,
            S::AwaitingApproval => Self::AwaitingApproval,
            S::AwaitingInput => Self::AwaitingInput,
            S::Completed => Self::Completed,
            S::Failed => Self::Failed,
            S::Unknown => Self::Unknown,
        }
    }
}
#[derive(uniffi::Enum)]
pub enum OperationClass {
    ReadOnly,
    Change,
}
#[derive(uniffi::Enum, Clone)]
pub enum OperationStatus {
    Unknown,
    Pending,
    Approved,
    Executing,
    Executed,
    Failed,
    Rejected,
}
impl From<mikomai_app::queries::OperationStatus> for OperationStatus {
    fn from(value: mikomai_app::queries::OperationStatus) -> Self {
        use mikomai_app::queries::OperationStatus as S;
        match value {
            S::Unknown => Self::Unknown,
            S::Pending => Self::Pending,
            S::Approved => Self::Approved,
            S::Executing => Self::Executing,
            S::Executed => Self::Executed,
            S::Failed => Self::Failed,
            S::Rejected => Self::Rejected,
        }
    }
}
#[derive(uniffi::Record)]
pub struct OperationPlanRecord {
    pub id: String,
    pub plan_hash: String,
    pub tool_id: String,
    pub target: Option<String>,
    pub rationale: String,
    pub status: OperationStatus,
    pub operation_class: OperationClass,
    pub args: StructuredValue,
}
impl From<mikomai_app::queries::OperationPlanRecord> for OperationPlanRecord {
    fn from(v: mikomai_app::queries::OperationPlanRecord) -> Self {
        Self {
            id: v.id,
            plan_hash: v.plan_hash,
            tool_id: v.tool_id,
            target: v.target,
            rationale: v.rationale,
            status: v.status.into(),
            operation_class: match v.operation_class {
                mikomai_app::queries::OperationClass::ReadOnly => OperationClass::ReadOnly,
                mikomai_app::queries::OperationClass::Change => OperationClass::Change,
            },
            args: v.args.into(),
        }
    }
}
#[derive(uniffi::Record)]
pub struct OperationAuditRecord {
    pub id: String,
    pub timestamp: String,
    pub tool_id: String,
    pub target: Option<String>,
    pub operation_class: OperationClass,
    pub outcome: String,
    pub details: StructuredValue,
    pub integrity_hash: String,
}
impl From<mikomai_app::queries::OperationAuditRecord> for OperationAuditRecord {
    fn from(v: mikomai_app::queries::OperationAuditRecord) -> Self {
        Self {
            id: v.id,
            timestamp: v.timestamp,
            tool_id: v.tool_id,
            target: v.target,
            operation_class: match v.operation_class {
                mikomai_app::queries::OperationClass::ReadOnly => OperationClass::ReadOnly,
                mikomai_app::queries::OperationClass::Change => OperationClass::Change,
            },
            outcome: v.outcome,
            details: v.details.into(),
            integrity_hash: v.integrity_hash,
        }
    }
}
#[derive(uniffi::Enum)]
pub enum AgentTaskStatus {
    Pending,
    Running,
    AwaitingApproval,
    AwaitingInput,
    Completed,
    Failed,
    Unknown,
}
#[derive(uniffi::Record)]
pub struct AgentTaskSummary {
    pub task_id: String,
    pub started_at: String,
    pub goal: String,
    pub last_event_at: String,
    pub event_count: u64,
    pub status: AgentTaskStatus,
    pub registered_watch_id: Option<String>,
    pub registered_watch_name: Option<String>,
}
impl From<mikomai_app::queries::AgentTaskSummary> for AgentTaskSummary {
    fn from(v: mikomai_app::queries::AgentTaskSummary) -> Self {
        use mikomai_app::queries::AgentTaskStatus as S;
        Self {
            task_id: v.task_id,
            started_at: v.started_at,
            goal: v.goal,
            last_event_at: v.last_event_at,
            event_count: v.event_count,
            status: match v.status {
                S::Pending => AgentTaskStatus::Pending,
                S::Running => AgentTaskStatus::Running,
                S::AwaitingApproval => AgentTaskStatus::AwaitingApproval,
                S::AwaitingInput => AgentTaskStatus::AwaitingInput,
                S::Completed => AgentTaskStatus::Completed,
                S::Failed => AgentTaskStatus::Failed,
                S::Unknown => AgentTaskStatus::Unknown,
            },
            registered_watch_id: v.registered_watch_id,
            registered_watch_name: v.registered_watch_name,
        }
    }
}
#[derive(uniffi::Enum)]
pub enum DispatchMode {
    Worker,
    FastRouter,
    Agent,
}
#[derive(uniffi::Enum)]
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
    HostNetwork {
        request: HostNetworkRequest,
    },
    LoadSettings,
    LoadSessions,
    EditSessions {
        state: SessionStateRecord,
        edit: SessionEdit,
        now: f64,
    },
    LoadConnections,
    ConnectionPolicy {
        connection: ConnectionRecord,
        base: String,
    },
    SelectConnectionType {
        connection: ConnectionRecord,
        kind: String,
    },
    ApplyCredentialFlags {
        connection: ConnectionRecord,
        password_present: Option<bool>,
        enable_present: Option<bool>,
    },
    SaveConnectionInList {
        connection: ConnectionRecord,
        connections: Vec<ConnectionRecord>,
    },
    RemoveConnectionFromList {
        id: String,
        connections: Vec<ConnectionRecord>,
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
    CpuCommand {
        device_type: String,
    },
    CpuUsage {
        output: String,
    },
    ArpCommand {
        device_type: String,
    },
    ConfigCommand {
        device_type: String,
    },
    InterfaceCommand {
        device_type: String,
        interface: Option<String>,
    },
    PingParse {
        input: String,
    },
    PingArguments {
        command: PingSpec,
    },
    NetworkError {
        output: String,
    },
    DiagnosticHost {
        host: String,
        connections: Vec<DeviceAddressRecord>,
    },
    DryRun {
        process_succeeded: bool,
        output: String,
    },
    SuggestHosts {
        query: String,
        available_hosts: Vec<HostSuggestionEntry>,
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
        entries: Vec<HistoryTurnInput>,
        turn_limit: u32,
    },
    ExtractRecentHosts {
        text: String,
    },
    FactIntentGraph {
        include_invalid: bool,
        limit: u32,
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
}
impl From<Query> for mikomai_app::queries::Query {
    fn from(v: Query) -> Self {
        use Query as V;
        match v {
            V::LoadWatches => Self::LoadWatches,
            V::OperationPlan { plan_id } => Self::OperationPlan { plan_id },
            V::AgentHistory { task_id } => Self::AgentHistory { task_id },
            V::OperationAudit => Self::OperationAudit,
            V::AgentTasks => Self::AgentTasks,
            V::Dispatch {
                message,
                device_names,
            } => Self::Dispatch {
                message,
                device_names,
            },
            V::ModelStatus => Self::ModelStatus,
            V::HostNetwork { request } => Self::HostNetwork {
                request: request.into(),
            },
            V::LoadSettings => Self::LoadSettings,
            V::LoadSessions => Self::LoadSessions,
            V::EditSessions { state, edit, now } => Self::EditSessions {
                state: state.into(),
                edit: edit.into(),
                now,
            },
            V::LoadConnections => Self::LoadConnections,
            V::ConnectionPolicy { connection, base } => Self::ConnectionPolicy {
                connection: connection.into(),
                base,
            },
            V::SelectConnectionType { connection, kind } => Self::SelectConnectionType {
                connection: connection.into(),
                kind,
            },
            V::ApplyCredentialFlags {
                connection,
                password_present,
                enable_present,
            } => Self::ApplyCredentialFlags {
                connection: connection.into(),
                password_present,
                enable_present,
            },
            V::SaveConnectionInList {
                connection,
                connections,
            } => Self::SaveConnectionInList {
                connection: connection.into(),
                connections: connections.into_iter().map(Into::into).collect(),
            },
            V::RemoveConnectionFromList { id, connections } => Self::RemoveConnectionFromList {
                id,
                connections: connections.into_iter().map(Into::into).collect(),
            },
            V::Task { task_id } => Self::Task { task_id },
            V::ModelPresets => Self::ModelPresets,
            V::DeviceCatalog => Self::DeviceCatalog,
            V::CanonicalDeviceId { value } => Self::CanonicalDeviceId { value },
            V::PublicIp { value } => Self::PublicIp { value },
            V::CpuCommand { device_type } => Self::CpuCommand {
                device_type,
            },
            V::CpuUsage { output } => Self::CpuUsage { output },
            V::ArpCommand { device_type } => Self::ArpCommand {
                device_type,
            },
            V::ConfigCommand { device_type } => Self::ConfigCommand {
                device_type,
            },
            V::InterfaceCommand {
                device_type,
                interface,
            } => Self::InterfaceCommand {
                device_type,
                interface,
            },
            V::PingParse { input } => Self::PingParse { input },
            V::PingArguments { command } => Self::PingArguments {
                command: command.into(),
            },
            V::NetworkError { output } => Self::NetworkError { output },
            V::DiagnosticHost { host, connections } => Self::DiagnosticHost {
                host,
                connections: connections.into_iter().map(Into::into).collect(),
            },
            V::DryRun {
                process_succeeded,
                output,
            } => Self::DryRun {
                process_succeeded,
                output,
            },
            V::SuggestHosts {
                query,
                available_hosts,
                recent_ips,
                localhost_label,
                past_ips_label,
            } => Self::SuggestHosts {
                query,
                available_hosts: available_hosts.into_iter().map(Into::into).collect(),
                recent_ips,
                localhost_label,
                past_ips_label,
            },
            V::UpdateRecentHosts {
                hosts,
                current,
                limit,
            } => Self::UpdateRecentHosts {
                hosts,
                current,
                limit,
            },
            V::SelectHistoryIndices {
                entries,
                turn_limit,
            } => Self::SelectHistoryIndices {
                entries: entries.into_iter().map(Into::into).collect(),
                turn_limit,
            },
            V::ExtractRecentHosts { text } => Self::ExtractRecentHosts { text },
            V::FactIntentGraph {
                include_invalid,
                limit,
            } => Self::FactIntentGraph {
                include_invalid,
                limit,
            },
            V::FactHistory {
                fact_type,
                subject_id,
                dedup_key,
                limit,
            } => Self::FactHistory {
                fact_type,
                subject_id,
                dedup_key,
                limit,
            },
            V::SnapshotHistory {
                device_id,
                source_kind,
                raw_command,
                limit,
            } => Self::SnapshotHistory {
                device_id,
                source_kind,
                raw_command,
                limit,
            },
        }
    }
}
#[derive(uniffi::Record)]
pub struct HostSuggestionEntry {
    pub hostname: String,
    pub ip: String,
}
#[derive(uniffi::Record)]
pub struct HistoryTurnInput {
    pub is_user: bool,
    pub non_empty: bool,
}
impl From<HistoryTurnInput> for mikomai_app::queries::HistoryTurnInput {
    fn from(v: HistoryTurnInput) -> Self {
        Self {
            is_user: v.is_user,
            non_empty: v.non_empty,
        }
    }
}
impl From<mikomai_app::queries::HostSuggestionEntry> for HostSuggestionEntry {
    fn from(v: mikomai_app::queries::HostSuggestionEntry) -> Self {
        Self {
            hostname: v.hostname,
            ip: v.ip,
        }
    }
}
impl From<HostSuggestionEntry> for mikomai_app::queries::HostSuggestionEntry {
    fn from(v: HostSuggestionEntry) -> Self {
        Self {
            hostname: v.hostname,
            ip: v.ip,
        }
    }
}
#[derive(uniffi::Record)]
pub struct FactGraphRunRecord {
    pub run_id: String,
    pub session_id: String,
    pub user_prompt: String,
    pub status: String,
    pub step_count: i64,
    pub created_at: String,
    pub updated_at: String,
}
impl From<mikomai_core::domain::fact_intent::RunRecord> for FactGraphRunRecord {
    fn from(v: mikomai_core::domain::fact_intent::RunRecord) -> Self {
        use mikomai_core::domain::fact_intent::RunStatusKind as S;
        let status = match v.status {
            S::Running => "running",
            S::WaitingChoice => "waiting_choice",
            S::WaitingApproval => "waiting_approval",
            S::Completed => "completed",
            S::Failed => "failed",
            S::Cancelled => "cancelled",
        };
        Self {
            run_id: v.run_id,
            session_id: v.session_id,
            user_prompt: v.user_prompt,
            status: status.into(),
            step_count: v.step_count,
            created_at: v.created_at,
            updated_at: v.updated_at,
        }
    }
}
#[derive(uniffi::Record)]
pub struct FactGraphIntentRecord {
    pub intent_id: String,
    pub run_id: String,
    pub lane: String,
    pub tool_kind: String,
    pub device_id: Option<String>,
    pub params_json: String,
    pub status: String,
    pub result_fact_ids: Vec<String>,
    pub error_summary: Option<String>,
    pub created_at: String,
    pub finished_at: Option<String>,
}
impl From<mikomai_core::domain::fact_intent::IntentRecord> for FactGraphIntentRecord {
    fn from(v: mikomai_core::domain::fact_intent::IntentRecord) -> Self {
        use mikomai_core::domain::fact_intent::IntentStatusKind as S;
        use mikomai_core::domain::planner_action::IntentLaneSpec as L;
        let lane = match v.lane {
            L::LocalDb => "local_db",
            L::StatelessIo => "stateless_io",
            L::SessionIo => "session_io",
            L::WriteGate => "write_gate",
        };
        let status = match v.status {
            S::Queued => "queued",
            S::Running => "running",
            S::Succeeded => "succeeded",
            S::Failed => "failed",
            S::BlockedApproval => "blocked_approval",
            S::Cancelled => "cancelled",
        };
        Self {
            intent_id: v.intent_id,
            run_id: v.run_id,
            lane: lane.into(),
            tool_kind: v.tool_kind,
            device_id: v.device_id,
            params_json: v.params_json,
            status: status.into(),
            result_fact_ids: v.result_fact_ids,
            error_summary: v.error_summary,
            created_at: v.created_at,
            finished_at: v.finished_at,
        }
    }
}
#[derive(uniffi::Record)]
pub struct FactGraphSnapshotRecord {
    pub snapshot_id: String,
    pub device_id: Option<String>,
    pub source_kind: String,
    pub status: String,
    pub content_hash: String,
    pub payload_json: String,
    pub raw_command: Option<String>,
    pub observed_at: String,
    pub ttl_sec: i64,
    pub valid: bool,
}
impl From<mikomai_core::domain::fact_intent::CanonicalSnapshotRecord> for FactGraphSnapshotRecord {
    fn from(v: mikomai_core::domain::fact_intent::CanonicalSnapshotRecord) -> Self {
        use mikomai_core::domain::fact_intent::SnapshotStatusKind as S;
        let status = match v.status {
            S::ObservedData => "observed_data",
            S::ObservedEmpty => "observed_empty",
            S::Error => "error",
        };
        Self {
            snapshot_id: v.snapshot_id,
            device_id: v.device_id,
            source_kind: v.source_kind,
            status: status.into(),
            content_hash: v.content_hash,
            payload_json: v.payload_json,
            raw_command: v.raw_command,
            observed_at: v.observed_at,
            ttl_sec: v.ttl_sec,
            valid: v.valid,
        }
    }
}
#[derive(uniffi::Record)]
pub struct FactGraphFactRecord {
    pub fact_id: String,
    pub tier: u8,
    pub provenance: String,
    pub fact_type: String,
    pub subject_id: String,
    pub dedup_key: String,
    pub title: String,
    pub body_json: String,
    pub anomaly_flags: Vec<String>,
    pub seen_count: i64,
    pub first_seen_at: String,
    pub last_seen_at: String,
    pub valid: bool,
    pub stale: bool,
}
impl From<mikomai_core::domain::fact_intent::FactRecord> for FactGraphFactRecord {
    fn from(v: mikomai_core::domain::fact_intent::FactRecord) -> Self {
        use mikomai_core::domain::fact_intent::{FactProvenanceKind as P, FactTierKind as T};
        let tier = match v.tier {
            T::L1 => 1u8,
            T::L2 => 2u8,
        };
        let provenance = match v.provenance {
            P::Deterministic => "deterministic",
            P::UserInput => "user_input",
        };
        Self {
            fact_id: v.fact_id,
            tier,
            provenance: provenance.into(),
            fact_type: v.fact_type,
            subject_id: v.subject_id,
            dedup_key: v.dedup_key,
            title: v.title,
            body_json: v.body_json,
            anomaly_flags: v.anomaly_flags,
            seen_count: v.seen_count,
            first_seen_at: v.first_seen_at,
            last_seen_at: v.last_seen_at,
            valid: v.valid,
            stale: v.stale,
        }
    }
}
#[derive(uniffi::Record)]
pub struct FactGraphFactRefRecord {
    pub parent_fact_id: String,
    pub ref_kind: String,
    pub ref_id: String,
    pub ref_hash: String,
}
impl From<mikomai_core::domain::fact_intent::FactRefRecord> for FactGraphFactRefRecord {
    fn from(v: mikomai_core::domain::fact_intent::FactRefRecord) -> Self {
        use mikomai_core::domain::fact_intent::FactRefKindSpec as K;
        let ref_kind = match v.ref_kind {
            K::Canonical => "canonical",
            K::Fact => "fact",
        };
        Self {
            parent_fact_id: v.parent_fact_id,
            ref_kind: ref_kind.into(),
            ref_id: v.ref_id,
            ref_hash: v.ref_hash,
        }
    }
}
#[derive(uniffi::Record)]
pub struct FactGraphEpisodicCardRecord {
    pub card_id: String,
    pub run_id: String,
    pub subject_entities: Vec<String>,
    pub title: String,
    pub summary: String,
    pub created_at: String,
}
impl From<mikomai_core::domain::fact_intent::EpisodicCardRecord> for FactGraphEpisodicCardRecord {
    fn from(v: mikomai_core::domain::fact_intent::EpisodicCardRecord) -> Self {
        Self {
            card_id: v.card_id,
            run_id: v.run_id,
            subject_entities: v.subject_entities,
            title: v.title,
            summary: v.summary,
            created_at: v.created_at,
        }
    }
}
#[derive(uniffi::Record)]
pub struct FactGraphSupersedesRecord {
    pub new_fact_id: String,
    pub old_fact_id: String,
    pub created_at: String,
}
impl From<mikomai_core::domain::fact_intent::FactSupersedesRecord> for FactGraphSupersedesRecord {
    fn from(v: mikomai_core::domain::fact_intent::FactSupersedesRecord) -> Self {
        Self {
            new_fact_id: v.new_fact_id,
            old_fact_id: v.old_fact_id,
            created_at: v.created_at,
        }
    }
}
#[derive(uniffi::Record)]
pub struct FactIntentGraphSnapshot {
    pub runs: Vec<FactGraphRunRecord>,
    pub intents: Vec<FactGraphIntentRecord>,
    pub snapshots: Vec<FactGraphSnapshotRecord>,
    pub facts: Vec<FactGraphFactRecord>,
    pub fact_refs: Vec<FactGraphFactRefRecord>,
    pub supersedes_edges: Vec<FactGraphSupersedesRecord>,
    pub episodic_cards: Vec<FactGraphEpisodicCardRecord>,
}
impl From<mikomai_core::domain::fact_intent::FactIntentGraphSnapshot> for FactIntentGraphSnapshot {
    fn from(v: mikomai_core::domain::fact_intent::FactIntentGraphSnapshot) -> Self {
        Self {
            runs: v.runs.into_iter().map(Into::into).collect(),
            intents: v.intents.into_iter().map(Into::into).collect(),
            snapshots: v.snapshots.into_iter().map(Into::into).collect(),
            facts: v.facts.into_iter().map(Into::into).collect(),
            fact_refs: v.fact_refs.into_iter().map(Into::into).collect(),
            supersedes_edges: v.supersedes_edges.into_iter().map(Into::into).collect(),
            episodic_cards: v.episodic_cards.into_iter().map(Into::into).collect(),
        }
    }
}
#[derive(uniffi::Record)]
pub struct FieldDiffEntryRecord {
    pub path: String,
    pub kind: String,
    pub before: Option<String>,
    pub after: Option<String>,
}
impl From<mikomai_core::domain::fact_intent::FieldDiffEntry> for FieldDiffEntryRecord {
    fn from(v: mikomai_core::domain::fact_intent::FieldDiffEntry) -> Self {
        let kind = match v.kind {
            mikomai_core::domain::fact_intent::FieldDiffKind::Added => "added",
            mikomai_core::domain::fact_intent::FieldDiffKind::Removed => "removed",
            mikomai_core::domain::fact_intent::FieldDiffKind::Changed => "changed",
        };
        Self {
            path: v.path,
            kind: kind.to_owned(),
            before: v.before,
            after: v.after,
        }
    }
}
#[derive(uniffi::Record)]
pub struct FactHistoryDiffRecord {
    pub fact_type: String,
    pub subject_id: String,
    pub dedup_key: String,
    pub previous_fact_id: String,
    pub current_fact_id: String,
    pub previous_observed_at: String,
    pub current_observed_at: String,
    pub title_changed: bool,
    pub previous_title: String,
    pub current_title: String,
    pub added_flags: Vec<String>,
    pub removed_flags: Vec<String>,
    pub field_diffs: Vec<FieldDiffEntryRecord>,
    pub line_diff: Option<String>,
    pub summary: String,
}
impl From<mikomai_core::domain::fact_intent::FactHistoryDiff> for FactHistoryDiffRecord {
    fn from(v: mikomai_core::domain::fact_intent::FactHistoryDiff) -> Self {
        Self {
            fact_type: v.fact_type,
            subject_id: v.subject_id,
            dedup_key: v.dedup_key,
            previous_fact_id: v.previous_fact_id,
            current_fact_id: v.current_fact_id,
            previous_observed_at: v.previous_observed_at,
            current_observed_at: v.current_observed_at,
            title_changed: v.title_changed,
            previous_title: v.previous_title,
            current_title: v.current_title,
            added_flags: v.added_flags,
            removed_flags: v.removed_flags,
            field_diffs: v.field_diffs.into_iter().map(Into::into).collect(),
            line_diff: v.line_diff,
            summary: v.summary,
        }
    }
}
#[derive(uniffi::Record)]
pub struct FactHistoryEntryRecord {
    pub fact: FactGraphFactRecord,
    pub diff_from_previous: Option<FactHistoryDiffRecord>,
}
impl From<mikomai_core::domain::fact_intent::FactHistoryEntry> for FactHistoryEntryRecord {
    fn from(v: mikomai_core::domain::fact_intent::FactHistoryEntry) -> Self {
        Self {
            fact: v.fact.into(),
            diff_from_previous: v.diff_from_previous.map(Into::into),
        }
    }
}
#[derive(uniffi::Record)]
pub struct SnapshotHistoryDiffRecord {
    pub device_id: Option<String>,
    pub source_kind: String,
    pub raw_command: Option<String>,
    pub previous_snapshot_id: String,
    pub current_snapshot_id: String,
    pub previous_observed_at: String,
    pub current_observed_at: String,
    pub content_changed: bool,
    pub field_diffs: Vec<FieldDiffEntryRecord>,
    pub line_diff: Option<String>,
    pub summary: String,
}
impl From<mikomai_core::domain::fact_intent::SnapshotHistoryDiff> for SnapshotHistoryDiffRecord {
    fn from(v: mikomai_core::domain::fact_intent::SnapshotHistoryDiff) -> Self {
        Self {
            device_id: v.device_id,
            source_kind: v.source_kind,
            raw_command: v.raw_command,
            previous_snapshot_id: v.previous_snapshot_id,
            current_snapshot_id: v.current_snapshot_id,
            previous_observed_at: v.previous_observed_at,
            current_observed_at: v.current_observed_at,
            content_changed: v.content_changed,
            field_diffs: v.field_diffs.into_iter().map(Into::into).collect(),
            line_diff: v.line_diff,
            summary: v.summary,
        }
    }
}
#[derive(uniffi::Record)]
pub struct SnapshotHistoryEntryRecord {
    pub snapshot: FactGraphSnapshotRecord,
    pub diff_from_previous: Option<SnapshotHistoryDiffRecord>,
}
impl From<mikomai_core::domain::fact_intent::SnapshotHistoryEntry> for SnapshotHistoryEntryRecord {
    fn from(v: mikomai_core::domain::fact_intent::SnapshotHistoryEntry) -> Self {
        Self {
            snapshot: v.snapshot.into(),
            diff_from_previous: v.diff_from_previous.map(Into::into),
        }
    }
}
#[derive(uniffi::Enum)]
pub enum QueryResponse {
    Watches { definitions: Vec<WatchDefinition> },
    OperationPlan { record: OperationPlanRecord },
    AgentHistory { history: AgentHistory },
    OperationAudit { records: Vec<OperationAuditRecord> },
    AgentTasks { tasks: Vec<AgentTaskSummary> },
    Dispatch { mode: DispatchMode },
    ModelStatus { status: ModelStatusRecord },
    HostNetwork { observation: HostNetworkObservation },
    Settings { settings: Option<SettingsRecord> },
    Sessions { state: Option<SessionStateRecord> },
    Connections { connections: Vec<ConnectionRecord> },
    ConnectionPolicy { policy: ConnectionPolicy },
    Connection { connection: ConnectionRecord },
    Task { snapshot: Snapshot },
    ModelPresets { presets: Vec<ModelPresetRecord> },
    DeviceCatalog { catalog: DeviceCatalogRecord },
    CanonicalDeviceId { value: String },
    PublicIp { is_global: bool },
    CpuCommand { command: String },
    CpuUsage { value: Option<f64> },
    ArpCommand { command: String },
    ConfigCommand { command: String },
    InterfaceCommand { command: String },
    PingParse { command: Option<PingSpec> },
    PingArguments { arguments: Option<Vec<String>> },
    NetworkError { error: Option<DeviceOutputError> },
    DiagnosticHost { resolution: HostResolution },
    DryRun { accepted: bool },
    HostSuggestions { suggestions: Vec<HostSuggestionEntry> },
    RecentHosts { hosts: Vec<String> },
    HistoryIndices { indices: Vec<u32> },
    ExtractedHosts { hosts: Vec<String> },
    FactIntentGraph { graph: FactIntentGraphSnapshot },
    FactHistory { entries: Vec<FactHistoryEntryRecord> },
    SnapshotHistory { entries: Vec<SnapshotHistoryEntryRecord> },
}
impl From<mikomai_app::queries::QueryResponse> for QueryResponse {
    fn from(v: mikomai_app::queries::QueryResponse) -> Self {
        use mikomai_app::queries::QueryResponse as V;
        match v {
            V::Watches { definitions } => Self::Watches {
                definitions: definitions.into_iter().map(Into::into).collect(),
            },
            V::OperationPlan { record } => Self::OperationPlan {
                record: record.into(),
            },
            V::AgentHistory { history } => Self::AgentHistory {
                history: history.into(),
            },
            V::OperationAudit { records } => Self::OperationAudit {
                records: records.into_iter().map(Into::into).collect(),
            },
            V::AgentTasks { tasks } => Self::AgentTasks {
                tasks: tasks.into_iter().map(Into::into).collect(),
            },
            V::Dispatch { mode } => Self::Dispatch {
                mode: match mode {
                    mikomai_app::queries::DispatchMode::Worker => DispatchMode::Worker,
                    mikomai_app::queries::DispatchMode::FastRouter => DispatchMode::FastRouter,
                    mikomai_app::queries::DispatchMode::Agent => DispatchMode::Agent,
                },
            },
            V::ModelStatus { status } => Self::ModelStatus {
                status: status.into(),
            },
            V::HostNetwork { observation } => Self::HostNetwork {
                observation: observation.into(),
            },
            V::Settings { settings } => Self::Settings {
                settings: settings.map(Into::into),
            },
            V::Sessions { state } => Self::Sessions {
                state: state.map(Into::into),
            },
            V::Connections { connections } => Self::Connections {
                connections: connections.into_iter().map(Into::into).collect(),
            },
            V::ConnectionPolicy { policy } => Self::ConnectionPolicy {
                policy: policy.into(),
            },
            V::Connection { connection } => Self::Connection {
                connection: connection.into(),
            },
            V::Task { snapshot } => Self::Task {
                snapshot: snapshot.into(),
            },
            V::ModelPresets { presets } => Self::ModelPresets {
                presets: presets.into_iter().map(Into::into).collect(),
            },
            V::DeviceCatalog { catalog } => Self::DeviceCatalog {
                catalog: catalog.into(),
            },
            V::CanonicalDeviceId { value } => Self::CanonicalDeviceId { value },
            V::PublicIp { is_global } => Self::PublicIp {
                is_global,
            },
            V::CpuCommand { command } => Self::CpuCommand { command },
            V::CpuUsage { value } => Self::CpuUsage { value },
            V::ArpCommand { command } => Self::ArpCommand { command },
            V::ConfigCommand { command } => Self::ConfigCommand { command },
            V::InterfaceCommand { command } => Self::InterfaceCommand { command },
            V::PingParse { command } => Self::PingParse {
                command: command.map(Into::into),
            },
            V::PingArguments { arguments } => Self::PingArguments {
                arguments,
            },
            V::NetworkError { error } => Self::NetworkError {
                error: error.map(Into::into),
            },
            V::DiagnosticHost { resolution } => Self::DiagnosticHost {
                resolution: resolution.into(),
            },
            V::DryRun { accepted } => Self::DryRun { accepted },
            V::HostSuggestions { suggestions } => Self::HostSuggestions {
                suggestions: suggestions.into_iter().map(Into::into).collect(),
            },
            V::RecentHosts { hosts } => Self::RecentHosts { hosts },
            V::HistoryIndices { indices } => Self::HistoryIndices { indices },
            V::ExtractedHosts { hosts } => Self::ExtractedHosts { hosts },
            V::FactIntentGraph { graph } => Self::FactIntentGraph {
                graph: graph.into(),
            },
            V::FactHistory { entries } => Self::FactHistory {
                entries: entries.into_iter().map(Into::into).collect(),
            },
            V::SnapshotHistory { entries } => Self::SnapshotHistory {
                entries: entries.into_iter().map(Into::into).collect(),
            },
        }
    }
}

