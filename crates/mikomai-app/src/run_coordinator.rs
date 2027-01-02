//! DB-driven (ARTEX-based) 1-turn mission coordinator connecting `CardPlanner`,
//! the 3-lane `IntentDispatcher`, `OperationPlan` approval gates, operator choice
//! prompts, and automatic `episodic_cards` generation on completion.

use crate::error::{AppError, AppResult};
use crate::intent_dispatcher::IntentDispatcher;
use chrono::Utc;
use mikomai_core::agent::inventory::RegisteredDevice;
use mikomai_core::agent::planner::{
    select_hot_and_cold_cards, summarize_intent_params, try_build_shortcut_choice,
    try_build_shortcut_intents, CardPlanner, HotColdPromptContext, IntentExecutionSummary,
    MAX_COLD_CARDS,
};
use mikomai_core::domain::fact_intent::{
    EpisodicCardRecord, FactIntentPort, FactProvenanceKind, FactRecord, FactTierKind, IntentRecord,
    IntentStatusKind, NewFactRecord, ObservationState, RunRecord, RunStatusKind,
};
use mikomai_core::domain::index_card::{
    format_age_label, format_live_fact_title, format_past_context_title, CardKind, IndexCard,
};
use mikomai_core::domain::operation::OperationPlan;
use mikomai_core::domain::planner_action::{ChoiceSpec, IntentSpec, PlannerAction};
use mikomai_core::port::InferencePort;
use std::collections::HashSet;
use std::sync::Arc;

pub const DEFAULT_MAX_STEPS: i64 = 6;

#[derive(Debug, Clone)]
pub enum RunOutcome {
    Completed {
        run_id: String,
        answer: String,
        supporting_fact_ids: Vec<String>,
        episodic_card_id: String,
    },
    WaitingChoice {
        run_id: String,
        choice: ChoiceSpec,
    },
    WaitingApproval {
        run_id: String,
        plan: Option<OperationPlan>,
        message: String,
    },
    Failed {
        run_id: String,
        message: String,
    },
}

pub type StreamSink = Arc<dyn Fn(&str) + Send + Sync>;
pub type AgentProgressSink = Arc<dyn Fn(crate::event_payload::AgentProgress) + Send + Sync>;

pub struct RunCoordinator<'a> {
    pub store: Arc<dyn FactIntentPort>,
    pub dispatcher: &'a IntentDispatcher,
    pub inference: &'a dyn InferencePort,
    pub inventory: &'a [RegisteredDevice],
    pub available_tools: &'a [String],
    pub history: &'a str,
    pub attachments: &'a str,
    pub reference_material: &'a str,
    pub initial_intent_summaries: Vec<IntentExecutionSummary>,
    pub max_steps: i64,
    pub existing_run_id: Option<String>,
    pub stream_sink: Option<StreamSink>,
    pub progress_sink: Option<AgentProgressSink>,
}

impl RunCoordinator<'_> {
    fn stream(&self, text: &str) {
        if let Some(sink) = &self.stream_sink {
            sink(text);
        }
    }

    fn emit_progress(&self, phase: &str, next_action: &str, detail: impl Into<String>) {
        if let Some(sink) = &self.progress_sink {
            sink(crate::event_payload::AgentProgress {
                phase: phase.into(),
                next_action: next_action.into(),
                detail: detail.into(),
            });
        }
    }

    /// Persists an operator's choice response as a `provenance = user_input` fact.
    pub fn record_operator_choice_fact(
        &self,
        run_id: &str,
        subject_id: &str,
        selection: &str,
    ) -> AppResult<String> {
        let now = Utc::now().to_rfc3339();
        let fact_id = format!("U-{}", short_id());
        let title = format_live_fact_title(
            &fact_id,
            subject_id,
            "user_choice",
            selection,
            &[],
            "0s ago",
        );
        let body = format!(
            r#"{{"run_id":"{run_id}","selection":{}}}"#,
            serde_json::to_string(selection).map_err(|e| AppError::internal(e.to_string()))?
        );
        self.store
            .upsert_fact(
                &NewFactRecord {
                    fact_id: fact_id.clone(),
                    tier: FactTierKind::L1,
                    provenance: FactProvenanceKind::UserInput,
                    fact_type: "user_choice".into(),
                    subject_id: subject_id.into(),
                    dedup_key: run_id.into(),
                    title,
                    body_json: body,
                    anomaly_flags: Vec::new(),
                    observed_at: now,
                    fts_keywords: format!("{subject_id} user_choice {selection}"),
                },
                &[],
            )
            .map_err(|e| AppError::internal(e.message))?;
        Ok(fact_id)
    }

    /// Executes a single user mission from `runs` creation through completion,
    /// operator choice, or approval gate.
    pub async fn execute_run(&self, session_id: &str, user_prompt: &str) -> AppResult<RunOutcome> {
        let now = Utc::now().to_rfc3339();
        let run_id = self
            .existing_run_id
            .clone()
            .filter(|id| !id.trim().is_empty())
            .unwrap_or_else(|| format!("run-{}", short_id()));
        if self
            .store
            .get_run(&run_id)
            .map_err(|e| AppError::internal(e.message))?
            .is_some()
        {
            self.store
                .update_run_status(&run_id, RunStatusKind::Running, 0, &now)
                .map_err(|e| AppError::internal(e.message))?;
        } else {
            self.store
                .create_run(&RunRecord {
                    run_id: run_id.clone(),
                    session_id: session_id.into(),
                    user_prompt: user_prompt.into(),
                    status: RunStatusKind::Running,
                    step_count: 0,
                    created_at: now.clone(),
                    updated_at: now,
                })
                .map_err(|e| AppError::internal(e.message))?;
        }

        self.emit_progress(
            "開始",
            "調査計画を作成",
            "目的と対象を確認しています",
        );

        let mut current_run_fact_ids: Vec<String> = Vec::new();
        let mut opened_card_ids: Vec<String> = Vec::new();
        let mut step: i64 = 0;

        // Deterministic missing/ambiguous target prompts bypass LLM planning.
        if let Some(choice) = try_build_shortcut_choice(user_prompt, self.inventory) {
            self.store
                .update_run_status(
                    &run_id,
                    RunStatusKind::WaitingChoice,
                    0,
                    &Utc::now().to_rfc3339(),
                )
                .map_err(|e| AppError::internal(e.message))?;
            return Ok(RunOutcome::WaitingChoice { run_id, choice });
        }

        // Deterministic ARP / MAC lookup shortcut completes in 1 read without calling the LLM.
        if let Some(mac) = mikomai_core::dispatch::arp_mac_target(user_prompt) {
            if mikomai_core::dispatch::local_arp_mac_target(user_prompt).is_none() {
                let lower = user_prompt.to_lowercase();
                let matching: Vec<&RegisteredDevice> = self
                    .inventory
                    .iter()
                    .filter(|d| {
                        (!d.hostname.is_empty() && lower.contains(&d.hostname.to_lowercase()))
                            || d.ip
                                .as_deref()
                                .is_some_and(|ip| !ip.is_empty() && lower.contains(&ip.to_lowercase()))
                    })
                    .collect();
                if let Some(dev) = matching.first() {
                    if matching.len() == 1 {
                        let target = dev.hostname.clone();
                        step += 1;
                        let spec = IntentSpec {
                            lane: mikomai_core::domain::planner_action::IntentLaneSpec::SessionIo,
                            tool_kind: "get_state".into(),
                            device_id: Some(target.clone()),
                            params_json: serde_json::json!({
                                "device": target,
                                "resource": "arp",
                                "mac": mac,
                            })
                            .to_string(),
                        };
                        let records = build_intent_records(&run_id, vec![spec], self.inventory);
                        let batch = self
                            .dispatcher
                            .dispatch_batch(&run_id, step, records)
                            .await?;
                        if let Some(raw) = batch.succeeded_payloads.values().next() {
                            let answer = mikomai_core::network::arp::mac_lookup_answer(
                                &target, &mac, raw,
                            );
                            self.stream(&answer);
                            let completed_at = Utc::now().to_rfc3339();
                            let devices: Vec<String> =
                                self.inventory.iter().map(|d| d.hostname.clone()).collect();
                            let episodic_card_id = save_episodic_card(
                                self.store.as_ref(),
                                &run_id,
                                user_prompt,
                                &answer,
                                &devices,
                                &completed_at,
                            )?;
                            self.store
                                .update_run_status(
                                    &run_id,
                                    RunStatusKind::Completed,
                                    step,
                                    &completed_at,
                                )
                                .map_err(|e| AppError::internal(e.message))?;
                            return Ok(RunOutcome::Completed {
                                run_id,
                                answer,
                                supporting_fact_ids: batch.produced_fact_ids,
                                episodic_card_id,
                            });
                        }
                    }
                }
            }
        }
        {
            let probe_task = mikomai_core::TaskSnapshot::new(user_prompt);
            match mikomai_core::agent::inventory::registered_arp_decision(
                &probe_task,
                self.inventory,
            ) {
                Some(mikomai_core::PlanDecision::Observe {
                    tool,
                    target: Some(target),
                    args,
                }) => {
                    step += 1;
                    let spec = IntentSpec {
                        lane: mikomai_core::domain::planner_action::IntentLaneSpec::SessionIo,
                        tool_kind: tool,
                        device_id: Some(target.clone()),
                        params_json: args.to_string(),
                    };
                    let records = build_intent_records(&run_id, vec![spec], self.inventory);
                    let batch = self
                        .dispatcher
                        .dispatch_batch(&run_id, step, records)
                        .await?;
                    if let Some(raw) = batch.succeeded_payloads.values().next() {
                        let answer = format!(
                            "{target} のARP確認結果です。\n\n```text\n{raw}\n```"
                        );
                        self.stream(&answer);
                        let completed_at = Utc::now().to_rfc3339();
                        let devices: Vec<String> =
                            self.inventory.iter().map(|d| d.hostname.clone()).collect();
                        let episodic_card_id = save_episodic_card(
                            self.store.as_ref(),
                            &run_id,
                            user_prompt,
                            &answer,
                            &devices,
                            &completed_at,
                        )?;
                        self.store
                            .update_run_status(
                                &run_id,
                                RunStatusKind::Completed,
                                step,
                                &completed_at,
                            )
                            .map_err(|e| AppError::internal(e.message))?;
                        return Ok(RunOutcome::Completed {
                            run_id,
                            answer,
                            supporting_fact_ids: batch.produced_fact_ids,
                            episodic_card_id,
                        });
                    }
                }
                Some(mikomai_core::PlanDecision::AskUser { message }) => {
                    self.store
                        .update_run_status(
                            &run_id,
                            RunStatusKind::WaitingChoice,
                            0,
                            &Utc::now().to_rfc3339(),
                        )
                        .map_err(|e| AppError::internal(e.message))?;
                    return Ok(RunOutcome::WaitingChoice {
                        run_id,
                        choice: ChoiceSpec {
                            prompt: message,
                            options: Vec::new(),
                            reason: Some("registered_arp".into()),
                        },
                    });
                }
                _ => {}
            }
        }

        // Fast-path deterministic shortcuts bypass LLM planning for the initial dispatch.
        if let Some(shortcut_intents) = try_build_shortcut_intents(user_prompt, self.inventory) {
            step += 1;
            let summary = format_intent_specs_summary(&shortcut_intents);
            self.emit_progress("実行", "定型観測を実行", summary);
            let records = build_intent_records(&run_id, shortcut_intents, self.inventory);
            let batch = self
                .dispatcher
                .dispatch_batch(&run_id, step, records)
                .await?;
            self.emit_progress(
                "結果整理",
                "追加調査または回答を判断",
                format_batch_outcome_summary(&batch),
            );
            current_run_fact_ids.extend(batch.produced_fact_ids);
            if !batch.blocked_write_intents.is_empty() {
                return Ok(RunOutcome::WaitingApproval {
                    run_id,
                    plan: None,
                    message: "変更操作は承認ゲート待ちです。".into(),
                });
            }
        }

        let devices: Vec<String> = self.inventory.iter().map(|d| d.hostname.clone()).collect();
        let planner = CardPlanner {
            inference: self.inference,
        };
        let require_evidence = !self.inventory.is_empty() && !current_run_fact_ids.is_empty();

        while step < self.max_steps {
            step += 1;
            let now_ts = Utc::now().to_rfc3339();
            let live_facts = self
                .store
                .list_live_facts(None, 40)
                .map_err(|e| AppError::internal(e.message))?;
            let episodic = self
                .store
                .list_recent_episodic_cards(10)
                .map_err(|e| AppError::internal(e.message))?;

            let mut live_cards: Vec<IndexCard> = live_facts
                .iter()
                .map(|f| fact_record_to_card(f, &now_ts))
                .collect();
            let mut past_cards: Vec<IndexCard> = episodic
                .iter()
                .map(|e| episodic_record_to_card(e, &now_ts))
                .collect();

            // Pre-filter via FTS5 against prompt entities/keywords.
            if let Ok(hits) = self.store.search_cards_fts(user_prompt, MAX_COLD_CARDS) {
                let hit_ids: HashSet<&str> = hits.iter().map(|h| h.card_id.as_str()).collect();
                live_cards.sort_by_key(|c| !hit_ids.contains(c.card_id.as_str()));
                past_cards.sort_by_key(|c| !hit_ids.contains(c.card_id.as_str()));
            }

            let mut all_cards = Vec::with_capacity(live_cards.len() + past_cards.len());
            all_cards.extend(live_cards.iter().cloned());
            all_cards.extend(past_cards.iter().cloned());

            let (hot_cards, cold_cards) = select_hot_and_cold_cards(
                &live_cards,
                &past_cards,
                &current_run_fact_ids,
                &opened_card_ids,
                MAX_COLD_CARDS,
            );

            let intent_rows = self
                .store
                .list_intents_for_run(&run_id, None)
                .map_err(|e| AppError::internal(e.message))?;
            let mut intent_summaries: Vec<IntentExecutionSummary> =
                self.initial_intent_summaries.clone();
            intent_summaries.extend(intent_rows.iter().map(|row| IntentExecutionSummary {
                intent_id: row.intent_id.clone(),
                tool_kind: row.tool_kind.clone(),
                device_id: row.device_id.clone(),
                params_summary: summarize_intent_params(&row.params_json),
                status: format!("{:?}", row.status).to_lowercase(),
                error_summary: row.error_summary.clone(),
            }));

            let coverage = collect_coverage(self.store.as_ref(), self.inventory);
            let ctx = HotColdPromptContext {
                goal: user_prompt,
                history: self.history,
                attachments: self.attachments,
                reference_material: self.reference_material,
                hot_cards: &hot_cards,
                cold_cards: &cold_cards,
                intent_summaries: &intent_summaries,
                available_tools: self.available_tools,
                devices: &devices,
            };

            self.emit_progress(
                "計画",
                "次の操作を選択",
                format!(
                    "ステップ {}/{} を計画中（Hot Fact {}件・実行済み {}件）",
                    step,
                    self.max_steps,
                    hot_cards.len(),
                    intent_summaries.len()
                ),
            );

            let action = match planner
                .plan_step(&ctx, &all_cards, &coverage, require_evidence)
                .await
            {
                Ok(action) => action,
                Err(err) => {
                    let _ = self.store.update_run_status(
                        &run_id,
                        RunStatusKind::Failed,
                        step,
                        &Utc::now().to_rfc3339(),
                    );
                    return Ok(RunOutcome::Failed {
                        run_id,
                        message: err.message,
                    });
                }
            };

            match action {
                PlannerAction::OpenCards { card_ids } => {
                    self.emit_progress(
                        "確認",
                        "既存Factの内容を展開",
                        format!("参照カード: {}", card_ids.join(", ")),
                    );
                    for id in card_ids {
                        if !opened_card_ids.contains(&id) {
                            opened_card_ids.push(id);
                        }
                    }
                }
                PlannerAction::SearchCards { query } => {
                    self.emit_progress(
                        "確認",
                        "関連Factを検索",
                        format!("検索クエリ: {query}"),
                    );
                    if let Ok(hits) = self.store.search_cards_fts(&query, 10) {
                        for hit in hits {
                            if !opened_card_ids.contains(&hit.card_id) {
                                opened_card_ids.push(hit.card_id);
                            }
                        }
                    }
                }
                PlannerAction::DispatchIntents { intents } => {
                    let dispatch_summary = format_intent_specs_summary(&intents);
                    self.emit_progress("実行", "観測・調査を実行", dispatch_summary);
                    let records = build_intent_records(&run_id, intents, self.inventory);
                    let batch = self
                        .dispatcher
                        .dispatch_batch(&run_id, step, records)
                        .await?;
                    self.emit_progress(
                        "結果整理",
                        "追加調査または回答を判断",
                        format_batch_outcome_summary(&batch),
                    );
                    current_run_fact_ids.extend(batch.produced_fact_ids);
                    if !batch.blocked_write_intents.is_empty() {
                        return Ok(RunOutcome::WaitingApproval {
                            run_id,
                            plan: None,
                            message: "変更操作は承認ゲート待ちです。".into(),
                        });
                    }
                }
                PlannerAction::AskOperator { choice } => {
                    self.store
                        .update_run_status(
                            &run_id,
                            RunStatusKind::WaitingChoice,
                            step,
                            &Utc::now().to_rfc3339(),
                        )
                        .map_err(|e| AppError::internal(e.message))?;
                    return Ok(RunOutcome::WaitingChoice { run_id, choice });
                }
                PlannerAction::ProposeWrite { plan } => {
                    let args = serde_json::from_str(&plan.args_json)
                        .map_err(|e| AppError::invalid_input(format!("invalid plan args: {e}")))?;
                    let mut op_plan =
                        OperationPlan::new(&plan.tool_id, plan.target, args, &plan.rationale)
                            .map_err(|e| AppError::invalid_input(e.message))?;
                    if !plan.rollback_hint.is_empty() {
                        op_plan.rollback_hint = Some(plan.rollback_hint);
                    }
                    self.store
                        .update_run_status(
                            &run_id,
                            RunStatusKind::WaitingApproval,
                            step,
                            &Utc::now().to_rfc3339(),
                        )
                        .map_err(|e| AppError::internal(e.message))?;
                    return Ok(RunOutcome::WaitingApproval {
                        run_id,
                        message: format!("承認が必要です: {}", op_plan.tool_id),
                        plan: Some(op_plan),
                    });
                }
                PlannerAction::FinalAnswer {
                    answer,
                    supporting_fact_ids,
                } => {
                    self.stream(&answer);
                    let completed_at = Utc::now().to_rfc3339();
                    let episodic_card_id = save_episodic_card(
                        self.store.as_ref(),
                        &run_id,
                        user_prompt,
                        &answer,
                        &devices,
                        &completed_at,
                    )?;
                    self.store
                        .update_run_status(&run_id, RunStatusKind::Completed, step, &completed_at)
                        .map_err(|e| AppError::internal(e.message))?;
                    return Ok(RunOutcome::Completed {
                        run_id,
                        answer,
                        supporting_fact_ids,
                        episodic_card_id,
                    });
                }
            }
        }

        let _ = self.store.update_run_status(
            &run_id,
            RunStatusKind::Failed,
            step,
            &Utc::now().to_rfc3339(),
        );
        Ok(RunOutcome::Failed {
            run_id,
            message: "最大ステップ数に到達しました。".into(),
        })
    }
}

pub(crate) fn save_episodic_card(
    store: &dyn FactIntentPort,
    run_id: &str,
    user_prompt: &str,
    answer: &str,
    devices: &[String],
    created_at: &str,
) -> AppResult<String> {
    let card_id = format!("H-{}", short_id());
    let matched_entities: Vec<String> = devices
        .iter()
        .filter(|dev| user_prompt.contains(dev.as_str()) || answer.contains(dev.as_str()))
        .cloned()
        .collect();
    let subject = matched_entities
        .first()
        .cloned()
        .unwrap_or_else(|| "global".into());
    let summary_short: String = answer
        .lines()
        .next()
        .unwrap_or(answer)
        .chars()
        .take(80)
        .collect();
    let title = format_past_context_title(&card_id, &subject, &summary_short, "0s ago");
    let keywords = format!(
        "{user_prompt} {} {summary_short}",
        matched_entities.join(" ")
    );
    store
        .insert_episodic_card(
            &EpisodicCardRecord {
                card_id: card_id.clone(),
                run_id: run_id.into(),
                subject_entities: if matched_entities.is_empty() {
                    vec![subject]
                } else {
                    matched_entities
                },
                title,
                summary: summary_short,
                created_at: created_at.into(),
            },
            &keywords,
        )
        .map_err(|e| AppError::internal(e.message))?;
    Ok(card_id)
}

fn collect_coverage(
    store: &dyn FactIntentPort,
    inventory: &[RegisteredDevice],
) -> Vec<(String, String, ObservationState)> {
    let mut out = Vec::new();
    for dev in inventory {
        for source_kind in ["routing_v4", "routing_v6", "mac_table", "graph_neighbors"] {
            if let Ok(state) = store.check_observation_coverage(Some(&dev.hostname), source_kind) {
                out.push((dev.hostname.clone(), source_kind.into(), state));
            }
        }
    }
    out
}

fn normalize_intent_params(
    tool_kind: &str,
    device_id: Option<&str>,
    params_json: &str,
    inventory: &[RegisteredDevice],
) -> String {
    let mut obj = match serde_json::from_str::<serde_json::Value>(params_json) {
        Ok(serde_json::Value::Object(map)) => map,
        _ => serde_json::Map::new(),
    };
    let dev_name = device_id
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let resolve_registered_ip = |candidate: &str| -> Option<String> {
        inventory
            .iter()
            .find(|d| d.hostname.eq_ignore_ascii_case(candidate))
            .and_then(|d| d.ip.as_deref())
            .map(str::trim)
            .filter(|ip| !ip.is_empty())
            .map(str::to_owned)
    };
    match tool_kind {
        "self_network_ping" | "self_network_traceroute" | "self_network_test_connection" => {
            let existing_host = obj
                .get("host")
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            let resolved_host = match existing_host {
                Some(h) => resolve_registered_ip(&h).unwrap_or(h),
                None => dev_name
                    .map(|d| resolve_registered_ip(d).unwrap_or_else(|| d.to_owned()))
                    .unwrap_or_default(),
            };
            if !resolved_host.is_empty() {
                obj.insert("host".into(), serde_json::Value::String(resolved_host));
            }
        }
        "fetch_config" | "fetch_routing" | "fetch_arp" | "get_state" => {
            let has_device = obj
                .get("device")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|s| !s.trim().is_empty());
            if !has_device {
                if let Some(d) = dev_name {
                    obj.insert("device".into(), serde_json::Value::String(d.to_owned()));
                }
            }
            if tool_kind == "fetch_routing" && !obj.contains_key("family") {
                obj.insert("family".into(), serde_json::Value::String("both".into()));
            }
        }
        _ => {}
    }
    serde_json::Value::Object(obj).to_string()
}

fn build_intent_records(
    run_id: &str,
    specs: Vec<IntentSpec>,
    inventory: &[RegisteredDevice],
) -> Vec<IntentRecord> {
    let now = Utc::now().to_rfc3339();
    specs
        .into_iter()
        .map(|spec| {
            let lane = if spec.lane == mikomai_core::domain::planner_action::IntentLaneSpec::WriteGate
            {
                spec.lane
            } else {
                crate::intent_dispatcher::classify_tool_lane(&spec.tool_kind)
            };
            let params_json = normalize_intent_params(
                &spec.tool_kind,
                spec.device_id.as_deref(),
                &spec.params_json,
                inventory,
            );
            IntentRecord {
                intent_id: format!("int-{}", short_id()),
                run_id: run_id.into(),
                lane,
                tool_kind: spec.tool_kind,
                device_id: spec.device_id,
                params_json,
                status: IntentStatusKind::Queued,
                result_fact_ids: Vec::new(),
                error_summary: None,
                created_at: now.clone(),
                finished_at: None,
            }
        })
        .collect()
}

fn fact_record_to_card(fact: &FactRecord, now_rfc3339: &str) -> IndexCard {
    let age_label = compute_age_label(&fact.last_seen_at, now_rfc3339);
    IndexCard {
        card_id: fact.fact_id.clone(),
        kind: CardKind::LiveFact,
        subject_id: fact.subject_id.clone(),
        title: fact.title.clone(),
        anomaly_flags: fact.anomaly_flags.clone(),
        body: Some(fact.body_json.clone()),
        age_label,
    }
}

fn episodic_record_to_card(card: &EpisodicCardRecord, now_rfc3339: &str) -> IndexCard {
    let age_label = compute_age_label(&card.created_at, now_rfc3339);
    let subject = card
        .subject_entities
        .first()
        .cloned()
        .unwrap_or_else(|| "global".into());
    IndexCard {
        card_id: card.card_id.clone(),
        kind: CardKind::PastContext,
        subject_id: subject.clone(),
        title: format_past_context_title(&card.card_id, &subject, &card.summary, &age_label),
        anomaly_flags: Vec::new(),
        body: Some(card.summary.clone()),
        age_label,
    }
}

fn compute_age_label(ts_rfc3339: &str, now_rfc3339: &str) -> String {
    let parsed_ts = chrono::DateTime::parse_from_rfc3339(ts_rfc3339).map(|d| d.with_timezone(&Utc));
    let parsed_now =
        chrono::DateTime::parse_from_rfc3339(now_rfc3339).map(|d| d.with_timezone(&Utc));
    match (parsed_ts, parsed_now) {
        (Ok(ts), Ok(now)) => format_age_label((now - ts).num_seconds()),
        _ => "0s ago".into(),
    }
}

fn format_intent_specs_summary(specs: &[IntentSpec]) -> String {
    specs
        .iter()
        .map(|spec| {
            let dev = spec.device_id.as_deref().unwrap_or("local");
            match summarize_intent_params(&spec.params_json) {
                Some(params) => format!("{}({}, {})", spec.tool_kind, dev, params),
                None => format!("{}({})", spec.tool_kind, dev),
            }
        })
        .collect::<Vec<_>>()
        .join(" / ")
}

fn format_batch_outcome_summary(batch: &crate::intent_dispatcher::DispatchBatchResult) -> String {
    let mut parts = Vec::new();
    if !batch.succeeded_intent_ids.is_empty() {
        parts.push(format!("成功 {}件", batch.succeeded_intent_ids.len()));
    }
    if !batch.failed_intent_ids.is_empty() {
        parts.push(format!("失敗 {}件", batch.failed_intent_ids.len()));
    }
    if !batch.produced_fact_ids.is_empty() {
        parts.push(format!("Fact: {}", batch.produced_fact_ids.join(", ")));
    }
    if parts.is_empty() {
        "観測結果を整理しました".into()
    } else {
        parts.join(" / ")
    }
}

fn short_id() -> String {
    let full = uuid::Uuid::new_v4().simple().to_string();
    full[..8].to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::intent_dispatcher::{IntentFuture, IntentRunOutput, IntentRunner};
    use crate::scheduling::DeviceLockManager;
    use mikomai_adapters::graph::PortableGraph;
    use mikomai_core::error::CoreResult;
    use mikomai_core::port::PortFuture;
    use std::collections::VecDeque;
    use std::sync::Mutex;

    struct ScriptedInference(Mutex<VecDeque<String>>);

    impl InferencePort for ScriptedInference {
        fn complete<'a>(&'a self, _prompt: &'a str) -> PortFuture<'a, String> {
            Box::pin(async move {
                let next = self.0.lock().unwrap().pop_front().unwrap_or_else(|| {
                    r#"{"action":"final_answer","answer":"done","supporting_fact_ids":[]}"#.into()
                });
                Ok(next)
            })
        }
    }

    struct MockRunner;

    impl IntentRunner for MockRunner {
        fn run_intent<'a>(
            &'a self,
            intent: &'a IntentRecord,
        ) -> IntentFuture<'a, AppResult<IntentRunOutput>> {
            Box::pin(async move {
                let payload = match intent.tool_kind.as_str() {
                    "fetch_routing" => {
                        r#"{"family":"both","ipv4_routes":[{"prefix":"0.0.0.0/0"}],"ipv6_routes":[]}"#
                            .into()
                    }
                    _ => r#"{"entries":[]}"#.into(),
                };
                Ok(IntentRunOutput {
                    payload_json: payload,
                    raw_command: None,
                    produced_fact_ids: Vec::new(),
                    cards: Vec::new(),
                })
            })
        }
    }

    fn inv() -> Vec<RegisteredDevice> {
        vec![RegisteredDevice {
            id: Some("r1".into()),
            hostname: "R1".into(),
            ip: Some("192.0.2.1".into()),
            device_type: Some("cisco_ios".into()),
        }]
    }

    #[tokio::test]
    async fn shortcut_bypasses_planner_and_completion_persists_episodic_card() {
        let graph = PortableGraph::in_memory().await.unwrap();
        let store = graph.fact_intent_port();
        let lock_root = std::env::temp_dir().join(format!("mikomai-rc-{}", uuid::Uuid::new_v4()));
        let dispatcher = IntentDispatcher::new(
            store.clone(),
            Arc::new(MockRunner),
            Arc::new(DeviceLockManager::default()),
            lock_root.clone(),
        );

        // First response cites a fake ID -> rejected, then we supply the live fact ID via a custom wrapper
        struct DynamicAnswerInference {
            store: Arc<dyn FactIntentPort>,
        }
        impl InferencePort for DynamicAnswerInference {
            fn complete<'a>(&'a self, _prompt: &'a str) -> PortFuture<'a, String> {
                Box::pin(async move {
                    let facts: CoreResult<Vec<FactRecord>> =
                        self.store.list_live_facts(Some("R1"), 5);
                    let fid = facts.unwrap()[0].fact_id.clone();
                    Ok(format!(
                        r#"{{"action":"final_answer","answer":"R1 の IPv6 デフォルト経路が欠落しています。","supporting_fact_ids":["{fid}"]}}"#
                    ))
                })
            }
        }

        let inference = DynamicAnswerInference {
            store: store.clone(),
        };
        let inventory = inv();
        let tools = vec!["fetch_routing".into(), "mac_table".into()];
        let streamed = Arc::new(Mutex::new(String::new()));
        let streamed_clone = streamed.clone();
        let progress_events = Arc::new(Mutex::new(Vec::<crate::event_payload::AgentProgress>::new()));
        let progress_clone = progress_events.clone();
        let coordinator = RunCoordinator {
            store: store.clone(),
            dispatcher: &dispatcher,
            inference: &inference,
            inventory: &inventory,
            available_tools: &tools,
            history: "",
            attachments: "",
            reference_material: "",
            initial_intent_summaries: Vec::new(),
            max_steps: DEFAULT_MAX_STEPS,
            existing_run_id: None,
            stream_sink: Some(Arc::new(move |chunk| {
                streamed_clone.lock().unwrap().push_str(chunk);
            })),
            progress_sink: Some(Arc::new(move |progress| {
                progress_clone.lock().unwrap().push(progress);
            })),
        };

        let outcome = coordinator
            .execute_run("sess-1", "R1 のルーティングを確認して")
            .await
            .unwrap();
        match outcome {
            RunOutcome::Completed {
                run_id,
                answer,
                supporting_fact_ids,
                episodic_card_id,
            } => {
                assert!(answer.contains("IPv6"));
                assert_eq!(supporting_fact_ids.len(), 1);
                assert!(episodic_card_id.starts_with("H-"));
                assert_eq!(
                    store.get_run(&run_id).unwrap().unwrap().status,
                    RunStatusKind::Completed
                );
                let cards = store.list_recent_episodic_cards(5).unwrap();
                assert_eq!(cards.len(), 1);
                assert_eq!(cards[0].card_id, episodic_card_id);
                assert_eq!(*streamed.lock().unwrap(), answer);
                let events = progress_events.lock().unwrap();
                assert!(events.iter().any(|e| e.phase == "開始"));
                assert!(events.iter().any(|e| e.phase == "計画"));
                assert!(events.iter().any(|e| e.phase == "実行"));
                assert!(events.iter().any(|e| e.phase == "結果整理"));
            }
            other => panic!("expected Completed, got {other:?}"),
        }

        let _ = std::fs::remove_dir_all(lock_root);
    }

    #[tokio::test]
    async fn ask_operator_and_propose_write_transition_run_statuses() {
        let graph = PortableGraph::in_memory().await.unwrap();
        let store = graph.fact_intent_port();
        let lock_root = std::env::temp_dir().join(format!("mikomai-rc2-{}", uuid::Uuid::new_v4()));
        let dispatcher = IntentDispatcher::new(
            store.clone(),
            Arc::new(MockRunner),
            Arc::new(DeviceLockManager::default()),
            lock_root.clone(),
        );
        let inventory = inv();
        let tools = vec!["network_config".into()];

        // AskOperator -> WaitingChoice + user_input fact
        let ask_inf = ScriptedInference(Mutex::new(VecDeque::from([
            r#"{"action":"ask_operator","choice":{"prompt":"対象機器を選んでください","options":["R1","R2"],"reason":"unresolved_peer"}}"#.into(),
        ])));
        let coord_ask = RunCoordinator {
            store: store.clone(),
            dispatcher: &dispatcher,
            inference: &ask_inf,
            inventory: &inventory,
            available_tools: &tools,
            history: "",
            attachments: "",
            reference_material: "",
            initial_intent_summaries: Vec::new(),
            max_steps: DEFAULT_MAX_STEPS,
            existing_run_id: None,
            stream_sink: None,
            progress_sink: None,
        };
        let RunOutcome::WaitingChoice { run_id, choice } = coord_ask
            .execute_run("sess-1", "対向機器を確認")
            .await
            .unwrap()
        else {
            panic!("expected WaitingChoice");
        };
        assert_eq!(choice.options, vec!["R1", "R2"]);
        let uid = coord_ask
            .record_operator_choice_fact(&run_id, "R1", "R1")
            .unwrap();
        let ufact = store.get_fact(&uid).unwrap().unwrap();
        assert_eq!(ufact.provenance, FactProvenanceKind::UserInput);

        // ProposeWrite -> WaitingApproval with SHA-256 OperationPlan
        let write_inf = ScriptedInference(Mutex::new(VecDeque::from([
            r#"{"action":"propose_write","plan":{"tool_id":"network_config","target":"R1","args_json":"{\"vlan\":10}","rationale":"add vlan 10","rollback_hint":["no vlan 10"]}}"#.into(),
        ])));
        let coord_write = RunCoordinator {
            store: store.clone(),
            dispatcher: &dispatcher,
            inference: &write_inf,
            inventory: &inventory,
            available_tools: &tools,
            history: "",
            attachments: "",
            reference_material: "",
            initial_intent_summaries: Vec::new(),
            max_steps: DEFAULT_MAX_STEPS,
            existing_run_id: None,
            stream_sink: None,
            progress_sink: None,
        };
        let RunOutcome::WaitingApproval { run_id, plan, .. } = coord_write
            .execute_run("sess-1", "R1 に VLAN 10 を設定して")
            .await
            .unwrap()
        else {
            panic!("expected WaitingApproval");
        };
        let op = plan.expect("operation plan should be created");
        assert!(!op.plan_hash.is_empty());
        assert_eq!(
            store.get_run(&run_id).unwrap().unwrap().status,
            RunStatusKind::WaitingApproval
        );

        let _ = std::fs::remove_dir_all(lock_root);
    }
}
