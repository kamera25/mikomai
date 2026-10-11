//! Typed watch programs, commands and query/event records.
use mikomai_app::watch::domain;

#[derive(uniffi::Enum, Clone)]
pub enum WatchStatus {
    Enabled,
    Disabled,
}
impl From<domain::WatchStatus> for WatchStatus {
    fn from(v: domain::WatchStatus) -> Self {
        match v {
            domain::WatchStatus::Enabled => Self::Enabled,
            domain::WatchStatus::Disabled => Self::Disabled,
        }
    }
}
impl From<WatchStatus> for domain::WatchStatus {
    fn from(v: WatchStatus) -> Self {
        match v {
            WatchStatus::Enabled => Self::Enabled,
            WatchStatus::Disabled => Self::Disabled,
        }
    }
}
#[derive(uniffi::Enum, Clone)]
pub enum WatchPrimitive {
    GetState,
}
impl From<domain::PrimitiveName> for WatchPrimitive {
    fn from(v: domain::PrimitiveName) -> Self {
        match v {
            domain::PrimitiveName::GetState => Self::GetState,
        }
    }
}
impl From<WatchPrimitive> for domain::PrimitiveName {
    fn from(v: WatchPrimitive) -> Self {
        match v {
            WatchPrimitive::GetState => Self::GetState,
        }
    }
}
#[derive(uniffi::Enum, Clone)]
pub enum WatchResource {
    Cpu,
}
impl From<domain::WatchResource> for WatchResource {
    fn from(v: domain::WatchResource) -> Self {
        match v {
            domain::WatchResource::Cpu => Self::Cpu,
        }
    }
}
impl From<WatchResource> for domain::WatchResource {
    fn from(v: WatchResource) -> Self {
        match v {
            WatchResource::Cpu => Self::Cpu,
        }
    }
}
#[derive(uniffi::Enum, Clone)]
pub enum WatchComparisonOperator {
    Eq,
    Ne,
    Gt,
    Gte,
    Lt,
    Lte,
}
impl From<domain::ComparisonOperator> for WatchComparisonOperator {
    fn from(v: domain::ComparisonOperator) -> Self {
        match v {
            domain::ComparisonOperator::Eq => Self::Eq,
            domain::ComparisonOperator::Ne => Self::Ne,
            domain::ComparisonOperator::Gt => Self::Gt,
            domain::ComparisonOperator::Gte => Self::Gte,
            domain::ComparisonOperator::Lt => Self::Lt,
            domain::ComparisonOperator::Lte => Self::Lte,
        }
    }
}
impl From<WatchComparisonOperator> for domain::ComparisonOperator {
    fn from(v: WatchComparisonOperator) -> Self {
        match v {
            WatchComparisonOperator::Eq => Self::Eq,
            WatchComparisonOperator::Ne => Self::Ne,
            WatchComparisonOperator::Gt => Self::Gt,
            WatchComparisonOperator::Gte => Self::Gte,
            WatchComparisonOperator::Lt => Self::Lt,
            WatchComparisonOperator::Lte => Self::Lte,
        }
    }
}
#[derive(uniffi::Record, Clone)]
pub struct WatchStateArgs {
    pub device: String,
    pub resource: WatchResource,
}
impl From<domain::GetStateArgs> for WatchStateArgs {
    fn from(v: domain::GetStateArgs) -> Self {
        Self {
            device: v.device,
            resource: v.resource.into(),
        }
    }
}
impl From<WatchStateArgs> for domain::GetStateArgs {
    fn from(v: WatchStateArgs) -> Self {
        Self {
            device: v.device,
            resource: v.resource.into(),
        }
    }
}
#[derive(uniffi::Record, Clone)]
pub struct WatchCallStep {
    pub id: String,
    pub call: WatchPrimitive,
    pub args: WatchStateArgs,
}
impl From<domain::CallStep> for WatchCallStep {
    fn from(v: domain::CallStep) -> Self {
        Self {
            id: v.id,
            call: v.call.into(),
            args: v.args.into(),
        }
    }
}
impl From<WatchCallStep> for domain::CallStep {
    fn from(v: WatchCallStep) -> Self {
        Self {
            id: v.id,
            call: v.call.into(),
            args: v.args.into(),
        }
    }
}
#[derive(uniffi::Record, Clone)]
pub struct WatchReference {
    pub path: String,
}
impl From<domain::Reference> for WatchReference {
    fn from(v: domain::Reference) -> Self {
        Self { path: v.path }
    }
}
impl From<WatchReference> for domain::Reference {
    fn from(v: WatchReference) -> Self {
        Self { path: v.path }
    }
}
#[derive(uniffi::Record, Clone)]
pub struct WatchNotificationArgs {
    pub message: String,
}
impl From<domain::NotificationArgs> for WatchNotificationArgs {
    fn from(v: domain::NotificationArgs) -> Self {
        Self { message: v.message }
    }
}
impl From<WatchNotificationArgs> for domain::NotificationArgs {
    fn from(v: WatchNotificationArgs) -> Self {
        Self { message: v.message }
    }
}
#[derive(uniffi::Record, Clone)]
pub struct WatchNotificationAction {
    pub call: String,
    pub args: WatchNotificationArgs,
}
impl From<domain::NotificationAction> for WatchNotificationAction {
    fn from(v: domain::NotificationAction) -> Self {
        Self {
            call: v.call,
            args: v.args.into(),
        }
    }
}
impl From<WatchNotificationAction> for domain::NotificationAction {
    fn from(v: WatchNotificationAction) -> Self {
        Self {
            call: v.call,
            args: v.args.into(),
        }
    }
}
#[derive(uniffi::Record, Clone)]
pub struct WatchComparison {
    pub left: WatchReference,
    pub operator: WatchComparisonOperator,
    pub right: f64,
}
impl From<domain::Comparison> for WatchComparison {
    fn from(v: domain::Comparison) -> Self {
        Self {
            left: v.left.into(),
            operator: v.operator.into(),
            right: v.right,
        }
    }
}
impl From<WatchComparison> for domain::Comparison {
    fn from(v: WatchComparison) -> Self {
        Self {
            left: v.left.into(),
            operator: v.operator.into(),
            right: v.right,
        }
    }
}
#[derive(uniffi::Record, Clone)]
pub struct WatchWhenStep {
    pub when: WatchComparison,
    pub then_actions: Vec<WatchNotificationAction>,
}
impl From<domain::WhenStep> for WatchWhenStep {
    fn from(v: domain::WhenStep) -> Self {
        Self {
            when: v.when.into(),
            then_actions: v.then_actions.into_iter().map(Into::into).collect(),
        }
    }
}
impl From<WatchWhenStep> for domain::WhenStep {
    fn from(v: WatchWhenStep) -> Self {
        Self {
            when: v.when.into(),
            then_actions: v.then_actions.into_iter().map(Into::into).collect(),
        }
    }
}
#[derive(uniffi::Record, Clone)]
pub struct WatchSchedule {
    pub every: String,
}
impl From<domain::EverySchedule> for WatchSchedule {
    fn from(v: domain::EverySchedule) -> Self {
        Self { every: v.every }
    }
}
impl From<WatchSchedule> for domain::EverySchedule {
    fn from(v: WatchSchedule) -> Self {
        Self { every: v.every }
    }
}
#[derive(uniffi::Record, Clone)]
pub struct WatchProgram {
    pub version: u8,
    pub schedule: WatchSchedule,
    pub steps: Vec<WatchStep>,
}
impl From<domain::ExecutionIr> for WatchProgram {
    fn from(v: domain::ExecutionIr) -> Self {
        Self {
            version: v.version,
            schedule: v.schedule.into(),
            steps: v.steps.into_iter().map(Into::into).collect(),
        }
    }
}
impl From<WatchProgram> for domain::ExecutionIr {
    fn from(v: WatchProgram) -> Self {
        Self {
            version: v.version,
            schedule: v.schedule.into(),
            steps: v.steps.into_iter().map(Into::into).collect(),
        }
    }
}
#[derive(uniffi::Record, Clone)]
pub struct WatchCreateRequest {
    pub name: String,
    pub ir: WatchProgram,
}
impl From<domain::CreateWatchRequest> for WatchCreateRequest {
    fn from(v: domain::CreateWatchRequest) -> Self {
        Self {
            name: v.name,
            ir: v.ir.into(),
        }
    }
}
impl From<WatchCreateRequest> for domain::CreateWatchRequest {
    fn from(v: WatchCreateRequest) -> Self {
        Self {
            name: v.name,
            ir: v.ir.into(),
        }
    }
}
#[derive(uniffi::Record, Clone)]
pub struct WatchUpdateRequest {
    pub name: String,
    pub ir: WatchProgram,
}
impl From<domain::UpdateWatchRequest> for WatchUpdateRequest {
    fn from(v: domain::UpdateWatchRequest) -> Self {
        Self {
            name: v.name,
            ir: v.ir.into(),
        }
    }
}
impl From<WatchUpdateRequest> for domain::UpdateWatchRequest {
    fn from(v: WatchUpdateRequest) -> Self {
        Self {
            name: v.name,
            ir: v.ir.into(),
        }
    }
}
#[derive(uniffi::Record, Clone)]
pub struct WatchNotification {
    pub watch_id: String,
    pub message: String,
    pub emitted_at: String,
}
impl From<domain::WatchNotification> for WatchNotification {
    fn from(v: domain::WatchNotification) -> Self {
        Self {
            watch_id: v.watch_id.to_string(),
            message: v.message,
            emitted_at: v.emitted_at.to_rfc3339(),
        }
    }
}
#[derive(uniffi::Record, Clone)]
pub struct WatchRunRecord {
    pub run_id: String,
    pub started_at: String,
    pub completed_at: String,
    pub notifications: Vec<WatchNotification>,
    pub error: Option<String>,
}
impl From<domain::WatchRunRecord> for WatchRunRecord {
    fn from(v: domain::WatchRunRecord) -> Self {
        Self {
            run_id: v.run_id.to_string(),
            started_at: v.started_at.to_rfc3339(),
            completed_at: v.completed_at.to_rfc3339(),
            notifications: v.notifications.into_iter().map(Into::into).collect(),
            error: v.error,
        }
    }
}
#[derive(uniffi::Record, Clone)]
pub struct WatchDefinition {
    pub id: String,
    pub name: String,
    pub status: WatchStatus,
    pub ir: WatchProgram,
    pub created_at: String,
    pub last_run_at: Option<String>,
    pub last_error: Option<String>,
    pub history: Vec<WatchRunRecord>,
}
impl From<domain::WatchDefinition> for WatchDefinition {
    fn from(v: domain::WatchDefinition) -> Self {
        Self {
            id: v.id.to_string(),
            name: v.name,
            status: v.status.into(),
            ir: v.ir.into(),
            created_at: v.created_at.to_rfc3339(),
            last_run_at: v.last_run_at.map(|t| t.to_rfc3339()),
            last_error: v.last_error,
            history: v.history.into_iter().map(Into::into).collect(),
        }
    }
}
#[derive(uniffi::Enum, Clone)]
pub enum WatchStep {
    Probe { record: WatchCallStep },
    Condition { record: WatchWhenStep },
}
impl From<domain::ExecutionStep> for WatchStep {
    fn from(v: domain::ExecutionStep) -> Self {
        match v {
            domain::ExecutionStep::Call(v) => Self::Probe { record: v.into() },
            domain::ExecutionStep::When(v) => Self::Condition { record: v.into() },
        }
    }
}
impl From<WatchStep> for domain::ExecutionStep {
    fn from(v: WatchStep) -> Self {
        match v {
            WatchStep::Probe { record } => Self::Call(record.into()),
            WatchStep::Condition { record } => Self::When(record.into()),
        }
    }
}
#[derive(uniffi::Enum, Clone)]
pub enum WatchMutation {
    Create {
        request: WatchCreateRequest,
    },
    Update {
        id: String,
        request: WatchUpdateRequest,
    },
    SetEnabled {
        id: String,
        enabled: bool,
    },
    Delete {
        id: String,
    },
}
impl From<WatchMutation> for mikomai_app::watch::WatchMutation {
    fn from(v: WatchMutation) -> Self {
        match v {
            WatchMutation::Create { request } => Self::Create {
                request: request.into(),
            },
            WatchMutation::Update { id, request } => Self::Update {
                id,
                request: request.into(),
            },
            WatchMutation::SetEnabled { id, enabled } => Self::SetEnabled { id, enabled },
            WatchMutation::Delete { id } => Self::Delete { id },
        }
    }
}
#[derive(uniffi::Record, Clone)]
pub struct WatchChangeRecord {
    pub id: String,
    pub definition: Option<WatchDefinition>,
}
impl From<mikomai_app::watch::WatchChangeRecord> for WatchChangeRecord {
    fn from(v: mikomai_app::watch::WatchChangeRecord) -> Self {
        Self {
            id: v.id,
            definition: v.definition.map(Into::into),
        }
    }
}

#[derive(uniffi::Enum, Clone)]
pub enum WatchRunOutcome {
    Completed,
    Failed,
    Cancelled,
    Skipped,
}
impl From<mikomai_app::watch::WatchRunOutcome> for WatchRunOutcome {
    fn from(v: mikomai_app::watch::WatchRunOutcome) -> Self {
        use mikomai_app::watch::WatchRunOutcome as V;
        match v {
            V::Completed => Self::Completed,
            V::Failed => Self::Failed,
            V::Cancelled => Self::Cancelled,
            V::Skipped => Self::Skipped,
        }
    }
}
#[derive(uniffi::Record, Clone)]
pub struct WatchRunResult {
    pub watch_id: String,
    pub outcome: WatchRunOutcome,
    pub record: Option<WatchRunRecord>,
}
impl From<mikomai_app::watch::WatchRunResult> for WatchRunResult {
    fn from(v: mikomai_app::watch::WatchRunResult) -> Self {
        Self {
            watch_id: v.watch_id,
            outcome: v.outcome.into(),
            record: v.record.map(Into::into),
        }
    }
}
