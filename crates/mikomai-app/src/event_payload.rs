//! Structured event bodies. Legacy JSON/prefix decoding ends at this boundary.
use crate::event_kind::TaskEventKind;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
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
impl From<serde_json::Value> for StructuredValue {
    fn from(v: serde_json::Value) -> Self {
        use serde_json::Value as V;
        match v {
            V::Null => Self::Null,
            V::Bool(value) => Self::Boolean { value },
            V::String(value) => Self::Text { value },
            V::Number(n) => {
                if let Some(value) = n.as_i64() {
                    Self::Integer { value }
                } else if let Some(value) = n.as_u64() {
                    Self::Unsigned { value }
                } else {
                    Self::Float {
                        value: n.as_f64().expect("finite JSON number"),
                    }
                }
            }
            V::Array(items) => Self::Array {
                items: items.into_iter().map(Self::from).collect(),
            },
            V::Object(fields) => Self::Object {
                fields: fields
                    .into_iter()
                    .map(|(k, v)| (k, Self::from(v)))
                    .collect(),
            },
        }
    }
}
impl From<StructuredValue> for serde_json::Value {
    fn from(v: StructuredValue) -> Self {
        match v {
            StructuredValue::Null => Self::Null,
            StructuredValue::Boolean { value } => value.into(),
            StructuredValue::Text { value } => value.into(),
            StructuredValue::Integer { value } => value.into(),
            StructuredValue::Unsigned { value } => value.into(),
            StructuredValue::Float { value } => value.into(),
            StructuredValue::Array { items } => {
                Self::Array(items.into_iter().map(Self::from).collect())
            }
            StructuredValue::Object { fields } => Self::Object(
                fields
                    .into_iter()
                    .map(|(k, v)| (k, Self::from(v)))
                    .collect(),
            ),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeviceLockWait {
    pub device: String,
    pub wait_seconds: u64,
    pub message: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentProgress {
    pub phase: String,
    pub next_action: String,
    pub detail: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolObservation {
    pub tool: String,
    pub output: String,
    pub succeeded: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DiagnosticRecord {
    pub timestamp: Option<String>,
    pub kind: TaskEventKind,
    pub data: StructuredValue,
    pub tool_result: Option<ToolObservation>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ApprovalRequest {
    pub id: String,
    pub plan_hash: String,
    pub tool_id: String,
    pub target: Option<String>,
    pub rationale: String,
    pub status: mikomai_core::OperationStatus,
    pub args: StructuredValue,
    pub message: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChoicePrompt {
    pub task_id: String,
    pub text: String,
    #[serde(default)]
    pub options: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TaskEventPayload {
    WatchRun {
        result: crate::watch::WatchRunResult,
    },
    WatchChange {
        change: crate::watch::WatchChangeRecord,
    },
    TaskProposal {
        proposal: crate::watch::domain::TaskProposal,
    },
    Lifecycle {
        text: String,
    },
    Stream {
        text: String,
        done: bool,
    },
    LockWait {
        wait: DeviceLockWait,
    },
    Progress {
        progress: AgentProgress,
    },
    Diagnostic {
        record: DiagnosticRecord,
    },
    Approval {
        request: ApprovalRequest,
    },
    Choice {
        prompt: ChoicePrompt,
    },
    OperationExecution {
        result: crate::operation_result::OperationExecutionRecord,
    },
    Response {
        status: i32,
        text: String,
    },
    Data {
        value: StructuredValue,
    },
}
impl TaskEventPayload {
    pub fn validates_kind(&self, kind: TaskEventKind) -> bool {
        use TaskEventKind as K;
        match self {
            Self::Lifecycle { .. } => crate::api::TaskState::from_event(kind).is_some(),
            Self::Stream { .. } | Self::Progress { .. } => kind == K::Stream,
            Self::LockWait { .. } | Self::Choice { .. } => kind == K::AwaitingUser,
            Self::Diagnostic { .. } => kind == K::Debug,
            Self::Approval { .. } => kind == K::OperationPlan,
            Self::WatchRun { .. } => kind == K::WatchRun,
            Self::WatchChange { .. } => kind == K::WatchChanged,
            Self::TaskProposal { .. } => kind == K::TaskProposal,
            Self::OperationExecution { .. } => kind == K::OperationExecution,
            Self::Response { .. } => kind == K::CoreResponse,
            Self::Data { .. } => {
                crate::api::TaskState::from_event(kind).is_none()
                    && !matches!(
                        kind,
                        K::Stream
                            | K::Debug
                            | K::OperationPlan
                            | K::WatchRun
                            | K::WatchChanged
                            | K::TaskProposal
                            | K::OperationExecution
                            | K::CoreResponse
                    )
            }
        }
    }
    /// Stable CLI diagnostic representation; native clients consume the records.
    pub fn trace_value(&self) -> serde_json::Value {
        use serde_json::json;
        match self {
            Self::Lifecycle { text } => {
                serde_json::from_str(text).unwrap_or(serde_json::Value::Null)
            }
            Self::Stream { text, done } => json!({"text":text,"done":done}),
            Self::Progress { progress } => {
                json!({"phase":progress.phase,"nextAction":progress.next_action,"detail":progress.detail})
            }
            Self::LockWait { wait } => {
                json!({"reason":"device_lock_timeout","device":wait.device,"wait_seconds":wait.wait_seconds,"message":wait.message})
            }
            Self::Diagnostic { record } => {
                json!({"kind":record.kind.as_str(),"payload":serde_json::Value::from(record.data.clone())})
            }
            Self::Approval { request } => {
                json!({"id":request.id,"planHash":request.plan_hash,"toolId":request.tool_id,"target":request.target,"rationale":request.rationale,"status":request.status,"args":serde_json::Value::from(request.args.clone()),"message":request.message})
            }
            Self::Choice { prompt } => {
                json!({"task_id":prompt.task_id,"text":prompt.text,"options":prompt.options})
            }
            Self::WatchRun { result } => serde_json::to_value(result).expect("typed watch run"),
            Self::WatchChange { change } => {
                serde_json::to_value(change).expect("typed watch change")
            }
            Self::TaskProposal { proposal } => {
                serde_json::to_value(proposal).expect("typed task proposal")
            }
            Self::OperationExecution { result } => {
                serde_json::to_value(result).expect("typed operation result")
            }
            Self::Response { status, text } => json!({"status":status,"text":text}),
            Self::Data { value } => value.clone().into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_values_preserve_unsigned_numbers_nulls_arrays_and_unicode() {
        let value = serde_json::json!({"large":u64::MAX,"negative":-2.5,"array":[null,true,{"text":"日本語"}]});
        let typed = StructuredValue::from(value.clone());
        let restored: StructuredValue =
            serde_json::from_str(&serde_json::to_string(&typed).unwrap()).unwrap();
        assert_eq!(serde_json::Value::from(restored), value);
    }
    #[test]
    fn typed_payloads_validate_matching_event_kinds() {
        let stream = TaskEventPayload::Stream {
            text: "回答".into(),
            done: false,
        };
        assert!(stream.validates_kind(TaskEventKind::Stream));
        assert!(!stream.validates_kind(TaskEventKind::Debug));
        let choice = TaskEventPayload::Choice {
            prompt: ChoicePrompt {
                task_id: "t-1".into(),
                text: "選択".into(),
                options: vec!["はい".into(), "いいえ".into()],
            },
        };
        assert!(choice.validates_kind(TaskEventKind::AwaitingUser));
        assert!(!choice.validates_kind(TaskEventKind::Stream));
    }
}
