//! Public command, event, lifecycle state, snapshot, and listener types.
use crate::event_kind::TaskEventKind;
use crate::event_payload::TaskEventPayload;
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Command {
    StartWatch,
    StopWatch,
    RunWatch {
        watch_id: String,
    },
    MutateWatch {
        mutation: crate::watch::WatchMutation,
    },
    UpdateCredentials {
        update: crate::credentials::CredentialUpdate,
    },
    UpdateSnmpCredentials {
        update: crate::credentials::SnmpCredentialUpdate,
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
    RejectOperation {
        plan_id: String,
        plan_hash: String,
    },
    DeleteAgentTask {
        task_id: String,
    },
    DeleteAllAgentTasks,
    PruneFactIntent {
        retention_sec: i64,
        keep_snapshots_per_key: u32,
    },
    InstallMib {
        path: String,
        vendor: String,
    },
    DeleteMib {
        name: String,
    },
    RerunAgentTaskDeterministic {
        task_id: String,
    },
    RegisterTaskFromAgentHistory {
        task_id: String,
        schedule_text: String,
    },
    ConfigureModel {
        configuration: crate::model::ModelConfiguration,
    },
    SaveSettings {
        settings: crate::settings::SettingsRecord,
    },
    SaveSessions {
        state: crate::sessions::SessionStateRecord,
    },
    SaveConnections {
        connections: Vec<crate::connections::ConnectionRecord>,
    },
    Chat {
        request: crate::chat_input::ChatRequest,
    },
    ResumeTask {
        request: crate::chat_input::ChatRequest,
        task_id: String,
        saved: bool,
    },
    ReadDevice {
        target: String,
        commands: Vec<String>,
        timeout_seconds: u32,
    },
    TestConnection {
        request: crate::connections::ConnectionTestRequest,
    },
    ExecuteApproved {
        plan_id: String,
        plan_hash: String,
    },
    Contract {
        fixture_json: String,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TaskEvent {
    pub task_id: String,
    pub seq: u64,
    #[serde(deserialize_with = "deserialize_event_version")]
    pub version: u32,
    pub kind: TaskEventKind,
    pub payload: TaskEventPayload,
}
fn deserialize_event_version<'de, D: serde::Deserializer<'de>>(
    decoder: D,
) -> Result<u32, D::Error> {
    let version = u32::deserialize(decoder)?;
    if version == 2 {
        Ok(version)
    } else {
        Err(serde::de::Error::custom(format!(
            "unsupported TaskEvent version: {version}"
        )))
    }
}

/// Stable task lifecycle shared by native clients and the durable journal.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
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
impl TaskState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::WaitingDevice => "waiting_device",
            Self::AwaitingUser => "awaiting_user",
            Self::AwaitingApproval => "awaiting_approval",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Unknown => "unknown",
        }
    }
    pub fn from_event(kind: TaskEventKind) -> Option<Self> {
        Some(match kind {
            TaskEventKind::Queued => Self::Queued,
            TaskEventKind::Running => Self::Running,
            TaskEventKind::WaitingDevice => Self::WaitingDevice,
            TaskEventKind::AwaitingUser => Self::AwaitingUser,
            TaskEventKind::AwaitingApproval => Self::AwaitingApproval,
            TaskEventKind::Completed => Self::Completed,
            TaskEventKind::Failed => Self::Failed,
            TaskEventKind::Cancelled => Self::Cancelled,
            TaskEventKind::Unknown => Self::Unknown,
            _ => return None,
        })
    }
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Completed | Self::Failed | Self::Cancelled | Self::Unknown
        )
    }
}
/// Typed interpretation of a task's current result/outcome so callers do not
/// have to guess semantics from `Snapshot.result` strings alone.
#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TaskOutcome {
    Pending,
    Completed { text: String },
    AwaitingUser { prompt: String },
    AwaitingApproval { message: String },
    WaitingDevice { message: String },
    Failed { message: String },
    Cancelled { message: String },
    Unknown { message: String },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snapshot {
    pub task_id: String,
    pub state: TaskState,
    pub seq: u64,
    pub result: String,
    pub events: Vec<TaskEvent>,
}
impl Snapshot {
    pub fn outcome(&self) -> TaskOutcome {
        match self.state {
            TaskState::Queued | TaskState::Running => TaskOutcome::Pending,
            TaskState::WaitingDevice => TaskOutcome::WaitingDevice {
                message: self.result.clone(),
            },
            TaskState::AwaitingUser => TaskOutcome::AwaitingUser {
                prompt: self.result.clone(),
            },
            TaskState::AwaitingApproval => TaskOutcome::AwaitingApproval {
                message: self.result.clone(),
            },
            TaskState::Completed => TaskOutcome::Completed {
                text: self.result.clone(),
            },
            TaskState::Failed => TaskOutcome::Failed {
                message: self.result.clone(),
            },
            TaskState::Cancelled => TaskOutcome::Cancelled {
                message: self.result.clone(),
            },
            TaskState::Unknown => TaskOutcome::Unknown {
                message: self.result.clone(),
            },
        }
    }
}
pub trait EventListener: Send + Sync {
    fn on_event(&self, event: TaskEvent);
}
