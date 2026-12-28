use super::parse_ir::{validate_extractors, ExtractedValue, OutputExtractor};
use super::step::TaskStep;
use crate::error::{CoreError, CoreResult};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WatchStatus {
    Enabled,
    Paused,
    Completed,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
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

impl TaskTool {
    pub fn wire_name(self) -> &'static str {
        match self {
            Self::NetworkShow => "network_show",
            Self::GetState => "get_state",
            Self::FetchConfig => "fetch_config",
            Self::FetchRouting => "fetch_routing",
            Self::FetchArp => "fetch_arp",
            Self::SelfNetworkPing => "self_network_ping",
            Self::SelfNetworkTraceroute => "self_network_traceroute",
            Self::SelfNetworkRoute => "self_network_route",
            Self::SelfNetworkNdp => "self_network_ndp",
            Self::NetworkGetIpInfo => "network_get_ip_info",
            Self::NetworkListSerialPorts => "network_list_serial_ports",
            Self::QueryState => "query_state",
            Self::DiffState => "diff_state",
            Self::SelfNetworkTestConnection => "self_network_test_connection",
        }
    }

    pub fn from_wire_name(name: &str) -> Option<Self> {
        match name.trim() {
            "network_show" => Some(Self::NetworkShow),
            "get_state" => Some(Self::GetState),
            "fetch_config" => Some(Self::FetchConfig),
            "fetch_routing" => Some(Self::FetchRouting),
            "fetch_arp" => Some(Self::FetchArp),
            "self_network_ping" => Some(Self::SelfNetworkPing),
            "self_network_traceroute" => Some(Self::SelfNetworkTraceroute),
            "self_network_route" => Some(Self::SelfNetworkRoute),
            "self_network_ndp" => Some(Self::SelfNetworkNdp),
            "network_get_ip_info" => Some(Self::NetworkGetIpInfo),
            "network_list_serial_ports" => Some(Self::NetworkListSerialPorts),
            "query_state" => Some(Self::QueryState),
            "diff_state" => Some(Self::DiffState),
            "self_network_test_connection" | "self_network_test_net_connection" => {
                Some(Self::SelfNetworkTestConnection)
            }
            _ => None,
        }
    }

    pub fn requires_device(self) -> bool {
        matches!(
            self,
            Self::NetworkShow
                | Self::GetState
                | Self::FetchConfig
                | Self::FetchRouting
                | Self::FetchArp
        )
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ComparisonOperator {
    Eq,
    Ne,
    Gt,
    Gte,
    Lt,
    Lte,
}

impl ComparisonOperator {
    pub fn evaluate(self, left: f64, right: f64) -> bool {
        match self {
            Self::Eq => left == right,
            Self::Ne => left != right,
            Self::Gt => left > right,
            Self::Gte => left >= right,
            Self::Lt => left < right,
            Self::Lte => left <= right,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TaskSchedule {
    Interval {
        every_seconds: u64,
    },
    Daily {
        hour: u8,
        minute: u8,
    },
    Weekly {
        /// 0 = Sunday ..= 6 = Saturday (local timezone).
        weekdays: Vec<u8>,
        hour: u8,
        minute: u8,
    },
    Once {
        run_at: DateTime<Utc>,
    },
}

impl TaskSchedule {
    pub fn validate(&self) -> CoreResult<()> {
        match self {
            Self::Interval { every_seconds } => {
                if *every_seconds == 0 {
                    return Err(CoreError::internal(
                        "schedule interval must be greater than zero",
                    ));
                }
                Ok(())
            }
            Self::Daily { hour, minute } => {
                if *hour > 23 || *minute > 59 {
                    return Err(CoreError::internal(
                        "daily schedule requires hour 0..=23 and minute 0..=59",
                    ));
                }
                Ok(())
            }
            Self::Weekly {
                weekdays,
                hour,
                minute,
            } => {
                if *hour > 23 || *minute > 59 {
                    return Err(CoreError::internal(
                        "weekly schedule requires hour 0..=23 and minute 0..=59",
                    ));
                }
                if weekdays.is_empty() || weekdays.iter().any(|d| *d > 6) {
                    return Err(CoreError::internal(
                        "weekly schedule requires weekdays in 0..=6 (Sun..=Sat)",
                    ));
                }
                Ok(())
            }
            Self::Once { .. } => Ok(()),
        }
    }

    pub fn is_one_shot(&self) -> bool {
        matches!(self, Self::Once { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SuccessRule {
    NoError,
    Contains {
        step_id: Option<String>,
        pattern: String,
        #[serde(default)]
        case_sensitive: bool,
    },
    NotContains {
        step_id: Option<String>,
        pattern: String,
        #[serde(default)]
        case_sensitive: bool,
    },
    NumericCompare {
        step_id: String,
        field: String,
        operator: ComparisonOperator,
        right: f64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NotificationPolicy {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub on_failure: bool,
    #[serde(default)]
    pub on_condition_match: bool,
    #[serde(default)]
    pub message: String,
}

fn default_true() -> bool {
    true
}

impl Default for NotificationPolicy {
    fn default() -> Self {
        Self {
            enabled: false,
            on_failure: true,
            on_condition_match: false,
            message: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExecutionIr {
    pub version: u8,
    pub schedule: TaskSchedule,
    pub steps: Vec<TaskStep>,
    #[serde(default)]
    pub success_rules: Vec<SuccessRule>,
    #[serde(default)]
    pub semantic_criterion: Option<String>,
    #[serde(default)]
    pub extractors: Vec<OutputExtractor>,
    #[serde(default)]
    pub answer_template: Option<String>,
    #[serde(default)]
    pub notification: NotificationPolicy,
}

impl ExecutionIr {
    pub fn validate(&self) -> CoreResult<()> {
        if self.version != 1 {
            return Err(CoreError::internal(
                "Only Execution IR version 1 is supported",
            ));
        }
        self.schedule.validate()?;
        if self.steps.is_empty() {
            return Err(CoreError::internal("Task IR requires at least one step"));
        }
        let mut step_ids = HashSet::new();
        for step in &self.steps {
            step.validate()?;
            if !step_ids.insert(step.id.clone()) {
                return Err(CoreError::internal(format!(
                    "Duplicate step id '{}'",
                    step.id
                )));
            }
        }
        for rule in &self.success_rules {
            match rule {
                SuccessRule::NoError => {}
                SuccessRule::Contains {
                    step_id, pattern, ..
                }
                | SuccessRule::NotContains {
                    step_id, pattern, ..
                } => {
                    if pattern.is_empty() {
                        return Err(CoreError::internal("text rule pattern cannot be empty"));
                    }
                    if let Some(id) = step_id {
                        if !step_ids.contains(id) {
                            return Err(CoreError::internal(format!(
                                "rule references unknown step id '{id}'"
                            )));
                        }
                    }
                }
                SuccessRule::NumericCompare {
                    step_id,
                    field,
                    right,
                    ..
                } => {
                    if !step_ids.contains(step_id) {
                        return Err(CoreError::internal(format!(
                            "rule references unknown step id '{step_id}'"
                        )));
                    }
                    if field.trim().is_empty() {
                        return Err(CoreError::internal(
                            "numeric_compare rule requires a field name",
                        ));
                    }
                    if !right.is_finite() {
                        return Err(CoreError::internal(
                            "numeric_compare threshold must be finite",
                        ));
                    }
                }
            }
        }
        validate_extractors(&self.extractors, self.answer_template.as_deref(), &step_ids)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RunOutcome {
    Succeeded,
    Failed,
    Indeterminate,
    Cancelled,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JudgmentSource {
    Deterministic,
    Nev,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepRunRecord {
    pub step_id: String,
    pub tool: TaskTool,
    pub target: String,
    pub command: String,
    pub output: String,
    pub error: Option<String>,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchNotification {
    pub watch_id: Uuid,
    pub message: String,
    pub emitted_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchRunRecord {
    pub run_id: Uuid,
    pub started_at: DateTime<Utc>,
    pub completed_at: DateTime<Utc>,
    pub outcome: RunOutcome,
    pub judgment_source: JudgmentSource,
    pub confidence: Option<f32>,
    pub judgment_reason: String,
    #[serde(default)]
    pub answer: Option<String>,
    #[serde(default)]
    pub extracted_values: Vec<ExtractedValue>,
    #[serde(default)]
    pub steps: Vec<StepRunRecord>,
    #[serde(default)]
    pub notifications: Vec<WatchNotification>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchDefinition {
    pub id: Uuid,
    pub name: String,
    pub status: WatchStatus,
    pub ir: ExecutionIr,
    pub created_at: DateTime<Utc>,
    pub last_run_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
    #[serde(default)]
    pub unread_notifications: u32,
    #[serde(default)]
    pub history: Vec<WatchRunRecord>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateWatchRequest {
    pub name: String,
    pub ir: ExecutionIr,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateWatchRequest {
    pub name: String,
    pub ir: ExecutionIr,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TaskProposalAction {
    Create,
    Update,
    Pause,
    Resume,
    Delete,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskProposal {
    pub proposal_id: Uuid,
    pub action: TaskProposalAction,
    pub task_id: Option<Uuid>,
    pub name: String,
    pub ir: Option<ExecutionIr>,
    pub summary: String,
}

/// Deterministic evaluation outcome before any Nev fallback.
#[derive(Debug, Clone, PartialEq)]
pub enum DeterministicEvaluation {
    Decided {
        outcome: RunOutcome,
        condition_matched: bool,
        reason: String,
    },
    NeedsNev {
        reason: String,
    },
}
