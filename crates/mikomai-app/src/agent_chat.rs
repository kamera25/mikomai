//! Dispatch and orchestration of multi-step agent conversations.
use crate::agent_executor::AgentExecutor;
use crate::agent_planner::FfiAgentPlanner;
use crate::agent_reporter::AgentReporter;
use crate::audit::resume_saved_agent_task_for;
use crate::chat::{chat_with_paths, prepare_typed_attachments_for, ChatListener};
use crate::chat_input::ChatRequest;
use crate::error::{AppError, AppResult};
use crate::native_transport::{execute_fast_route, NativeReadOnlyTransport};
use crate::runtime_support::{expand_tilde, portable_runtime_for};
use crate::{attachment_upload, debug_trace, llm_runtime};
use mikomai_core::device::{CredentialedReadOnlyTransport, ReadOnlyToolRegistry};
#[derive(Default, Clone)]
struct InMemoryTaskRepository(Arc<Mutex<HashMap<uuid::Uuid, TaskSnapshot>>>);
impl mikomai_core::TaskRepository for InMemoryTaskRepository {
    fn save(&self, snapshot: &TaskSnapshot) -> Result<(), mikomai_core::ApplicationError> {
        self.0
            .lock()
            .map_err(|e| mikomai_core::ApplicationError::storage(e.to_string()))?
            .insert(snapshot.task.id, snapshot.clone());
        Ok(())
    }
    fn load(&self, id: uuid::Uuid) -> Result<Option<TaskSnapshot>, mikomai_core::ApplicationError> {
        Ok(self
            .0
            .lock()
            .map_err(|e| mikomai_core::ApplicationError::storage(e.to_string()))?
            .get(&id)
            .cloned())
    }
}
use mikomai_core::application::{ChatService, TaskManager};
use mikomai_core::port::{OperationProposalPort, ToolResult};
use mikomai_core::{DispatchMode, TaskSnapshot};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub(super) fn pending_agent_tasks_for(
    service: &crate::MikomaiService,
) -> Arc<Mutex<HashMap<uuid::Uuid, TaskSnapshot>>> {
    service
        .pending_agent_tasks
        .get_or_init(|| Arc::new(Mutex::new(HashMap::new())))
        .clone()
}

pub(super) fn resume_pending_agent_task_for(
    service: &crate::MikomaiService,
    id: uuid::Uuid,
    selection: String,
) -> AppResult<TaskSnapshot> {
    let task_owner = pending_agent_tasks_for(service);
    let mut task = task_owner
        .lock()
        .map_err(|_| AppError::internal("pending agent task state is unavailable"))?
        .remove(&id)
        .ok_or_else(|| AppError::invalid_input("agent choice session expired; please ask again"))?;
    task.evidence.push(mikomai_core::Evidence::from_tool(
        format!("__USER_CHOICE__{}", selection),
        None,
        Some("user_choice".into()),
    ));
    Ok(task)
}

pub(crate) struct ExplicitResume {
    pub(crate) resume_id: Option<uuid::Uuid>,
    pub(crate) saved_resume_id: Option<uuid::Uuid>,
    pub(crate) goal: String,
    pub(crate) selection: Option<String>,
}

/// Runs a portable multi-step agent loop using the native read-only transport
/// and operation proposal adapter.
pub(crate) fn invoke_agent(
    service: Arc<crate::MikomaiService>,
    request: &ChatRequest,
    listener: Option<Arc<dyn ChatListener>>,
) -> AppResult<String> {
    let transport = Arc::new(NativeReadOnlyTransport {
        service: service.clone(),
    });
    let proposal = Some(
        Arc::new(crate::operation_proposal::NativeOperationProposal {
            service: service.clone(),
        }) as Arc<dyn OperationProposalPort>,
    );
    run_agent_chat_inner(service, request, listener, transport, proposal, None)
}

/// Runs a portable multi-step agent loop resuming an explicit task ID without
/// legacy `__MIKOMAI_RESUME__*` text framing.
pub(crate) fn invoke_agent_with_resume(
    service: Arc<crate::MikomaiService>,
    request: &ChatRequest,
    listener: Option<Arc<dyn ChatListener>>,
    resume_id: Option<uuid::Uuid>,
    saved_resume_id: Option<uuid::Uuid>,
    goal: String,
    selection: Option<String>,
) -> AppResult<String> {
    let transport = Arc::new(NativeReadOnlyTransport {
        service: service.clone(),
    });
    let proposal = Some(
        Arc::new(crate::operation_proposal::NativeOperationProposal {
            service: service.clone(),
        }) as Arc<dyn OperationProposalPort>,
    );
    run_agent_chat_inner(
        service,
        request,
        listener,
        transport,
        proposal,
        Some(ExplicitResume {
            resume_id,
            saved_resume_id,
            goal,
            selection,
        }),
    )
}

/// Runs a portable multi-step agent loop with caller-supplied transport and
/// optional operation proposal ports.
#[cfg(test)]
pub(crate) fn run_agent_chat(
    service: Arc<crate::MikomaiService>,
    request: &ChatRequest,
    listener: Option<Arc<dyn ChatListener>>,
    transport: Arc<dyn CredentialedReadOnlyTransport>,
    proposal: Option<Arc<dyn OperationProposalPort>>,
) -> AppResult<String> {
    run_agent_chat_inner(service, request, listener, transport, proposal, None)
}

fn run_agent_chat_inner(
    app_service: Arc<crate::MikomaiService>,
    request: &ChatRequest,
    listener: Option<Arc<dyn ChatListener>>,
    transport: Arc<dyn CredentialedReadOnlyTransport>,
    proposal: Option<Arc<dyn OperationProposalPort>>,
    explicit_resume: Option<ExplicitResume>,
) -> AppResult<String> {
    request.validate()?;
    debug_trace::with_listener(listener.clone(), || {
        let incoming_for_run = request.message.clone();
        let run_id = crate::api::current_task_id()
            .unwrap_or_else(|| format!("run-{}", &uuid::Uuid::new_v4().simple().to_string()[..8]));
        app_service.record_run_start(&run_id, "", &incoming_for_run);
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let incoming = request.message.clone();
            if let Some(outcome) = attachment_upload::prepare(
                &incoming,
                &request.attachments,
                &crate::operation_proposal::OperationProposals(proposal.clone()),
            )? {
                let answer = match outcome {
                    attachment_upload::Outcome::Ask(answer) => answer,
                    attachment_upload::Outcome::Plan(plan, answer) => {
                        let plan = *plan;
                        if let Some(listener) = &listener {
                            let typed = crate::event_payload::TaskEventPayload::Approval {
                                request: crate::event_payload::ApprovalRequest {
                                    id: plan.id.to_string(),
                                    plan_hash: plan.plan_hash.clone(),
                                    tool_id: plan.tool_id.clone(),
                                    target: plan.target.clone(),
                                    rationale: plan.rationale.clone(),
                                    status: plan.status,
                                    args: plan.args.clone().into(),
                                    message: answer.clone(),
                                },
                            };
                            if !listener
                                .emit_typed(crate::event_kind::TaskEventKind::OperationPlan, typed)
                            {
                                let event = format!(
                                    "__MIKOMAI_APPROVAL_PLAN__{}",
                                    serde_json::to_string(&plan)
                                        .map_err(|e| AppError::internal(e.to_string()))?
                                );
                                listener.stream(&event, false);
                            }
                        }
                        answer
                    }
                };
                if let Some(listener) = &listener {
                    listener.stream(&answer, false);
                    listener.stream("", true);
                }
                return Ok(answer);
            }
            // Deterministic replies need neither RAG nor an agent task/status event.
            let empty_attachments = request.attachments.is_empty();
            let mut fast_failure = None;
            let next_hop = mikomai_core::dispatch::local_next_hop_shortcut(&incoming);
            if let Some(shortcut) = empty_attachments
                .then(|| {
                    next_hop
                        .clone()
                        .or_else(|| mikomai_core::dispatch::fast_route(&incoming))
                        .or_else(|| llm_runtime::nev_fast_route_for(&app_service, &incoming))
                })
                .flatten()
            {
                let registry = ReadOnlyToolRegistry::new(request.registered_devices())?;
                debug_trace::emit(
                    if next_hop.is_some() {
                        "agent_event"
                    } else {
                        "fast_route"
                    },
                    serde_json::json!({
                        "event_type":"tool_call", "target":"localhost", "confidence":1.0, "tool":shortcut.tool, "args":shortcut.args,
                    }),
                );
                let fast_intent_id = shortcut.tool.as_deref().map(|tool_name| {
                    let id = format!("int-{}", &uuid::Uuid::new_v4().simple().to_string()[..8]);
                    let lane = crate::intent_dispatcher::classify_tool_lane(tool_name);
                    let dev = shortcut
                        .args
                        .get("host")
                        .and_then(serde_json::Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .or(shortcut.target.as_deref());
                    app_service.record_intent_start(
                        &id,
                        &run_id,
                        lane,
                        tool_name,
                        dev,
                        &shortcut.args.to_string(),
                    );
                    id
                });
                let outcome = execute_fast_route(&shortcut, &registry, transport.as_ref())
                    .unwrap_or_else(|error| ToolResult {
                        success: false,
                        output: error.to_string(),
                    });
                let mut fast_fact_ids = Vec::new();
                if outcome.success {
                    if let Ok(graph) = crate::runtime_support::portable_graph_for(&app_service) {
                        let tool_name = shortcut.tool.as_deref().unwrap_or("");
                        match tool_name {
                            "self_network_ping" => {
                                let ping_host = shortcut
                                    .args
                                    .get("host")
                                    .and_then(serde_json::Value::as_str)
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                    .or(shortcut.target.as_deref());
                                let payload = crate::agent_executor::ping_fact_payload(
                                    ping_host,
                                    true,
                                    &outcome.output,
                                );
                                fast_fact_ids =
                                    crate::agent_executor::record_fact_observation_best_effort(
                                        graph.as_ref(),
                                        "self_network_ping",
                                        ping_host,
                                        Some("ping"),
                                        &payload,
                                    );
                            }
                            "get_state" => {
                                if let Some(resource) = shortcut
                                    .args
                                    .get("resource")
                                    .and_then(serde_json::Value::as_str)
                                    .filter(|s| !s.trim().is_empty())
                                {
                                    let target_dev = shortcut
                                        .target
                                        .as_deref()
                                        .or_else(|| shortcut.args["device"].as_str())
                                        .unwrap_or("localhost");
                                    fast_fact_ids =
                                        crate::agent_executor::record_fact_observation_best_effort(
                                            graph.as_ref(),
                                            resource,
                                            Some(target_dev),
                                            None,
                                            &outcome.output,
                                        );
                                }
                            }
                            "self_network_test_connection"
                            | "self_network_test_net_connection"
                            | "self_network_route"
                            | "self_network_arp"
                            | "self_network_dns"
                            | "self_network_traceroute" => {
                                let target_host = shortcut
                                    .args
                                    .get("host")
                                    .or_else(|| shortcut.args.get("destination"))
                                    .and_then(serde_json::Value::as_str)
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                    .or(shortcut.target.as_deref())
                                    .unwrap_or("localhost");
                                fast_fact_ids =
                                    crate::agent_executor::record_fact_observation_best_effort(
                                        graph.as_ref(),
                                        tool_name,
                                        Some(target_host),
                                        None,
                                        &outcome.output,
                                    );
                            }
                            _ => {}
                        }
                    }
                }
                if let Some(intent_id) = fast_intent_id {
                    let (status, err) = if outcome.success {
                        (
                            mikomai_core::domain::fact_intent::IntentStatusKind::Succeeded,
                            None,
                        )
                    } else {
                        (
                            mikomai_core::domain::fact_intent::IntentStatusKind::Failed,
                            Some(outcome.output.as_str()),
                        )
                    };
                    app_service.record_intent_finish(&intent_id, status, &fast_fact_ids, err);
                }
                debug_trace::emit(
                    if next_hop.is_some() {
                        "agent_event"
                    } else {
                        "fast_route_result"
                    },
                    serde_json::json!({
                        "event_type":"observation", "target":"localhost", "tool":shortcut.tool, "success":outcome.success, "output":outcome.output,
                    }),
                );
                if (shortcut.tool.as_deref() == Some("self_network_route")
                    || shortcut.args["resource"] == "ndp")
                    && (!outcome.success || outcome.output.trim().is_empty())
                {
                    return Err(AppError::internal(format!(
                        "自機の{}の取得に失敗しました: {}",
                        if shortcut.args["resource"] == "ndp" {
                            "NDP"
                        } else {
                            "経路"
                        },
                        if outcome.output.trim().is_empty() {
                            "取得結果が空です。"
                        } else {
                            &outcome.output
                        }
                    )));
                }
                if outcome.success {
                    let answer = if shortcut.tool.as_deref() == Some("get_state")
                        && shortcut.args["resource"] == "ndp"
                    {
                        mikomai_core::network::ndp::local_answer(&outcome.output)?
                    } else if shortcut.tool.as_deref() == Some("self_network_route") {
                        mikomai_core::network::route::local_route_answer(
                            shortcut.args["destination"]
                                .as_str()
                                .or_else(|| shortcut.args["scope"].as_str())
                                .unwrap_or("default"),
                            &outcome.output,
                        )
                    } else {
                        outcome.output
                    };
                    if let Some(listener) = &listener {
                        listener.stream(&answer, false);
                        listener.stream("", true);
                    }
                    return Ok(answer);
                }
                let mut evidence = mikomai_core::Evidence::from_tool(
                    format!("FastRouter execution failed: {}", outcome.output),
                    shortcut.target,
                    shortcut.tool,
                );
                evidence.source.success = Some(false);
                evidence.source.request = Some(shortcut.args.to_string());
                fast_failure = Some(evidence);
            }
            if let Some(reply) = empty_attachments
                .then(|| mikomai_core::dispatch::legacy_shortcut(&incoming))
                .flatten()
                .and_then(|shortcut| shortcut.reply)
            {
                if let Some(listener) = &listener {
                    listener.stream(&reply, false);
                    listener.stream("", true);
                }
                return Ok(reply);
            }
            let (resume_id, saved_resume_id, goal, selection) =
                if let Some(resume) = explicit_resume {
                    (
                        resume.resume_id,
                        resume.saved_resume_id,
                        resume.goal,
                        resume.selection,
                    )
                } else {
                    (None, None, incoming, None)
                };
            if saved_resume_id.is_none()
                && goal.trim().is_empty()
                && selection.as_deref().unwrap_or_default().is_empty()
            {
                return Err(AppError::internal("chat message is required"));
            }
            let needs_history = !request.history.is_empty()
                && ((!request.mentions_registered_device(&goal)
                    && mikomai_core::nev::is_elliptical_followup(&goal))
                    || llm_runtime::nev_needs_anaphora_context_for(&app_service, &goal));
            let history = if needs_history {
                request.last_turn_anaphora_hint().unwrap_or_default()
            } else {
                String::new()
            };
            let documents = expand_tilde(&PathBuf::from(&request.documents_dir));
            let knowledge = expand_tilde(&PathBuf::from(&request.knowledge_dir));
            let ingest_outcome =
                crate::chat_ingest::ingest_attached_documents(&app_service, request)?;
            if let Some(outcome) = &ingest_outcome {
                if outcome.ingest_only {
                    if let Some(listener) = &listener {
                        listener.stream(&outcome.summary_markdown, false);
                        listener.stream("", true);
                    }
                    return Ok(outcome.summary_markdown.clone());
                }
            }
            let attachments = prepare_typed_attachments_for(&app_service, &goal, request)?;
            let registry = ReadOnlyToolRegistry::new(request.registered_devices())?;
            let registered_devices = registry.devices().to_vec();
            let history = if needs_history && !request.mentions_registered_device(&history) {
                if let Some(recent_device) =
                    request.last_mentioned_registered_device(&registered_devices)
                {
                    if history.trim().is_empty() {
                        format!("直近の言及機器: {recent_device}")
                    } else {
                        format!("{history}\n直近の言及機器: {recent_device}")
                    }
                } else {
                    history
                }
            } else {
                history
            };
            let graph = crate::runtime_support::portable_graph_for(&app_service)?;
            let fact_cards = build_matched_fact_cards_context(
                &goal,
                &history,
                &registered_devices,
                graph.as_ref(),
            );
            let devices = registry
                .devices()
                .iter()
                .flat_map(|d| [d.hostname.clone(), d.ip.clone().unwrap_or_default()])
                .collect::<Vec<_>>();
            let followup_live_device_turn = !history.trim().is_empty()
                && (!fact_cards.trim().is_empty()
                    || mikomai_core::dispatch::select_dispatch_mode_for_devices(
                        &history, &devices,
                    ) == DispatchMode::Agent)
                && !mikomai_core::dispatch::is_explanatory_request(&goal.to_lowercase())
                && !mikomai_core::reference_context::is_explicit_manual_request(&goal);
            let rag_query = if !history.trim().is_empty() && !followup_live_device_turn {
                if let Some(last_user) = request
                    .last_user_text()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    format!("{last_user} {goal}")
                } else {
                    goal.clone()
                }
            } else {
                goal.clone()
            };
            // Plotter uses supplied topology, history and attachments, rather than
            // configuration manuals. Do not require downloading an embedding model to draw it.
            let fetch_references = !followup_live_device_turn
                && !mikomai_core::plotter::is_diagram_request(&goal)
                && !mikomai_core::network::ndp::is_local_request(&goal)
                && mikomai_core::agent::registered_manual_query(&goal, registry.devices())
                    .is_none()
                && mikomai_core::reference_context::needs_selected_references(&rag_query);
            let reference_start = std::time::Instant::now();
            let reference_material = if fetch_references && documents.is_dir() {
                chat_with_paths(
                    &app_service,
                    &rag_query,
                    documents.clone(),
                    knowledge.clone(),
                )
                .unwrap_or_default()
            } else {
                String::new()
            };
            if fetch_references && !reference_material.trim().is_empty() {
                if let Ok(graph) = crate::runtime_support::portable_graph_for(&app_service) {
                    let citations = extract_reference_citations(&reference_material);
                    let excerpt: String = reference_material.chars().take(1500).collect();
                    let payload = serde_json::json!({
                        "query": goal,
                        "brand": "nw-docs",
                        "citations": citations,
                        "output": excerpt,
                    })
                    .to_string();
                    let intent_id =
                        format!("int-{}", &uuid::Uuid::new_v4().simple().to_string()[..8]);
                    app_service.record_intent_start(
                        &intent_id,
                        &run_id,
                        mikomai_core::domain::planner_action::IntentLaneSpec::LocalDb,
                        "prefetch_rag",
                        Some("nw-docs"),
                        &serde_json::json!({"query": goal}).to_string(),
                    );
                    let fact_ids = crate::agent_executor::record_fact_observation_best_effort(
                        graph.as_ref(),
                        "prefetch_rag",
                        Some("nw-docs"),
                        Some(&goal),
                        &payload,
                    );
                    app_service.record_intent_finish(
                        &intent_id,
                        mikomai_core::domain::fact_intent::IntentStatusKind::Succeeded,
                        &fact_ids,
                        None,
                    );
                }
            }
            debug_trace::emit(
                "reference_context",
                serde_json::json!({
                    "policy": if fetch_references { "deduplicate" } else { "without_references" },
                    "prefetch":fetch_references, "characters":reference_material.chars().count(),
                    "elapsed_ms":reference_start.elapsed().as_millis(),
                }),
            );
            if fetch_references
                && reference_material.trim().is_empty()
                && mikomai_core::dispatch::select_dispatch_mode(&goal) == DispatchMode::Worker
            {
                debug_trace::emit(
                    "worker_fallback",
                    serde_json::json!({
                        "from":"worker", "to":"agent", "reason":"no_similar_knowledge", "query":goal,
                    }),
                );
            }
            let tools = registry
                .tools()
                .into_iter()
                .map(|tool| tool.id)
                .chain([
                    "query_network_graph".to_string(),
                    "query_openconfig_tree".to_string(),
                    "get_subgraph".to_string(),
                    "graph_neighbors".to_string(),
                    "graph_path".to_string(),
                    "graph_impact".to_string(),
                    "graph_route_impact".to_string(),
                    "graph_common_transit".to_string(),
                    "graph_vlan_continuity".to_string(),
                    "locate_endpoint".to_string(),
                    "read_fact".to_string(),
                    "search_facts".to_string(),
                    "find_ip_by_mac".to_string(),
                    "find_mac_by_ip".to_string(),
                    "find_interface_by_mac".to_string(),
                    "require_host_registered".to_string(),
                    "get_operation_plan".to_string(),
                    "ask_user_choice".to_string(),
                    "ask_interface_choice".to_string(),
                    "ask_ipaddress_choice".to_string(),
                    "network_config".to_string(),
                    "network_send_console_message".to_string(),
                    "network_ftp_download".to_string(),
                    "network_ftp_upload".to_string(),
                    "network_tftp_download".to_string(),
                    "network_tftp_upload".to_string(),
                ])
                .collect::<Vec<_>>();
            let reference_material =
                llm_runtime::selected_references_for_model(&app_service, &reference_material)?;
            let answer_streamed = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let planner = FfiAgentPlanner {
                service: app_service.clone(),
                inventory: registered_devices.clone(),
                devices,
                tools: tools.clone(),
                fact_cards,
                history,
                attachments: attachments.to_string(),
                reference_material,
                proposal,
                stream_listener: listener.clone(),
                answer_streamed: answer_streamed.clone(),
            };
            let rag = app_service.rag()?;
            let executor = AgentExecutor {
                service: app_service.clone(),
                registry,
                transport,
                graph: graph.clone(),
                rag,
                rag_sources: vec![documents.clone(), knowledge.clone()],
                canonical_inference: llm_runtime::infer_constrained_for,
                decision_port: Some(Arc::new(llm_runtime::ServiceDecisionPort(
                    app_service.clone(),
                ))),
                allow_refresh: crate::agent_executor::is_explicit_refresh_request(&goal),
            };
            if resume_id.is_none()
                && saved_resume_id.is_none()
                && !mikomai_core::plotter::is_diagram_request(&goal)
            {
                if let Some(store) = graph.fact_intent() {
                    let mut initial_intent_summaries = Vec::new();
                    if let Some(ref ev) = fast_failure {
                        initial_intent_summaries.push(
                            mikomai_core::agent::planner::IntentExecutionSummary {
                                intent_id: "fast_failure".into(),
                                tool_kind: ev
                                    .source
                                    .tool
                                    .clone()
                                    .unwrap_or_else(|| "fast_router".into()),
                                device_id: ev.source.target.clone(),
                                params_summary: ev
                                    .source
                                    .request
                                    .as_deref()
                                    .and_then(mikomai_core::agent::planner::summarize_intent_params),
                                status: "failed".into(),
                                error_summary: Some(ev.content.clone()),
                            },
                        );
                    }
                    let card_executor = Arc::new(AgentExecutor {
                        service: app_service.clone(),
                        registry: executor.registry.clone(),
                        transport: executor.transport.clone(),
                        graph: executor.graph.clone(),
                        rag: executor.rag.clone(),
                        rag_sources: executor.rag_sources.clone(),
                        canonical_inference: executor.canonical_inference,
                        decision_port: executor.decision_port.clone(),
                        allow_refresh: executor.allow_refresh,
                    });
                    if let Some(answer) = try_run_with_card_planner(
                        store,
                        card_executor,
                        &planner,
                        &goal,
                        initial_intent_summaries,
                        Some(run_id.clone()),
                    )? {
                        return Ok(answer);
                    }
                }
            }
            let task_snapshots = Arc::new(Mutex::new(HashMap::new()));
            let reporter = AgentReporter {
                service: app_service.clone(),
                listener: listener.clone(),
                snapshots: task_snapshots.clone(),
                answer_streamed,
            };
            let repository = InMemoryTaskRepository::default();
            let manager = TaskManager::new(repository.clone());
            let mut task = if let Some(id) = resume_id {
                resume_pending_agent_task_for(&app_service, id, selection.unwrap_or_default())?
            } else if let Some(id) = saved_resume_id {
                resume_saved_agent_task_for(&app_service, id)?
            } else {
                manager
                    .start(goal)
                    .map_err(|e| AppError::internal(e.to_string()))?
            };
            if let Some(evidence) = fast_failure {
                // Retain the failed attempt so the planner can recover without
                // blindly repeating the deterministic command.
                task.evidence.push(evidence);
            }
            if mikomai_core::plotter::is_port_diagram_request(&task.task.goal) {
                let goal_lower = task.task.goal.to_lowercase();
                for device in &registered_devices {
                    let name_hit = !device.hostname.is_empty()
                        && goal_lower.contains(&device.hostname.to_lowercase());
                    let ip_hit = device.ip.as_deref().is_some_and(|ip| {
                        !ip.is_empty() && goal_lower.contains(&ip.to_lowercase())
                    });
                    if !name_hit && !ip_hit {
                        continue;
                    }
                    let mut candidates = vec![device.hostname.as_str()];
                    if let Some(id) = device.id.as_deref() {
                        candidates.push(id);
                    }
                    if let Some(ip) = device.ip.as_deref() {
                        candidates.push(ip);
                    }
                    if let Some((device_name, info)) =
                        crate::native_execution::latest_system_info_for(&app_service, &candidates)
                    {
                        if info.model.is_some() {
                            let evidence = mikomai_core::Evidence::from_tool(
                                serde_json::json!({
                                    "device_name": device_name,
                                    "system": info.to_canonical_json(),
                                })
                                .to_string(),
                                Some(device_name),
                                Some("graph_system_info".into()),
                            );
                            task.evidence.push(evidence);
                        }
                    }
                }
            }
            mikomai_core::vision::retain_attachment_context(&mut task, &attachments);
            let task_id = task.task.id;
            task_snapshots
                .lock()
                .map_err(|_| AppError::internal("agent task snapshot state is unavailable"))?
                .insert(task_id, task.clone());
            let service = ChatService::new(&planner, &executor, &reporter).with_max_steps(10);
            let mut response = match portable_runtime_for(&app_service)?
                .block_on(manager.run_chat(&service, task))
            {
                Ok(response) => response,
                Err(error) => {
                    let failed = task_snapshots.lock().ok().and_then(|mut snapshots| {
                        snapshots.get_mut(&task_id).map(|snapshot| {
                            snapshot.status = mikomai_core::TaskStatus::Failed;
                            snapshot.clone()
                        })
                    });
                    if let Some(snapshot) = failed {
                        let _ = crate::audit::persist_agent_audit_for(
                            &app_service,
                            &snapshot,
                            serde_json::json!({"event_type":"finished","task_id":task_id,"error":error,"timestamp":chrono::Utc::now()}),
                        );
                    }
                    return Err(error.into());
                }
            };
            // Release the read guard before updating the same mutex below.
            let snapshot = {
                task_snapshots
                    .lock()
                    .map_err(|_| AppError::internal("agent task snapshot state is unavailable"))?
                    .get(&task_id)
                    .cloned()
            };
            if let Some(mut snapshot) = snapshot {
                if response.starts_with("### ❓") {
                    snapshot.status = mikomai_core::domain::TaskStatus::AwaitingInput;
                }
                if let Ok(mut snapshots) = task_snapshots.lock() {
                    snapshots.insert(task_id, snapshot.clone());
                }
                let _ = crate::audit::persist_agent_audit_for(
                    &app_service,
                    &snapshot,
                    serde_json::json!({"event_type":"state_updated","task_id":task_id,"status":snapshot.status,"timestamp":chrono::Utc::now()}),
                );
                if snapshot.status == mikomai_core::domain::TaskStatus::AwaitingInput {
                    let pending_owner = pending_agent_tasks_for(&app_service);
                    let mut pending = pending_owner.lock().map_err(|_| {
                        AppError::internal("pending agent task state is unavailable")
                    })?;
                    if pending.len() >= 128 {
                        if let Some(oldest) = pending.keys().next().copied() {
                            pending.remove(&oldest);
                        }
                    }
                    pending.insert(task_id, snapshot.clone());
                    let question = snapshot
                        .evidence
                        .last()
                        .and_then(|item| item.content.strip_prefix("__ASK_HUMAN__"))
                        .and_then(|value| serde_json::from_str::<serde_json::Value>(value).ok())
                        .unwrap_or(serde_json::Value::Null);
                    let options = question
                        .get("options")
                        .and_then(|v| v.as_array())
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|v| v.as_str().map(str::to_owned))
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    let mut display = if response.starts_with("### ❓") {
                        response
                    } else {
                        format!("### ❓ 確認要求\n{response}")
                    };
                    if !options.is_empty() {
                        display.push_str("\n\n");
                        display.push_str(
                            &options
                                .iter()
                                .enumerate()
                                .map(|(i, opt)| format!("{}. {opt}", i + 1))
                                .collect::<Vec<_>>()
                                .join("\n"),
                        );
                    }
                    if let Some(listener) = &listener {
                        listener.emit_typed(
                            crate::event_kind::TaskEventKind::AwaitingUser,
                            crate::event_payload::TaskEventPayload::Choice {
                                prompt: crate::event_payload::ChoicePrompt {
                                    task_id: task_id.to_string(),
                                    text: display.clone(),
                                    options,
                                },
                            },
                        );
                    }
                    response = display;
                }
            }
            if let Some(listener) = &listener {
                listener.stream("", true);
            }
            Ok(response)
        }));
        let result = match caught {
            Ok(result) => result,
            Err(_) => Err(AppError::internal("agent chat failed unexpectedly")),
        };
        let final_status = match &result {
            Ok(text) if text.starts_with("### ❓") => {
                mikomai_core::domain::fact_intent::RunStatusKind::WaitingChoice
            }
            Ok(_) => mikomai_core::domain::fact_intent::RunStatusKind::Completed,
            Err(err) if err.to_string().contains("停止") || err.to_string().contains("cancel") => {
                mikomai_core::domain::fact_intent::RunStatusKind::Cancelled
            }
            Err(_) => mikomai_core::domain::fact_intent::RunStatusKind::Failed,
        };
        app_service.record_run_finish(&run_id, final_status);
        if final_status == mikomai_core::domain::fact_intent::RunStatusKind::Completed {
            if let Ok(ref answer) = result {
                if !answer.trim().is_empty() {
                    if let Ok(graph) = crate::runtime_support::portable_graph_for(&app_service) {
                        if let Some(port) = graph.fact_intent() {
                            let devices: Vec<String> = request
                                .devices
                                .iter()
                                .map(|d| d.hostname.clone())
                                .filter(|s| !s.trim().is_empty())
                                .collect();
                            let _ = crate::run_coordinator::save_episodic_card(
                                port.as_ref(),
                                &run_id,
                                &incoming_for_run,
                                answer,
                                &devices,
                                &chrono::Utc::now().to_rfc3339(),
                            );
                        }
                    }
                }
            }
        }
        result
    })
}

struct ExecutorIntentRunner {
    executor: Arc<AgentExecutor>,
}

impl crate::intent_dispatcher::IntentRunner for ExecutorIntentRunner {
    fn run_intent<'a>(
        &'a self,
        intent: &'a mikomai_core::domain::fact_intent::IntentRecord,
    ) -> crate::intent_dispatcher::IntentFuture<'a, AppResult<crate::intent_dispatcher::IntentRunOutput>>
    {
        Box::pin(async move {
            let args: serde_json::Value =
                serde_json::from_str(&intent.params_json).unwrap_or_else(|_| serde_json::json!({}));
            let result = self
                .executor
                .execute_with_intent_recording(
                    &intent.tool_kind,
                    intent.device_id.as_deref(),
                    &args,
                    false,
                )
                .await
                .map_err(|e| AppError::internal(e.message))?;
            debug_trace::emit(
                "agent_event",
                serde_json::json!({
                    "event_type": "observation",
                    "evidence": {
                        "source": {
                            "tool": intent.tool_kind,
                            "target": intent.device_id,
                            "request": intent.params_json,
                            "success": result.success,
                        },
                        "content": result.output,
                    }
                }),
            );
            if !result.success {
                return Err(AppError::internal(result.output));
            }
            let effective_tool_kind = if intent.tool_kind == "get_state" {
                args.get("resource")
                    .and_then(serde_json::Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(intent.tool_kind.as_str())
            } else {
                intent.tool_kind.as_str()
            };
            let clean_output = result
                .output
                .split("\n\n[前回観測からの差分]")
                .next()
                .unwrap_or(&result.output);
            let mut fact_ids = crate::agent_executor::record_fact_observation_best_effort(
                self.executor.graph.as_ref(),
                effective_tool_kind,
                intent.device_id.as_deref(),
                None,
                clean_output,
            );
            if fact_ids.is_empty() && intent.tool_kind == "get_state" {
                if let Some(port) = self.executor.graph.fact_intent() {
                    if let Ok(live) = port.list_live_facts(intent.device_id.as_deref(), 40) {
                        let key = effective_tool_kind.to_ascii_lowercase();
                        for fact in live {
                            if fact.dedup_key.eq_ignore_ascii_case(&key)
                                || fact.fact_type.eq_ignore_ascii_case(&key)
                                || fact.fact_type.to_ascii_lowercase().starts_with(&key)
                            {
                                fact_ids.push(fact.fact_id);
                            }
                        }
                    }
                }
            }
            Ok(crate::intent_dispatcher::IntentRunOutput {
                payload_json: result.output,
                raw_command: None,
                produced_fact_ids: fact_ids,
                cards: Vec::new(),
            })
        })
    }
}

struct ServiceInferenceAdapter {
    service: Arc<crate::MikomaiService>,
}

impl mikomai_core::port::InferencePort for ServiceInferenceAdapter {
    fn complete<'a>(
        &'a self,
        prompt: &'a str,
    ) -> mikomai_core::port::PortFuture<'a, String> {
        let prompt = prompt.to_owned();
        Box::pin(async move {
            llm_runtime::infer_for(&self.service, &prompt)
                .map_err(|e| mikomai_core::error::CoreError::internal(e.to_string()))
        })
    }
}

fn emit_agent_progress_json(
    listener: &Arc<dyn ChatListener>,
    progress: crate::event_payload::AgentProgress,
) {
    let typed = crate::event_payload::TaskEventPayload::Progress {
        progress: progress.clone(),
    };
    if listener.emit_typed(crate::event_kind::TaskEventKind::Stream, typed) {
        return;
    }
    listener.stream(
        &format!(
            "__MIKOMAI_AGENT_PROGRESS__{}",
            serde_json::json!({
                "phase": progress.phase,
                "nextAction": progress.next_action,
                "detail": progress.detail,
            })
        ),
        false,
    );
}

fn try_run_with_card_planner(
    store: Arc<dyn mikomai_core::domain::fact_intent::FactIntentPort>,
    executor: Arc<AgentExecutor>,
    planner: &FfiAgentPlanner,
    goal: &str,
    initial_intent_summaries: Vec<mikomai_core::agent::planner::IntentExecutionSummary>,
    existing_run_id: Option<String>,
) -> AppResult<Option<String>> {
    let service = &planner.service;
    let inventory = &planner.inventory;
    let available_tools = &planner.tools;
    let history = &planner.history;
    let attachments = &planner.attachments;
    let reference_material = &planner.reference_material;
    let listener = &planner.stream_listener;
    let lock_root = service
        .database_path()
        .ok()
        .and_then(|p| p.parent().map(|dir| dir.join("locks")))
        .unwrap_or_else(|| std::env::temp_dir().join("mikomai-locks"));
    let mut dispatcher = crate::intent_dispatcher::IntentDispatcher::new(
        store.clone(),
        Arc::new(ExecutorIntentRunner { executor }),
        service.device_locks.get_or_init(Default::default).clone(),
        lock_root,
    );
    if let Some(l) = listener.clone() {
        dispatcher = dispatcher.with_progress_sink(Arc::new(move |msg: &str| {
            let phase = if msg.starts_with("承認待ち:") {
                "承認待ち"
            } else {
                "実行"
            };
            emit_agent_progress_json(
                &l,
                crate::event_payload::AgentProgress {
                    phase: phase.into(),
                    next_action: "ツール実行の完了を待機".into(),
                    detail: msg.to_owned(),
                },
            );
        }));
    }
    let inference = ServiceInferenceAdapter {
        service: service.clone(),
    };
    let stream_sink = listener.clone().map(|l| {
        Arc::new(move |chunk: &str| {
            l.stream(chunk, false);
        }) as crate::run_coordinator::StreamSink
    });
    let progress_sink = listener.clone().map(|l| {
        Arc::new(move |progress: crate::event_payload::AgentProgress| {
            emit_agent_progress_json(&l, progress);
        }) as crate::run_coordinator::AgentProgressSink
    });
    let coordinator = crate::run_coordinator::RunCoordinator {
        store,
        dispatcher: &dispatcher,
        inference: &inference,
        inventory,
        available_tools,
        history,
        attachments,
        reference_material,
        initial_intent_summaries,
        max_steps: crate::run_coordinator::DEFAULT_MAX_STEPS,
        existing_run_id,
        stream_sink,
        progress_sink,
    };
    let outcome = service
        .run(debug_trace::with_listener_async(
            listener.clone(),
            coordinator.execute_run("chat", goal),
        ))
        ??;
    match outcome {
        crate::run_coordinator::RunOutcome::Completed { answer, .. } => {
            if let Some(l) = listener {
                l.stream("", true);
            }
            Ok(Some(answer))
        }
        crate::run_coordinator::RunOutcome::WaitingChoice { run_id, choice } => {
            let mut display = format!("### ❓ 確認要求\n{}", choice.prompt);
            if !choice.options.is_empty() {
                display.push_str("\n\n");
                display.push_str(
                    &choice
                        .options
                        .iter()
                        .enumerate()
                        .map(|(i, opt)| format!("{}. {opt}", i + 1))
                        .collect::<Vec<_>>()
                        .join("\n"),
                );
            }
            if let Some(l) = listener {
                l.emit_typed(
                    crate::event_kind::TaskEventKind::AwaitingUser,
                    crate::event_payload::TaskEventPayload::Choice {
                        prompt: crate::event_payload::ChoicePrompt {
                            task_id: run_id,
                            text: display.clone(),
                            options: choice.options,
                        },
                    },
                );
                l.stream("", true);
            }
            Ok(Some(display))
        }
        crate::run_coordinator::RunOutcome::WaitingApproval { plan, message, .. } => {
            if let (Some(plan), Some(l)) = (plan, listener) {
                let typed = crate::event_payload::TaskEventPayload::Approval {
                    request: crate::event_payload::ApprovalRequest {
                        id: plan.id.to_string(),
                        plan_hash: plan.plan_hash.clone(),
                        tool_id: plan.tool_id.clone(),
                        target: plan.target.clone(),
                        rationale: plan.rationale.clone(),
                        status: plan.status,
                        args: plan.args.clone().into(),
                        message: message.clone(),
                    },
                };
                l.emit_typed(crate::event_kind::TaskEventKind::OperationPlan, typed);
                l.stream("", true);
            }
            Ok(Some(message))
        }
        crate::run_coordinator::RunOutcome::Failed { message, .. } => Err(AppError::internal(message)),
    }
}

pub(crate) fn build_matched_fact_cards_context(
    goal: &str,
    history: &str,
    devices: &[mikomai_core::device::RegisteredDevice],
    graph: &dyn crate::graph_port::GraphPort,
) -> String {
    let Some(port) = graph.fact_intent() else {
        return String::new();
    };
    let mut matched_subjects = std::collections::BTreeSet::<String>::new();
    for text in [goal, history] {
        if text.trim().is_empty() {
            continue;
        }
        let lower_text = text.to_ascii_lowercase();
        for dev in devices {
            if !dev.hostname.trim().is_empty()
                && lower_text.contains(&dev.hostname.to_ascii_lowercase())
            {
                matched_subjects.insert(dev.hostname.to_ascii_lowercase());
            }
            if let Some(ip) = dev.ip.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                if lower_text.contains(&ip.to_ascii_lowercase()) {
                    matched_subjects.insert(ip.to_ascii_lowercase());
                    if !dev.hostname.trim().is_empty() {
                        matched_subjects.insert(dev.hostname.to_ascii_lowercase());
                    }
                }
            }
        }
        for candidate in mikomai_core::nev::extract_host_candidates(text) {
            let lower = candidate.to_ascii_lowercase();
            matched_subjects.insert(lower.clone());
            for dev in devices {
                if dev
                    .ip
                    .as_deref()
                    .is_some_and(|ip| ip.eq_ignore_ascii_case(&candidate))
                    && !dev.hostname.trim().is_empty()
                {
                    matched_subjects.insert(dev.hostname.to_ascii_lowercase());
                }
            }
        }
    }

    let mut candidate_fact_ids = std::collections::BTreeSet::<String>::new();
    let mut ordered_ids = Vec::<String>::new();

    if let Ok(hits) = port.search_cards_fts(goal, 10) {
        for hit in hits {
            if candidate_fact_ids.insert(hit.card_id.clone()) {
                ordered_ids.push(hit.card_id);
            }
        }
    }

    if !matched_subjects.is_empty() {
        if let Ok(snapshot) = port.load_fact_intent_graph(false, 100) {
            for fact in mikomai_core::domain::fact_intent::filter_live_head_facts(
                &snapshot.facts,
                &snapshot.supersedes_edges,
            ) {
                // Keep RAG knowledge references out of the Planner's live-device Fact cards.
                if fact.fact_type == "rag_reference" {
                    continue;
                }
                let subj = fact.subject_id.to_ascii_lowercase();
                if matched_subjects.contains(&subj)
                    && candidate_fact_ids.insert(fact.fact_id.clone())
                {
                    ordered_ids.push(fact.fact_id.clone());
                }
            }
        }
    }

    if ordered_ids.is_empty() {
        return String::new();
    }

    let now = chrono::Utc::now().to_rfc3339();
    let mut lines = Vec::new();
    for fact_id in ordered_ids.into_iter().take(15) {
        if let Ok(Some(detail)) = port.get_fact_detail(&fact_id, &now) {
            if detail.fact.fact_type == "rag_reference" {
                continue;
            }
            if detail.expired {
                lines.push(format!(
                    "- {} [EXPIRED ({}s / TTL {}s)]",
                    detail.fact.title, detail.age_sec, detail.ttl_sec
                ));
            } else {
                lines.push(format!("- {}", detail.fact.title));
            }
        }
    }
    lines.join("\n")
}

fn extract_reference_citations(reference_material: &str) -> Vec<String> {
    let mut paths = Vec::new();
    for line in reference_material.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("=== 選択資料:") {
            if let (Some(start), Some(end)) = (rest.rfind('('), rest.rfind(')')) {
                if start < end {
                    let path = rest[start + 1..end].trim();
                    if !path.is_empty() && !paths.iter().any(|p| p == path) {
                        paths.push(path.to_owned());
                    }
                }
            }
        } else if let Some(start) = trimmed.find("【出典:") {
            let rest = &trimmed[start + "【出典:".len()..];
            if let Some(end) = rest.find('】') {
                let path = rest[..end].trim();
                if !path.is_empty() && !paths.iter().any(|p| p == path) {
                    paths.push(path.to_owned());
                }
            }
        }
    }
    paths
}
