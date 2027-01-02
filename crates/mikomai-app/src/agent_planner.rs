//! Agent planning with cancellation and operation proposals.
use crate::chat::ChatListener;
use crate::debug_trace;
use crate::llm_runtime::{apple_selected_for, infer_for};
use crate::operation_proposal::OperationProposals;
use mikomai_core::port::{PlanDecision, PlannerPort, PortFuture};
use mikomai_core::TaskSnapshot;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub(super) struct FfiAgentPlanner {
    pub(super) service: std::sync::Arc<crate::MikomaiService>,
    pub(super) inventory: Vec<mikomai_core::device::RegisteredDevice>,
    pub(super) devices: Vec<String>,
    pub(super) tools: Vec<String>,
    pub(super) fact_cards: String,
    pub(super) history: String,
    pub(super) attachments: String,
    pub(super) reference_material: String,
    pub(super) proposal: Option<std::sync::Arc<dyn mikomai_core::port::OperationProposalPort>>,
    pub(super) stream_listener: Option<Arc<dyn ChatListener>>,
    pub(super) answer_streamed: Arc<AtomicBool>,
}

impl PlannerPort for FfiAgentPlanner {
    fn plan<'a>(&'a self, task: &'a TaskSnapshot) -> PortFuture<'a, PlanDecision> {
        self.plan_with_cancellation(
            task,
            self.service
                .llama
                .cancellation_flag()
                .load(Ordering::Relaxed),
        )
    }
}
struct FnInference<F>(F);
impl<F> mikomai_core::port::InferencePort for FnInference<F>
where
    F: Fn(&str) -> mikomai_core::error::CoreResult<String> + Send + Sync,
{
    fn complete<'a>(&'a self, prompt: &'a str) -> mikomai_core::port::PortFuture<'a, String> {
        Box::pin(async move { (self.0)(prompt) })
    }
}

impl FfiAgentPlanner {
    pub(super) fn plan_with_cancellation<'a>(
        &'a self,
        task: &'a TaskSnapshot,
        cancelled: bool,
    ) -> PortFuture<'a, PlanDecision> {
        Box::pin(async move {
            let inference = FnInference(|prompt: &str| {
                infer_for(&self.service, prompt).map_err(crate::error::AppError::into_core)
            });
            let worker = FnInference(|question: &str| {
                let context = mikomai_core::response::ResponseContext {
                    question,
                    history: &self.history,
                    references: &self.reference_material,
                    attachments: &self.attachments,
                };
                mikomai_core::block_on(context.answer(&inference))
            });
            let approval = OperationProposals(self.proposal.clone());
            let planner = mikomai_core::agent::AgentPlanner {
                inventory: &self.inventory,
                devices: &self.devices,
                tools: &self.tools,
                fact_cards: &self.fact_cards,
                history: &self.history,
                attachments: &self.attachments,
                reference_material: &self.reference_material,
                inference: &inference,
                worker: &worker,
                approval: &approval,
            };
            debug_trace::emit(
                "agent_query",
                serde_json::json!({"task":task, "fact_cards":self.fact_cards, "history":self.history, "attachments":self.attachments, "references":self.reference_material}),
            );
            self.answer_streamed.store(false, Ordering::Relaxed);
            let analytics = crate::runtime_support::portable_graph_for(&self.service)
                .ok()
                .and_then(|g| g.observation_analytics_port());
            let use_streaming =
                self.stream_listener.is_some() && !apple_selected_for(&self.service);
            if use_streaming {
                let listener = self.stream_listener.clone().expect("checked is_some");
                let streamed_flag = self.answer_streamed.clone();
                let stream_inf = debug_trace::StreamingInference(self.service.clone());
                let on_chunk = move |chunk: &str, done: bool| {
                    if !done && !chunk.is_empty() {
                        streamed_flag.store(true, Ordering::Relaxed);
                    }
                    listener.stream(chunk, done);
                };
                planner
                    .plan_with_cancellation_and_analytics_streaming(
                        task,
                        cancelled,
                        analytics.as_deref(),
                        Some((&stream_inf, &on_chunk)),
                    )
                    .await
            } else {
                planner
                    .plan_with_cancellation_and_analytics(task, cancelled, analytics.as_deref())
                    .await
            }
        })
    }
}
