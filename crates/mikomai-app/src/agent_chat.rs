//! Dispatch and orchestration of multi-step agent conversations.
use crate::agent_executor::FfiAgentExecutor;
use crate::agent_planner::FfiAgentPlanner;
use crate::agent_reporter::FfiAgentReporter;
use crate::audit::{persist_agent_audit, resume_saved_agent_task};
use crate::bridge::{
    error_result, result, MikomaiPlanCallback, MikomaiResult, MikomaiStreamCallback,
    MikomaiToolCallback,
};
use crate::callback_transport::{execute_fast_route, SwiftCallbackTransport};
use crate::chat::{chat_with_paths, prepare_attachments};
use crate::runtime_support::{expand_tilde, portable_graph, portable_runtime};
use crate::service::shared_service;
use crate::{attachment_upload, debug_trace, llm_runtime};
use mikomai_adapters::headless::JsonTaskRepository;
use mikomai_core::application::{ChatService, TaskManager};
use mikomai_core::port::ToolResult;
use mikomai_core::{DispatchMode, TaskSnapshot};
use std::collections::HashMap;
use std::ffi::{c_char, CStr, CString};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub(super) fn pending_agent_tasks() -> Arc<Mutex<HashMap<uuid::Uuid, TaskSnapshot>>> {
    shared_service()
        .pending_agent_tasks
        .get_or_init(|| Arc::new(Mutex::new(HashMap::new())))
        .clone()
}

pub(super) fn resume_pending_agent_task(
    id: uuid::Uuid,
    selection: String,
) -> Result<TaskSnapshot, String> {
    let task_owner = pending_agent_tasks();
    let mut task = task_owner
        .lock()
        .map_err(|_| "pending agent task state is unavailable".to_string())?
        .remove(&id)
        .ok_or_else(|| "agent choice session expired; please ask again".to_string())?;
    task.evidence.push(mikomai_core::Evidence::from_tool(
        format!("__USER_CHOICE__{}", selection),
        None,
        Some("user_choice".into()),
    ));
    Ok(task)
}

/// Routes a request using the same portable dispatch policy as the desktop
/// planner. `devices_json` contains public device metadata only.
pub unsafe fn mikomai_dispatch_mode(
    message: *const c_char,
    devices_json: *const c_char,
) -> MikomaiResult {
    if message.is_null() || devices_json.is_null() {
        return error_result("message and device metadata must not be null".into());
    }
    let caught = std::panic::catch_unwind(|| {
        let message = CStr::from_ptr(message)
            .to_str()
            .map_err(|e| e.to_string())?;
        let devices: Vec<mikomai_adapters::portable_device::RegisteredDevice> =
            serde_json::from_str(
                CStr::from_ptr(devices_json)
                    .to_str()
                    .map_err(|e| e.to_string())?,
            )
            .map_err(|e| format!("invalid device metadata: {e}"))?;
        let names = devices
            .into_iter()
            .flat_map(|device| [device.hostname, device.ip.unwrap_or_default()])
            .collect::<Vec<_>>();
        let mode = mikomai_core::dispatch::select_dispatch_mode_for_devices(message, &names);
        Ok(match mode {
            DispatchMode::Agent => "agent",
            DispatchMode::FastRouter => "fast_router",
            DispatchMode::Worker => "worker",
        }
        .to_string())
    });
    match caught {
        Ok(Ok(value)) => result(0, value),
        Ok(Err(error)) => error_result(error),
        Err(_) => error_result("dispatch classification failed unexpectedly".into()),
    }
}

/// Runs a portable multi-step agent loop. Device execution is delegated to the
/// host callback, which resolves credentials from its own secure store.
pub unsafe fn mikomai_agent_chat_streaming(
    message: *const c_char,
    history: *const c_char,
    documents_dir: *const c_char,
    knowledge_dir: *const c_char,
    attachments: *const c_char,
    devices_json: *const c_char,
    callback: Option<MikomaiStreamCallback>,
    tool_callback: Option<MikomaiToolCallback>,
    plan_callback: Option<MikomaiPlanCallback>,
    context: *mut std::ffi::c_void,
) -> MikomaiResult {
    if message.is_null()
        || history.is_null()
        || documents_dir.is_null()
        || knowledge_dir.is_null()
        || devices_json.is_null()
        || tool_callback.is_none()
    {
        return error_result(
            "message, history, paths, device metadata and a read-only tool callback are required"
                .into(),
        );
    }
    let _debug_scope = debug_trace::Scope::enter(callback, context);
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let incoming = CStr::from_ptr(message)
            .to_str()
            .map_err(|e| e.to_string())?
            .to_owned();

        let raw_attachments = if attachments.is_null() {
            ""
        } else {
            CStr::from_ptr(attachments)
                .to_str()
                .map_err(|e| e.to_string())?
        };
        if let Some(outcome) =
            attachment_upload::prepare(&incoming, raw_attachments, plan_callback, context as usize)?
        {
            let answer = match outcome {
                attachment_upload::Outcome::Ask(answer) => answer,
                attachment_upload::Outcome::Plan(plan, answer) => {
                    if let Some(cb) = callback {
                        let event = CString::new(format!(
                            "__MIKOMAI_APPROVAL_PLAN__{}",
                            serde_json::to_string(&plan).map_err(|e| e.to_string())?
                        ))
                        .map_err(|e| e.to_string())?;
                        cb(event.as_ptr(), 0, context);
                    }
                    answer
                }
            };
            if let Some(cb) = callback {
                let text = CString::new(answer.clone()).map_err(|e| e.to_string())?;
                cb(text.as_ptr(), 0, context);
                cb(c"".as_ptr(), 1, context);
            }
            return Ok(answer);
        }
        // Deterministic replies need neither RAG nor an agent task/status event.
        let empty_attachments =
            attachments.is_null() || CStr::from_ptr(attachments).to_bytes().is_empty();
        let mut fast_failure = None;
        let next_hop = mikomai_core::dispatch::local_next_hop_shortcut(&incoming);
        if let Some(shortcut) = empty_attachments
            .then(|| {
                next_hop
                    .clone()
                    .or_else(|| mikomai_core::dispatch::fast_route(&incoming))
            })
            .flatten()
        {
            let registry = mikomai_adapters::portable_device::ReadOnlyToolRegistry::from_json(
                CStr::from_ptr(devices_json)
                    .to_str()
                    .map_err(|e| e.to_string())?,
            )?;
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
            let outcome = execute_fast_route(
                &shortcut,
                &registry,
                &SwiftCallbackTransport {
                    callback: tool_callback.unwrap(),
                    context: context as usize,
                },
            )
            .unwrap_or_else(|error| ToolResult {
                success: false,
                output: error,
            });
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
                return Err(format!(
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
                ));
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
                if let Some(cb) = callback {
                    let text = CString::new(answer.replace('\0', "")).map_err(|e| e.to_string())?;
                    cb(text.as_ptr(), 0, context);
                    let done = CString::new("").unwrap();
                    cb(done.as_ptr(), 1, context);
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
            if let Some(cb) = callback {
                let text = CString::new(reply.clone()).map_err(|e| e.to_string())?;
                cb(text.as_ptr(), 0, context);
                let done = CString::new("").unwrap();
                cb(done.as_ptr(), 1, context);
            }
            return Ok(reply);
        }
        let (resume_id, saved_resume_id, goal, selection) =
            if let Some(rest) = incoming.strip_prefix("__MIKOMAI_RESUME__") {
                let (id, selection) = rest
                    .split_once('\n')
                    .ok_or_else(|| "agent resume payload is malformed".to_string())?;
                let id = uuid::Uuid::parse_str(id.trim())
                    .map_err(|error| format!("invalid agent task id: {error}"))?;
                (
                    Some(id),
                    None,
                    String::new(),
                    Some(selection.trim().to_string()),
                )
            } else if let Some(id) = incoming.strip_prefix("__MIKOMAI_RESUME_SAVED__") {
                let id = uuid::Uuid::parse_str(id.trim())
                    .map_err(|error| format!("invalid saved agent task id: {error}"))?;
                (None, Some(id), String::new(), None)
            } else {
                (None, None, incoming, None)
            };
        if goal.trim().is_empty() && selection.as_deref().unwrap_or_default().is_empty() {
            return Err("chat message is required".into());
        }
        let history = CStr::from_ptr(history)
            .to_str()
            .map_err(|e| e.to_string())?
            .to_owned();
        let documents = expand_tilde(&PathBuf::from(
            CStr::from_ptr(documents_dir)
                .to_str()
                .map_err(|e| e.to_string())?,
        ));
        let knowledge = expand_tilde(&PathBuf::from(
            CStr::from_ptr(knowledge_dir)
                .to_str()
                .map_err(|e| e.to_string())?,
        ));
        let attachments = if attachments.is_null() {
            ""
        } else {
            CStr::from_ptr(attachments)
                .to_str()
                .map_err(|e| e.to_string())?
        };
        let attachments = prepare_attachments(&goal, attachments)?;
        let device_text = CStr::from_ptr(devices_json)
            .to_str()
            .map_err(|e| e.to_string())?;
        let registry =
            mikomai_adapters::portable_device::ReadOnlyToolRegistry::from_json(device_text)?;
        // Plotter uses supplied topology, history and attachments, rather than
        // configuration manuals. Do not require downloading an embedding model to draw it.
        let fetch_references = !mikomai_core::plotter::is_diagram_request(&goal)
            && !mikomai_core::network::ndp::is_local_request(&goal)
            && mikomai_core::agent::registered_manual_query(&goal, registry.devices()).is_none()
            && mikomai_core::reference_context::needs_selected_references(&goal);
        let reference_start = std::time::Instant::now();
        let reference_material = if fetch_references && documents.is_dir() {
            chat_with_paths(&goal, documents.clone(), knowledge.clone()).unwrap_or_default()
        } else {
            String::new()
        };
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
        let devices = registry
            .devices()
            .iter()
            .flat_map(|d| [d.hostname.clone(), d.ip.clone().unwrap_or_default()])
            .collect::<Vec<_>>();
        let tools = registry
            .tools()
            .into_iter()
            .map(|tool| tool.id)
            .chain([
                "query_network_graph".to_string(),
                "get_subgraph".to_string(),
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
        let reference_material = llm_runtime::selected_references_for_model(&reference_material)?;
        let planner = FfiAgentPlanner {
            inventory: registry.devices().to_vec(),
            devices,
            tools,
            history,
            attachments: attachments.to_string(),
            reference_material,
            plan_callback,
            callback_context: context as usize,
        };
        let graph = portable_graph()?;
        let rag = mikomai_adapters::portable_rag::PortableRag::new(
            graph.clone(),
            Arc::new(mikomai_adapters::e5_embedder::FastEmbedE5::new()),
        );
        let executor = FfiAgentExecutor {
            registry,
            transport: SwiftCallbackTransport {
                callback: tool_callback.unwrap(),
                context: context as usize,
            },
            graph,
            rag,
            rag_sources: vec![documents.clone(), knowledge.clone()],
            canonical_inference: llm_runtime::infer_constrained,
        };
        let task_snapshots = Arc::new(Mutex::new(HashMap::new()));
        let reporter = FfiAgentReporter {
            callback,
            context: context as usize,
            snapshots: task_snapshots.clone(),
        };
        let repository = JsonTaskRepository::default();
        let manager = TaskManager::new(repository.clone());
        let mut task = if let Some(id) = resume_id {
            resume_pending_agent_task(id, selection.unwrap_or_default())?
        } else if let Some(id) = saved_resume_id {
            resume_saved_agent_task(id)?
        } else {
            manager.start(goal).map_err(|error| error.to_string())?
        };
        if let Some(evidence) = fast_failure {
            // Retain the failed attempt so the planner can recover without
            // blindly repeating the deterministic command.
            task.evidence.push(evidence);
        }
        mikomai_core::vision::retain_attachment_context(&mut task, &attachments);
        let task_id = task.task.id;
        task_snapshots
            .lock()
            .map_err(|_| "agent task snapshot state is unavailable".to_string())?
            .insert(task_id, task.clone());
        let service = ChatService::new(&planner, &executor, &reporter).with_max_steps(10);
        let mut response = match portable_runtime()?.block_on(manager.run_chat(&service, task)) {
            Ok(response) => response,
            Err(error) => {
                let failed = task_snapshots.lock().ok().and_then(|mut snapshots| {
                    snapshots.get_mut(&task_id).map(|snapshot| {
                        snapshot.status = mikomai_core::TaskStatus::Failed;
                        snapshot.clone()
                    })
                });
                if let Some(snapshot) = failed {
                    let _ = persist_agent_audit(
                        &snapshot,
                        serde_json::json!({"event_type":"finished","task_id":task_id,"error":error,"timestamp":chrono::Utc::now()}),
                    );
                }
                return Err(error);
            }
        };
        // Release the read guard before updating the same mutex below.
        let snapshot = {
            task_snapshots
                .lock()
                .map_err(|_| "agent task snapshot state is unavailable".to_string())?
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
            let _ = persist_agent_audit(
                &snapshot,
                serde_json::json!({"event_type":"state_updated","task_id":task_id,"status":snapshot.status,"timestamp":chrono::Utc::now()}),
            );
            if snapshot.status == mikomai_core::domain::TaskStatus::AwaitingInput {
                let pending_owner = pending_agent_tasks();
                let mut pending = pending_owner
                    .lock()
                    .map_err(|_| "pending agent task state is unavailable".to_string())?;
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
                let display = if response.starts_with("### ❓") {
                    response
                } else {
                    format!("### ❓ 確認要求\n{response}")
                };
                let payload =
                    serde_json::json!({"task_id": task_id, "text": display, "question": question});
                response = format!("__MIKOMAI_CHOICE__{}", payload);
            }
        }
        if let Some(cb) = callback {
            let _ = CString::new("").map(|done| cb(done.as_ptr(), 1, context));
        }
        Ok(response)
    }));
    match caught {
        Ok(Ok(answer)) => result(0, answer),
        Ok(Err(error)) => error_result(error),
        Err(_) => error_result("agent chat failed unexpectedly".into()),
    }
}
