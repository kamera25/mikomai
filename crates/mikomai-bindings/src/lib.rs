//! The sole foreign-language boundary, generated for Swift and C# from this crate.
mod watch_contract;
use std::sync::Arc;
pub use watch_contract::*;
uniffi::setup_scaffolding!();
#[derive(Debug, uniffi::Enum)]
pub enum ErrorCode {
    InvalidInput,
    NotFound,
    InvalidState,
    Cancelled,
    Timeout,
    Unknown,
    Storage,
    Internal,
}
#[derive(Debug, uniffi::Error)]
pub enum AppError {
    Failure {
        code: ErrorCode,
        retryable: bool,
        user_message: String,
    },
}
impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Failure { user_message, .. } => f.write_str(user_message),
        }
    }
}
impl std::error::Error for AppError {}
impl From<mikomai_app::error::AppError> for AppError {
    fn from(error: mikomai_app::error::AppError) -> Self {
        use mikomai_app::error::ErrorCode as E;
        let code = match error.code {
            E::InvalidInput => ErrorCode::InvalidInput,
            E::NotFound => ErrorCode::NotFound,
            E::InvalidState => ErrorCode::InvalidState,
            E::Cancelled => ErrorCode::Cancelled,
            E::Timeout => ErrorCode::Timeout,
            E::Unknown => ErrorCode::Unknown,
            E::Storage => ErrorCode::Storage,
            E::Internal => ErrorCode::Internal,
        };
        Self::Failure {
            code,
            retryable: error.retryable,
            user_message: error.user_message,
        }
    }
}

#[derive(uniffi::Enum)]
pub enum ChatRole {
    User,
    Assistant,
}
#[derive(uniffi::Record)]
pub struct HistoryEntry {
    pub role: ChatRole,
    pub text: String,
}
#[derive(uniffi::Enum)]
pub enum ChatAttachment {
    Text {
        name: String,
        text: String,
    },
    Image {
        name: String,
        mime_type: String,
        data: Vec<u8>,
    },
}
#[derive(uniffi::Record)]
pub struct RegisteredDevice {
    pub id: String,
    pub hostname: String,
    pub ip: String,
    pub device_type: String,
}
#[derive(uniffi::Record)]
pub struct ChatRequest {
    pub version: u32,
    pub message: String,
    pub history: Vec<HistoryEntry>,
    pub documents_dir: String,
    pub knowledge_dir: String,
    pub attachments: Vec<ChatAttachment>,
    pub devices: Vec<RegisteredDevice>,
    pub agent: bool,
}
impl From<ChatRequest> for mikomai_app::chat_input::ChatRequest {
    fn from(request: ChatRequest) -> Self {
        use mikomai_app::chat_input as input;
        Self {
            version: request.version,
            message: request.message,
            history: request
                .history
                .into_iter()
                .map(|h| input::HistoryEntry {
                    role: match h.role {
                        ChatRole::User => input::ChatRole::User,
                        ChatRole::Assistant => input::ChatRole::Assistant,
                    },
                    text: h.text,
                })
                .collect(),
            documents_dir: request.documents_dir,
            knowledge_dir: request.knowledge_dir,
            attachments: request
                .attachments
                .into_iter()
                .map(|a| match a {
                    ChatAttachment::Text { name, text } => {
                        input::ChatAttachment::Text { name, text }
                    }
                    ChatAttachment::Image {
                        name,
                        mime_type,
                        data,
                    } => input::ChatAttachment::Image {
                        name,
                        mime_type,
                        data,
                    },
                })
                .collect(),
            devices: request
                .devices
                .into_iter()
                .map(|d| input::RegisteredDevice {
                    id: d.id,
                    hostname: d.hostname,
                    ip: d.ip,
                    device_type: d.device_type,
                })
                .collect(),
            agent: request.agent,
        }
    }
}

#[derive(uniffi::Record)]
pub struct ConnectionRecord {
    pub id: String,
    pub source_id: Option<String>,
    pub name: String,
    pub host: String,
    pub port: String,
    pub connection_type: Option<String>,
    pub username: String,
    pub device_type: String,
    pub has_password: bool,
    pub has_enable_password: bool,
}
impl From<ConnectionRecord> for mikomai_app::connections::ConnectionRecord {
    fn from(v: ConnectionRecord) -> Self {
        Self {
            id: v.id,
            source_id: v.source_id,
            name: v.name,
            host: v.host,
            port: v.port,
            connection_type: v.connection_type,
            username: v.username,
            device_type: v.device_type,
            has_password: v.has_password,
            has_enable_password: v.has_enable_password,
        }
    }
}
impl From<mikomai_app::connections::ConnectionRecord> for ConnectionRecord {
    fn from(v: mikomai_app::connections::ConnectionRecord) -> Self {
        Self {
            id: v.id,
            source_id: v.source_id,
            name: v.name,
            host: v.host,
            port: v.port,
            connection_type: v.connection_type,
            username: v.username,
            device_type: v.device_type,
            has_password: v.has_password,
            has_enable_password: v.has_enable_password,
        }
    }
}
#[derive(uniffi::Enum)]
pub enum ConnectionIssueCode {
    Name,
    Host,
    Port,
    Username,
    DeviceType,
}
impl From<mikomai_app::connections::ConnectionIssueCode> for ConnectionIssueCode {
    fn from(v: mikomai_app::connections::ConnectionIssueCode) -> Self {
        use mikomai_app::connections::ConnectionIssueCode as V;
        match v {
            V::Name => Self::Name,
            V::Host => Self::Host,
            V::Port => Self::Port,
            V::Username => Self::Username,
            V::DeviceType => Self::DeviceType,
        }
    }
}
#[derive(uniffi::Record)]
pub struct ConnectionIssue {
    pub code: ConnectionIssueCode,
    pub message: String,
}
impl From<mikomai_app::connections::ConnectionIssue> for ConnectionIssue {
    fn from(v: mikomai_app::connections::ConnectionIssue) -> Self {
        Self {
            code: v.code.into(),
            message: v.message,
        }
    }
}
#[derive(uniffi::Record)]
pub struct ConnectionPolicy {
    pub issue: Option<ConnectionIssue>,
    pub default_port: String,
    pub effective_port: String,
    pub driver: String,
}
impl From<mikomai_app::connections::ConnectionPolicy> for ConnectionPolicy {
    fn from(v: mikomai_app::connections::ConnectionPolicy) -> Self {
        Self {
            issue: v.issue.map(Into::into),
            default_port: v.default_port,
            effective_port: v.effective_port,
            driver: v.driver,
        }
    }
}

#[derive(uniffi::Record)]
pub struct SessionProgressRecord {
    pub id: String,
    pub phase: String,
    pub next_action: String,
    pub detail: String,
}
impl From<SessionProgressRecord> for mikomai_app::sessions::SessionProgressRecord {
    fn from(v: SessionProgressRecord) -> Self {
        Self {
            id: v.id,
            phase: v.phase,
            next_action: v.next_action,
            detail: v.detail,
        }
    }
}
impl From<mikomai_app::sessions::SessionProgressRecord> for SessionProgressRecord {
    fn from(v: mikomai_app::sessions::SessionProgressRecord) -> Self {
        Self {
            id: v.id,
            phase: v.phase,
            next_action: v.next_action,
            detail: v.detail,
        }
    }
}
#[derive(uniffi::Record)]
pub struct SessionToolRecord {
    pub id: String,
    pub tool: String,
    pub output: String,
    pub succeeded: bool,
    pub command: String,
    pub session_id: Option<String>,
    pub message_id: Option<String>,
    pub is_historical: Option<bool>,
}
impl From<SessionToolRecord> for mikomai_app::sessions::SessionToolRecord {
    fn from(v: SessionToolRecord) -> Self {
        Self {
            id: v.id,
            tool: v.tool,
            output: v.output,
            succeeded: v.succeeded,
            command: v.command,
            session_id: v.session_id,
            message_id: v.message_id,
            is_historical: v.is_historical,
        }
    }
}
impl From<mikomai_app::sessions::SessionToolRecord> for SessionToolRecord {
    fn from(v: mikomai_app::sessions::SessionToolRecord) -> Self {
        Self {
            id: v.id,
            tool: v.tool,
            output: v.output,
            succeeded: v.succeeded,
            command: v.command,
            session_id: v.session_id,
            message_id: v.message_id,
            is_historical: v.is_historical,
        }
    }
}
#[derive(uniffi::Record)]
pub struct SessionMessageRecord {
    pub id: String,
    pub role: ChatRole,
    pub text: String,
    pub agent_goal: Option<String>,
    pub agent_progress: Option<Vec<SessionProgressRecord>>,
    pub attachments: Vec<String>,
    pub probe_results: Option<Vec<SessionToolRecord>>,
}
impl From<SessionMessageRecord> for mikomai_app::sessions::SessionMessageRecord {
    fn from(v: SessionMessageRecord) -> Self {
        Self {
            id: v.id,
            role: v.role.into(),
            text: v.text,
            agent_goal: v.agent_goal,
            agent_progress: v
                .agent_progress
                .map(|items| items.into_iter().map(Into::into).collect()),
            attachments: v.attachments,
            probe_results: v
                .probe_results
                .map(|items| items.into_iter().map(Into::into).collect()),
        }
    }
}
impl From<mikomai_app::sessions::SessionMessageRecord> for SessionMessageRecord {
    fn from(v: mikomai_app::sessions::SessionMessageRecord) -> Self {
        Self {
            id: v.id,
            role: v.role.into(),
            text: v.text,
            agent_goal: v.agent_goal,
            agent_progress: v
                .agent_progress
                .map(|items| items.into_iter().map(Into::into).collect()),
            attachments: v.attachments,
            probe_results: v
                .probe_results
                .map(|items| items.into_iter().map(Into::into).collect()),
        }
    }
}
#[derive(uniffi::Record)]
pub struct SessionRecord {
    pub id: String,
    pub title: String,
    pub messages: Vec<SessionMessageRecord>,
    pub updated_at: f64,
}
impl From<SessionRecord> for mikomai_app::sessions::SessionRecord {
    fn from(v: SessionRecord) -> Self {
        Self {
            id: v.id,
            title: v.title,
            messages: v.messages.into_iter().map(Into::into).collect(),
            updated_at: v.updated_at,
        }
    }
}
impl From<mikomai_app::sessions::SessionRecord> for SessionRecord {
    fn from(v: mikomai_app::sessions::SessionRecord) -> Self {
        Self {
            id: v.id,
            title: v.title,
            messages: v.messages.into_iter().map(Into::into).collect(),
            updated_at: v.updated_at,
        }
    }
}
#[derive(uniffi::Record)]
pub struct SessionStateRecord {
    pub sessions: Vec<SessionRecord>,
    pub active_session_id: Option<String>,
}
impl From<SessionStateRecord> for mikomai_app::sessions::SessionStateRecord {
    fn from(v: SessionStateRecord) -> Self {
        Self {
            sessions: v.sessions.into_iter().map(Into::into).collect(),
            active_session_id: v.active_session_id,
        }
    }
}
impl From<mikomai_app::sessions::SessionStateRecord> for SessionStateRecord {
    fn from(v: mikomai_app::sessions::SessionStateRecord) -> Self {
        Self {
            sessions: v.sessions.into_iter().map(Into::into).collect(),
            active_session_id: v.active_session_id,
        }
    }
}
#[derive(uniffi::Enum)]
pub enum SessionEdit {
    Normalize,
    Create { title: String },
    Select { id: String },
    Delete { id: String },
    Rename { id: String, title: String },
}
impl From<SessionEdit> for mikomai_app::sessions::SessionEdit {
    fn from(v: SessionEdit) -> Self {
        match v {
            SessionEdit::Normalize => Self::Normalize,
            SessionEdit::Create { title } => Self::Create { title },
            SessionEdit::Select { id } => Self::Select { id },
            SessionEdit::Delete { id } => Self::Delete { id },
            SessionEdit::Rename { id, title } => Self::Rename { id, title },
        }
    }
}
#[derive(uniffi::Enum)]
pub enum RuntimeLlmBackend {
    Llamacpp,
    Apple,
}
impl From<RuntimeLlmBackend> for mikomai_app::settings::RuntimeLlmBackend {
    fn from(v: RuntimeLlmBackend) -> Self {
        match v {
            RuntimeLlmBackend::Llamacpp => Self::Llamacpp,
            RuntimeLlmBackend::Apple => Self::Apple,
        }
    }
}
impl From<mikomai_app::settings::RuntimeLlmBackend> for RuntimeLlmBackend {
    fn from(v: mikomai_app::settings::RuntimeLlmBackend) -> Self {
        match v {
            mikomai_app::settings::RuntimeLlmBackend::Llamacpp => Self::Llamacpp,
            mikomai_app::settings::RuntimeLlmBackend::Apple => Self::Apple,
        }
    }
}
#[derive(uniffi::Record)]
pub struct SettingsRecord {
    pub history_limit: i64,
    pub temperature: f64,
    pub repetition_penalty: f64,
    pub documents_directory: Option<String>,
    pub knowledge_directory: Option<String>,
    pub model_path: Option<String>,
    pub llm_backend: RuntimeLlmBackend,
    pub recent_ips: Vec<String>,
    pub mcp_timeout: Option<i64>,
    pub ip_version: Option<String>,
    pub console_port: Option<String>,
    pub console_baud_rate: Option<i64>,
    pub preload_knowledge: bool,
    pub preload_analysis: bool,
    pub preload_rag: bool,
    pub preload_plotter: bool,
    pub preload_builder: bool,
    pub preload_summarization: bool,
    pub cache_expiry_minutes: Option<i64>,
    pub n_ctx: i64,
    pub max_gen: i64,
    pub prompt_keep_tokens: i64,
    pub vision_enabled: bool,
    pub auto_dry_run: bool,
    pub mmproj_path: Option<String>,
    pub mtp_enabled: bool,
    pub mtp_model_path: Option<String>,
}
impl From<SettingsRecord> for mikomai_app::settings::SettingsRecord {
    fn from(v: SettingsRecord) -> Self {
        Self {
            history_limit: v.history_limit,
            temperature: v.temperature,
            repetition_penalty: v.repetition_penalty,
            documents_directory: v.documents_directory,
            knowledge_directory: v.knowledge_directory,
            model_path: v.model_path,
            llm_backend: v.llm_backend.into(),
            recent_ips: v.recent_ips,
            mcp_timeout: v.mcp_timeout,
            ip_version: v.ip_version,
            console_port: v.console_port,
            console_baud_rate: v.console_baud_rate,
            preload_knowledge: v.preload_knowledge,
            preload_analysis: v.preload_analysis,
            preload_rag: v.preload_rag,
            preload_plotter: v.preload_plotter,
            preload_builder: v.preload_builder,
            preload_summarization: v.preload_summarization,
            cache_expiry_minutes: v.cache_expiry_minutes,
            n_ctx: v.n_ctx,
            max_gen: v.max_gen,
            prompt_keep_tokens: v.prompt_keep_tokens,
            vision_enabled: v.vision_enabled,
            auto_dry_run: v.auto_dry_run,
            mmproj_path: v.mmproj_path,
            mtp_enabled: v.mtp_enabled,
            mtp_model_path: v.mtp_model_path,
        }
    }
}
impl From<mikomai_app::settings::SettingsRecord> for SettingsRecord {
    fn from(v: mikomai_app::settings::SettingsRecord) -> Self {
        Self {
            history_limit: v.history_limit,
            temperature: v.temperature,
            repetition_penalty: v.repetition_penalty,
            documents_directory: v.documents_directory,
            knowledge_directory: v.knowledge_directory,
            model_path: v.model_path,
            llm_backend: v.llm_backend.into(),
            recent_ips: v.recent_ips,
            mcp_timeout: v.mcp_timeout,
            ip_version: v.ip_version,
            console_port: v.console_port,
            console_baud_rate: v.console_baud_rate,
            preload_knowledge: v.preload_knowledge,
            preload_analysis: v.preload_analysis,
            preload_rag: v.preload_rag,
            preload_plotter: v.preload_plotter,
            preload_builder: v.preload_builder,
            preload_summarization: v.preload_summarization,
            cache_expiry_minutes: v.cache_expiry_minutes,
            n_ctx: v.n_ctx,
            max_gen: v.max_gen,
            prompt_keep_tokens: v.prompt_keep_tokens,
            vision_enabled: v.vision_enabled,
            auto_dry_run: v.auto_dry_run,
            mmproj_path: v.mmproj_path,
            mtp_enabled: v.mtp_enabled,
            mtp_model_path: v.mtp_model_path,
        }
    }
}
#[derive(uniffi::Record)]
pub struct ModelConfiguration {
    pub backend: RuntimeLlmBackend,
    pub model_path: Option<String>,
    pub temperature: f32,
    pub repetition_penalty: f32,
    pub context_tokens: u32,
    pub max_output_tokens: u32,
    pub vision_enabled: bool,
    pub projector_path: Option<String>,
    pub mtp_enabled: bool,
    pub mtp_model_path: Option<String>,
}
impl From<ModelConfiguration> for mikomai_app::model::ModelConfiguration {
    fn from(v: ModelConfiguration) -> Self {
        Self {
            backend: v.backend.into(),
            model_path: v.model_path,
            temperature: v.temperature,
            repetition_penalty: v.repetition_penalty,
            context_tokens: v.context_tokens,
            max_output_tokens: v.max_output_tokens,
            vision_enabled: v.vision_enabled,
            projector_path: v.projector_path,
            mtp_enabled: v.mtp_enabled,
            mtp_model_path: v.mtp_model_path,
        }
    }
}
#[derive(uniffi::Enum)]
pub enum ModelReadiness {
    Available,
    NotLoaded,
    Unavailable,
    Unknown,
}
#[derive(uniffi::Record)]
pub struct ModelStatusRecord {
    pub backend: RuntimeLlmBackend,
    pub readiness: ModelReadiness,
    pub model_path: Option<String>,
    pub reason: Option<String>,
}
impl From<mikomai_app::model::ModelStatusRecord> for ModelStatusRecord {
    fn from(v: mikomai_app::model::ModelStatusRecord) -> Self {
        use mikomai_app::model::ModelReadiness as R;
        Self {
            backend: v.backend.into(),
            readiness: match v.readiness {
                R::Available => ModelReadiness::Available,
                R::NotLoaded => ModelReadiness::NotLoaded,
                R::Unavailable => ModelReadiness::Unavailable,
                R::Unknown => ModelReadiness::Unknown,
            },
            model_path: v.model_path,
            reason: v.reason,
        }
    }
}
#[derive(uniffi::Record)]
pub struct CredentialUpdate {
    pub connection_id: String,
    pub password: Option<String>,
    pub enable_password: Option<String>,
}
impl From<CredentialUpdate> for mikomai_app::credentials::CredentialUpdate {
    fn from(v: CredentialUpdate) -> Self {
        Self {
            connection_id: v.connection_id,
            password: v.password,
            enable_password: v.enable_password,
        }
    }
}
#[derive(uniffi::Record)]
pub struct ConnectionTestRequest {
    pub connection: ConnectionRecord,
    pub password: Option<String>,
    pub enable_password: Option<String>,
    pub timeout_seconds: u32,
}
impl From<ConnectionTestRequest> for mikomai_app::connections::ConnectionTestRequest {
    fn from(v: ConnectionTestRequest) -> Self {
        Self {
            connection: v.connection.into(),
            password: v.password,
            enable_password: v.enable_password,
            timeout_seconds: v.timeout_seconds,
        }
    }
}
#[derive(uniffi::Enum)]
pub enum Command {
    StartWatch,
    StopWatch,
    RunWatch {
        watch_id: String,
    },
    MutateWatch {
        mutation: WatchMutation,
    },
    UpdateCredentials {
        update: CredentialUpdate,
    },
    CreateOperationPlan {
        connection_id: String,
        proposal: String,
        rationale: String,
    },
    ApproveOperation {
        plan_id: String,
        plan_hash: String,
    },
    DeleteAgentTask {
        task_id: String,
    },
    DeleteAllAgentTasks,
    RerunAgentTaskDeterministic {
        task_id: String,
    },
    RegisterTaskFromAgentHistory {
        task_id: String,
        schedule_text: String,
    },
    ConfigureModel {
        configuration: ModelConfiguration,
    },
    SaveSettings {
        settings: SettingsRecord,
    },
    SaveSessions {
        state: SessionStateRecord,
    },
    SaveConnections {
        connections: Vec<ConnectionRecord>,
    },
    Chat {
        request: ChatRequest,
    },
    ReadDevice {
        target: String,
        commands: Vec<String>,
        timeout_seconds: u32,
    },
    TestConnection {
        request: ConnectionTestRequest,
    },
    ExecuteApproved {
        plan_id: String,
        plan_hash: String,
    },
    Contract {
        fixture_json: String,
    },
}
#[derive(uniffi::Enum, Clone)]
pub enum TaskEventKind {
    Queued,
    Running,
    WaitingDevice,
    AwaitingUser,
    AwaitingApproval,
    Completed,
    Failed,
    Cancelled,
    Unknown,
    Stream,
    Debug,
    OperationPlan,
    OperationExecution,
    WatchChanged,
    WatchRun,
    TaskProposal,
    CliRequest,
    CoreStream,
    CoreResponse,
    AgentEvent,
    FastRoute,
    FastRouteResult,
    InvalidDebugRecord,
    DeterministicReply,
    ReferenceContext,
    ReferenceContextCompaction,
    WorkerFallback,
    ToolResponse,
    AgentQuery,
    LlmRequest,
    LlmResponse,
    RagTranslationRequest,
    RagTranslationResponse,
    LlmContextRequest,
    InterfaceStateRequest,
    InterfaceGraphState,
    RouterStateRequest,
    RouterGraphState,
    AttachmentRoute,
    AttachmentTransfer,
    RouterCanonicalizationRequest,
    RouterCanonicalizationResponse,
    InterfaceCanonicalizationRequest,
    InterfaceCanonicalizationResponse,
    ArpCanonicalizationRequest,
    ArpCanonicalizationResponse,
}
impl From<mikomai_app::api::TaskEventKind> for TaskEventKind {
    fn from(kind: mikomai_app::api::TaskEventKind) -> Self {
        use mikomai_app::api::TaskEventKind as K;
        match kind {
            K::Queued => Self::Queued,
            K::Running => Self::Running,
            K::WaitingDevice => Self::WaitingDevice,
            K::AwaitingUser => Self::AwaitingUser,
            K::AwaitingApproval => Self::AwaitingApproval,
            K::Completed => Self::Completed,
            K::Failed => Self::Failed,
            K::Cancelled => Self::Cancelled,
            K::Unknown => Self::Unknown,
            K::Stream => Self::Stream,
            K::Debug => Self::Debug,
            K::OperationPlan => Self::OperationPlan,
            K::WatchRun => Self::WatchRun,
            K::WatchChanged => Self::WatchChanged,
            K::TaskProposal => Self::TaskProposal,
            K::OperationExecution => Self::OperationExecution,
            K::CliRequest => Self::CliRequest,
            K::CoreStream => Self::CoreStream,
            K::CoreResponse => Self::CoreResponse,
            K::AgentEvent => Self::AgentEvent,
            K::FastRoute => Self::FastRoute,
            K::FastRouteResult => Self::FastRouteResult,
            K::InvalidDebugRecord => Self::InvalidDebugRecord,
            K::DeterministicReply => Self::DeterministicReply,
            K::ReferenceContext => Self::ReferenceContext,
            K::ReferenceContextCompaction => Self::ReferenceContextCompaction,
            K::WorkerFallback => Self::WorkerFallback,
            K::ToolResponse => Self::ToolResponse,
            K::AgentQuery => Self::AgentQuery,
            K::LlmRequest => Self::LlmRequest,
            K::LlmResponse => Self::LlmResponse,
            K::RagTranslationRequest => Self::RagTranslationRequest,
            K::RagTranslationResponse => Self::RagTranslationResponse,
            K::LlmContextRequest => Self::LlmContextRequest,
            K::InterfaceStateRequest => Self::InterfaceStateRequest,
            K::InterfaceGraphState => Self::InterfaceGraphState,
            K::RouterStateRequest => Self::RouterStateRequest,
            K::RouterGraphState => Self::RouterGraphState,
            K::AttachmentRoute => Self::AttachmentRoute,
            K::AttachmentTransfer => Self::AttachmentTransfer,
            K::RouterCanonicalizationRequest => Self::RouterCanonicalizationRequest,
            K::RouterCanonicalizationResponse => Self::RouterCanonicalizationResponse,
            K::InterfaceCanonicalizationRequest => Self::InterfaceCanonicalizationRequest,
            K::InterfaceCanonicalizationResponse => Self::InterfaceCanonicalizationResponse,
            K::ArpCanonicalizationRequest => Self::ArpCanonicalizationRequest,
            K::ArpCanonicalizationResponse => Self::ArpCanonicalizationResponse,
        }
    }
}

use std::collections::HashMap;
#[derive(uniffi::Record, Clone)]
pub struct DeviceLockWait {
    pub device: String,
    pub wait_seconds: u64,
    pub message: String,
}
impl From<mikomai_app::event_payload::DeviceLockWait> for DeviceLockWait {
    fn from(v: mikomai_app::event_payload::DeviceLockWait) -> Self {
        Self {
            device: v.device,
            wait_seconds: v.wait_seconds,
            message: v.message,
        }
    }
}
#[derive(uniffi::Record, Clone)]
pub struct AgentProgress {
    pub phase: String,
    pub next_action: String,
    pub detail: String,
}
impl From<mikomai_app::event_payload::AgentProgress> for AgentProgress {
    fn from(v: mikomai_app::event_payload::AgentProgress) -> Self {
        Self {
            phase: v.phase,
            next_action: v.next_action,
            detail: v.detail,
        }
    }
}
#[derive(uniffi::Record, Clone)]
pub struct ToolObservation {
    pub tool: String,
    pub output: String,
    pub succeeded: bool,
}
impl From<mikomai_app::event_payload::ToolObservation> for ToolObservation {
    fn from(v: mikomai_app::event_payload::ToolObservation) -> Self {
        Self {
            tool: v.tool,
            output: v.output,
            succeeded: v.succeeded,
        }
    }
}
#[derive(uniffi::Record, Clone)]
pub struct DiagnosticRecord {
    pub timestamp: Option<String>,
    pub kind: TaskEventKind,
    pub data: StructuredValue,
    pub tool_result: Option<ToolObservation>,
}
impl From<mikomai_app::event_payload::DiagnosticRecord> for DiagnosticRecord {
    fn from(v: mikomai_app::event_payload::DiagnosticRecord) -> Self {
        Self {
            timestamp: v.timestamp,
            kind: v.kind.into(),
            data: v.data.into(),
            tool_result: v.tool_result.map(Into::into),
        }
    }
}
#[derive(uniffi::Record, Clone)]
pub struct ApprovalRequest {
    pub id: String,
    pub plan_hash: String,
    pub tool_id: String,
    pub target: Option<String>,
    pub rationale: String,
    pub status: OperationStatus,
    pub args: StructuredValue,
    pub message: String,
}
impl From<mikomai_app::event_payload::ApprovalRequest> for ApprovalRequest {
    fn from(v: mikomai_app::event_payload::ApprovalRequest) -> Self {
        Self {
            id: v.id,
            plan_hash: v.plan_hash,
            tool_id: v.tool_id,
            target: v.target,
            rationale: v.rationale,
            status: v.status.into(),
            args: v.args.into(),
            message: v.message,
        }
    }
}
#[derive(uniffi::Enum, Clone)]
pub enum StructuredValue {
    Null,
    Boolean {
        value: bool,
    },
    Text {
        value: String,
    },
    Integer {
        value: i64,
    },
    Unsigned {
        value: u64,
    },
    Float {
        value: f64,
    },
    Array {
        items: Vec<StructuredValue>,
    },
    Object {
        fields: HashMap<String, StructuredValue>,
    },
}
impl From<mikomai_app::event_payload::StructuredValue> for StructuredValue {
    fn from(v: mikomai_app::event_payload::StructuredValue) -> Self {
        use mikomai_app::event_payload::StructuredValue as V;
        match v {
            V::Null => Self::Null,
            V::Boolean { value } => Self::Boolean { value },
            V::Text { value } => Self::Text { value },
            V::Integer { value } => Self::Integer { value },
            V::Unsigned { value } => Self::Unsigned { value },
            V::Float { value } => Self::Float { value },
            V::Array { items } => Self::Array {
                items: items.into_iter().map(Into::into).collect(),
            },
            V::Object { fields } => Self::Object {
                fields: fields.into_iter().map(|(k, v)| (k, v.into())).collect(),
            },
        }
    }
}
#[derive(uniffi::Enum, Clone)]
pub enum OperationOutcome {
    Completed,
    Failed,
    Cancelled,
    Unknown,
}
#[derive(uniffi::Enum, Clone)]
pub enum OperationVerification {
    NotRequired,
    ConfigurationReadBack,
    Incomplete,
}
#[derive(uniffi::Record, Clone)]
pub struct OperationExecutionRecord {
    pub plan_id: String,
    pub outcome: OperationOutcome,
    pub output: String,
    pub message: String,
    pub before_config: Option<String>,
    pub after_config: Option<String>,
    pub diff: Vec<String>,
    pub verification: OperationVerification,
}
impl From<mikomai_app::operation_result::OperationExecutionRecord> for OperationExecutionRecord {
    fn from(v: mikomai_app::operation_result::OperationExecutionRecord) -> Self {
        use mikomai_app::operation_result::{OperationOutcome as O, OperationVerification as V};
        Self {
            plan_id: v.plan_id,
            outcome: match v.outcome {
                O::Completed => OperationOutcome::Completed,
                O::Failed => OperationOutcome::Failed,
                O::Cancelled => OperationOutcome::Cancelled,
                O::Unknown => OperationOutcome::Unknown,
            },
            output: v.output,
            message: v.message,
            before_config: v.before_config,
            after_config: v.after_config,
            diff: v.diff,
            verification: match v.verification {
                V::NotRequired => OperationVerification::NotRequired,
                V::ConfigurationReadBack => OperationVerification::ConfigurationReadBack,
                V::Incomplete => OperationVerification::Incomplete,
            },
        }
    }
}
#[derive(uniffi::Enum, Clone)]
pub enum TaskEventPayload {
    WatchRun { result: WatchRunResult },
    WatchChange { change: WatchChangeRecord },
    TaskProposal { proposal: TaskProposal },
    Lifecycle { text: String },
    Stream { text: String, done: bool },
    LockWait { wait: DeviceLockWait },
    Progress { progress: AgentProgress },
    Diagnostic { record: DiagnosticRecord },
    Approval { request: ApprovalRequest },
    OperationExecution { result: OperationExecutionRecord },
    Response { status: i32, text: String },
    Data { value: StructuredValue },
}
impl From<mikomai_app::event_payload::TaskEventPayload> for TaskEventPayload {
    fn from(v: mikomai_app::event_payload::TaskEventPayload) -> Self {
        use mikomai_app::event_payload::TaskEventPayload as P;
        match v {
            P::Lifecycle { text } => Self::Lifecycle { text },
            P::Stream { text, done } => Self::Stream { text, done },
            P::LockWait { wait } => Self::LockWait { wait: wait.into() },
            P::Progress { progress } => Self::Progress {
                progress: progress.into(),
            },
            P::Diagnostic { record } => Self::Diagnostic {
                record: record.into(),
            },
            P::Approval { request } => Self::Approval {
                request: request.into(),
            },
            P::WatchRun { result } => Self::WatchRun {
                result: result.into(),
            },
            P::WatchChange { change } => Self::WatchChange {
                change: change.into(),
            },
            P::TaskProposal { proposal } => Self::TaskProposal {
                proposal: proposal.into(),
            },
            P::OperationExecution { result } => Self::OperationExecution {
                result: result.into(),
            },
            P::Response { status, text } => Self::Response { status, text },
            P::Data { value } => Self::Data {
                value: value.into(),
            },
        }
    }
}

#[derive(uniffi::Record, Clone)]
pub struct TaskEvent {
    pub task_id: String,
    pub seq: u64,
    pub version: u32,
    pub kind: TaskEventKind,
    pub payload: TaskEventPayload,
}
impl From<mikomai_app::api::TaskEvent> for TaskEvent {
    fn from(e: mikomai_app::api::TaskEvent) -> Self {
        Self {
            task_id: e.task_id,
            seq: e.seq,
            version: e.version,
            kind: e.kind.into(),
            payload: e.payload.into(),
        }
    }
}
#[derive(uniffi::Enum)]
pub enum TaskState {
    Queued,
    Running,
    WaitingDevice,
    AwaitingUser,
    AwaitingApproval,
    Completed,
    Failed,
    Cancelled,
    Unknown,
}
impl From<mikomai_app::api::TaskState> for TaskState {
    fn from(state: mikomai_app::api::TaskState) -> Self {
        use mikomai_app::api::TaskState as S;
        match state {
            S::Queued => Self::Queued,
            S::Running => Self::Running,
            S::WaitingDevice => Self::WaitingDevice,
            S::AwaitingUser => Self::AwaitingUser,
            S::AwaitingApproval => Self::AwaitingApproval,
            S::Completed => Self::Completed,
            S::Failed => Self::Failed,
            S::Cancelled => Self::Cancelled,
            S::Unknown => Self::Unknown,
        }
    }
}
#[derive(uniffi::Record)]
pub struct Snapshot {
    pub task_id: String,
    pub state: TaskState,
    pub seq: u64,
    pub result: String,
    pub events: Vec<TaskEvent>,
}
impl From<mikomai_app::api::Snapshot> for Snapshot {
    fn from(s: mikomai_app::api::Snapshot) -> Self {
        Self {
            task_id: s.task_id,
            state: s.state.into(),
            seq: s.seq,
            result: s.result,
            events: s.events.into_iter().map(Into::into).collect(),
        }
    }
}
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
            V::Resolved { host } => Self::Resolved { host: host },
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
            V::Resolved { host } => Self::Resolved { host: host },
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
            V::Started { goal } => Self::Started { goal: goal },
            V::GoalSet { goal } => Self::GoalSet { goal: goal },
            V::Decision {
                action_type,
                objective,
                reasons,
                parameters,
            } => Self::Decision {
                action_type: action_type,
                objective: objective,
                reasons: reasons,
                parameters: parameters.map(Into::into),
            },
            V::Action {
                tool,
                target,
                parameters,
            } => Self::Action {
                tool: tool,
                target: target,
                parameters: parameters.map(Into::into),
            },
            V::Result {
                tool,
                success,
                error,
                output,
                data,
            } => Self::Result {
                tool: tool,
                success: success,
                error: error,
                output: output,
                data: data.into(),
            },
            V::Observation { output, data } => Self::Observation {
                output: output,
                data: data.into(),
            },
            V::State {
                status,
                status_label,
                progress,
                data,
            } => Self::State {
                status: status.into(),
                status_label: status_label,
                progress: progress.map(Into::into),
                data: data.into(),
            },
            V::Approval { message } => Self::Approval { message: message },
            V::Finished { answer, error } => Self::Finished {
                answer: answer,
                error: error,
            },
            V::Other { name, detail, data } => Self::Other {
                name: name,
                detail: detail,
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
    LegacyLocations,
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
            V::LegacyLocations => Self::LegacyLocations,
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
            V::Task { task_id } => Self::Task { task_id: task_id },
            V::ModelPresets => Self::ModelPresets,
            V::DeviceCatalog => Self::DeviceCatalog,
            V::CanonicalDeviceId { value } => Self::CanonicalDeviceId { value: value },
            V::PublicIp { value } => Self::PublicIp { value: value },
            V::CpuCommand { device_type } => Self::CpuCommand {
                device_type: device_type,
            },
            V::CpuUsage { output } => Self::CpuUsage { output: output },
            V::ArpCommand { device_type } => Self::ArpCommand {
                device_type: device_type,
            },
            V::InterfaceCommand {
                device_type,
                interface,
            } => Self::InterfaceCommand {
                device_type: device_type,
                interface: interface,
            },
            V::PingParse { input } => Self::PingParse { input: input },
            V::PingArguments { command } => Self::PingArguments {
                command: command.into(),
            },
            V::NetworkError { output } => Self::NetworkError { output: output },
            V::DiagnosticHost { host, connections } => Self::DiagnosticHost {
                host: host,
                connections: connections.into_iter().map(Into::into).collect(),
            },
            V::DryRun {
                process_succeeded,
                output,
            } => Self::DryRun {
                process_succeeded: process_succeeded,
                output: output,
            },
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
    LegacyLocations { paths: Vec<String> },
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
    InterfaceCommand { command: String },
    PingParse { command: Option<PingSpec> },
    PingArguments { arguments: Option<Vec<String>> },
    NetworkError { error: Option<DeviceOutputError> },
    DiagnosticHost { resolution: HostResolution },
    DryRun { accepted: bool },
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
            V::LegacyLocations { paths } => Self::LegacyLocations { paths },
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
            V::CanonicalDeviceId { value } => Self::CanonicalDeviceId { value: value },
            V::PublicIp { is_global } => Self::PublicIp {
                is_global: is_global,
            },
            V::CpuCommand { command } => Self::CpuCommand { command: command },
            V::CpuUsage { value } => Self::CpuUsage { value: value },
            V::ArpCommand { command } => Self::ArpCommand { command: command },
            V::InterfaceCommand { command } => Self::InterfaceCommand { command: command },
            V::PingParse { command } => Self::PingParse {
                command: command.map(Into::into),
            },
            V::PingArguments { arguments } => Self::PingArguments {
                arguments: arguments,
            },
            V::NetworkError { error } => Self::NetworkError {
                error: error.map(Into::into),
            },
            V::DiagnosticHost { resolution } => Self::DiagnosticHost {
                resolution: resolution.into(),
            },
            V::DryRun { accepted } => Self::DryRun { accepted: accepted },
        }
    }
}

#[uniffi::export(callback_interface)]
pub trait EventListener: Send + Sync {
    fn on_event(&self, event: TaskEvent);
}
struct Sink(Arc<dyn EventListener>);
impl mikomai_app::api::EventListener for Sink {
    fn on_event(&self, event: mikomai_app::api::TaskEvent) {
        self.0.on_event(event.into());
    }
}
#[derive(uniffi::Object)]
pub struct MikomaiService {
    engine: Arc<mikomai_app::api::Engine>,
}
#[uniffi::export]
impl MikomaiService {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            engine: Arc::new(mikomai_app::api::Engine::default()),
        })
    }
    pub fn submit(&self, command: Command) -> Result<String, AppError> {
        use mikomai_app::api::Command as C;
        let command = match command {
            Command::StartWatch => C::StartWatch,
            Command::StopWatch => C::StopWatch,
            Command::RunWatch { watch_id } => C::RunWatch { watch_id },
            Command::MutateWatch { mutation } => C::MutateWatch {
                mutation: mutation.try_into()?,
            },
            Command::UpdateCredentials { update } => C::UpdateCredentials {
                update: update.into(),
            },
            Command::CreateOperationPlan {
                connection_id,
                proposal,
                rationale,
            } => C::CreateOperationPlan {
                connection_id,
                proposal,
                rationale,
            },
            Command::ApproveOperation { plan_id, plan_hash } => {
                C::ApproveOperation { plan_id, plan_hash }
            }
            Command::DeleteAgentTask { task_id } => C::DeleteAgentTask { task_id },
            Command::DeleteAllAgentTasks => C::DeleteAllAgentTasks,
            Command::RerunAgentTaskDeterministic { task_id } => {
                C::RerunAgentTaskDeterministic { task_id }
            }
            Command::RegisterTaskFromAgentHistory {
                task_id,
                schedule_text,
            } => C::RegisterTaskFromAgentHistory {
                task_id,
                schedule_text,
            },
            Command::ConfigureModel { configuration } => C::ConfigureModel {
                configuration: configuration.into(),
            },
            Command::SaveSettings { settings } => C::SaveSettings {
                settings: settings.into(),
            },
            Command::SaveSessions { state } => C::SaveSessions {
                state: state.into(),
            },
            Command::SaveConnections { connections } => C::SaveConnections {
                connections: connections.into_iter().map(Into::into).collect(),
            },
            Command::Chat { request } => C::Chat {
                request: request.into(),
            },
            Command::ReadDevice {
                target,
                commands,
                timeout_seconds,
            } => C::ReadDevice {
                target,
                commands,
                timeout_seconds,
            },
            Command::TestConnection { request } => C::TestConnection {
                request: request.into(),
            },
            Command::ExecuteApproved { plan_id, plan_hash } => {
                C::ExecuteApproved { plan_id, plan_hash }
            }
            Command::Contract { fixture_json } => C::Contract { fixture_json },
        };
        self.engine.submit(command).map_err(AppError::from)
    }
    pub fn query(&self, query: Query) -> Result<QueryResponse, AppError> {
        self.engine
            .query_request(query.into())
            .map(Into::into)
            .map_err(AppError::from)
    }
    pub fn cancel(&self, task_id: String) -> Result<(), AppError> {
        self.engine.cancel(&task_id).map_err(AppError::from)
    }
    pub fn resume(&self, task_id: String) -> Result<(), AppError> {
        self.engine.resume(&task_id).map_err(AppError::from)
    }
    pub fn subscribe(&self, listener: Box<dyn EventListener>) {
        self.engine.subscribe(Arc::new(Sink(Arc::from(listener))));
    }
}

impl Drop for MikomaiService {
    fn drop(&mut self) {
        self.engine.shutdown();
    }
}

impl From<mikomai_app::chat_input::ChatRole> for ChatRole {
    fn from(v: mikomai_app::chat_input::ChatRole) -> Self {
        match v {
            mikomai_app::chat_input::ChatRole::User => Self::User,
            mikomai_app::chat_input::ChatRole::Assistant => Self::Assistant,
        }
    }
}
impl From<ChatRole> for mikomai_app::chat_input::ChatRole {
    fn from(v: ChatRole) -> Self {
        match v {
            ChatRole::User => Self::User,
            ChatRole::Assistant => Self::Assistant,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_error_maps_all_error_codes_and_preserves_metadata() {
        use mikomai_app::error::ErrorCode as Src;
        let cases = [
            (Src::InvalidInput, false, "invalid"),
            (Src::NotFound, false, "missing"),
            (Src::InvalidState, false, "bad state"),
            (Src::Cancelled, false, "cancelled"),
            (Src::Timeout, true, "timeout"),
            (Src::Unknown, false, "unknown"),
            (Src::Storage, false, "storage"),
            (Src::Internal, false, "internal"),
        ];
        for (src_code, retryable, msg) in cases {
            let mapped = AppError::from(mikomai_app::error::AppError::new(
                src_code, retryable, msg,
            ));
            let AppError::Failure {
                code,
                retryable: mapped_retryable,
                user_message,
            } = mapped;
            assert_eq!(mapped_retryable, retryable);
            assert_eq!(user_message, msg);
            let matches_expected = matches!(
                (src_code, code),
                (Src::InvalidInput, ErrorCode::InvalidInput)
                    | (Src::NotFound, ErrorCode::NotFound)
                    | (Src::InvalidState, ErrorCode::InvalidState)
                    | (Src::Cancelled, ErrorCode::Cancelled)
                    | (Src::Timeout, ErrorCode::Timeout)
                    | (Src::Unknown, ErrorCode::Unknown)
                    | (Src::Storage, ErrorCode::Storage)
                    | (Src::Internal, ErrorCode::Internal)
            );
            assert!(matches_expected, "unexpected mapping for {src_code:?}");
        }
    }

    #[test]
    fn structured_value_converts_all_variants() {
        use mikomai_app::event_payload::StructuredValue as Src;
        let mut fields = HashMap::new();
        fields.insert("null".into(), Src::Null);
        fields.insert("bool".into(), Src::Boolean { value: true });
        fields.insert("text".into(), Src::Text { value: "日本語".into() });
        fields.insert("int".into(), Src::Integer { value: -42 });
        fields.insert("uint".into(), Src::Unsigned { value: u64::MAX });
        fields.insert("float".into(), Src::Float { value: 3.5 });
        fields.insert(
            "arr".into(),
            Src::Array {
                items: vec![Src::Integer { value: 1 }],
            },
        );
        let converted = StructuredValue::from(Src::Object { fields });
        let StructuredValue::Object { fields } = converted else {
            panic!("expected object");
        };
        assert!(matches!(fields["null"], StructuredValue::Null));
        assert!(matches!(
            fields["bool"],
            StructuredValue::Boolean { value: true }
        ));
        assert!(matches!(
            &fields["text"],
            StructuredValue::Text { value } if value == "日本語"
        ));
        assert!(matches!(
            fields["int"],
            StructuredValue::Integer { value: -42 }
        ));
        assert!(matches!(
            fields["uint"],
            StructuredValue::Unsigned { value } if value == u64::MAX
        ));
        assert!(matches!(
            fields["float"],
            StructuredValue::Float { value } if (value - 3.5).abs() < f64::EPSILON
        ));
        assert!(matches!(
            &fields["arr"],
            StructuredValue::Array { items } if items.len() == 1
        ));
    }

    #[test]
    fn chat_request_conversion_preserves_history_attachments_devices_and_agent() {
        let req = ChatRequest {
            version: 1,
            message: "check r1".into(),
            history: vec![
                HistoryEntry {
                    role: ChatRole::User,
                    text: "hello".into(),
                },
                HistoryEntry {
                    role: ChatRole::Assistant,
                    text: "hi".into(),
                },
            ],
            documents_dir: "/docs".into(),
            knowledge_dir: "/knowledge".into(),
            attachments: vec![
                ChatAttachment::Text {
                    name: "notes.md".into(),
                    text: "body".into(),
                },
                ChatAttachment::Image {
                    name: "shot.png".into(),
                    mime_type: "image/png".into(),
                    data: vec![1, 2, 3],
                },
            ],
            devices: vec![RegisteredDevice {
                id: "dev-1".into(),
                hostname: "r1".into(),
                ip: "192.0.2.1".into(),
                device_type: "cisco_ios".into(),
            }],
            agent: true,
        };
        let converted = mikomai_app::chat_input::ChatRequest::from(req);
        assert_eq!(converted.version, 1);
        assert_eq!(converted.message, "check r1");
        assert!(converted.agent);
        assert_eq!(converted.history.len(), 2);
        assert_eq!(converted.history[0].role, mikomai_app::chat_input::ChatRole::User);
        assert_eq!(
            converted.history[1].role,
            mikomai_app::chat_input::ChatRole::Assistant
        );
        assert_eq!(converted.attachments.len(), 2);
        assert!(matches!(
            &converted.attachments[1],
            mikomai_app::chat_input::ChatAttachment::Image { name, mime_type, data }
            if name == "shot.png" && mime_type == "image/png" && data == &vec![1, 2, 3]
        ));
        assert_eq!(converted.devices[0].hostname, "r1");
    }

    #[test]
    fn task_event_payload_converts_core_variants() {
        use mikomai_app::event_payload as src;
        assert!(matches!(
            TaskEventPayload::from(src::TaskEventPayload::Stream {
                text: "chunk".into(),
                done: true,
            }),
            TaskEventPayload::Stream { text, done: true } if text == "chunk"
        ));
        assert!(matches!(
            TaskEventPayload::from(src::TaskEventPayload::Progress {
                progress: src::AgentProgress {
                    phase: "p".into(),
                    next_action: "n".into(),
                    detail: "d".into(),
                },
            }),
            TaskEventPayload::Progress { .. }
        ));
        assert!(matches!(
            TaskEventPayload::from(src::TaskEventPayload::Diagnostic {
                record: src::DiagnosticRecord {
                    timestamp: Some("2026-01-01T00:00:00Z".into()),
                    kind: mikomai_app::event_kind::TaskEventKind::ToolResponse,
                    data: src::StructuredValue::Null,
                    tool_result: Some(src::ToolObservation {
                        tool: "get_state".into(),
                        output: "ok".into(),
                        succeeded: true,
                    }),
                },
            }),
            TaskEventPayload::Diagnostic { .. }
        ));
        assert!(matches!(
            TaskEventPayload::from(src::TaskEventPayload::Approval {
                request: src::ApprovalRequest {
                    id: "id".into(),
                    plan_hash: "hash".into(),
                    tool_id: "network_config".into(),
                    target: Some("r1".into()),
                    rationale: "why".into(),
                    status: serde_json::from_str("\"pending\"").unwrap(),
                    args: src::StructuredValue::Null,
                    message: "approve".into(),
                },
            }),
            TaskEventPayload::Approval { .. }
        ));
        assert!(matches!(
            TaskEventPayload::from(src::TaskEventPayload::Response {
                status: 0,
                text: "done".into(),
            }),
            TaskEventPayload::Response { status: 0, text } if text == "done"
        ));
        assert!(matches!(
            TaskEventPayload::from(src::TaskEventPayload::Lifecycle {
                text: "queued".into(),
            }),
            TaskEventPayload::Lifecycle { text } if text == "queued"
        ));
    }

    #[test]
    fn service_submit_rejects_invalid_watch_params_json_before_engine_dispatch() {
        let service = MikomaiService::new();
        let command = Command::MutateWatch {
            mutation: WatchMutation::Create {
                request: WatchCreateRequest {
                    name: "invalid".into(),
                    ir: WatchProgram {
                        version: 1,
                        schedule: TaskSchedule::Interval { every_seconds: 60 },
                        steps: vec![TaskStep {
                            id: "s1".into(),
                            tool: TaskTool::GetState,
                            device: None,
                            command: None,
                            resource: None,
                            interface: None,
                            host: None,
                            destination: None,
                            scope: None,
                            count: None,
                            size: None,
                            df: None,
                            port: None,
                            params_json: Some("{invalid".into()),
                        }],
                        success_rules: vec![SuccessRule::NoError],
                        semantic_criterion: None,
                        notification: NotificationPolicy {
                            enabled: false,
                            on_failure: false,
                            on_condition_match: false,
                            message: String::new(),
                        },
                    },
                },
            },
        };
        let err = service.submit(command).unwrap_err();
        assert!(matches!(
            err,
            AppError::Failure {
                code: ErrorCode::InvalidInput,
                retryable: false,
                ..
            }
        ));
    }
}
