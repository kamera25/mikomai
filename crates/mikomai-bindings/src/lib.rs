//! The sole foreign-language boundary, generated for Swift and C# from this crate.
use std::sync::Arc;
uniffi::setup_scaffolding!();
#[derive(uniffi::Record)]
pub struct LegacyResult {
    pub status: i32,
    pub text: String,
}
#[uniffi::export(callback_interface)]
pub trait LegacyListener: Send + Sync {
    fn event(&self, kind: String, text: String, done: bool);
}
struct LegacySink(Arc<dyn LegacyListener>);
impl mikomai_app::owned_bridge::LegacyListener for LegacySink {
    fn event(&self, kind: String, text: String, done: bool) {
        self.0.event(kind, text, done);
    }
}
fn legacy_invoke(
    op: String,
    args: Vec<String>,
    listener: Option<Box<dyn LegacyListener>>,
) -> LegacyResult {
    let listener = listener.map(|l| {
        Arc::new(LegacySink(Arc::from(l))) as Arc<dyn mikomai_app::owned_bridge::LegacyListener>
    });
    match mikomai_app::owned_bridge::invoke(&op, &args, listener) {
        Ok(text) => LegacyResult { status: 0, text },
        Err(text) => LegacyResult { status: 1, text },
    }
}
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

#[derive(uniffi::Enum)]
pub enum Command {
    Chat {
        request: ChatRequest,
    },
    ReadDevice {
        target: String,
        commands: Vec<String>,
        timeout_seconds: u32,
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

#[derive(uniffi::Record, Clone)]
pub struct TaskEvent {
    pub task_id: String,
    pub seq: u64,
    pub version: u32,
    pub kind: TaskEventKind,
    pub payload: String,
}
impl From<mikomai_app::api::TaskEvent> for TaskEvent {
    fn from(e: mikomai_app::api::TaskEvent) -> Self {
        Self {
            task_id: e.task_id,
            seq: e.seq,
            version: e.version,
            kind: e.kind.into(),
            payload: e.payload,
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
#[derive(uniffi::Enum)]
pub enum Query {
    Task { task_id: String },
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
    pub fn legacy_invoke(
        &self,
        op: String,
        args: Vec<String>,
        listener: Option<Box<dyn LegacyListener>>,
    ) -> LegacyResult {
        self.engine.with_scope(|| legacy_invoke(op, args, listener))
    }
    pub fn submit(&self, command: Command) -> Result<String, AppError> {
        use mikomai_app::api::Command as C;
        let command = match command {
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
            Command::ExecuteApproved { plan_id, plan_hash } => {
                C::ExecuteApproved { plan_id, plan_hash }
            }
            Command::Contract { fixture_json } => C::Contract { fixture_json },
        };
        self.engine.submit(command).map_err(AppError::from)
    }
    pub fn query(&self, query: Query) -> Result<Snapshot, AppError> {
        let Query::Task { task_id } = query;
        let s = self.engine.query(&task_id).map_err(AppError::from)?;
        Ok(Snapshot {
            task_id: s.task_id,
            state: s.state.into(),
            seq: s.seq,
            result: s.result,
            events: s.events.into_iter().map(Into::into).collect(),
        })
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
