//! GUI and infrastructure independent application core.
pub mod agent;
pub mod application;
pub mod attachment_policy;
pub mod attachment_transfer;
pub mod audit;
pub mod config_snmp;
pub mod device;
pub mod dispatch;
pub mod domain;
pub mod error;
pub mod graph_identity;
pub mod intent;
pub mod mib;
pub mod network;
pub mod nev;
pub mod nwdiag;
pub mod planner;
pub mod plotter;
pub mod port;
pub mod rag_translation;
pub mod redaction;
pub mod reference_context;
pub mod response;
pub mod schema;
pub mod service_ports;
pub mod snmp;
pub mod snmp_crypto;
pub mod time_calc;
pub mod tool_kind;
pub mod ui_policy;
pub mod vision;
pub use application::{ApplicationError, ApplicationResult, TaskManager};
pub use application::{ChangeService, ChatService, DiagnoseService};
pub use dispatch::{select_dispatch_mode, DispatchMode};
pub use domain::desired::{
    DesiredStatePatch, EntityRef, EntityType, Mutation, PatchError, PropertyChange, StateEntity,
    StateGraph,
};
pub use domain::{
    ActionType, Decision, Evidence, Observation, ObservationSource, OperationClass, OperationGate,
    OperationPlan, OperationStatus, Provenance, ProvenanceOrigin, Task, TaskSnapshot, TaskStatus,
};
pub use intent::is_configuration_change_request;
pub use port::{
    HistoryRepository, InferencePort, OperationRepository, PlanDecision, PlannerPort, PortFuture,
    ReportEvent, ReporterPort, SearchHit, SearchPort, TaskRepository, ToolExecutorPort, ToolResult,
};

/// Synchronously drives a future to completion on the current thread using `std::thread::park`.
pub fn block_on<F: std::future::Future>(future: F) -> F::Output {
    use std::pin::pin;
    use std::sync::Arc;
    use std::task::{Context, Poll, Wake, Waker};
    use std::thread::{self, Thread};

    struct ThreadWaker(Thread);
    impl Wake for ThreadWaker {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
        fn wake_by_ref(self: &Arc<Self>) {
            self.0.unpark();
        }
    }

    let waker = Waker::from(Arc::new(ThreadWaker(thread::current())));
    let mut cx = Context::from_waker(&waker);
    let mut future = pin!(future);
    loop {
        match future.as_mut().poll(&mut cx) {
            Poll::Ready(output) => return output,
            Poll::Pending => thread::park(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use uuid::Uuid;
    #[derive(Default)]
    struct Repo(Mutex<Vec<TaskSnapshot>>);
    impl TaskRepository for Repo {
        fn save(&self, value: &TaskSnapshot) -> ApplicationResult<()> {
            self.0
                .lock()
                .map_err(|_| ApplicationError::storage("repo lock poisoned"))?
                .push(value.clone());
            Ok(())
        }
        fn load(&self, id: Uuid) -> ApplicationResult<Option<TaskSnapshot>> {
            Ok(self
                .0
                .lock()
                .map_err(|_| ApplicationError::storage("repo lock poisoned"))?
                .iter()
                .find(|v| v.task.id == id)
                .cloned())
        }
    }
    #[test]
    fn task_manager_persists_without_gui_or_adapter() {
        let manager = application::TaskManager::new(Repo::default());
        let task = manager.start("diagnose vlan").unwrap();
        assert_eq!(
            manager.resume(task.task.id).unwrap().unwrap().task.goal,
            "diagnose vlan"
        );
    }
    #[test]
    fn operation_gate_requires_exact_plan_hash() {
        let mut plan = OperationPlan::new(
            "network_config",
            Some("sw1".into()),
            serde_json::json!({"vlan": 10}),
            "requested",
        )
        .unwrap();
        plan.status = domain::OperationStatus::Approved;
        assert!(OperationGate::authorize(&plan, Some(&plan.plan_hash)).is_ok());
        assert!(OperationGate::authorize(&plan, Some("other")).is_err());
    }

    #[test]
    fn dispatches_explanations_to_worker_and_live_checks_to_agent() {
        assert_eq!(
            select_dispatch_mode("F220のVLAN設定方法を教えて"),
            DispatchMode::Worker
        );
        assert_eq!(
            select_dispatch_mode("F220の状態を確認して"),
            DispatchMode::Agent
        );
    }
}

pub mod host_network;

pub mod watch;
