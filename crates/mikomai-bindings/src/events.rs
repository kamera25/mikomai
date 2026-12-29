// Task event kinds, structured payloads, lifecycle states, and snapshots.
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
    EmbeddingFallback,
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
            K::EmbeddingFallback => Self::EmbeddingFallback,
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
#[derive(uniffi::Record, Clone)]
pub struct ChoicePrompt {
    pub task_id: String,
    pub text: String,
    pub options: Vec<String>,
}
impl From<mikomai_app::event_payload::ChoicePrompt> for ChoicePrompt {
    fn from(v: mikomai_app::event_payload::ChoicePrompt) -> Self {
        Self {
            task_id: v.task_id,
            text: v.text,
            options: v.options,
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
    Choice { prompt: ChoicePrompt },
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
            P::Choice { prompt } => Self::Choice {
                prompt: prompt.into(),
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
