//! Batch-capable structured planner action contract for DB-driven (ARTEX-based) planning.

use super::index_card::{CardKind, IndexCard};
use crate::error::{CoreError, CoreResult};
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const MAX_DISPATCH_INTENTS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum IntentLaneSpec {
    #[default]
    LocalDb,
    StatelessIo,
    SessionIo,
    WriteGate,
}

fn deserialize_lane_lenient<'de, D>(deserializer: D) -> Result<IntentLaneSpec, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    match value.as_str().map(str::trim) {
        Some("local_db") => Ok(IntentLaneSpec::LocalDb),
        Some("stateless_io") => Ok(IntentLaneSpec::StatelessIo),
        Some("session_io") => Ok(IntentLaneSpec::SessionIo),
        Some("write_gate") => Ok(IntentLaneSpec::WriteGate),
        _ => Ok(IntentLaneSpec::SessionIo),
    }
}

fn default_empty_json_object() -> String {
    "{}".into()
}

fn deserialize_json_string_or_value<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    match value {
        serde_json::Value::Null => Ok("{}".into()),
        serde_json::Value::String(s) => Ok(if s.trim().is_empty() { "{}".into() } else { s }),
        other => serde_json::to_string(&other).map_err(serde::de::Error::custom),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentSpec {
    #[serde(default, deserialize_with = "deserialize_lane_lenient")]
    pub lane: IntentLaneSpec,
    pub tool_kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_id: Option<String>,
    #[serde(
        default = "default_empty_json_object",
        alias = "params",
        alias = "args",
        deserialize_with = "deserialize_json_string_or_value"
    )]
    pub params_json: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChoiceSpec {
    pub prompt: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperationPlanSpec {
    pub tool_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(
        default = "default_empty_json_object",
        alias = "args",
        deserialize_with = "deserialize_json_string_or_value"
    )]
    pub args_json: String,
    pub rationale: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rollback_hint: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum PlannerAction {
    OpenCards {
        card_ids: Vec<String>,
    },
    SearchCards {
        query: String,
    },
    DispatchIntents {
        intents: Vec<IntentSpec>,
    },
    AskOperator {
        choice: ChoiceSpec,
    },
    ProposeWrite {
        plan: OperationPlanSpec,
    },
    FinalAnswer {
        answer: String,
        supporting_fact_ids: Vec<String>,
    },
}

impl PlannerAction {
    /// Validates structural invariants before executing or routing the planner action.
    pub fn validate(&self) -> CoreResult<()> {
        match self {
            Self::OpenCards { card_ids } => {
                if card_ids.is_empty() || card_ids.iter().any(|id| id.trim().is_empty()) {
                    return Err(CoreError::validation(
                        "OpenCards requires at least one non-empty card_id",
                    ));
                }
                Ok(())
            }
            Self::SearchCards { query } => {
                if query.trim().is_empty() {
                    return Err(CoreError::validation("SearchCards query must not be empty"));
                }
                Ok(())
            }
            Self::DispatchIntents { intents } => {
                if intents.is_empty() {
                    return Err(CoreError::validation(
                        "DispatchIntents requires at least 1 intent",
                    ));
                }
                if intents.len() > MAX_DISPATCH_INTENTS {
                    return Err(CoreError::validation(format!(
                        "DispatchIntents allows at most {MAX_DISPATCH_INTENTS} intents per turn"
                    )));
                }
                for intent in intents {
                    if intent.lane == IntentLaneSpec::WriteGate {
                        return Err(CoreError::validation(
                            "write_gate operations must use ProposeWrite instead of DispatchIntents",
                        ));
                    }
                    if intent.tool_kind.trim().is_empty() {
                        return Err(CoreError::validation("intent tool_kind must not be empty"));
                    }
                    validate_json_syntax(&intent.params_json, "intent params_json")?;
                }
                Ok(())
            }
            Self::AskOperator { choice } => {
                if choice.prompt.trim().is_empty() {
                    return Err(CoreError::validation(
                        "AskOperator choice prompt must not be empty",
                    ));
                }
                Ok(())
            }
            Self::ProposeWrite { plan } => {
                if plan.tool_id.trim().is_empty() {
                    return Err(CoreError::validation(
                        "ProposeWrite plan tool_id must not be empty",
                    ));
                }
                if plan.rationale.trim().is_empty() {
                    return Err(CoreError::validation(
                        "ProposeWrite plan rationale must not be empty",
                    ));
                }
                validate_json_syntax(&plan.args_json, "plan args_json")?;
                Ok(())
            }
            Self::FinalAnswer { answer, .. } => {
                if answer.trim().is_empty() {
                    return Err(CoreError::validation("FinalAnswer text must not be empty"));
                }
                Ok(())
            }
        }
    }
}

/// Ensures every cited supporting fact ID exists in `available_cards` and is a `LiveFact`
/// (rejecting `PastContext` cards and unknown/invalidated/stale IDs).
pub fn validate_supporting_facts(
    supporting_fact_ids: &[String],
    available_cards: &[IndexCard],
    require_evidence: bool,
) -> CoreResult<()> {
    if require_evidence && supporting_fact_ids.is_empty() {
        return Err(CoreError::validation(
            "FinalAnswer requires at least one supporting LiveFact ID",
        ));
    }
    let index: HashMap<&str, CardKind> = available_cards
        .iter()
        .map(|card| (card.card_id.as_str(), card.kind))
        .collect();
    for fact_id in supporting_fact_ids {
        match index.get(fact_id.as_str()).copied() {
            Some(CardKind::LiveFact) => {}
            Some(CardKind::PastContext) => {
                return Err(CoreError::validation(format!(
                    "PastContext card '{fact_id}' cannot be cited as supporting evidence"
                )));
            }
            None => {
                return Err(CoreError::validation(format!(
                    "supporting fact '{fact_id}' is missing, invalid, or stale"
                )));
            }
        }
    }
    Ok(())
}

fn validate_json_syntax(raw: &str, label: &str) -> CoreResult<()> {
    serde_json::from_str::<IgnoredAny>(raw)
        .map(|_| ())
        .map_err(|e| CoreError::validation(format!("{label} is not valid JSON: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_live_card(id: &str) -> IndexCard {
        IndexCard {
            card_id: id.into(),
            kind: CardKind::LiveFact,
            subject_id: "R1".into(),
            title: format!("[{id}] R1 | routing | 1件 | 1m ago"),
            anomaly_flags: Vec::new(),
            body: Some("{}".into()),
            age_label: "1m ago".into(),
        }
    }

    fn sample_past_card(id: &str) -> IndexCard {
        IndexCard {
            card_id: id.into(),
            kind: CardKind::PastContext,
            subject_id: "198.51.100.20".into(),
            title: format!("[{id}] PAST_CHAT | 198.51.100.20 | prev | 10m ago"),
            anomaly_flags: Vec::new(),
            body: None,
            age_label: "10m ago".into(),
        }
    }

    #[test]
    fn planner_action_roundtrips_json() {
        let action = PlannerAction::DispatchIntents {
            intents: vec![
                IntentSpec {
                    lane: IntentLaneSpec::SessionIo,
                    tool_kind: "fetch_routing".into(),
                    device_id: Some("R1".into()),
                    params_json: r#"{"family":"both"}"#.into(),
                },
                IntentSpec {
                    lane: IntentLaneSpec::LocalDb,
                    tool_kind: "locate_endpoint".into(),
                    device_id: None,
                    params_json: r#"{"ip":"192.0.2.10"}"#.into(),
                },
            ],
        };
        action.validate().unwrap();
        let encoded = serde_json::to_string(&action).unwrap();
        let decoded: PlannerAction = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, action);
    }

    #[test]
    fn dispatch_intents_enforces_batch_size_lane_and_json() {
        // Empty rejected
        assert!(PlannerAction::DispatchIntents { intents: vec![] }
            .validate()
            .is_err());

        // More than MAX_DISPATCH_INTENTS rejected
        let too_many = (0..5)
            .map(|i| IntentSpec {
                lane: IntentLaneSpec::LocalDb,
                tool_kind: format!("t{i}"),
                device_id: None,
                params_json: "{}".into(),
            })
            .collect();
        assert!(PlannerAction::DispatchIntents { intents: too_many }
            .validate()
            .is_err());

        // WriteGate inside DispatchIntents rejected
        assert!(PlannerAction::DispatchIntents {
            intents: vec![IntentSpec {
                lane: IntentLaneSpec::WriteGate,
                tool_kind: "network_config".into(),
                device_id: Some("R1".into()),
                params_json: "{}".into(),
            }],
        }
        .validate()
        .is_err());

        // Invalid params_json rejected
        assert!(PlannerAction::DispatchIntents {
            intents: vec![IntentSpec {
                lane: IntentLaneSpec::LocalDb,
                tool_kind: "graph_neighbors".into(),
                device_id: Some("R1".into()),
                params_json: "{broken".into(),
            }],
        }
        .validate()
        .is_err());
    }

    #[test]
    fn propose_write_and_ask_operator_validate() {
        PlannerAction::ProposeWrite {
            plan: OperationPlanSpec {
                tool_id: "network_config".into(),
                target: Some("SW-A".into()),
                args_json: r#"{"vlan":10}"#.into(),
                rationale: "operator requested VLAN 10".into(),
                rollback_hint: vec!["no vlan 10".into()],
            },
        }
        .validate()
        .unwrap();

        PlannerAction::AskOperator {
            choice: ChoiceSpec {
                prompt: "Which target router?".into(),
                options: vec!["R1".into(), "R2".into()],
                reason: Some("unresolved_peer".into()),
            },
        }
        .validate()
        .unwrap();

        assert!(PlannerAction::ProposeWrite {
            plan: OperationPlanSpec {
                tool_id: "network_config".into(),
                target: None,
                args_json: "not-json".into(),
                rationale: "test".into(),
                rollback_hint: vec![],
            },
        }
        .validate()
        .is_err());
    }

    #[test]
    fn supporting_facts_validation_rejects_past_missing_and_required_empty() {
        let cards = vec![sample_live_card("F-104"), sample_past_card("H-012")];

        validate_supporting_facts(&["F-104".into()], &cards, true).unwrap();
        validate_supporting_facts(&[], &cards, false).unwrap();

        assert!(validate_supporting_facts(&[], &cards, true).is_err());
        assert!(validate_supporting_facts(&["H-012".into()], &cards, true).is_err());
        assert!(validate_supporting_facts(&["F-999".into()], &cards, true).is_err());
    }

    #[test]
    fn planner_action_accepts_object_for_params_json_and_args_json() {
        let dispatch_raw = r#"{"action":"dispatch_intents","intents":[{"lane":"session_io","tool_kind":"get_state","device_id":"R1","params_json":{"device":"R1","resource":"interfaces"}}]}"#;
        let dispatch: PlannerAction = serde_json::from_str(dispatch_raw).unwrap();
        dispatch.validate().unwrap();
        match dispatch {
            PlannerAction::DispatchIntents { intents } => {
                let parsed: serde_json::Value =
                    serde_json::from_str(&intents[0].params_json).unwrap();
                assert_eq!(parsed["device"], "R1");
                assert_eq!(parsed["resource"], "interfaces");
            }
            other => panic!("unexpected action: {other:?}"),
        }

        let write_raw = r#"{"action":"propose_write","plan":{"tool_id":"network_config","target":"R1","args_json":{"commands":["show version"]},"rationale":"check","rollback_hint":[]}}"#;
        let write: PlannerAction = serde_json::from_str(write_raw).unwrap();
        write.validate().unwrap();
        match write {
            PlannerAction::ProposeWrite { plan } => {
                let parsed: serde_json::Value = serde_json::from_str(&plan.args_json).unwrap();
                assert_eq!(parsed["commands"][0], "show version");
            }
            other => panic!("unexpected action: {other:?}"),
        }
    }

    #[test]
    fn planner_action_defaults_missing_params_json_to_empty_object() {
        let raw = r#"{"action":"dispatch_intents","intents":[{"lane":"stateless_io","tool_kind":"self_network_ping","device_id":"R1"},{"lane":"session_io","tool_kind":"fetch_config","device_id":"R1"}]}"#;
        let action: PlannerAction = serde_json::from_str(raw).unwrap();
        action.validate().unwrap();
        match action {
            PlannerAction::DispatchIntents { intents } => {
                assert_eq!(intents.len(), 2);
                assert_eq!(intents[0].params_json, "{}");
                assert_eq!(intents[1].params_json, "{}");
            }
            other => panic!("unexpected action: {other:?}"),
        }
    }
}
