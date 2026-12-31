//! Typed views of persisted history. Historical JSON is decoded only here.
use crate::audit::{AgentTaskStatus, AgentTaskSummary};
use crate::event_payload::{AgentProgress, StructuredValue};
use serde::{Deserialize, Serialize};
use serde_json::Value;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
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
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AgentHistoryEvent {
    pub timestamp: Option<String>,
    pub payload: AgentHistoryPayload,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AgentHistory {
    pub summary: AgentTaskSummary,
    pub initial_prompt: String,
    pub events: Vec<AgentHistoryEvent>,
    #[serde(default)]
    pub deterministic_steps: Vec<mikomai_core::watch::TaskStep>,
    #[serde(default)]
    pub can_register_task: bool,
}

fn sv_to_json(value: &StructuredValue) -> Value {
    serde_json::Value::from(value.clone())
}

fn is_ignored_metadata_tool(tool: &str) -> bool {
    matches!(
        tool,
        "agent_task_resume" | "user_choice" | "query_nw_db" | "rag_search" | "rag"
    )
}

fn is_change_tool(tool: &str) -> bool {
    matches!(
        tool,
        "network_config"
            | "config_apply"
            | "send_command"
            | "network_tftp_upload"
            | "network_ftp_upload"
            | "rollback"
    )
}

pub(crate) fn extract_deterministic_steps(
    events: &[AgentHistoryEvent],
) -> Vec<mikomai_core::watch::TaskStep> {
    extract_steps_and_samples(events).0
}

pub(crate) fn extract_history_parse_context(
    events: &[AgentHistoryEvent],
) -> (Vec<(String, String)>, Option<String>) {
    let (_, samples) = extract_steps_and_samples(events);
    let final_answer = events.iter().rev().find_map(|event| match &event.payload {
        AgentHistoryPayload::Finished {
            answer: Some(ans), ..
        } if !ans.trim().is_empty() => Some(ans.clone()),
        _ => None,
    });
    (samples, final_answer)
}

fn extract_steps_and_samples(
    events: &[AgentHistoryEvent],
) -> (Vec<mikomai_core::watch::TaskStep>, Vec<(String, String)>) {
    use mikomai_core::watch::TaskStep;
    let mut steps: Vec<TaskStep> = Vec::new();
    let mut seen: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let mut samples: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let mut last_action_step_id: Option<String> = None;

    for event in events {
        match &event.payload {
            AgentHistoryPayload::Approval { .. } => {
                return (Vec::new(), Vec::new());
            }
            AgentHistoryPayload::Action {
                tool: Some(tool),
                target,
                parameters,
            } => {
                let name = tool.trim();
                if is_change_tool(name) {
                    return (Vec::new(), Vec::new());
                }
                if is_ignored_metadata_tool(name) {
                    last_action_step_id = None;
                    continue;
                }
                let args = parameters.as_ref().map(sv_to_json);
                let step_id = format!("step-{}", steps.len() + 1);
                let Ok(step) =
                    TaskStep::from_recorded_call(step_id, name, target.as_deref(), args.as_ref())
                else {
                    return (Vec::new(), Vec::new());
                };
                let sig = step.execution_signature();
                let resolved_id = if let Some(existing_id) = seen.get(&sig) {
                    existing_id.clone()
                } else {
                    let id = step.id.clone();
                    seen.insert(sig, id.clone());
                    steps.push(step);
                    id
                };
                last_action_step_id = Some(resolved_id);
            }
            AgentHistoryPayload::Result {
                success, output, ..
            } => {
                if *success != Some(false) {
                    if let (Some(step_id), Some(text)) = (
                        last_action_step_id.take(),
                        output.as_deref().map(str::trim).filter(|s| !s.is_empty()),
                    ) {
                        samples.entry(step_id).or_insert_with(|| text.to_owned());
                    }
                } else {
                    last_action_step_id = None;
                }
            }
            AgentHistoryPayload::Observation { output, data } => {
                let raw = sv_to_json(data);
                let source = raw.get("source");
                let origin = raw
                    .get("provenance")
                    .and_then(|p| p.get("origin"))
                    .and_then(Value::as_str);
                if matches!(origin, Some("Inference" | "Human" | "Parser")) {
                    continue;
                }
                let Some(tool_name) = source
                    .and_then(|s| s.get("tool").or_else(|| s.get("tool_name")))
                    .and_then(Value::as_str)
                    .or_else(|| raw.get("tool").and_then(Value::as_str))
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                else {
                    continue;
                };
                if is_change_tool(tool_name) {
                    return (Vec::new(), Vec::new());
                }
                if is_ignored_metadata_tool(tool_name) {
                    continue;
                }
                let target = source
                    .and_then(|s| s.get("target"))
                    .and_then(Value::as_str)
                    .or_else(|| raw.get("target").and_then(Value::as_str));
                let parsed_args = source
                    .and_then(|s| s.get("request"))
                    .and_then(|req| match req {
                        Value::String(s) => serde_json::from_str::<Value>(s).ok(),
                        other if other.is_object() => Some(other.clone()),
                        _ => None,
                    })
                    .or_else(|| raw.get("args").cloned())
                    .or_else(|| raw.get("parameters").cloned());
                let step_id = format!("step-{}", steps.len() + 1);
                let Ok(step) =
                    TaskStep::from_recorded_call(step_id, tool_name, target, parsed_args.as_ref())
                else {
                    return (Vec::new(), Vec::new());
                };
                let sig = step.execution_signature();
                let resolved_id = if let Some(existing_id) = seen.get(&sig) {
                    existing_id.clone()
                } else {
                    let id = step.id.clone();
                    seen.insert(sig, id.clone());
                    steps.push(step);
                    id
                };
                let succeeded = source
                    .and_then(|s| s.get("success"))
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                if succeeded {
                    let sample = output
                        .as_deref()
                        .or_else(|| raw.get("content").and_then(Value::as_str))
                        .or_else(|| raw.get("raw").and_then(Value::as_str))
                        .map(str::trim)
                        .filter(|s| !s.is_empty());
                    if let Some(text) = sample {
                        samples
                            .entry(resolved_id)
                            .or_insert_with(|| text.to_owned());
                    }
                }
            }
            _ => {}
        }
    }

    let ordered_samples: Vec<(String, String)> = steps
        .iter()
        .filter_map(|step| samples.remove(&step.id).map(|out| (step.id.clone(), out)))
        .collect();
    (steps, ordered_samples)
}
fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}
fn display(value: &Value) -> Option<String> {
    if value.is_null() {
        None
    } else {
        Some(
            value
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| value.to_string()),
        )
    }
}
pub(crate) fn parse_event(event: &Value) -> Option<AgentHistoryEvent> {
    use AgentHistoryPayload as P;
    let name = event.get("event_type")?.as_str()?;
    let data = |value: &Value| StructuredValue::from(value.clone());
    let parameters = || event.get("parameters").map(data);
    let payload = match name {
        "task_started" => P::Started {
            goal: text(event, "goal"),
        },
        "goal_set" => P::GoalSet {
            goal: text(event, "goal"),
        },
        "decision" => P::Decision {
            action_type: text(event, "action_type"),
            objective: text(event, "objective").or_else(|| text(event, "goal")),
            reasons: event["reason"]
                .as_array()
                .map(|v| {
                    v.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_else(|| text(event, "reason").into_iter().collect()),
            parameters: parameters(),
        },
        "action" => P::Action {
            tool: text(event, "tool"),
            target: text(event, "target"),
            parameters: parameters(),
        },
        "result" => {
            let observation = &event["observation"];
            let error = display(&event["error"]);
            P::Result {
                tool: text(&observation["source"], "tool_name").or_else(|| text(event, "tool")),
                success: event["success"].as_bool(),
                output: text(observation, "raw")
                    .or_else(|| text(observation, "content"))
                    .or_else(|| error.clone()),
                error,
                data: data(if observation.is_object() {
                    observation
                } else {
                    event
                }),
            }
        }
        "observation" => {
            let evidence = &event["evidence"];
            P::Observation {
                output: text(evidence, "content")
                    .or_else(|| text(evidence, "raw"))
                    .or_else(|| text(event, "raw"))
                    .or_else(|| text(event, "output")),
                data: data(if evidence.as_object().is_some_and(|v| !v.is_empty()) {
                    evidence
                } else {
                    event
                }),
            }
        }
        "state_updated" => {
            let original = &event["status"];
            let decoded = original
                .as_str()
                .and_then(|v| serde_json::from_str::<Value>(v).ok())
                .filter(Value::is_object);
            let state = decoded.as_ref().unwrap_or(original);
            let label = if state.is_object() {
                text(state, "status")
            } else {
                display(state)
            };
            let normalized = label
                .as_deref()
                .unwrap_or("")
                .chars()
                .filter(char::is_ascii_alphabetic)
                .flat_map(char::to_lowercase)
                .collect::<String>();
            let status = match normalized.as_str() {
                "pending" => AgentTaskStatus::Pending,
                "running" => AgentTaskStatus::Running,
                "awaitingapproval" | "approvalrequired" => AgentTaskStatus::AwaitingApproval,
                "awaitinginput" | "awaitinguserinput" => AgentTaskStatus::AwaitingInput,
                "completed" | "complete" | "finished" | "success" | "succeeded" => {
                    AgentTaskStatus::Completed
                }
                "failed" | "failure" | "error" => AgentTaskStatus::Failed,
                _ => AgentTaskStatus::Unknown,
            };
            let progress = state.is_object().then(|| AgentProgress {
                phase: text(state, "phase").unwrap_or_default(),
                next_action: text(state, "nextAction").unwrap_or_default(),
                detail: text(state, "detail").unwrap_or_default(),
            });
            P::State {
                status,
                status_label: label,
                progress,
                data: data(state),
            }
        }
        "approval_required" => P::Approval {
            message: text(event, "message"),
        },
        "finished" => P::Finished {
            answer: text(event, "answer").or_else(|| text(event, "reason")),
            error: display(&event["error"]),
        },
        _ => P::Other {
            name: name.into(),
            detail: text(event, "detail").or_else(|| text(event, "reason")),
            data: data(event),
        },
    };
    Some(AgentHistoryEvent {
        timestamp: text(event, "timestamp")
            .or_else(|| text(event, "created_at"))
            .or_else(|| text(event, "occurred_at")),
        payload,
    })
}
pub(crate) fn make_history(summary: AgentTaskSummary, events: &[Value]) -> AgentHistory {
    let events: Vec<_> = events.iter().filter_map(parse_event).collect();
    let initial_prompt = events
        .iter()
        .find_map(|event| match &event.payload {
            AgentHistoryPayload::Started { goal } | AgentHistoryPayload::GoalSet { goal } => {
                goal.as_ref().filter(|g| !g.trim().is_empty()).cloned()
            }
            _ => None,
        })
        .unwrap_or_else(|| summary.goal.clone());
    let deterministic_steps = extract_deterministic_steps(&events);
    let can_register_task = !deterministic_steps.is_empty();
    AgentHistory {
        summary,
        initial_prompt,
        events,
        deterministic_steps,
        can_register_task,
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct OperationAuditRecord {
    pub id: String,
    pub timestamp: String,
    pub tool_id: String,
    pub target: Option<String>,
    pub operation_class: mikomai_core::OperationClass,
    pub outcome: String,
    pub details: StructuredValue,
    pub integrity_hash: String,
}
impl From<mikomai_core::audit::AuditRecord> for OperationAuditRecord {
    fn from(v: mikomai_core::audit::AuditRecord) -> Self {
        Self {
            id: v.id.to_string(),
            timestamp: v.timestamp.to_rfc3339(),
            tool_id: v.tool_id,
            target: v.target,
            operation_class: v.operation_class,
            outcome: v.outcome,
            details: v.details.into(),
            integrity_hash: v.integrity_hash,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn summary() -> AgentTaskSummary {
        AgentTaskSummary {
            task_id: uuid::Uuid::new_v4().to_string(),
            started_at: String::new(),
            goal: "fallback".into(),
            last_event_at: String::new(),
            event_count: 0,
            status: AgentTaskStatus::Completed,
            registered_watch_id: None,
            registered_watch_name: None,
        }
    }
    #[test]
    fn historical_fixture_preserves_semantics_and_typed_metadata() {
        let events: Vec<Value> = serde_json::from_str(include_str!(
            "../../../contracts/fixtures/agent-history-events.json"
        ))
        .unwrap();
        let history = make_history(summary(), &events);
        assert_eq!(history.events.len(), 11);
        assert_eq!(
            history.initial_prompt,
            "最初の依頼\nVLAN 100を確認してください"
        );
        assert_eq!(history.events[0].timestamp.as_deref(), Some("not-a-date"));
        let AgentHistoryPayload::Decision {
            parameters: Some(StructuredValue::Object { fields }),
            ..
        } = &history.events[2].payload
        else {
            panic!("missing parameters")
        };
        assert_eq!(
            fields["large"],
            StructuredValue::Unsigned { value: u64::MAX }
        );
        let AgentHistoryPayload::Result {
            tool,
            output,
            success,
            ..
        } = &history.events[4].payload
        else {
            panic!("missing result")
        };
        assert_eq!(tool.as_deref(), Some("query_nw_db"));
        assert_eq!(output.as_deref(), Some("vlan database"));
        assert_eq!(*success, Some(true));
        let AgentHistoryPayload::State {
            status,
            progress: Some(progress),
            ..
        } = &history.events[7].payload
        else {
            panic!("missing state")
        };
        assert_eq!(*status, AgentTaskStatus::Running);
        assert_eq!(progress.phase, "計画");
        assert_eq!(progress.next_action, "観測結果から次の操作を選択");
        assert!(
            matches!(&history.events[10].payload, AgentHistoryPayload::Other { name, .. } if name == "custom_extension_event")
        );
        assert!(history.deterministic_steps.is_empty());
        assert!(!history.can_register_task);
    }

    #[test]
    fn extracts_deterministic_steps_and_disqualifies_changes_and_approvals() {
        let events = vec![
            serde_json::json!({"event_type":"task_started","goal":"router-a の状態確認"}),
            serde_json::json!({
                "event_type":"observation",
                "evidence":{
                    "content":"doc snippet",
                    "source":{"tool":"query_nw_db","target":"DB","request":"{\"query\":\"vlan\"}","success":true},
                    "provenance":{"origin":"Tool","confidence":null}
                }
            }),
            serde_json::json!({
                "event_type":"observation",
                "evidence":{
                    "content":"Gi0/1 is up",
                    "source":{"tool":"network_show","target":"router-a","request":"{\"command\":\"show interfaces\"}","success":true},
                    "provenance":{"origin":"Tool","confidence":null}
                }
            }),
            serde_json::json!({
                "event_type":"observation",
                "evidence":{
                    "content":"Gi0/1 is up",
                    "source":{"tool":"network_show","target":"router-a","request":"{\"command\":\"show interfaces\"}","success":true},
                    "provenance":{"origin":"Tool","confidence":null}
                }
            }),
            serde_json::json!({
                "event_type":"observation",
                "evidence":{
                    "content":"tcp ok",
                    "source":{"tool":"self_network_test_connection","target":"localhost","request":"{\"host\":\"router-a\",\"port\":\"ssh\"}","success":true},
                    "provenance":{"origin":"Tool","confidence":null}
                }
            }),
        ];
        let history = make_history(summary(), &events);
        assert!(history.can_register_task);
        assert_eq!(history.deterministic_steps.len(), 2);
        assert_eq!(
            history.deterministic_steps[0].tool,
            mikomai_core::watch::TaskTool::NetworkShow
        );
        assert_eq!(
            history.deterministic_steps[0].device.as_deref(),
            Some("router-a")
        );
        assert_eq!(
            history.deterministic_steps[1].tool,
            mikomai_core::watch::TaskTool::SelfNetworkTestConnection
        );
        assert_eq!(history.deterministic_steps[1].port, Some(22));
        let (samples, _) = extract_history_parse_context(&history.events);
        assert_eq!(samples.len(), 2);
        assert_eq!(samples[0], ("step-1".into(), "Gi0/1 is up".into()));
        assert_eq!(samples[1], ("step-2".into(), "tcp ok".into()));

        let mut with_approval = events.clone();
        with_approval
            .push(serde_json::json!({"event_type":"approval_required","message":"approve"}));
        let h2 = make_history(summary(), &with_approval);
        assert!(!h2.can_register_task);
        assert!(h2.deterministic_steps.is_empty());

        let mut with_change = events;
        with_change.push(serde_json::json!({
            "event_type":"action",
            "tool":"network_config",
            "target":"router-a",
            "parameters":{"commands":["hostname x"]}
        }));
        let h3 = make_history(summary(), &with_change);
        assert!(!h3.can_register_task);
    }
    #[test]
    fn initial_prompt_ignores_blank_and_later_goals_and_falls_back_when_missing() {
        let values = vec![
            serde_json::json!({"event_type":"task_started"}),
            serde_json::json!({"event_type":"goal_set","goal":"  "}),
            serde_json::json!({"event_type":"goal_set","goal":"最初"}),
            serde_json::json!({"event_type":"goal_set","goal":"後"}),
        ];
        assert_eq!(make_history(summary(), &values).initial_prompt, "最初");
        assert_eq!(
            make_history(summary(), &values[..2]).initial_prompt,
            "fallback"
        );
        assert_eq!(make_history(summary(), &[]).initial_prompt, "fallback");
    }
    #[test]
    fn state_aliases_and_direct_observations_are_normalized() {
        for (label, expected) in [
            ("complete", AgentTaskStatus::Completed),
            ("completed", AgentTaskStatus::Completed),
            ("awaiting_approval", AgentTaskStatus::AwaitingApproval),
            ("awaiting_user_input", AgentTaskStatus::AwaitingInput),
            ("unknown_value", AgentTaskStatus::Unknown),
        ] {
            let event =
                parse_event(&serde_json::json!({"event_type":"state_updated","status":label}))
                    .unwrap();
            assert!(
                matches!(event.payload, AgentHistoryPayload::State { status, .. } if status == expected)
            );
        }
        let event = parse_event(
            &serde_json::json!({"event_type":"observation","output":"actual route output"}),
        )
        .unwrap();
        assert!(
            matches!(event.payload, AgentHistoryPayload::Observation { output: Some(output), .. } if output == "actual route output")
        );
    }
    #[test]
    fn history_query_distinguishes_invalid_missing_and_storage_errors_and_audit_tampering() {
        let engine = crate::api::test_engine();
        let query = |id: String| {
            engine
                .query_request(crate::queries::Query::AgentHistory { task_id: id })
                .err()
                .unwrap()
                .code
        };
        assert_eq!(
            query("bad-id".into()),
            crate::error::ErrorCode::InvalidInput
        );
        assert_eq!(
            query(uuid::Uuid::new_v4().to_string()),
            crate::error::ErrorCode::NotFound
        );
        let db_path = engine.service.data_dir().unwrap().join("mikomai.sqlite3");
        let raw_graph = engine
            .service
            .run(mikomai_adapters::graph::PortableGraph::initialize_at(
                &db_path,
            ))
            .unwrap()
            .unwrap();
        raw_graph
            .store()
            .with_conn(|conn| {
                conn.execute(
                    "INSERT INTO tasks (id, bucket, raw_id, state, kind, result, record_json, updated_at)
                     VALUES ('agent:corrupt', 'agent', 'corrupt', 'failed', 'agent', '', '{invalid', '2026-01-01T00:00:00Z')",
                    [],
                )
                .map(|_| ())
                .map_err(Into::into)
            })
            .unwrap();
        assert_eq!(
            query(uuid::Uuid::new_v4().to_string()),
            crate::error::ErrorCode::Storage
        );
        let record = mikomai_core::audit::record(
            "config_apply",
            None,
            mikomai_core::OperationClass::Change,
            "executed",
            &serde_json::json!({"password":"secret"}),
        );
        let mut tampered = serde_json::to_value(&record).unwrap();
        tampered["outcome"] = "changed".into();
        engine
            .service
            .save_internal("audit", &serde_json::json!([tampered]))
            .unwrap();
        assert_eq!(
            engine
                .query_request(crate::queries::Query::OperationAudit)
                .err()
                .unwrap()
                .code,
            crate::error::ErrorCode::Storage
        );
    }
}
