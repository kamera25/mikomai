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
    pub(crate) fn from_legacy(kind: TaskEventKind, payload: String) -> Result<Self, String> {
        use serde_json::Value as V;
        use TaskEventKind as K;
        let parse = |s: &str| {
            serde_json::from_str::<V>(s).map_err(|e| format!("invalid event payload: {e}"))
        };
        let text = |v: &V, key: &str| {
            v[key]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("event {key} missing"))
        };
        if kind == K::WatchRun {
            return Ok(Self::WatchRun {
                result: serde_json::from_str(&payload)
                    .map_err(|e| format!("invalid watch run: {e}"))?,
            });
        }
        if kind == K::WatchChanged {
            return Ok(Self::WatchChange {
                change: serde_json::from_str(&payload)
                    .map_err(|e| format!("invalid watch change: {e}"))?,
            });
        }
        if kind == K::TaskProposal {
            return Ok(Self::TaskProposal {
                proposal: serde_json::from_str(&payload)
                    .map_err(|e| format!("invalid task proposal: {e}"))?,
            });
        }
        if kind == K::OperationExecution {
            return Ok(Self::OperationExecution {
                result: serde_json::from_str(&payload)
                    .map_err(|e| format!("invalid operation result: {e}"))?,
            });
        }
        if matches!(kind, K::Stream | K::Debug | K::OperationPlan) {
            let v = parse(&payload)?;
            let content = text(&v, "text")?;
            let done = v["done"].as_bool().ok_or("event done missing")?;
            if let Some(body) = content.strip_prefix("__MIKOMAI_AGENT_PROGRESS__") {
                return Ok(Self::Progress {
                    progress: serde_json::from_str(body)
                        .map_err(|e| format!("invalid progress: {e}"))?,
                });
            }
            if kind == K::Debug {
                let body = content
                    .strip_prefix("__MIKOMAI_DEBUG__")
                    .ok_or("debug prefix missing")?;
                let value = parse(body)?;
                let category = TaskEventKind::from_wire(&text(&value, "kind")?)?;
                let data = value["payload"].clone();
                let tool_result = if category == K::ToolResponse {
                    Some(ToolObservation {
                        tool: text(&data, "tool")?,
                        output: text(&data, "output")?,
                        succeeded: data["success"].as_bool().ok_or("tool success missing")?,
                    })
                } else {
                    None
                };
                return Ok(Self::Diagnostic {
                    record: DiagnosticRecord {
                        timestamp: value["timestamp"].as_str().map(str::to_owned),
                        kind: category,
                        data: data.into(),
                        tool_result,
                    },
                });
            }
            if kind == K::OperationPlan {
                let body = content
                    .strip_prefix("__MIKOMAI_APPROVAL_PLAN__")
                    .ok_or("approval prefix missing")?;
                let mut decoder = serde_json::Deserializer::from_str(body).into_iter::<V>();
                let plan = decoder
                    .next()
                    .ok_or("approval plan missing")?
                    .map_err(|e| e.to_string())?;
                let message = body[decoder.byte_offset()..].trim().into();
                return Ok(Self::Approval {
                    request: ApprovalRequest {
                        id: text(&plan, "id")?,
                        plan_hash: text(&plan, "planHash")?,
                        tool_id: text(&plan, "toolId")?,
                        target: plan["target"].as_str().map(str::to_owned),
                        rationale: text(&plan, "rationale")?,
                        status: serde_json::from_value(plan["status"].clone())
                            .map_err(|e| format!("invalid operation status: {e}"))?,
                        args: plan["args"].clone().into(),
                        message,
                    },
                });
            }
            return Ok(Self::Stream {
                text: content,
                done,
            });
        }
        if kind == K::CoreResponse {
            let v = parse(&payload)?;
            return Ok(Self::Response {
                status: i32::try_from(v["status"].as_i64().ok_or("response status missing")?)
                    .map_err(|e| e.to_string())?,
                text: text(&v, "text")?,
            });
        }
        if crate::api::TaskState::from_event(kind).is_some() {
            if kind == K::AwaitingUser && payload.starts_with('{') {
                if let Ok(v) = parse(&payload) {
                    if v["reason"] == "device_lock_timeout" {
                        return Ok(Self::LockWait {
                            wait: DeviceLockWait {
                                device: text(&v, "device")?,
                                wait_seconds: v["wait_seconds"]
                                    .as_u64()
                                    .ok_or("wait seconds missing")?,
                                message: text(&v, "message")?,
                            },
                        });
                    }
                }
            }
            return Ok(Self::Lifecycle { text: payload });
        }
        Ok(Self::Data {
            value: if payload.is_empty() {
                V::Null
            } else {
                parse(&payload)?
            }
            .into(),
        })
    }
    pub fn validates_kind(&self, kind: TaskEventKind) -> bool {
        use TaskEventKind as K;
        match self {
            Self::Lifecycle { .. } => crate::api::TaskState::from_event(kind).is_some(),
            Self::Stream { .. } | Self::Progress { .. } => kind == K::Stream,
            Self::LockWait { .. } => kind == K::AwaitingUser,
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
    fn native_stream_progress_debug_and_approval_are_decoded_once_at_the_boundary() {
        let stream = TaskEventPayload::from_legacy(
            TaskEventKind::Stream,
            serde_json::json!({"text":"回答","done":false}).to_string(),
        )
        .unwrap();
        assert_eq!(
            stream,
            TaskEventPayload::Stream {
                text: "回答".into(),
                done: false
            }
        );
        let progress=TaskEventPayload::from_legacy(TaskEventKind::Stream,serde_json::json!({"text":"__MIKOMAI_AGENT_PROGRESS__{\"phase\":\"調査\",\"nextAction\":\"整理\",\"detail\":\"観測\"}","done":false}).to_string()).unwrap();
        assert!(matches!(progress, TaskEventPayload::Progress { .. }));
        let diagnostic=TaskEventPayload::from_legacy(TaskEventKind::Debug,serde_json::json!({"text":"__MIKOMAI_DEBUG__{\"kind\":\"tool_response\",\"payload\":{\"tool\":\"get_state\",\"output\":\"観測\",\"success\":true}}","done":false}).to_string()).unwrap();
        assert!(matches!(
            diagnostic,
            TaskEventPayload::Diagnostic {
                record: DiagnosticRecord {
                    tool_result: Some(ToolObservation {
                        succeeded: true,
                        ..
                    }),
                    ..
                }
            }
        ));
        let plan = serde_json::json!({"id":"id","planHash":"hash","toolId":"send_command","target":"router","rationale":"確認","status":"pending","args":{"commands":["show version"]}});
        let approval=TaskEventPayload::from_legacy(TaskEventKind::OperationPlan,serde_json::json!({"text":format!("__MIKOMAI_APPROVAL_PLAN__{plan}\n承認してください"),"done":false}).to_string()).unwrap();
        assert!(
            matches!(approval,TaskEventPayload::Approval {request:ApprovalRequest {message,..}} if message=="承認してください")
        );
        assert!(TaskEventPayload::from_legacy(TaskEventKind::Stream, "bad json".into()).is_err());
        assert!(!stream.validates_kind(TaskEventKind::Debug));
    }
}
