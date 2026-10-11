//! Validated read-only watch programs and persisted definitions.
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WatchStatus {
    Enabled,
    Disabled,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PrimitiveName {
    GetState,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WatchResource {
    Cpu,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GetStateArgs {
    pub device: String,
    pub resource: WatchResource,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CallStep {
    pub id: String,
    pub call: PrimitiveName,
    pub args: GetStateArgs,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ComparisonOperator {
    Eq,
    Ne,
    Gt,
    Gte,
    Lt,
    Lte,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Reference {
    #[serde(rename = "ref")]
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NotificationArgs {
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NotificationAction {
    pub call: String,
    pub args: NotificationArgs,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Comparison {
    pub left: Reference,
    pub operator: ComparisonOperator,
    pub right: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WhenStep {
    pub when: Comparison,
    #[serde(rename = "then")]
    pub then_actions: Vec<NotificationAction>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ExecutionStep {
    Call(CallStep),
    When(WhenStep),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EverySchedule {
    pub every: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExecutionIr {
    pub version: u8,
    pub schedule: EverySchedule,
    pub steps: Vec<ExecutionStep>,
}

impl ExecutionIr {
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err("Only Execution IR version 1 is supported".into());
        }
        self.interval_seconds()?;
        let mut calls = HashMap::new();
        for step in &self.steps {
            match step {
                ExecutionStep::Call(call) => {
                    if call.id.trim().is_empty() || calls.insert(call.id.clone(), ()).is_some() {
                        return Err("Each call step requires a unique id".into());
                    }
                    if call.args.device.trim().is_empty() {
                        return Err("get_state requires a device".into());
                    }
                }
                ExecutionStep::When(condition) => {
                    let (id, field) = condition
                        .when
                        .left
                        .path
                        .split_once('.')
                        .ok_or("ref must have the form <step_id>.<field>")?;
                    if !calls.contains_key(id) || field != "usage" {
                        return Err("ref must point to an earlier CPU step's usage field".into());
                    }
                    if !condition.when.right.is_finite() {
                        return Err("comparison threshold must be a finite number".into());
                    }
                    if condition.then_actions.is_empty()
                        || condition.then_actions.iter().any(|action| {
                            action.call != "notify" || action.args.message.trim().is_empty()
                        })
                    {
                        return Err("when.then supports notify actions with a message".into());
                    }
                }
            }
        }
        if calls.is_empty() {
            Err("IR requires at least one call step".into())
        } else {
            Ok(())
        }
    }

    pub fn interval_seconds(&self) -> Result<u64, String> {
        let seconds = self
            .schedule
            .every
            .trim()
            .strip_suffix('s')
            .ok_or("schedule.every must use seconds, for example '60s'")?
            .parse::<u64>()
            .map_err(|_| "schedule.every must be a positive number of seconds")?;
        if seconds == 0 {
            return Err("schedule.every must be greater than zero".into());
        }
        if seconds > 59
            && seconds != 86_400
            && !(seconds % 3_600 == 0 && seconds / 3_600 < 24 && 24 % (seconds / 3_600) == 0)
            && !(seconds % 60 == 0 && seconds / 60 <= 59)
        {
            return Err(
                "schedule.every must map to a whole-minute, supported hourly, or daily interval"
                    .into(),
            );
        }
        Ok(seconds)
    }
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
