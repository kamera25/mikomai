//! Agent planning with cancellation and operation proposals.
use crate::bridge::MikomaiPlanCallback;
use crate::callback_transport::SwiftPlanTransport;
use crate::debug_trace;
use crate::llm_runtime::infer;
use mikomai_adapters::local_llama::CANCEL_INFERENCE;
use mikomai_core::port::{PlanDecision, PlannerPort, PortFuture};
use mikomai_core::TaskSnapshot;
use std::sync::atomic::Ordering;

pub(super) struct FfiAgentPlanner {
    pub(super) inventory: Vec<mikomai_adapters::portable_device::RegisteredDevice>,
    pub(super) devices: Vec<String>,
    pub(super) tools: Vec<String>,
    pub(super) history: String,
    pub(super) attachments: String,
    pub(super) reference_material: String,
    pub(super) plan_callback: Option<MikomaiPlanCallback>,
    pub(super) callback_context: usize,
}

impl PlannerPort for FfiAgentPlanner {
    fn plan<'a>(&'a self, task: &'a TaskSnapshot) -> PortFuture<'a, PlanDecision> {
        self.plan_with_cancellation(task, CANCEL_INFERENCE.load(Ordering::Relaxed))
    }
}
impl FfiAgentPlanner {
    pub(super) fn plan_with_cancellation<'a>(
        &'a self,
        task: &'a TaskSnapshot,
        cancelled: bool,
    ) -> PortFuture<'a, PlanDecision> {
        Box::pin(async move {
            let inference = mikomai_adapters::inference::FnInference(infer);
            let worker = mikomai_adapters::inference::FnInference(|question: &str| {
                let context = mikomai_core::response::ResponseContext {
                    question,
                    history: &self.history,
                    references: &self.reference_material,
                    attachments: &self.attachments,
                };
                futures_lite::future::block_on(context.answer(&inference))
            });
            let approval = SwiftPlanTransport {
                callback: self.plan_callback,
                context: self.callback_context,
            };
            let planner = mikomai_core::agent::AgentPlanner {
                inventory: &self.inventory,
                devices: &self.devices,
                tools: &self.tools,
                history: &self.history,
                attachments: &self.attachments,
                reference_material: &self.reference_material,
                inference: &inference,
                worker: &worker,
                approval: &approval,
            };
            debug_trace::emit(
                "agent_query",
                serde_json::json!({"task":task, "history":self.history, "attachments":self.attachments, "references":self.reference_material}),
            );
            planner.plan_with_cancellation(task, cancelled).await
        })
    }
}
