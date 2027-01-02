//! 3-lane parallel worker dispatcher for DB-driven (ARTEX-based) `intents`.
//!
//! - `local_db`: fully concurrent (graph queries, RAG, topology, canonicalize).
//! - `stateless_io`: high concurrency bounded per device (SNMP, ping, DNS, probes).
//! - `session_io`: parallel across distinct devices, strictly serialized per device
//!   via `DeviceLockManager` so multiple read intents reuse one session lock scope.
//! - `write_gate`: never executed autonomously; marked `blocked_approval` and
//!   transitions the run to `waiting_approval`.

use crate::error::AppResult;
use crate::scheduling::DeviceLockManager;
use chrono::Utc;
use mikomai_core::domain::fact_intent::{
    FactIntentPort, IntentRecord, IntentStatusKind, RunStatusKind,
};
use mikomai_core::domain::index_card::IndexCard;
use mikomai_core::domain::operation::{classify_tool, OperationClass};
use mikomai_core::domain::planner_action::IntentLaneSpec;
use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use tokio::sync::{watch, Semaphore};
use tokio::task::JoinSet;

pub const DEFAULT_STATELESS_PER_DEVICE_LIMIT: usize = 4;

/// Deterministically maps a tool kind to its execution lane.
pub fn classify_tool_lane(tool_kind: &str) -> IntentLaneSpec {
    let lower = tool_kind.trim().to_ascii_lowercase();
    if classify_tool(&lower) == OperationClass::Change
        || matches!(
            lower.as_str(),
            "network_config" | "network_ftp_upload" | "network_tftp_upload"
        )
    {
        return IntentLaneSpec::WriteGate;
    }
    if matches!(
        lower.as_str(),
        "graph_neighbors"
            | "locate_endpoint"
            | "read_fact"
            | "search_facts"
            | "graph_path"
            | "graph_impact"
            | "graph_route_impact"
            | "graph_common_transit"
            | "graph_vlan_continuity"
            | "query_network_graph"
            | "get_subgraph"
            | "find_ip_by_mac"
            | "find_mac_by_ip"
            | "find_interface_by_mac"
            | "query_rag"
            | "query_nw_db"
            | "network_query_nw_db"
            | "query_state"
            | "diff_state"
            | "self_network_nwdiag"
            | "self_network_port_diagram"
    ) {
        return IntentLaneSpec::LocalDb;
    }
    if lower.starts_with("snmp_")
        || matches!(
            lower.as_str(),
            "self_network_ping"
                | "self_network_traceroute"
                | "self_network_test_connection"
                | "self_network_test_net_connection"
                | "network_get_ip_info"
                | "self_network_route"
        )
    {
        return IntentLaneSpec::StatelessIo;
    }
    IntentLaneSpec::SessionIo
}

#[derive(Debug, Clone)]
pub struct IntentRunOutput {
    pub payload_json: String,
    pub raw_command: Option<String>,
    pub produced_fact_ids: Vec<String>,
    pub cards: Vec<IndexCard>,
}

pub type IntentFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait IntentRunner: Send + Sync {
    fn run_intent<'a>(
        &'a self,
        intent: &'a IntentRecord,
    ) -> IntentFuture<'a, AppResult<IntentRunOutput>>;
}

pub type ProgressSink = Arc<dyn Fn(&str) + Send + Sync>;

#[derive(Debug, Clone, Default)]
pub struct DispatchBatchResult {
    pub succeeded_intent_ids: Vec<String>,
    pub failed_intent_ids: Vec<String>,
    pub blocked_write_intents: Vec<IntentRecord>,
    pub emitted_cards: Vec<IndexCard>,
    pub produced_fact_ids: Vec<String>,
    pub succeeded_payloads: BTreeMap<String, String>,
}

pub struct IntentDispatcher {
    store: Arc<dyn FactIntentPort>,
    runner: Arc<dyn IntentRunner>,
    device_locks: Arc<DeviceLockManager>,
    lock_root: PathBuf,
    stateless_per_device_limit: usize,
    stateless_semaphores: Arc<Mutex<HashMap<String, Arc<Semaphore>>>>,
    progress_sink: Option<ProgressSink>,
}

impl IntentDispatcher {
    pub fn new(
        store: Arc<dyn FactIntentPort>,
        runner: Arc<dyn IntentRunner>,
        device_locks: Arc<DeviceLockManager>,
        lock_root: PathBuf,
    ) -> Self {
        Self {
            store,
            runner,
            device_locks,
            lock_root,
            stateless_per_device_limit: DEFAULT_STATELESS_PER_DEVICE_LIMIT,
            stateless_semaphores: Arc::new(Mutex::new(HashMap::new())),
            progress_sink: None,
        }
    }

    pub fn with_stateless_limit(mut self, limit: usize) -> Self {
        self.stateless_per_device_limit = limit.max(1);
        self
    }

    pub fn with_progress_sink(mut self, sink: ProgressSink) -> Self {
        self.progress_sink = Some(sink);
        self
    }

    fn emit_progress(&self, message: &str) {
        if let Some(sink) = &self.progress_sink {
            sink(message);
        }
    }

    fn stateless_semaphore(&self, key: &str) -> Arc<Semaphore> {
        let mut map = crate::sync::lock_recover(&self.stateless_semaphores);
        map.entry(key.to_owned())
            .or_insert_with(|| Arc::new(Semaphore::new(self.stateless_per_device_limit)))
            .clone()
    }

    /// Enqueues `intents` for `run_id`, isolates `write_gate` intents for approval,
    /// and executes the remaining intents concurrently across the 3 worker lanes.
    pub async fn dispatch_batch(
        &self,
        run_id: &str,
        step_count: i64,
        intents: Vec<IntentRecord>,
    ) -> AppResult<DispatchBatchResult> {
        if intents.is_empty() {
            return Ok(DispatchBatchResult::default());
        }
        self.store.enqueue_intents(&intents)?;

        let mut local_db = Vec::new();
        let mut stateless_io = Vec::new();
        let mut session_by_device: BTreeMap<String, Vec<IntentRecord>> = BTreeMap::new();
        let mut write_gate = Vec::new();

        for intent in intents {
            match intent.lane {
                IntentLaneSpec::WriteGate => write_gate.push(intent),
                IntentLaneSpec::LocalDb => local_db.push(intent),
                IntentLaneSpec::StatelessIo => stateless_io.push(intent),
                IntentLaneSpec::SessionIo => {
                    let key = intent.device_id.clone().unwrap_or_else(|| "default".into());
                    session_by_device.entry(key).or_default().push(intent);
                }
            }
        }

        let mut result = DispatchBatchResult::default();
        let now = Utc::now().to_rfc3339();

        // Gate write operations: never execute autonomously.
        if !write_gate.is_empty() {
            for mut intent in write_gate {
                intent.status = IntentStatusKind::BlockedApproval;
                intent.error_summary = Some("承認ゲート待ち".into());
                let _ = self.store.update_intent_status(
                    &intent.intent_id,
                    IntentStatusKind::BlockedApproval,
                    &[],
                    intent.error_summary.as_deref(),
                    None,
                );
                self.emit_progress(&format!("承認待ち: {}", intent.tool_kind));
                result.blocked_write_intents.push(intent);
            }
            let _ = self.store.update_run_status(
                run_id,
                RunStatusKind::WaitingApproval,
                step_count,
                &now,
            );
        }

        let mut join_set: JoinSet<Vec<SingleIntentOutcome>> = JoinSet::new();
        let parent_context = crate::api::TaskContext::current();
        let parent_listener = crate::debug_trace::current_listener();

        // Lane 1: local_db (full parallelism).
        for intent in local_db {
            let store = self.store.clone();
            let runner = self.runner.clone();
            let sink = self.progress_sink.clone();
            let ctx = parent_context.clone();
            let listener = parent_listener.clone();
            join_set.spawn(async move {
                let fut = execute_single_intent(store, runner, sink, intent);
                let out = run_with_parent_context(ctx, listener, fut).await;
                vec![out]
            });
        }

        // Lane 2: stateless_io (bounded per device).
        for intent in stateless_io {
            let key = intent.device_id.clone().unwrap_or_else(|| "global".into());
            let sem = self.stateless_semaphore(&key);
            let store = self.store.clone();
            let runner = self.runner.clone();
            let sink = self.progress_sink.clone();
            let ctx = parent_context.clone();
            let listener = parent_listener.clone();
            join_set.spawn(async move {
                let fut = async move {
                    let _permit = sem.acquire_owned().await.ok();
                    execute_single_intent(store, runner, sink, intent).await
                };
                let out = run_with_parent_context(ctx, listener, fut).await;
                vec![out]
            });
        }

        // Lane 3: session_io (parallel across distinct devices, serialized per device).
        for (device_key, batch) in session_by_device {
            let store = self.store.clone();
            let runner = self.runner.clone();
            let locks = self.device_locks.clone();
            let lock_root = self.lock_root.clone();
            let sink = self.progress_sink.clone();
            let ctx = parent_context.clone();
            let listener = parent_listener.clone();
            join_set.spawn(async move {
                let fut = async move {
                    let (_tx, mut cancel_rx) = watch::channel(false);
                    let lease = locks
                        .acquire(&device_key, false, true, false, lock_root, &mut cancel_rx)
                        .await;
                    let mut outcomes = Vec::with_capacity(batch.len());
                    match lease {
                        Ok(_guard) => {
                            for intent in batch {
                                outcomes.push(
                                    execute_single_intent(
                                        store.clone(),
                                        runner.clone(),
                                        sink.clone(),
                                        intent,
                                    )
                                    .await,
                                );
                            }
                        }
                        Err(err) => {
                            let summary = sanitize_error_summary(&err.to_string());
                            let finished_at = Utc::now().to_rfc3339();
                            for intent in batch {
                                let _ = store.update_intent_status(
                                    &intent.intent_id,
                                    IntentStatusKind::Failed,
                                    &[],
                                    Some(&summary),
                                    Some(&finished_at),
                                );
                                outcomes.push(SingleIntentOutcome {
                                    intent_id: intent.intent_id,
                                    succeeded: false,
                                    produced_fact_ids: Vec::new(),
                                    cards: Vec::new(),
                                    payload_json: None,
                                });
                            }
                        }
                    }
                    outcomes
                };
                run_with_parent_context(ctx, listener, fut).await
            });
        }

        while let Some(joined) = join_set.join_next().await {
            if let Ok(outcomes) = joined {
                for outcome in outcomes {
                    if outcome.succeeded {
                        if let Some(payload) = outcome.payload_json {
                            result.succeeded_payloads.insert(outcome.intent_id.clone(), payload);
                        }
                        result.succeeded_intent_ids.push(outcome.intent_id);
                        result.produced_fact_ids.extend(outcome.produced_fact_ids);
                        result.emitted_cards.extend(outcome.cards);
                    } else {
                        result.failed_intent_ids.push(outcome.intent_id);
                    }
                }
            }
        }

        result.succeeded_intent_ids.sort();
        result.failed_intent_ids.sort();
        Ok(result)
    }
}

struct SingleIntentOutcome {
    intent_id: String,
    succeeded: bool,
    produced_fact_ids: Vec<String>,
    cards: Vec<IndexCard>,
    payload_json: Option<String>,
}

async fn run_with_parent_context<F>(
    ctx: Option<crate::api::TaskContext>,
    listener: Option<std::sync::Arc<dyn crate::chat::ChatListener>>,
    fut: F,
) -> F::Output
where
    F: Future,
{
    let traced = crate::debug_trace::with_listener_async(listener, fut);
    if let Some(ctx) = ctx {
        ctx.scope(traced).await
    } else {
        traced.await
    }
}

async fn execute_single_intent(
    store: Arc<dyn FactIntentPort>,
    runner: Arc<dyn IntentRunner>,
    progress_sink: Option<ProgressSink>,
    intent: IntentRecord,
) -> SingleIntentOutcome {
    if let Some(sink) = &progress_sink {
        sink(&format!(
            "実行中: {} ({})",
            intent.tool_kind,
            intent.device_id.as_deref().unwrap_or("local")
        ));
    }
    let _ = store.update_intent_status(
        &intent.intent_id,
        IntentStatusKind::Running,
        &[],
        None,
        None,
    );

    match runner.run_intent(&intent).await {
        Ok(output) => {
            let observed_at = Utc::now().to_rfc3339();
            let mut fact_ids = output.produced_fact_ids;
            let mut cards = output.cards;
            if cards.is_empty() && fact_ids.is_empty() {
                if let Ok(derived) = store.record_tool_observation(
                    &intent.tool_kind,
                    intent.device_id.as_deref(),
                    output.raw_command.as_deref(),
                    &output.payload_json,
                    &observed_at,
                ) {
                    for card in &derived {
                        if !fact_ids.contains(&card.card_id) {
                            fact_ids.push(card.card_id.clone());
                        }
                    }
                    cards = derived;
                }
            }
            let _ = store.update_intent_status(
                &intent.intent_id,
                IntentStatusKind::Succeeded,
                &fact_ids,
                None,
                Some(&observed_at),
            );
            SingleIntentOutcome {
                intent_id: intent.intent_id,
                succeeded: true,
                produced_fact_ids: fact_ids,
                cards,
                payload_json: Some(output.payload_json),
            }
        }
        Err(error) => {
            let summary = sanitize_error_summary(&error.to_string());
            let finished_at = Utc::now().to_rfc3339();
            let _ = store.update_intent_status(
                &intent.intent_id,
                IntentStatusKind::Failed,
                &[],
                Some(&summary),
                Some(&finished_at),
            );
            SingleIntentOutcome {
                intent_id: intent.intent_id,
                succeeded: false,
                produced_fact_ids: Vec::new(),
                cards: Vec::new(),
                payload_json: None,
            }
        }
    }
}

/// Keeps planner-visible failure summaries concise without leaking raw JSON payloads.
pub fn sanitize_error_summary(raw: &str) -> String {
    let first_line = raw
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("intent execution failed");
    const MAX_CHARS: usize = 120;
    let count = first_line.chars().count();
    if count <= MAX_CHARS {
        first_line.to_owned()
    } else {
        let truncated: String = first_line.chars().take(MAX_CHARS).collect();
        format!("{truncated}...")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AppError;
    use mikomai_adapters::graph::PortableGraph;
    use mikomai_core::domain::fact_intent::RunRecord;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    struct TrackingRunner {
        active_global: AtomicUsize,
        max_global: AtomicUsize,
        active_by_device: Mutex<HashMap<String, usize>>,
        max_by_device: Mutex<HashMap<String, usize>>,
        delay_ms: u64,
        fail_tool: Option<String>,
    }

    impl TrackingRunner {
        fn new(delay_ms: u64) -> Self {
            Self {
                active_global: AtomicUsize::new(0),
                max_global: AtomicUsize::new(0),
                active_by_device: Mutex::new(HashMap::new()),
                max_by_device: Mutex::new(HashMap::new()),
                delay_ms,
                fail_tool: None,
            }
        }

        fn with_fail_tool(mut self, tool: &str) -> Self {
            self.fail_tool = Some(tool.into());
            self
        }
    }

    impl IntentRunner for TrackingRunner {
        fn run_intent<'a>(
            &'a self,
            intent: &'a IntentRecord,
        ) -> IntentFuture<'a, AppResult<IntentRunOutput>> {
            Box::pin(async move {
                let g = self.active_global.fetch_add(1, Ordering::SeqCst) + 1;
                self.max_global.fetch_max(g, Ordering::SeqCst);

                let dev = intent.device_id.clone().unwrap_or_else(|| "none".into());
                {
                    let mut active = self.active_by_device.lock().unwrap();
                    let cur = *active.get(&dev).unwrap_or(&0) + 1;
                    active.insert(dev.clone(), cur);
                    let mut max_map = self.max_by_device.lock().unwrap();
                    let prev_max = *max_map.get(&dev).unwrap_or(&0);
                    if cur > prev_max {
                        max_map.insert(dev.clone(), cur);
                    }
                }

                tokio::time::sleep(Duration::from_millis(self.delay_ms)).await;

                {
                    let mut active = self.active_by_device.lock().unwrap();
                    if let Some(c) = active.get_mut(&dev) {
                        *c = c.saturating_sub(1);
                    }
                }
                self.active_global.fetch_sub(1, Ordering::SeqCst);

                if self.fail_tool.as_deref() == Some(intent.tool_kind.as_str()) {
                    return Err(AppError::internal("SSH timeout\n{\"raw\":\"noise\"}"));
                }

                let payload = match intent.tool_kind.as_str() {
                    "fetch_routing" => {
                        r#"{"family":"both","ipv4_routes":[{"prefix":"0.0.0.0/0"}],"ipv6_routes":[]}"#
                            .into()
                    }
                    "graph_neighbors" => {
                        r#"{"neighbors":[{}],"unresolved_peers":[]}"#.into()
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

    fn make_intent(
        id: &str,
        lane: IntentLaneSpec,
        tool: &str,
        device: Option<&str>,
    ) -> IntentRecord {
        IntentRecord {
            intent_id: id.into(),
            run_id: "run-1".into(),
            lane,
            tool_kind: tool.into(),
            device_id: device.map(str::to_owned),
            params_json: "{}".into(),
            status: IntentStatusKind::Queued,
            result_fact_ids: Vec::new(),
            error_summary: None,
            created_at: Utc::now().to_rfc3339(),
            finished_at: None,
        }
    }

    async fn setup_store() -> Arc<dyn FactIntentPort> {
        let graph = PortableGraph::in_memory().await.unwrap();
        let store = graph.fact_intent_port();
        store
            .create_run(&RunRecord {
                run_id: "run-1".into(),
                session_id: "sess-1".into(),
                user_prompt: "check".into(),
                status: RunStatusKind::Running,
                step_count: 0,
                created_at: Utc::now().to_rfc3339(),
                updated_at: Utc::now().to_rfc3339(),
            })
            .unwrap();
        store
    }

    #[test]
    fn classifies_tools_into_expected_lanes() {
        assert_eq!(
            classify_tool_lane("graph_neighbors"),
            IntentLaneSpec::LocalDb
        );
        assert_eq!(
            classify_tool_lane("locate_endpoint"),
            IntentLaneSpec::LocalDb
        );
        assert_eq!(
            classify_tool_lane("self_network_ping"),
            IntentLaneSpec::StatelessIo
        );
        assert_eq!(classify_tool_lane("snmp_walk"), IntentLaneSpec::StatelessIo);
        assert_eq!(
            classify_tool_lane("fetch_routing"),
            IntentLaneSpec::SessionIo
        );
        assert_eq!(
            classify_tool_lane("network_config"),
            IntentLaneSpec::WriteGate
        );
    }

    #[tokio::test]
    async fn local_db_and_cross_device_session_io_run_in_parallel_while_same_device_serializes() {
        let store = setup_store().await;
        let runner = Arc::new(TrackingRunner::new(40));
        let lock_root =
            std::env::temp_dir().join(format!("mikomai-locks-{}", uuid::Uuid::new_v4()));
        let dispatcher = IntentDispatcher::new(
            store.clone(),
            runner.clone(),
            Arc::new(DeviceLockManager::default()),
            lock_root.clone(),
        );

        let batch = vec![
            make_intent(
                "i-db-1",
                IntentLaneSpec::LocalDb,
                "graph_neighbors",
                Some("R1"),
            ),
            make_intent(
                "i-db-2",
                IntentLaneSpec::LocalDb,
                "graph_neighbors",
                Some("R1"),
            ),
            make_intent(
                "i-s1-a",
                IntentLaneSpec::SessionIo,
                "fetch_routing",
                Some("R1"),
            ),
            make_intent("i-s1-b", IntentLaneSpec::SessionIo, "mac_table", Some("R1")),
            make_intent(
                "i-s2-a",
                IntentLaneSpec::SessionIo,
                "fetch_routing",
                Some("R2"),
            ),
        ];
        // Note: isolate same-device check on dedicated device R-SER
        let _ = batch;
        let batch_ser = vec![
            make_intent(
                "i-ser-1",
                IntentLaneSpec::SessionIo,
                "fetch_routing",
                Some("R-SER"),
            ),
            make_intent(
                "i-ser-2",
                IntentLaneSpec::SessionIo,
                "mac_table",
                Some("R-SER"),
            ),
            make_intent(
                "i-par-1",
                IntentLaneSpec::SessionIo,
                "fetch_routing",
                Some("R-PAR"),
            ),
            make_intent(
                "i-db-a",
                IntentLaneSpec::LocalDb,
                "graph_neighbors",
                Some("R-DB1"),
            ),
            make_intent(
                "i-db-b",
                IntentLaneSpec::LocalDb,
                "graph_neighbors",
                Some("R-DB2"),
            ),
        ];

        let outcome = dispatcher
            .dispatch_batch("run-1", 1, batch_ser)
            .await
            .unwrap();
        assert_eq!(outcome.succeeded_intent_ids.len(), 5);
        assert!(outcome.failed_intent_ids.is_empty());
        assert!(!outcome.emitted_cards.is_empty());

        // Global concurrency > 1 proves cross-lane / cross-device parallelism
        assert!(runner.max_global.load(Ordering::SeqCst) >= 2);
        // Same-device session_io intents strictly serialized (max concurrency == 1)
        let max_map = runner.max_by_device.lock().unwrap();
        assert_eq!(*max_map.get("R-SER").unwrap_or(&0), 1);

        let _ = std::fs::remove_dir_all(lock_root);
    }

    #[tokio::test]
    async fn stateless_io_caps_per_device_concurrency() {
        let store = setup_store().await;
        let runner = Arc::new(TrackingRunner::new(40));
        let lock_root =
            std::env::temp_dir().join(format!("mikomai-locks-{}", uuid::Uuid::new_v4()));
        let dispatcher = IntentDispatcher::new(
            store,
            runner.clone(),
            Arc::new(DeviceLockManager::default()),
            lock_root.clone(),
        )
        .with_stateless_limit(2);

        let batch = (0..5)
            .map(|i| {
                make_intent(
                    &format!("st-{i}"),
                    IntentLaneSpec::StatelessIo,
                    "self_network_ping",
                    Some("192.0.2.10"),
                )
            })
            .collect();

        let outcome = dispatcher.dispatch_batch("run-1", 1, batch).await.unwrap();
        assert_eq!(outcome.succeeded_intent_ids.len(), 5);
        let max_map = runner.max_by_device.lock().unwrap();
        assert!(*max_map.get("192.0.2.10").unwrap_or(&0) <= 2);

        let _ = std::fs::remove_dir_all(lock_root);
    }

    #[tokio::test]
    async fn write_gate_blocks_execution_and_failure_records_concise_summary() {
        let store = setup_store().await;
        let runner = Arc::new(TrackingRunner::new(10).with_fail_tool("fetch_routing"));
        let lock_root =
            std::env::temp_dir().join(format!("mikomai-locks-{}", uuid::Uuid::new_v4()));
        let dispatcher = IntentDispatcher::new(
            store.clone(),
            runner,
            Arc::new(DeviceLockManager::default()),
            lock_root.clone(),
        );

        let batch = vec![
            make_intent(
                "w-1",
                IntentLaneSpec::WriteGate,
                "network_config",
                Some("R1"),
            ),
            make_intent(
                "f-1",
                IntentLaneSpec::SessionIo,
                "fetch_routing",
                Some("R1"),
            ),
            make_intent(
                "ok-1",
                IntentLaneSpec::LocalDb,
                "graph_neighbors",
                Some("R1"),
            ),
        ];

        let outcome = dispatcher.dispatch_batch("run-1", 1, batch).await.unwrap();
        assert_eq!(outcome.blocked_write_intents.len(), 1);
        assert_eq!(outcome.failed_intent_ids, vec!["f-1".to_string()]);
        assert_eq!(outcome.succeeded_intent_ids, vec!["ok-1".to_string()]);

        let run = store.get_run("run-1").unwrap().unwrap();
        assert_eq!(run.status, RunStatusKind::WaitingApproval);

        let intents = store
            .list_intents_for_run("run-1", Some(IntentStatusKind::Failed))
            .unwrap();
        assert_eq!(intents.len(), 1);
        assert_eq!(intents[0].error_summary.as_deref(), Some("SSH timeout"));

        let _ = std::fs::remove_dir_all(lock_root);
    }
}
