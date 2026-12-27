//! Command dispatch implementation for `Engine::run`.
use super::context::TaskContext;
use super::engine::{ChatSink, Engine};
use super::types::Command;
use crate::error::AppError;
use crate::event_kind::TaskEventKind;
use crate::event_payload::TaskEventPayload;
use serde_json::Value;
use std::sync::{Arc, Mutex};
use tokio::sync::watch;

impl Engine {
    pub(super) async fn run(
        self: &Arc<Self>,
        id: &str,
        command: Command,
        mut cancel: watch::Receiver<bool>,
    ) -> Result<(TaskEventKind, String), AppError> {
        let mut permit = Some(
            self.scheduler
                .acquire(&mut cancel)
                .await
                .map_err(AppError::from_legacy_message)?,
        );
        self.event_payload(
            id,
            TaskEventKind::Running,
            TaskEventPayload::Lifecycle {
                text: String::new(),
            },
        )
        .map_err(AppError::storage)?;
        match command {
            Command::DeleteAgentTask { task_id } => {
                crate::audit::delete_agent_audit_for(
                    &self.service,
                    uuid::Uuid::parse_str(&task_id)
                        .map_err(|e| AppError::invalid_input(e.to_string()))?,
                )
                .map_err(AppError::storage)?;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::DeleteAllAgentTasks => {
                crate::audit::delete_all_agent_audits_for(&self.service)
                    .map_err(AppError::storage)?;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::RerunAgentTaskDeterministic { task_id } => {
                let parsed = uuid::Uuid::parse_str(&task_id)
                    .map_err(|e| AppError::invalid_input(e.to_string()))?;
                let report =
                    crate::watch::rerun_agent_task_deterministic(&self.service, parsed, &cancel)
                        .await
                        .map_err(AppError::from_legacy_message)?;
                self.event_payload(
                    id,
                    TaskEventKind::Stream,
                    TaskEventPayload::Stream {
                        text: report.clone(),
                        done: false,
                    },
                )
                .map_err(AppError::storage)?;
                self.event_payload(
                    id,
                    TaskEventKind::Stream,
                    TaskEventPayload::Stream {
                        text: String::new(),
                        done: true,
                    },
                )
                .map_err(AppError::storage)?;
                Ok((TaskEventKind::Completed, report))
            }
            Command::RegisterTaskFromAgentHistory {
                task_id,
                schedule_text,
            } => {
                let parsed = uuid::Uuid::parse_str(&task_id)
                    .map_err(|e| AppError::invalid_input(e.to_string()))?;
                let service = self.service.clone();
                let context = TaskContext::current()
                    .ok_or_else(|| AppError::internal("task context missing"))?;
                let change = tokio::task::spawn_blocking(move || {
                    context.scope_sync(|| {
                        crate::watch::register_task_from_history(&service, parsed, &schedule_text)
                    })
                })
                .await
                .map_err(|_| AppError::internal("register task worker failed"))?
                .map_err(AppError::from_legacy_message)?;
                self.event_payload(
                    id,
                    TaskEventKind::WatchChanged,
                    TaskEventPayload::WatchChange { change },
                )
                .map_err(AppError::storage)?;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::ConfigureModel { configuration } => {
                let context = TaskContext::current()
                    .ok_or_else(|| AppError::internal("task context missing"))?;
                let service = self.service.clone();
                tokio::task::spawn_blocking(move || {
                    context.scope_sync(|| crate::model::configure(&service, configuration))
                })
                .await
                .map_err(|_| AppError::internal("model configuration worker failed"))?
                .map_err(AppError::from_legacy_message)?;
                if *cancel.borrow() {
                    return Err(AppError::cancelled("cancelled"));
                }
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::SaveSettings { settings } => {
                self.service
                    .save_document(
                        "settings",
                        &serde_json::to_value(settings)
                            .map_err(|e| AppError::internal(e.to_string()))?,
                    )
                    .map_err(AppError::storage)?;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::SaveSessions { state } => {
                self.service
                    .save_document(
                        "sessions",
                        &serde_json::to_value(state)
                            .map_err(|e| AppError::internal(e.to_string()))?,
                    )
                    .map_err(AppError::storage)?;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::SaveConnections { connections } => {
                self.service
                    .save_document(
                        "connections",
                        &serde_json::to_value(connections)
                            .map_err(|e| AppError::internal(e.to_string()))?,
                    )
                    .map_err(AppError::storage)?;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::Contract { fixture_json } => {
                let fixture: Value = serde_json::from_str(&fixture_json)
                    .map_err(|e| AppError::invalid_input(e.to_string()))?;
                for state in fixture["states"]
                    .as_array()
                    .ok_or_else(|| AppError::invalid_input("contract states missing"))?
                {
                    let state = state
                        .as_str()
                        .ok_or_else(|| AppError::invalid_input("invalid contract state"))?;
                    if matches!(
                        state,
                        "awaiting_user" | "awaiting_approval" | "waiting_device"
                    ) {
                        permit.take();
                        self.event_payload(
                            id,
                            TaskEventKind::from_wire(state).map_err(AppError::invalid_input)?,
                            TaskEventPayload::Lifecycle {
                                text: String::new(),
                            },
                        )
                        .map_err(AppError::storage)?;
                    } else if state == "running" {
                        if permit.is_none() {
                            permit = Some(
                                self.scheduler
                                    .acquire(&mut cancel)
                                    .await
                                    .map_err(AppError::from_legacy_message)?,
                            );
                        }
                        self.event_payload(
                            id,
                            TaskEventKind::from_wire(state).map_err(AppError::invalid_input)?,
                            TaskEventPayload::Lifecycle {
                                text: String::new(),
                            },
                        )
                        .map_err(AppError::storage)?;
                    } else {
                        return Err(AppError::invalid_input("invalid contract transition"));
                    }
                }
                if let Some(events) = fixture["events"].as_array() {
                    for value in events {
                        let kind: TaskEventKind = serde_json::from_value(value["kind"].clone())
                            .map_err(|e| AppError::invalid_input(e.to_string()))?;
                        let payload: TaskEventPayload =
                            serde_json::from_value(value["payload"].clone())
                                .map_err(|e| AppError::invalid_input(e.to_string()))?;
                        self.event_payload(id, kind, payload)
                            .map_err(AppError::storage)?;
                    }
                }
                Ok((
                    TaskEventKind::Completed,
                    fixture["result"].as_str().unwrap_or("").into(),
                ))
            }
            Command::ReadDevice {
                target,
                commands,
                timeout_seconds,
            } => {
                let connection = crate::native_execution::connection(&target)
                    .map_err(AppError::from_legacy_message)?;
                permit.take();
                self.event_payload(
                    id,
                    TaskEventKind::WaitingDevice,
                    TaskEventPayload::Lifecycle {
                        text: String::new(),
                    },
                )
                .map_err(AppError::storage)?;
                let result = crate::native_execution::read_task(
                    id,
                    &connection,
                    commands,
                    timeout_seconds,
                    &mut cancel,
                    &self.scheduler,
                )
                .await
                .map_err(AppError::from_legacy_message)?;
                if result.status == "completed" {
                    Ok((TaskEventKind::Completed, result.payload.to_string()))
                } else {
                    Ok((
                        TaskEventKind::from_wire(&result.status).map_err(AppError::internal)?,
                        result.payload.to_string(),
                    ))
                }
            }
            Command::TestConnection { request } => {
                permit.take();
                self.event_payload(
                    id,
                    TaskEventKind::WaitingDevice,
                    TaskEventPayload::Lifecycle {
                        text: String::new(),
                    },
                )
                .map_err(AppError::storage)?;
                let (succeeded, message) = crate::native_execution::test_connection_task(
                    id,
                    request,
                    &mut cancel,
                    &self.scheduler,
                )
                .await
                .map_err(AppError::from_legacy_message)?;
                if succeeded {
                    Ok((TaskEventKind::Completed, message))
                } else {
                    Ok((TaskEventKind::Failed, message))
                }
            }
            Command::StartWatch => {
                let engine = self.clone();
                let context = TaskContext::current()
                    .ok_or_else(|| AppError::internal("task context missing"))?;
                tokio::task::spawn_blocking(move || {
                    context.scope_sync(|| crate::watch::start(&engine))
                })
                .await
                .map_err(|_| AppError::internal("watch start worker failed"))?
                .map_err(AppError::from_legacy_message)?;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::StopWatch => {
                permit.take();
                crate::watch::stop(self)
                    .await
                    .map_err(AppError::from_legacy_message)?;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::RunWatch { watch_id } => {
                permit.take();
                let (result, _watch_guard) =
                    crate::watch::run(self.service.clone(), watch_id, &cancel)
                    .await
                    .map_err(AppError::from_legacy_message)?;
                let terminal = result.terminal_kind();
                let text = result.display_text();
                self.event_payload(
                    id,
                    TaskEventKind::WatchRun,
                    TaskEventPayload::WatchRun { result },
                )
                .map_err(AppError::storage)?;
                Ok((terminal, text))
            }
            Command::MutateWatch { mutation } => {
                let context = TaskContext::current()
                    .ok_or_else(|| AppError::internal("task context missing"))?;
                let service = self.service.clone();
                let change = tokio::task::spawn_blocking(move || {
                    context.scope_sync(|| mutation.apply_for(&service))
                })
                        .await
                        .map_err(|_| AppError::internal("watch update worker failed"))?
                        .map_err(AppError::from_legacy_message)?;
                self.event_payload(
                    id,
                    TaskEventKind::WatchChanged,
                    TaskEventPayload::WatchChange { change },
                )
                .map_err(AppError::storage)?;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::UpdateCredentials { update } => {
                let service = self.service.clone();
                tokio::task::spawn_blocking(move || update.apply(&service))
                    .await
                    .map_err(|_| AppError::internal("credential update worker failed"))??;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::UpdateSnmpCredentials { update } => {
                let service = self.service.clone();
                tokio::task::spawn_blocking(move || update.apply(&service))
                    .await
                    .map_err(|_| AppError::internal("SNMP credential update worker failed"))??;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::CreateOperationPlan {
                connection_id,
                proposal,
                rationale,
            } => {
                let context = TaskContext::current()
                    .ok_or_else(|| AppError::internal("task context missing"))?;
                let plan = tokio::task::spawn_blocking(move || {
                    context.scope_sync(|| {
                        crate::operations::prepare_config_plan(
                            &connection_id,
                            &proposal,
                            &rationale,
                        )
                    })
                })
                .await
                .map_err(|_| AppError::internal("operation planning worker failed"))?
                .map_err(AppError::from_legacy_message)?;
                self.event_payload(
                    id,
                    TaskEventKind::OperationPlan,
                    TaskEventPayload::Approval {
                        request: crate::event_payload::ApprovalRequest {
                            id: plan.id.to_string(),
                            plan_hash: plan.plan_hash,
                            tool_id: plan.tool_id,
                            target: plan.target,
                            rationale: plan.rationale,
                            status: plan.status,
                            args: plan.args.into(),
                            message: String::new(),
                        },
                    },
                )
                .map_err(AppError::storage)?;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::ApproveOperation { plan_id, plan_hash } => {
                let service = self.service.clone();
                let context = TaskContext::current()
                    .ok_or_else(|| AppError::internal("task context missing"))?;
                tokio::task::spawn_blocking(move || {
                    context.scope_sync(|| {
                        crate::operations::approve_plan_for(&service, &plan_id, &plan_hash)
                    })
                })
                .await
                .map_err(|_| AppError::internal("operation approval worker failed"))?
                .map_err(AppError::from_legacy_message)?;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::RejectOperation { plan_id, plan_hash } => {
                let service = self.service.clone();
                let context = TaskContext::current()
                    .ok_or_else(|| AppError::internal("task context missing"))?;
                tokio::task::spawn_blocking(move || {
                    context.scope_sync(|| {
                        crate::operations::reject_plan_for(&service, &plan_id, &plan_hash)
                    })
                })
                .await
                .map_err(|_| AppError::internal("operation rejection worker failed"))?
                .map_err(AppError::from_legacy_message)?;
                Ok((TaskEventKind::Completed, String::new()))
            }
            Command::ExecuteApproved { plan_id, plan_hash } => {
                // Lock waiting never occupies a scheduler slot.
                permit.take();
                self.event_payload(
                    id,
                    TaskEventKind::WaitingDevice,
                    TaskEventPayload::Lifecycle {
                        text: String::new(),
                    },
                )
                .map_err(AppError::storage)?;
                let task_cancel = cancel.clone();
                let context = TaskContext::current()
                    .ok_or_else(|| AppError::internal("task context missing"))?;
                let service = self.service.clone();
                let result = tokio::task::spawn_blocking(move || {
                    context.scope_sync(|| {
                        crate::native_execution::execute_approved_with_cancel(
                            service,
                            &plan_id,
                            &plan_hash,
                            task_cancel,
                        )
                    })
                })
                .await
                .map_err(|_| {
                    AppError::unknown("operation worker stopped before reporting its result")
                })?
                .map_err(AppError::from_legacy_message)?;
                let kind = result.terminal_kind();
                let text = result.display_text();
                self.event_payload(
                    id,
                    TaskEventKind::OperationExecution,
                    TaskEventPayload::OperationExecution { result },
                )
                .map_err(AppError::storage)?;
                Ok((kind, text))
            }
            Command::Chat { request } => {
                let proposal_service = self.service.clone();
                let proposal_message = request.message.clone();
                let proposal_devices = request.devices.clone();
                let proposal_ctx = TaskContext::current();
                let maybe_proposal = tokio::task::spawn_blocking(move || {
                    let run = || {
                        crate::watch::maybe_propose_from_chat(
                            &proposal_service,
                            &proposal_message,
                            &proposal_devices,
                        )
                    };
                    if let Some(ctx) = proposal_ctx {
                        ctx.scope_sync(run)
                    } else {
                        run()
                    }
                })
                .await
                .map_err(|_| AppError::internal("task proposal worker failed"))?;
                if let Some(proposal) = maybe_proposal {
                    let summary = proposal.summary.clone();
                    self.event_payload(
                        id,
                        TaskEventKind::TaskProposal,
                        TaskEventPayload::TaskProposal { proposal },
                    )
                    .map_err(AppError::storage)?;
                    return Ok((TaskEventKind::AwaitingApproval, summary));
                }
                let agent = request.agent;
                permit.take();
                permit = Some(
                    self.scheduler
                        .acquire(&mut cancel)
                        .await
                        .map_err(AppError::from_legacy_message)?,
                );
                let sink: Arc<dyn crate::chat::ChatListener> = Arc::new(ChatSink {
                    engine: self.clone(),
                    id: id.into(),
                });
                let slot = Arc::new(Mutex::new(permit.take()));
                let mut context = TaskContext::current()
                    .ok_or_else(|| AppError::internal("task context missing"))?;
                context.slot = Some(slot.clone());
                let service = self.service.clone();
                let mut job = tokio::task::spawn_blocking(move || {
                    context.scope_sync(|| {
                        if agent {
                            crate::agent_chat::invoke_agent(service, &request, Some(sink))
                        } else {
                            crate::chat::assistant_chat(&request, Some(sink))
                        }
                    })
                });
                let response = tokio::select! {
                    response = &mut job => response
                        .map_err(|_| AppError::internal("chat worker failed"))?
                        .map_err(AppError::from_legacy_message)?,
                    _ = cancel.changed() => {
                        let _ = job.await;
                        return Err(AppError::cancelled("cancelled"));
                    }
                };
                let state = classify_chat_response_state(&response);
                crate::sync::lock_recover(&slot).take();
                Ok((state, response))
            }
            Command::ResumeTask {
                request,
                task_id,
                saved,
            } => {
                let parsed_id = uuid::Uuid::parse_str(task_id.trim())
                    .map_err(|e| AppError::invalid_input(format!("invalid agent task id: {e}")))?;
                permit.take();
                permit = Some(
                    self.scheduler
                        .acquire(&mut cancel)
                        .await
                        .map_err(AppError::from_legacy_message)?,
                );
                let sink: Arc<dyn crate::chat::ChatListener> = Arc::new(ChatSink {
                    engine: self.clone(),
                    id: id.into(),
                });
                let slot = Arc::new(Mutex::new(permit.take()));
                let mut context = TaskContext::current()
                    .ok_or_else(|| AppError::internal("task context missing"))?;
                context.slot = Some(slot.clone());
                let service = self.service.clone();
                let mut job = tokio::task::spawn_blocking(move || {
                    context.scope_sync(|| {
                        let (resume_id, saved_resume_id, goal, selection) = if saved {
                            (None, Some(parsed_id), String::new(), None)
                        } else {
                            (
                                Some(parsed_id),
                                None,
                                String::new(),
                                Some(request.message.trim().to_string()),
                            )
                        };
                        crate::agent_chat::invoke_agent_with_resume(
                            service,
                            &request,
                            Some(sink),
                            resume_id,
                            saved_resume_id,
                            goal,
                            selection,
                        )
                    })
                });
                let response = tokio::select! {
                    response = &mut job => response
                        .map_err(|_| AppError::internal("resume task worker failed"))?
                        .map_err(AppError::from_legacy_message)?,
                    _ = cancel.changed() => {
                        let _ = job.await;
                        return Err(AppError::cancelled("cancelled"));
                    }
                };
                let state = classify_chat_response_state(&response);
                crate::sync::lock_recover(&slot).take();
                Ok((state, response))
            }
        }
    }
}

pub(crate) fn classify_chat_response_state(response: &str) -> TaskEventKind {
    match mikomai_core::application::ChatOutcome::classify(response) {
        mikomai_core::application::ChatOutcome::AwaitingUser => TaskEventKind::AwaitingUser,
        mikomai_core::application::ChatOutcome::AwaitingApproval => TaskEventKind::AwaitingApproval,
        mikomai_core::application::ChatOutcome::Completed => TaskEventKind::Completed,
    }
}
