//! Typed scheduled task programs, execution records, proposals, commands, and queries.
use mikomai_app::watch::domain;

#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatchStatus {
    Enabled,
    Paused,
    Completed,
}
impl From<domain::WatchStatus> for WatchStatus {
    fn from(v: domain::WatchStatus) -> Self {
        match v {
            domain::WatchStatus::Enabled => Self::Enabled,
            domain::WatchStatus::Paused => Self::Paused,
            domain::WatchStatus::Completed => Self::Completed,
        }
    }
}
impl From<WatchStatus> for domain::WatchStatus {
    fn from(v: WatchStatus) -> Self {
        match v {
            WatchStatus::Enabled => Self::Enabled,
            WatchStatus::Paused => Self::Paused,
            WatchStatus::Completed => Self::Completed,
        }
    }
}

#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskTool {
    NetworkShow,
    GetState,
    FetchConfig,
    FetchRouting,
    FetchArp,
    SelfNetworkPing,
    SelfNetworkTraceroute,
    SelfNetworkRoute,
    SelfNetworkNdp,
    NetworkGetIpInfo,
    NetworkListSerialPorts,
    QueryState,
    DiffState,
    SelfNetworkTestConnection,
}
impl From<domain::TaskTool> for TaskTool {
    fn from(v: domain::TaskTool) -> Self {
        match v {
            domain::TaskTool::NetworkShow => Self::NetworkShow,
            domain::TaskTool::GetState => Self::GetState,
            domain::TaskTool::FetchConfig => Self::FetchConfig,
            domain::TaskTool::FetchRouting => Self::FetchRouting,
            domain::TaskTool::FetchArp => Self::FetchArp,
            domain::TaskTool::SelfNetworkPing => Self::SelfNetworkPing,
            domain::TaskTool::SelfNetworkTraceroute => Self::SelfNetworkTraceroute,
            domain::TaskTool::SelfNetworkRoute => Self::SelfNetworkRoute,
            domain::TaskTool::SelfNetworkNdp => Self::SelfNetworkNdp,
            domain::TaskTool::NetworkGetIpInfo => Self::NetworkGetIpInfo,
            domain::TaskTool::NetworkListSerialPorts => Self::NetworkListSerialPorts,
            domain::TaskTool::QueryState => Self::QueryState,
            domain::TaskTool::DiffState => Self::DiffState,
            domain::TaskTool::SelfNetworkTestConnection => Self::SelfNetworkTestConnection,
        }
    }
}
impl From<TaskTool> for domain::TaskTool {
    fn from(v: TaskTool) -> Self {
        match v {
            TaskTool::NetworkShow => Self::NetworkShow,
            TaskTool::GetState => Self::GetState,
            TaskTool::FetchConfig => Self::FetchConfig,
            TaskTool::FetchRouting => Self::FetchRouting,
            TaskTool::FetchArp => Self::FetchArp,
            TaskTool::SelfNetworkPing => Self::SelfNetworkPing,
            TaskTool::SelfNetworkTraceroute => Self::SelfNetworkTraceroute,
            TaskTool::SelfNetworkRoute => Self::SelfNetworkRoute,
            TaskTool::SelfNetworkNdp => Self::SelfNetworkNdp,
            TaskTool::NetworkGetIpInfo => Self::NetworkGetIpInfo,
            TaskTool::NetworkListSerialPorts => Self::NetworkListSerialPorts,
            TaskTool::QueryState => Self::QueryState,
            TaskTool::DiffState => Self::DiffState,
            TaskTool::SelfNetworkTestConnection => Self::SelfNetworkTestConnection,
        }
    }
}

#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(uniffi::Enum, Clone, Debug)]
pub enum TaskSchedule {
    Interval {
        every_seconds: u64,
    },
    Daily {
        hour: u8,
        minute: u8,
    },
    Weekly {
        weekdays: Vec<u8>,
        hour: u8,
        minute: u8,
    },
    Once {
        run_at: String,
    },
}
impl From<domain::TaskSchedule> for TaskSchedule {
    fn from(v: domain::TaskSchedule) -> Self {
        match v {
            domain::TaskSchedule::Interval { every_seconds } => Self::Interval { every_seconds },
            domain::TaskSchedule::Daily { hour, minute } => Self::Daily { hour, minute },
            domain::TaskSchedule::Weekly {
                weekdays,
                hour,
                minute,
            } => Self::Weekly {
                weekdays,
                hour,
                minute,
            },
            domain::TaskSchedule::Once { run_at } => Self::Once {
                run_at: run_at.to_rfc3339(),
            },
        }
    }
}
impl From<TaskSchedule> for domain::TaskSchedule {
    fn from(v: TaskSchedule) -> Self {
        match v {
            TaskSchedule::Interval { every_seconds } => Self::Interval { every_seconds },
            TaskSchedule::Daily { hour, minute } => Self::Daily { hour, minute },
            TaskSchedule::Weekly {
                weekdays,
                hour,
                minute,
            } => Self::Weekly {
                weekdays,
                hour,
                minute,
            },
            TaskSchedule::Once { run_at } => Self::Once {
                run_at: domain::parse_rfc3339_utc(&run_at),
            },
        }
    }
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct TaskStep {
    pub id: String,
    pub tool: TaskTool,
    pub device: Option<String>,
    pub command: Option<String>,
    pub resource: Option<String>,
    pub interface: Option<String>,
    pub host: Option<String>,
    pub destination: Option<String>,
    pub scope: Option<String>,
    pub count: Option<u32>,
    pub size: Option<u32>,
    pub df: Option<bool>,
    pub port: Option<u16>,
    pub params_json: Option<String>,
}
impl From<domain::TaskStep> for TaskStep {
    fn from(v: domain::TaskStep) -> Self {
        Self {
            id: v.id,
            tool: v.tool.into(),
            device: v.device,
            command: v.command,
            resource: v.resource,
            interface: v.interface,
            host: v.host,
            destination: v.destination,
            scope: v.scope,
            count: v.count,
            size: v.size,
            df: v.df,
            port: v.port,
            params_json: v.params.map(|p| p.to_string()),
        }
    }
}
impl TryFrom<TaskStep> for domain::TaskStep {
    type Error = crate::AppError;
    fn try_from(v: TaskStep) -> Result<Self, Self::Error> {
        let params = match v.params_json {
            Some(raw) if !raw.trim().is_empty() => Some(serde_json::from_str(&raw).map_err(
                |error| crate::AppError::Failure {
                    code: crate::ErrorCode::InvalidInput,
                    retryable: false,
                    user_message: format!("invalid task step params_json: {error}"),
                },
            )?),
            _ => None,
        };
        Ok(Self {
            id: v.id,
            tool: v.tool.into(),
            device: v.device,
            command: v.command,
            resource: v.resource,
            interface: v.interface,
            host: v.host,
            destination: v.destination,
            scope: v.scope,
            count: v.count,
            size: v.size,
            df: v.df,
            port: v.port,
            params,
        })
    }
}

#[derive(uniffi::Enum, Clone, Debug)]
pub enum SuccessRule {
    NoError,
    Contains {
        step_id: Option<String>,
        pattern: String,
        case_sensitive: bool,
    },
    NotContains {
        step_id: Option<String>,
        pattern: String,
        case_sensitive: bool,
    },
    NumericCompare {
        step_id: String,
        field: String,
        operator: WatchComparisonOperator,
        right: f64,
    },
}
impl From<domain::SuccessRule> for SuccessRule {
    fn from(v: domain::SuccessRule) -> Self {
        match v {
            domain::SuccessRule::NoError => Self::NoError,
            domain::SuccessRule::Contains {
                step_id,
                pattern,
                case_sensitive,
            } => Self::Contains {
                step_id,
                pattern,
                case_sensitive,
            },
            domain::SuccessRule::NotContains {
                step_id,
                pattern,
                case_sensitive,
            } => Self::NotContains {
                step_id,
                pattern,
                case_sensitive,
            },
            domain::SuccessRule::NumericCompare {
                step_id,
                field,
                operator,
                right,
            } => Self::NumericCompare {
                step_id,
                field,
                operator: operator.into(),
                right,
            },
        }
    }
}
impl From<SuccessRule> for domain::SuccessRule {
    fn from(v: SuccessRule) -> Self {
        match v {
            SuccessRule::NoError => Self::NoError,
            SuccessRule::Contains {
                step_id,
                pattern,
                case_sensitive,
            } => Self::Contains {
                step_id,
                pattern,
                case_sensitive,
            },
            SuccessRule::NotContains {
                step_id,
                pattern,
                case_sensitive,
            } => Self::NotContains {
                step_id,
                pattern,
                case_sensitive,
            },
            SuccessRule::NumericCompare {
                step_id,
                field,
                operator,
                right,
            } => Self::NumericCompare {
                step_id,
                field,
                operator: operator.into(),
                right,
            },
        }
    }
}

#[derive(uniffi::Enum, Clone, Debug)]
pub enum ParseOp {
    Grep {
        pattern: String,
        case_sensitive: bool,
        regex: bool,
        invert: bool,
    },
    Field {
        delimiter: Option<String>,
        index: u32,
    },
    RegexCapture {
        pattern: String,
        group: u32,
        case_sensitive: bool,
    },
    JsonField {
        path: String,
    },
    Line {
        index: u32,
    },
    Exists {
        true_value: Option<String>,
        false_value: Option<String>,
    },
    Count,
}
impl From<domain::ParseOp> for ParseOp {
    fn from(v: domain::ParseOp) -> Self {
        match v {
            domain::ParseOp::Grep {
                pattern,
                case_sensitive,
                regex,
                invert,
            } => Self::Grep {
                pattern,
                case_sensitive,
                regex,
                invert,
            },
            domain::ParseOp::Field { delimiter, index } => Self::Field {
                delimiter,
                index: index as u32,
            },
            domain::ParseOp::RegexCapture {
                pattern,
                group,
                case_sensitive,
            } => Self::RegexCapture {
                pattern,
                group: group as u32,
                case_sensitive,
            },
            domain::ParseOp::JsonField { path } => Self::JsonField { path },
            domain::ParseOp::Line { index } => Self::Line {
                index: index as u32,
            },
            domain::ParseOp::Exists {
                true_value,
                false_value,
            } => Self::Exists {
                true_value,
                false_value,
            },
            domain::ParseOp::Count => Self::Count,
        }
    }
}
impl From<ParseOp> for domain::ParseOp {
    fn from(v: ParseOp) -> Self {
        match v {
            ParseOp::Grep {
                pattern,
                case_sensitive,
                regex,
                invert,
            } => Self::Grep {
                pattern,
                case_sensitive,
                regex,
                invert,
            },
            ParseOp::Field { delimiter, index } => Self::Field {
                delimiter,
                index: index as usize,
            },
            ParseOp::RegexCapture {
                pattern,
                group,
                case_sensitive,
            } => Self::RegexCapture {
                pattern,
                group: group as usize,
                case_sensitive,
            },
            ParseOp::JsonField { path } => Self::JsonField { path },
            ParseOp::Line { index } => Self::Line {
                index: index as usize,
            },
            ParseOp::Exists {
                true_value,
                false_value,
            } => Self::Exists {
                true_value,
                false_value,
            },
            ParseOp::Count => Self::Count,
        }
    }
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct OutputExtractor {
    pub name: String,
    pub step_id: String,
    pub label: Option<String>,
    pub ops: Vec<ParseOp>,
    pub default_value: Option<String>,
    pub join_all: bool,
}
impl From<domain::OutputExtractor> for OutputExtractor {
    fn from(v: domain::OutputExtractor) -> Self {
        Self {
            name: v.name,
            step_id: v.step_id,
            label: v.label,
            ops: v.ops.into_iter().map(Into::into).collect(),
            default_value: v.default_value,
            join_all: v.join_all,
        }
    }
}
impl From<OutputExtractor> for domain::OutputExtractor {
    fn from(v: OutputExtractor) -> Self {
        Self {
            name: v.name,
            step_id: v.step_id,
            label: v.label,
            ops: v.ops.into_iter().map(Into::into).collect(),
            default_value: v.default_value,
            join_all: v.join_all,
        }
    }
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct ExtractedValue {
    pub name: String,
    pub label: Option<String>,
    pub value: String,
    pub matched: bool,
}
impl From<domain::ExtractedValue> for ExtractedValue {
    fn from(v: domain::ExtractedValue) -> Self {
        Self {
            name: v.name,
            label: v.label,
            value: v.value,
            matched: v.matched,
        }
    }
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct NotificationPolicy {
    pub enabled: bool,
    pub on_failure: bool,
    pub on_condition_match: bool,
    pub message: String,
}
impl From<domain::NotificationPolicy> for NotificationPolicy {
    fn from(v: domain::NotificationPolicy) -> Self {
        Self {
            enabled: v.enabled,
            on_failure: v.on_failure,
            on_condition_match: v.on_condition_match,
            message: v.message,
        }
    }
}
impl From<NotificationPolicy> for domain::NotificationPolicy {
    fn from(v: NotificationPolicy) -> Self {
        Self {
            enabled: v.enabled,
            on_failure: v.on_failure,
            on_condition_match: v.on_condition_match,
            message: v.message,
        }
    }
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct WatchProgram {
    pub version: u8,
    pub schedule: TaskSchedule,
    pub steps: Vec<TaskStep>,
    pub success_rules: Vec<SuccessRule>,
    pub semantic_criterion: Option<String>,
    pub extractors: Vec<OutputExtractor>,
    pub answer_template: Option<String>,
    pub notification: NotificationPolicy,
}
impl From<domain::ExecutionIr> for WatchProgram {
    fn from(v: domain::ExecutionIr) -> Self {
        Self {
            version: v.version,
            schedule: v.schedule.into(),
            steps: v.steps.into_iter().map(Into::into).collect(),
            success_rules: v.success_rules.into_iter().map(Into::into).collect(),
            semantic_criterion: v.semantic_criterion,
            extractors: v.extractors.into_iter().map(Into::into).collect(),
            answer_template: v.answer_template,
            notification: v.notification.into(),
        }
    }
}
impl TryFrom<WatchProgram> for domain::ExecutionIr {
    type Error = crate::AppError;
    fn try_from(v: WatchProgram) -> Result<Self, Self::Error> {
        Ok(Self {
            version: v.version,
            schedule: v.schedule.into(),
            steps: v
                .steps
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<_, _>>()?,
            success_rules: v.success_rules.into_iter().map(Into::into).collect(),
            semantic_criterion: v.semantic_criterion,
            extractors: v.extractors.into_iter().map(Into::into).collect(),
            answer_template: v.answer_template,
            notification: v.notification.into(),
        })
    }
}

#[derive(uniffi::Record, Clone, Debug)]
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
impl TryFrom<WatchCreateRequest> for domain::CreateWatchRequest {
    type Error = crate::AppError;
    fn try_from(v: WatchCreateRequest) -> Result<Self, Self::Error> {
        Ok(Self {
            name: v.name,
            ir: v.ir.try_into()?,
        })
    }
}

#[derive(uniffi::Record, Clone, Debug)]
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
impl TryFrom<WatchUpdateRequest> for domain::UpdateWatchRequest {
    type Error = crate::AppError;
    fn try_from(v: WatchUpdateRequest) -> Result<Self, Self::Error> {
        Ok(Self {
            name: v.name,
            ir: v.ir.try_into()?,
        })
    }
}

#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunOutcome {
    Succeeded,
    Failed,
    Indeterminate,
    Cancelled,
}
impl From<domain::RunOutcome> for RunOutcome {
    fn from(v: domain::RunOutcome) -> Self {
        match v {
            domain::RunOutcome::Succeeded => Self::Succeeded,
            domain::RunOutcome::Failed => Self::Failed,
            domain::RunOutcome::Indeterminate => Self::Indeterminate,
            domain::RunOutcome::Cancelled => Self::Cancelled,
        }
    }
}

#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum JudgmentSource {
    Deterministic,
    Nev,
}
impl From<domain::JudgmentSource> for JudgmentSource {
    fn from(v: domain::JudgmentSource) -> Self {
        match v {
            domain::JudgmentSource::Deterministic => Self::Deterministic,
            domain::JudgmentSource::Nev => Self::Nev,
        }
    }
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct StepRunRecord {
    pub step_id: String,
    pub tool: TaskTool,
    pub target: String,
    pub command: String,
    pub output: String,
    pub error: Option<String>,
    pub duration_ms: u64,
}
impl From<domain::StepRunRecord> for StepRunRecord {
    fn from(v: domain::StepRunRecord) -> Self {
        Self {
            step_id: v.step_id,
            tool: v.tool.into(),
            target: v.target,
            command: v.command,
            output: v.output,
            error: v.error,
            duration_ms: v.duration_ms,
        }
    }
}

#[derive(uniffi::Record, Clone, Debug)]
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

#[derive(uniffi::Record, Clone, Debug)]
pub struct WatchRunRecord {
    pub run_id: String,
    pub started_at: String,
    pub completed_at: String,
    pub outcome: RunOutcome,
    pub judgment_source: JudgmentSource,
    pub confidence: Option<f32>,
    pub judgment_reason: String,
    pub answer: Option<String>,
    pub extracted_values: Vec<ExtractedValue>,
    pub steps: Vec<StepRunRecord>,
    pub notifications: Vec<WatchNotification>,
    pub error: Option<String>,
}
impl From<domain::WatchRunRecord> for WatchRunRecord {
    fn from(v: domain::WatchRunRecord) -> Self {
        Self {
            run_id: v.run_id.to_string(),
            started_at: v.started_at.to_rfc3339(),
            completed_at: v.completed_at.to_rfc3339(),
            outcome: v.outcome.into(),
            judgment_source: v.judgment_source.into(),
            confidence: v.confidence,
            judgment_reason: v.judgment_reason,
            answer: v.answer,
            extracted_values: v.extracted_values.into_iter().map(Into::into).collect(),
            steps: v.steps.into_iter().map(Into::into).collect(),
            notifications: v.notifications.into_iter().map(Into::into).collect(),
            error: v.error,
        }
    }
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct WatchDefinition {
    pub id: String,
    pub name: String,
    pub status: WatchStatus,
    pub ir: WatchProgram,
    pub created_at: String,
    pub last_run_at: Option<String>,
    pub last_error: Option<String>,
    pub unread_notifications: u32,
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
            unread_notifications: v.unread_notifications,
            history: v.history.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(uniffi::Enum, Clone, Debug)]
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
    DeleteRun {
        id: String,
        run_id: String,
    },
    ClearUnread {
        id: String,
    },
}
impl TryFrom<WatchMutation> for mikomai_app::watch::WatchMutation {
    type Error = crate::AppError;
    fn try_from(v: WatchMutation) -> Result<Self, Self::Error> {
        Ok(match v {
            WatchMutation::Create { request } => Self::Create {
                request: request.try_into()?,
            },
            WatchMutation::Update { id, request } => Self::Update {
                id,
                request: request.try_into()?,
            },
            WatchMutation::SetEnabled { id, enabled } => Self::SetEnabled { id, enabled },
            WatchMutation::Delete { id } => Self::Delete { id },
            WatchMutation::DeleteRun { id, run_id } => Self::DeleteRun { id, run_id },
            WatchMutation::ClearUnread { id } => Self::ClearUnread { id },
        })
    }
}

#[derive(uniffi::Record, Clone, Debug)]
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

#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(uniffi::Record, Clone, Debug)]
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

#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskProposalAction {
    Create,
    Update,
    Pause,
    Resume,
    Delete,
}
impl From<domain::TaskProposalAction> for TaskProposalAction {
    fn from(v: domain::TaskProposalAction) -> Self {
        match v {
            domain::TaskProposalAction::Create => Self::Create,
            domain::TaskProposalAction::Update => Self::Update,
            domain::TaskProposalAction::Pause => Self::Pause,
            domain::TaskProposalAction::Resume => Self::Resume,
            domain::TaskProposalAction::Delete => Self::Delete,
        }
    }
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct TaskProposal {
    pub proposal_id: String,
    pub action: TaskProposalAction,
    pub task_id: Option<String>,
    pub name: String,
    pub ir: Option<WatchProgram>,
    pub summary: String,
}
impl From<domain::TaskProposal> for TaskProposal {
    fn from(v: domain::TaskProposal) -> Self {
        Self {
            proposal_id: v.proposal_id.to_string(),
            action: v.action.into(),
            task_id: v.task_id.map(|id| id.to_string()),
            name: v.name,
            ir: v.ir.map(Into::into),
            summary: v.summary,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_step(params_json: Option<&str>) -> TaskStep {
        TaskStep {
            id: "step-1".into(),
            tool: TaskTool::GetState,
            device: Some("router-1".into()),
            command: None,
            resource: Some("interfaces".into()),
            interface: Some("eth0".into()),
            host: None,
            destination: None,
            scope: None,
            count: Some(2),
            size: Some(64),
            df: Some(false),
            port: Some(22),
            params_json: params_json.map(str::to_owned),
        }
    }

    fn sample_program(params_json: Option<&str>) -> WatchProgram {
        WatchProgram {
            version: 1,
            schedule: TaskSchedule::Interval { every_seconds: 60 },
            steps: vec![sample_step(params_json)],
            success_rules: vec![SuccessRule::Contains {
                step_id: Some("step-1".into()),
                pattern: "up".into(),
                case_sensitive: false,
            }],
            semantic_criterion: Some("interface stays up".into()),
            extractors: vec![OutputExtractor {
                name: "state".into(),
                step_id: "step-1".into(),
                label: Some("状態".into()),
                ops: vec![
                    ParseOp::Grep {
                        pattern: "up".into(),
                        case_sensitive: false,
                        regex: false,
                        invert: false,
                    },
                    ParseOp::Exists {
                        true_value: Some("あり".into()),
                        false_value: Some("なし".into()),
                    },
                ],
                default_value: None,
                join_all: false,
            }],
            answer_template: Some("状態: {{state}}".into()),
            notification: NotificationPolicy {
                enabled: true,
                on_failure: true,
                on_condition_match: false,
                message: "alert".into(),
            },
        }
    }

    #[test]
    fn task_step_params_json_round_trips_and_rejects_invalid_json() {
        let parsed: domain::TaskStep = sample_step(Some(r#"{"key":"val","n":3}"#))
            .try_into()
            .unwrap();
        assert_eq!(
            parsed.params,
            Some(serde_json::json!({"key": "val", "n": 3}))
        );
        let round_tripped = TaskStep::from(parsed);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&round_tripped.params_json.unwrap()).unwrap(),
            serde_json::json!({"key": "val", "n": 3})
        );

        let none_step: domain::TaskStep = sample_step(None).try_into().unwrap();
        assert_eq!(none_step.params, None);
        let blank_step: domain::TaskStep = sample_step(Some("   ")).try_into().unwrap();
        assert_eq!(blank_step.params, None);

        for bad in ["{broken", "not-json"] {
            let err = domain::TaskStep::try_from(sample_step(Some(bad))).unwrap_err();
            assert!(matches!(
                err,
                crate::AppError::Failure {
                    code: crate::ErrorCode::InvalidInput,
                    retryable: false,
                    ..
                }
            ));
        }
    }

    #[test]
    fn watch_mutations_reject_invalid_params_json() {
        let create = WatchMutation::Create {
            request: WatchCreateRequest {
                name: "watch".into(),
                ir: sample_program(Some("{broken")),
            },
        };
        let Err(err) = mikomai_app::watch::WatchMutation::try_from(create) else {
            panic!("expected invalid params_json error for create");
        };
        assert!(matches!(
            err,
            crate::AppError::Failure {
                code: crate::ErrorCode::InvalidInput,
                retryable: false,
                ..
            }
        ));

        let update = WatchMutation::Update {
            id: "id-1".into(),
            request: WatchUpdateRequest {
                name: "watch".into(),
                ir: sample_program(Some("not-json")),
            },
        };
        let Err(err) = mikomai_app::watch::WatchMutation::try_from(update) else {
            panic!("expected invalid params_json error for update");
        };
        assert!(matches!(
            err,
            crate::AppError::Failure {
                code: crate::ErrorCode::InvalidInput,
                retryable: false,
                ..
            }
        ));
    }

    #[test]
    fn watch_enums_and_program_round_trip() {
        for status in [
            WatchStatus::Enabled,
            WatchStatus::Paused,
            WatchStatus::Completed,
        ] {
            let domain_status: domain::WatchStatus = status.into();
            assert_eq!(WatchStatus::from(domain_status), status);
        }
        for tool in [
            TaskTool::NetworkShow,
            TaskTool::GetState,
            TaskTool::FetchConfig,
            TaskTool::FetchRouting,
            TaskTool::FetchArp,
            TaskTool::SelfNetworkPing,
            TaskTool::SelfNetworkTraceroute,
            TaskTool::SelfNetworkRoute,
            TaskTool::SelfNetworkNdp,
            TaskTool::NetworkGetIpInfo,
            TaskTool::NetworkListSerialPorts,
            TaskTool::QueryState,
            TaskTool::DiffState,
            TaskTool::SelfNetworkTestConnection,
        ] {
            let domain_tool: domain::TaskTool = tool.into();
            assert_eq!(TaskTool::from(domain_tool), tool);
        }
        for op in [
            WatchComparisonOperator::Eq,
            WatchComparisonOperator::Ne,
            WatchComparisonOperator::Gt,
            WatchComparisonOperator::Gte,
            WatchComparisonOperator::Lt,
            WatchComparisonOperator::Lte,
        ] {
            let domain_op: domain::ComparisonOperator = op.into();
            assert_eq!(WatchComparisonOperator::from(domain_op), op);
        }
        let program = sample_program(Some(r#"{"timeout":5}"#));
        let domain_ir: domain::ExecutionIr = program.try_into().unwrap();
        let back = WatchProgram::from(domain_ir);
        assert_eq!(back.version, 1);
        assert_eq!(back.steps.len(), 1);
        assert!(back.notification.enabled);
        assert!(matches!(
            back.success_rules[0],
            SuccessRule::Contains { .. }
        ));
        assert_eq!(
            back.semantic_criterion.as_deref(),
            Some("interface stays up")
        );
    }
}
