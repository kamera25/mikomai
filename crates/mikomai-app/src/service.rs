//! Application state owned by an explicit Engine/service handle.
//! Legacy callbacks access this owner through a scoped compatibility context.
use crate::error::{AppError, AppResult};
use crate::watch::WatchController;
use mikomai_core::{OperationPlan, TaskSnapshot};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{atomic::AtomicBool, Mutex, OnceLock};

type SharedMap<K, V> = OnceLock<Result<std::sync::Arc<Mutex<HashMap<K, V>>>, String>>;

fn default_local_backend() -> std::sync::Arc<dyn mikomai_llm::LocalModelBackend> {
    #[cfg(test)]
    {
        std::sync::Arc::new(mikomai_llm_llamacpp::LocalInference::default())
    }
    #[cfg(not(test))]
    {
        std::sync::Arc::new(mikomai_llm::DisabledLocalModelBackend::new())
    }
}

pub struct MikomaiService {
    watch_control_lane: OnceLock<std::sync::Arc<tokio::sync::Semaphore>>,
    model_configuration_lane: OnceLock<std::sync::Arc<tokio::sync::Semaphore>>,
    host_network: OnceLock<std::sync::Arc<dyn mikomai_core::host_network::HostNetworkPort>>,
    secrets: OnceLock<std::sync::Arc<dyn mikomai_core::port::SecretPort>>,
    snmp_transport: OnceLock<std::sync::Arc<dyn mikomai_core::port::SnmpTransportPort>>,
    doc_ingest: OnceLock<std::sync::Arc<dyn mikomai_core::port::DocIngestPort>>,
    transfer: OnceLock<std::sync::Arc<dyn mikomai_core::port::TransferPort>>,
    canonicalizer: OnceLock<std::sync::Arc<dyn mikomai_core::port::CanonicalizerPort>>,
    #[cfg(target_os = "macos")]
    apple_factory: OnceLock<std::sync::Arc<dyn mikomai_core::port::AppleModelFactory>>,
    rag: OnceLock<std::sync::Arc<dyn mikomai_core::port::RagPort>>,
    graph_factory: OnceLock<std::sync::Arc<dyn crate::graph_port::GraphFactory>>,
    pub(crate) operation_plans: SharedMap<String, OperationPlan>,
    pub(crate) generic_execution_claims:
        OnceLock<AppResult<std::sync::Arc<Mutex<HashSet<String>>>>>,
    pub(crate) pending_agent_tasks:
        OnceLock<std::sync::Arc<Mutex<HashMap<uuid::Uuid, TaskSnapshot>>>>,
    pub(crate) rag_ingested_paths: OnceLock<std::sync::Arc<Mutex<HashSet<PathBuf>>>>,
    pub(crate) portable_graph:
        OnceLock<Mutex<Option<std::sync::Arc<dyn crate::graph_port::GraphPort>>>>,
    pub(crate) embedder: std::sync::Arc<dyn mikomai_llm::TextEmbedder>,
    pub(crate) device_workers:
        OnceLock<AppResult<std::sync::Arc<dyn crate::worker_port::DeviceWorkerPoolPort>>>,
    pub(crate) device_locks: OnceLock<std::sync::Arc<crate::scheduling::DeviceLockManager>>,
    pub(crate) inference_queue: std::sync::Arc<crate::scheduling::InferenceQueue>,
    pub(crate) watch_runtime: OnceLock<std::sync::Arc<Mutex<Option<WatchController>>>>,
    pub(crate) apple_selected: AtomicBool,
    pub(crate) llama: std::sync::Arc<dyn mikomai_llm::LocalModelBackend>,
    #[cfg(target_os = "macos")]
    pub(crate) apple_cancellation: std::sync::Arc<AtomicBool>,
    runtime: OnceLock<AppResult<tokio::runtime::Runtime>>,
    database_path: Option<PathBuf>,
    data_dir: Option<PathBuf>,
    pub(crate) document_lock: Mutex<()>,
}

impl Default for MikomaiService {
    fn default() -> Self {
        let service = Self {
            watch_control_lane: OnceLock::new(),
            model_configuration_lane: OnceLock::new(),
            host_network: OnceLock::new(),
            secrets: OnceLock::new(),
            snmp_transport: OnceLock::new(),
            doc_ingest: OnceLock::new(),
            transfer: OnceLock::new(),
            canonicalizer: OnceLock::new(),
            #[cfg(target_os = "macos")]
            apple_factory: OnceLock::new(),
            rag: OnceLock::new(),
            graph_factory: OnceLock::new(),
            operation_plans: OnceLock::new(),
            generic_execution_claims: OnceLock::new(),
            pending_agent_tasks: OnceLock::new(),
            rag_ingested_paths: OnceLock::new(),
            portable_graph: OnceLock::new(),
            embedder: std::sync::Arc::new(mikomai_llm::DisabledTextEmbedder::new()),
            device_workers: OnceLock::new(),
            device_locks: OnceLock::new(),
            inference_queue: std::sync::Arc::new(crate::scheduling::InferenceQueue::default()),
            watch_runtime: OnceLock::new(),
            apple_selected: AtomicBool::new(false),
            llama: default_local_backend(),
            #[cfg(target_os = "macos")]
            apple_cancellation: std::sync::Arc::new(AtomicBool::new(false)),
            runtime: OnceLock::new(),
            database_path: None,
            data_dir: None,
            document_lock: Mutex::new(()),
        };
        #[cfg(test)]
        let service = crate::test_adapters::wire(service);
        service
    }
}

impl MikomaiService {
    /// Inject a concrete local inference backend (e.g. `mikomai_llm_llamacpp::LocalInference`).
    pub fn with_local_backend(
        mut self,
        llama: std::sync::Arc<dyn mikomai_llm::LocalModelBackend>,
    ) -> Self {
        self.llama = llama;
        self
    }
    /// Inject a concrete text embedding backend (e.g. `mikomai_llm_llamacpp::EmbeddingGemma2Gguf`).
    pub fn with_embedder(
        mut self,
        embedder: std::sync::Arc<dyn mikomai_llm::TextEmbedder>,
    ) -> Self {
        self.embedder = embedder;
        self
    }
    /// Reserve the FIFO position at submission, before the runtime can reorder jobs.
    fn reserve_lane(
        &self,
        lane: &OnceLock<std::sync::Arc<tokio::sync::Semaphore>>,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<
                    Output = Result<tokio::sync::OwnedSemaphorePermit, tokio::sync::AcquireError>,
                > + Send,
        >,
    > {
        use std::future::Future;
        let lane = lane
            .get_or_init(|| std::sync::Arc::new(tokio::sync::Semaphore::new(1)))
            .clone();
        let mut reservation = Box::pin(lane.acquire_owned());
        let mut context = std::task::Context::from_waker(std::task::Waker::noop());
        match reservation.as_mut().poll(&mut context) {
            std::task::Poll::Ready(result) => Box::pin(std::future::ready(result)),
            std::task::Poll::Pending => reservation,
        }
    }
    pub(crate) fn reserve_model_configuration(
        &self,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<
                    Output = Result<tokio::sync::OwnedSemaphorePermit, tokio::sync::AcquireError>,
                > + Send,
        >,
    > {
        self.reserve_lane(&self.model_configuration_lane)
    }
    pub(crate) fn reserve_watch_control(
        &self,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<
                    Output = Result<tokio::sync::OwnedSemaphorePermit, tokio::sync::AcquireError>,
                > + Send,
        >,
    > {
        self.reserve_lane(&self.watch_control_lane)
    }
    pub(crate) fn database_path(&self) -> AppResult<PathBuf> {
        self.database_path
            .clone()
            .map(Ok)
            .unwrap_or_else(crate::runtime_support::resolve_portable_graph_path)
    }
    pub fn with_host_network(
        port: std::sync::Arc<dyn mikomai_core::host_network::HostNetworkPort>,
    ) -> Self {
        let mut service = Self::default();
        service.host_network = OnceLock::from(port);
        service
    }
    /// Inject a concrete `HostNetworkPort` implementation from a composition root.
    pub fn with_host_network_instance(
        self,
        port: std::sync::Arc<dyn mikomai_core::host_network::HostNetworkPort>,
    ) -> Self {
        let _ = self.host_network.set(port);
        self
    }
    /// Inject a concrete `SecretPort` implementation from a composition root.
    pub fn with_secrets(self, port: std::sync::Arc<dyn mikomai_core::port::SecretPort>) -> Self {
        let _ = self.secrets.set(port);
        self
    }
    /// Inject a concrete `SnmpTransportPort` implementation from a composition root.
    pub fn with_snmp_transport(
        self,
        port: std::sync::Arc<dyn mikomai_core::port::SnmpTransportPort>,
    ) -> Self {
        let _ = self.snmp_transport.set(port);
        self
    }
    /// Inject a concrete `DocIngestPort` implementation from a composition root.
    pub fn with_doc_ingest(
        self,
        port: std::sync::Arc<dyn mikomai_core::port::DocIngestPort>,
    ) -> Self {
        let _ = self.doc_ingest.set(port);
        self
    }
    /// Inject a concrete `TransferPort` implementation from a composition root.
    pub fn with_transfer(self, port: std::sync::Arc<dyn mikomai_core::port::TransferPort>) -> Self {
        let _ = self.transfer.set(port);
        self
    }
    /// Inject a concrete `CanonicalizerPort` implementation from a composition root.
    pub fn with_canonicalizer(
        self,
        port: std::sync::Arc<dyn mikomai_core::port::CanonicalizerPort>,
    ) -> Self {
        let _ = self.canonicalizer.set(port);
        self
    }
    /// Inject a concrete `AppleModelFactory` implementation from a composition root.
    #[cfg(target_os = "macos")]
    pub fn with_apple_factory(
        self,
        port: std::sync::Arc<dyn mikomai_core::port::AppleModelFactory>,
    ) -> Self {
        let _ = self.apple_factory.set(port);
        self
    }
    /// Inject a concrete `DeviceWorkerPoolPort` implementation from a composition root.
    pub fn with_device_workers(
        self,
        pool: std::sync::Arc<dyn crate::worker_port::DeviceWorkerPoolPort>,
    ) -> Self {
        let _ = self.device_workers.set(Ok(pool));
        self
    }
    /// Inject a concrete `GraphFactory` implementation from a composition root.
    pub fn with_graph_factory(
        self,
        factory: std::sync::Arc<dyn crate::graph_port::GraphFactory>,
    ) -> Self {
        let _ = self.graph_factory.set(factory);
        self
    }
    pub(crate) fn host_network(
        &self,
    ) -> std::sync::Arc<dyn mikomai_core::host_network::HostNetworkPort> {
        self.host_network
            .get()
            .cloned()
            .expect("HostNetworkPort must be wired by the composition root")
    }
    pub(crate) fn secrets(&self) -> std::sync::Arc<dyn mikomai_core::port::SecretPort> {
        self.secrets
            .get()
            .cloned()
            .expect("SecretPort must be wired by the composition root")
    }
    pub(crate) fn snmp_transport(
        &self,
    ) -> std::sync::Arc<dyn mikomai_core::port::SnmpTransportPort> {
        self.snmp_transport
            .get()
            .cloned()
            .expect("SnmpTransportPort must be wired by the composition root")
    }
    pub(crate) fn doc_ingest(&self) -> std::sync::Arc<dyn mikomai_core::port::DocIngestPort> {
        self.doc_ingest
            .get()
            .cloned()
            .expect("DocIngestPort must be wired by the composition root")
    }
    pub(crate) fn transfer(&self) -> std::sync::Arc<dyn mikomai_core::port::TransferPort> {
        self.transfer
            .get()
            .cloned()
            .expect("TransferPort must be wired by the composition root")
    }
    pub(crate) fn canonicalizer(
        &self,
    ) -> std::sync::Arc<dyn mikomai_core::port::CanonicalizerPort> {
        self.canonicalizer
            .get()
            .cloned()
            .expect("CanonicalizerPort must be wired by the composition root")
    }
    #[cfg(target_os = "macos")]
    pub(crate) fn apple_factory(
        &self,
    ) -> std::sync::Arc<dyn mikomai_core::port::AppleModelFactory> {
        self.apple_factory
            .get()
            .cloned()
            .expect("AppleModelFactory must be wired by the composition root")
    }
    pub(crate) fn rag(&self) -> AppResult<std::sync::Arc<dyn mikomai_core::port::RagPort>> {
        if let Some(rag) = self.rag.get() {
            return Ok(rag.clone());
        }
        let graph = self.graph()?;
        let rag = graph.create_rag(self.embedder.clone());
        Ok(self.rag.get_or_init(|| rag).clone())
    }
    pub fn new() -> Self {
        Self::default()
    }

    pub fn at(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let mut service = Self::default();
        service.database_path = Some(path.clone());
        service.data_dir = Some(path);
        service
    }

    pub fn with_data_dir(mut self, path: impl Into<PathBuf>) -> Self {
        self.data_dir = Some(path.into());
        self
    }

    pub(crate) fn data_dir(&self) -> Option<&std::path::Path> {
        self.data_dir.as_deref()
    }

    pub(crate) fn graph(&self) -> AppResult<std::sync::Arc<dyn crate::graph_port::GraphPort>> {
        let mut graph = self
            .portable_graph
            .get_or_init(|| Mutex::new(None))
            .lock()
            .map_err(|_| AppError::internal("portable graph lock is poisoned"))?;
        if graph.is_none() {
            let path = self
                .database_path
                .clone()
                .map(Ok)
                .unwrap_or_else(crate::runtime_support::resolve_portable_graph_path)?;
            let factory = self
                .graph_factory
                .get()
                .ok_or_else(|| AppError::invalid_state("GraphFactory is not configured"))?;
            *graph = Some(self.run(factory.initialize_at(&path))??);
        }
        graph
            .as_ref()
            .cloned()
            .ok_or_else(|| AppError::storage("portable graph initialization failed"))
    }

    pub fn load_document(&self, collection: &str) -> AppResult<Option<serde_json::Value>> {
        let graph = self.graph()?;
        self.run(graph.load_app_document(collection))?
    }

    pub fn save_document(&self, collection: &str, value: &serde_json::Value) -> AppResult<()> {
        validate_document(collection, value)?;
        let graph = self.graph()?;
        self.run(graph.save_app_document(collection, value))?
    }

    pub fn touch_connection_last_connected(&self, id: &str) -> AppResult<()> {
        let graph = self.graph()?;
        let timestamp = chrono::Utc::now().to_rfc3339();
        self.run(graph.touch_connection_last_connected(id, &timestamp))?
    }

    pub(crate) fn run<F: std::future::Future + Send>(&self, future: F) -> AppResult<F::Output>
    where
        F::Output: Send,
    {
        let runtime = self.runtime()?;
        let context = crate::api::TaskContext::current();
        // Carry context into block_on even when it runs on a different thread.
        let future = async move {
            match context {
                Some(context) => context.scope(future).await,
                None => future.await,
            }
        };
        if tokio::runtime::Handle::try_current().is_err() {
            return Ok(runtime.block_on(future));
        }
        let run_scoped = || {
            std::thread::scope(|scope| {
                std::thread::Builder::new()
                    .name("mikomai-service-run".into())
                    .spawn_scoped(scope, || runtime.block_on(future))
                    .map_err(|e| {
                        AppError::internal(format!("failed to spawn application job thread: {e}"))
                    })?
                    .join()
                    .map_err(|_| AppError::internal("application job panicked"))
            })
        };
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            if handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread {
                tokio::task::block_in_place(run_scoped)
            } else {
                run_scoped()
            }
        } else {
            run_scoped()
        }
    }

    pub(crate) fn save_internal(
        &self,
        collection: &str,
        value: &serde_json::Value,
    ) -> AppResult<()> {
        let graph = self.graph()?;
        self.run(graph.save_app_document(collection, value))?
    }

    pub(crate) fn update_internal<T>(
        &self,
        collection: &str,
        update: impl FnOnce(&mut serde_json::Value) -> AppResult<T>,
    ) -> AppResult<T> {
        let _guard = self
            .document_lock
            .lock()
            .map_err(|_| AppError::internal("store lock poisoned"))?;
        let mut value = self
            .load_document(collection)?
            .unwrap_or(serde_json::json!({}));
        let previous = value.clone();
        let result = update(&mut value)?;
        self.run(
            self.graph()?
                .merge_app_document(collection, &previous, &value),
        )??;
        Ok(result)
    }

    /// All application jobs, including Watch and approved operations, use this
    /// runtime. Construction is lazy so the synchronous bridge stays lightweight.
    pub(crate) fn runtime(&self) -> AppResult<&tokio::runtime::Runtime> {
        self.runtime
            .get_or_init(|| {
                tokio::runtime::Builder::new_multi_thread()
                    .thread_name("mikomai-app-worker")
                    .thread_stack_size(8 * 1024 * 1024)
                    .enable_all()
                    .build()
                    .map_err(|error| {
                        AppError::internal(format!(
                            "could not initialize application runtime: {error}"
                        ))
                    })
            })
            .as_ref()
            .map_err(Clone::clone)
    }
    /// Records the start of a run directly in the SQLite `runs` table via `FactIntentPort`.
    pub(crate) fn record_run_start(&self, run_id: &str, session_id: &str, user_prompt: &str) {
        let Ok(graph) = self.graph() else {
            return;
        };
        let Some(port) = graph.fact_intent() else {
            return;
        };
        let now = chrono::Utc::now().to_rfc3339();
        if let Ok(Some(existing)) = port.get_run(run_id) {
            let _ = port.update_run_status(
                run_id,
                mikomai_core::domain::fact_intent::RunStatusKind::Running,
                existing.step_count,
                &now,
            );
            return;
        }
        let _ = port.create_run(&mikomai_core::domain::fact_intent::RunRecord {
            run_id: run_id.to_owned(),
            session_id: session_id.to_owned(),
            user_prompt: user_prompt.to_owned(),
            status: mikomai_core::domain::fact_intent::RunStatusKind::Running,
            step_count: 0,
            created_at: now.clone(),
            updated_at: now,
        });
    }
    /// Increments the step counter for an active run in SQLite.
    pub(crate) fn record_run_step(&self, run_id: &str) {
        let Ok(graph) = self.graph() else {
            return;
        };
        let Some(port) = graph.fact_intent() else {
            return;
        };
        let now = chrono::Utc::now().to_rfc3339();
        if let Ok(Some(existing)) = port.get_run(run_id) {
            let _ = port.update_run_status(
                run_id,
                existing.status,
                existing.step_count.saturating_add(1),
                &now,
            );
        }
    }
    /// Updates the final status of a run in SQLite.
    pub(crate) fn record_run_finish(
        &self,
        run_id: &str,
        status: mikomai_core::domain::fact_intent::RunStatusKind,
    ) {
        let Ok(graph) = self.graph() else {
            return;
        };
        let Some(port) = graph.fact_intent() else {
            return;
        };
        let now = chrono::Utc::now().to_rfc3339();
        if let Ok(Some(existing)) = port.get_run(run_id) {
            let _ = port.update_run_status(run_id, status, existing.step_count, &now);
        }
    }
    /// Records the start of a tool intent directly in SQLite `intents` via `FactIntentPort`.
    pub(crate) fn record_intent_start(
        &self,
        intent_id: &str,
        run_id: &str,
        lane: mikomai_core::domain::planner_action::IntentLaneSpec,
        tool_kind: &str,
        device_id: Option<&str>,
        params_json: &str,
    ) {
        let Ok(graph) = self.graph() else {
            return;
        };
        let Some(port) = graph.fact_intent() else {
            return;
        };
        let now = chrono::Utc::now().to_rfc3339();
        let _ = port.enqueue_intents(&[mikomai_core::domain::fact_intent::IntentRecord {
            intent_id: intent_id.to_owned(),
            run_id: run_id.to_owned(),
            lane,
            tool_kind: tool_kind.to_owned(),
            device_id: device_id.map(str::to_owned),
            params_json: params_json.to_owned(),
            status: mikomai_core::domain::fact_intent::IntentStatusKind::Running,
            result_fact_ids: Vec::new(),
            error_summary: None,
            created_at: now,
            finished_at: None,
        }]);
    }
    /// Updates the final status and produced/inspected Fact IDs of an intent in SQLite.
    pub(crate) fn record_intent_finish(
        &self,
        intent_id: &str,
        status: mikomai_core::domain::fact_intent::IntentStatusKind,
        result_fact_ids: &[String],
        error_summary: Option<&str>,
    ) {
        let Ok(graph) = self.graph() else {
            return;
        };
        let Some(port) = graph.fact_intent() else {
            return;
        };
        let now = chrono::Utc::now().to_rfc3339();
        let mut deduped = Vec::new();
        for id in result_fact_ids {
            if !deduped.contains(id) {
                deduped.push(id.clone());
            }
        }
        let compact_err = error_summary.map(|msg| {
            let compact = msg.trim();
            let mut out: String = compact.chars().take(240).collect();
            if compact.chars().count() > 240 {
                out.push('…');
            }
            out
        });
        let _ = port.update_intent_status(
            intent_id,
            status,
            &deduped,
            compact_err.as_deref(),
            Some(&now),
        );
    }
}

impl Drop for MikomaiService {
    fn drop(&mut self) {
        if let Some(state) = self.watch_runtime.take() {
            if let Ok(mut state) = state.lock() {
                state.take();
            }
        }
        let graph = self.portable_graph.take().and_then(|state| {
            state
                .into_inner()
                .unwrap_or_else(|error| error.into_inner())
        });
        drop(graph);
        if let Some(Ok(runtime)) = self.runtime.take() {
            let in_tokio_runtime = tokio::runtime::Handle::try_current().is_ok();
            let shutdown = std::thread::spawn(move || {
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(65);
                while runtime.metrics().num_alive_tasks() > 0
                    && std::time::Instant::now() < deadline
                {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                runtime.shutdown_timeout(std::time::Duration::from_secs(1));
            });
            if !in_tokio_runtime {
                let _ = shutdown.join();
            }
        }
    }
}

pub(crate) fn validate_document(collection: &str, value: &serde_json::Value) -> AppResult<()> {
    fn contains_secret(value: &serde_json::Value) -> bool {
        match value {
            serde_json::Value::Object(object) => object.iter().any(|(key, value)| {
                let normalized = key.to_ascii_lowercase().replace(['_', '-'], "");
                [
                    "password",
                    "enablepassword",
                    "secret",
                    "passphrase",
                    "privatekey",
                    "token",
                ]
                .contains(&normalized.as_str())
                    || contains_secret(value)
            }),
            serde_json::Value::Array(array) => array.iter().any(contains_secret),
            _ => false,
        }
    }
    if contains_secret(value) {
        return Err(AppError::internal(
            "credentials must be stored in the OS credential store",
        ));
    }
    match collection {
        "connections" => {
            for connection in value
                .as_array()
                .ok_or_else(|| AppError::invalid_input("connections must be an array"))?
            {
                if let Some(error) = crate::native_features::validate_connection(connection) {
                    return Err(AppError::invalid_input(error));
                }
                connection["id"]
                    .as_str()
                    .and_then(|id| uuid::Uuid::parse_str(id).ok())
                    .ok_or_else(|| AppError::invalid_input("connection ID must be a UUID"))?;
            }
        }
        "sessions" => {
            if !value["sessions"].is_array() {
                return Err(AppError::internal("invalid session snapshot"));
            }
        }
        "settings" => {
            if !value.is_object() {
                return Err(AppError::internal("settings must be an object"));
            }
        }
        _ => return Err(AppError::internal("unsupported application collection")),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;

    #[test]
    #[cfg(unix)]
    fn surviving_services_take_over_the_store_after_each_owner_runtime_ends() {
        let path =
            std::env::temp_dir().join(format!("mikomai-owner-lifetime-{}", uuid::Uuid::new_v4()));
        let owner = MikomaiService::at(&path);
        owner
            .save_document("settings", &serde_json::json!({"temperature":0.2}))
            .unwrap();
        let survivor = MikomaiService::at(&path);
        let next = MikomaiService::at(&path);
        assert_eq!(
            survivor.load_document("settings").unwrap().unwrap()["temperature"],
            0.2
        );
        assert_eq!(
            next.load_document("settings").unwrap().unwrap()["temperature"],
            0.2
        );
        drop(owner);
        survivor
            .save_document("settings", &serde_json::json!({"temperature":0.4}))
            .unwrap();
        assert_eq!(
            next.load_document("settings").unwrap().unwrap()["temperature"],
            0.4
        );
        drop(survivor);
        next.save_document("settings", &serde_json::json!({"temperature":0.6}))
            .unwrap();
        assert_eq!(
            next.load_document("settings").unwrap().unwrap()["temperature"],
            0.6
        );
    }

    #[test]
    fn stores_are_isolated_and_credentials_cannot_replace_metadata() {
        let test_engine = crate::api::test_engine();
        test_engine.with_scope(|| {
            let root = std::env::temp_dir()
                .join(format!("mikomai-service-store-{}", uuid::Uuid::new_v4()));
            let first = MikomaiService::at(root.join("first"));
            let second = MikomaiService::at(root.join("second"));
            let original = serde_json::json!({"modelPath":"model.gguf", "temperature":0.2});
            first.save_document("settings", &original).unwrap();
            assert_eq!(
                first.load_document("settings").unwrap(),
                Some(original.clone())
            );
            assert_eq!(second.load_document("settings").unwrap(), None);
            assert!(first
                .save_document("settings", &serde_json::json!({"password":"do-not-store"}))
                .is_err());
            assert_eq!(first.load_document("settings").unwrap(), Some(original));
            assert!(first
                .save_document(
                    "connections",
                    &serde_json::json!([{"id":"bad","host":"host;touch"}])
                )
                .is_err());
        })
    }

    #[test]
    fn storage_initialization_failure_is_returned_to_the_caller() {
        let test_engine = crate::api::test_engine();
        test_engine.with_scope(|| {
            let path =
                std::env::temp_dir().join(format!("mikomai-store-file-{}", uuid::Uuid::new_v4()));
            std::fs::write(&path, "not a directory").unwrap();
            let service = MikomaiService::at(&path);
            assert!(service.load_document("settings").is_err());
            assert!(service
                .save_document("settings", &serde_json::json!({}))
                .is_err());
            std::fs::remove_file(path).unwrap();
        })
    }

    #[test]
    fn instances_do_not_share_application_state() {
        let test_engine = crate::api::test_engine();
        test_engine.with_scope(|| {
            let first = MikomaiService::new();
            let second = MikomaiService::new();
            first.apple_selected.store(true, Ordering::Relaxed);
            first
                .pending_agent_tasks
                .get_or_init(|| std::sync::Arc::new(Mutex::new(HashMap::new())))
                .lock()
                .unwrap()
                .insert(uuid::Uuid::new_v4(), TaskSnapshot::new("first"));
            assert!(!second.apple_selected.load(Ordering::Relaxed));
            assert!(second
                .pending_agent_tasks
                .get_or_init(|| std::sync::Arc::new(Mutex::new(HashMap::new())))
                .lock()
                .unwrap()
                .is_empty());
        })
    }

    #[test]
    fn nested_task_contexts_use_the_owned_service_and_restore_the_caller() {
        let test_engine = crate::api::test_engine();
        test_engine.with_scope(|| {
            let first = std::sync::Arc::new(crate::api::Engine::default());
            let second = std::sync::Arc::new(crate::api::Engine::default());
            first.with_scope(|| {
                assert!(std::sync::Arc::ptr_eq(
                    &crate::api::TaskContext::current().unwrap().engine.service,
                    &first.service
                ));
                second.with_scope(|| {
                    assert!(std::sync::Arc::ptr_eq(
                        &crate::api::TaskContext::current().unwrap().engine.service,
                        &second.service
                    ));
                });
                assert!(std::sync::Arc::ptr_eq(
                    &crate::api::TaskContext::current().unwrap().engine.service,
                    &first.service
                ));
                assert_eq!(
                    crate::api::TaskContext::current()
                        .unwrap()
                        .engine
                        .service
                        .runtime()
                        .unwrap()
                        .handle()
                        .id(),
                    crate::runtime_support::portable_runtime_for(&first.service)
                        .unwrap()
                        .id()
                );
            });
        })
    }

    #[test]
    fn persistent_runs_and_intents_track_lineage_in_sqlite() {
        use mikomai_core::domain::fact_intent::{IntentStatusKind, RunStatusKind};
        use mikomai_core::domain::planner_action::IntentLaneSpec;
        let temp = std::env::temp_dir().join(format!("mikomai-runs-{}", uuid::Uuid::new_v4()));
        let service = MikomaiService::at(&temp);

        service.record_run_start("run-1", "chat", "first check");
        service.record_run_step("run-1");
        service.record_intent_start(
            "int-done",
            "run-1",
            IntentLaneSpec::StatelessIo,
            "self_network_test_connection",
            Some("192.0.2.1"),
            r#"{"host":"192.0.2.1","port":22}"#,
        );
        service.record_intent_finish(
            "int-done",
            IntentStatusKind::Succeeded,
            &["F-1".into(), "F-1".into(), "F-2".into()],
            None,
        );
        service.record_run_finish("run-1", RunStatusKind::Completed);

        let port = service.graph().unwrap().fact_intent().unwrap();
        let snap = port.load_fact_intent_graph(false, 10).unwrap();
        let run = snap.runs.iter().find(|r| r.run_id == "run-1").unwrap();
        assert_eq!(run.status, RunStatusKind::Completed);
        assert_eq!(run.step_count, 1);
        let done = snap
            .intents
            .iter()
            .find(|i| i.intent_id == "int-done")
            .unwrap();
        assert_eq!(done.status, IntentStatusKind::Succeeded);
        assert_eq!(done.result_fact_ids, vec!["F-1", "F-2"]);
        assert!(done.finished_at.is_some());
        let _ = std::fs::remove_file(&temp);
    }
}
