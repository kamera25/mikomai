//! Composition-root adapter wiring connecting `mikomai-adapters` implementations
//! to `mikomai-app` port traits without `mikomai-app` depending on `mikomai-adapters`.
use mikomai_adapters::device_worker::{DeviceWorker, WorkerPool};
use mikomai_adapters::error::{AdapterError, AdapterErrorKind};
use mikomai_adapters::graph::{
    GraphDataKind as AGKind, GraphIngestInput as AGInput, PortableGraph,
};
use mikomai_app::error::{AppError, AppResult};
use mikomai_app::graph_port::{
    CollectArpFn, CollectResourceFn, GraphDataKind, GraphFactory, GraphFuture, GraphIngestInput,
    GraphObservationRow, GraphPort, InferFn,
};
use mikomai_app::worker_port::{
    DeviceWorkerPoolPort, DeviceWorkerPort, WorkerFuture, WorkerResult,
};
use mikomai_app::MikomaiService;
use mikomai_core::mib::{MibModuleRecord, MibObjectRecord};
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;

fn adapter_err(error: AdapterError) -> AppError {
    match error.kind {
        AdapterErrorKind::InvalidInput => AppError::invalid_input(error.message),
        AdapterErrorKind::NotFound => AppError::not_found(error.message),
        AdapterErrorKind::InvalidState => AppError::invalid_state(error.message),
        AdapterErrorKind::Cancelled => AppError::cancelled(error.message),
        AdapterErrorKind::Timeout => AppError::timeout(error.message),
        AdapterErrorKind::Storage => AppError::storage(error.message),
        AdapterErrorKind::Unavailable
        | AdapterErrorKind::Secret
        | AdapterErrorKind::Network
        | AdapterErrorKind::Device
        | AdapterErrorKind::Serialization
        | AdapterErrorKind::LockPoisoned
        | AdapterErrorKind::Internal => AppError::internal(error.message),
    }
}

fn core_to_adapter(error: mikomai_core::error::CoreError) -> AdapterError {
    use mikomai_core::error::CoreErrorKind as C;
    let kind = match error.kind {
        C::InvalidInput | C::Validation => AdapterErrorKind::InvalidInput,
        C::NotFound => AdapterErrorKind::NotFound,
        C::Unsupported => AdapterErrorKind::Unavailable,
        C::Protocol => AdapterErrorKind::Device,
        C::Internal => AdapterErrorKind::Internal,
    };
    AdapterError::new(kind, error.message)
}

fn map_kind(kind: GraphDataKind) -> AGKind {
    match kind {
        GraphDataKind::Arp => AGKind::Arp,
        GraphDataKind::Ndp => AGKind::Ndp,
        GraphDataKind::Interfaces => AGKind::Interfaces,
        GraphDataKind::Routing => AGKind::Routing,
        GraphDataKind::Routes => AGKind::Routing,
        GraphDataKind::System => AGKind::System,
        GraphDataKind::Lldp => AGKind::Lldp,
        GraphDataKind::MacTable => AGKind::MacTable,
        GraphDataKind::Bgp => AGKind::Bgp,
        GraphDataKind::Ospf => AGKind::Ospf,
        GraphDataKind::Config => AGKind::Config,
        GraphDataKind::Other => AGKind::Config,
    }
}

struct TextEmbedderBridge(Arc<dyn mikomai_llm::TextEmbedder>);
impl mikomai_adapters::rag::RagEmbedder for TextEmbedderBridge {
    fn is_available(&self) -> bool {
        self.0.is_available()
    }
    fn embed(&self, inputs: &[String]) -> Result<Vec<Vec<f32>>, String> {
        self.0.embed(inputs).map_err(String::from)
    }
}

struct GraphAdapter(PortableGraph);

impl GraphPort for GraphAdapter {
    fn load_app_document<'a>(
        &'a self,
        collection: &'a str,
    ) -> GraphFuture<'a, AppResult<Option<Value>>> {
        Box::pin(async move {
            self.0
                .load_app_document(collection)
                .await
                .map_err(adapter_err)
        })
    }

    fn save_app_document<'a>(
        &'a self,
        collection: &'a str,
        value: &'a Value,
    ) -> GraphFuture<'a, AppResult<()>> {
        Box::pin(async move {
            self.0
                .save_app_document(collection, value)
                .await
                .map_err(adapter_err)
        })
    }

    fn merge_app_document<'a>(
        &'a self,
        collection: &'a str,
        previous: &'a Value,
        next: &'a Value,
    ) -> GraphFuture<'a, AppResult<()>> {
        Box::pin(async move {
            self.0
                .merge_app_document(collection, previous, next)
                .await
                .map_err(adapter_err)
        })
    }

    fn touch_connection_last_connected<'a>(
        &'a self,
        id: &'a str,
        timestamp: &'a str,
    ) -> GraphFuture<'a, AppResult<()>> {
        Box::pin(async move {
            self.0
                .touch_connection_last_connected(id, timestamp)
                .await
                .map_err(adapter_err)
        })
    }

    fn save_operation_state<'a>(&'a self, payload: &'a Value) -> GraphFuture<'a, AppResult<()>> {
        Box::pin(async move {
            self.0
                .save_operation_state(payload)
                .await
                .map_err(adapter_err)
        })
    }

    fn approve_operation<'a>(
        &'a self,
        id: &'a str,
        hash: &'a str,
    ) -> GraphFuture<'a, AppResult<Value>> {
        Box::pin(async move {
            self.0
                .approve_operation(id, hash)
                .await
                .map_err(adapter_err)
        })
    }

    fn reject_operation<'a>(
        &'a self,
        id: &'a str,
        hash: &'a str,
    ) -> GraphFuture<'a, AppResult<Value>> {
        Box::pin(async move { self.0.reject_operation(id, hash).await.map_err(adapter_err) })
    }

    fn claim_operation<'a>(
        &'a self,
        id: &'a str,
        hash: &'a str,
    ) -> GraphFuture<'a, AppResult<Value>> {
        Box::pin(async move { self.0.claim_operation(id, hash).await.map_err(adapter_err) })
    }

    fn ingest<'a>(&'a self, input: GraphIngestInput) -> GraphFuture<'a, AppResult<Value>> {
        Box::pin(async move {
            self.0
                .ingest(AGInput {
                    source_id: input.source_id,
                    collected_at: input.collected_at,
                    device_name: input.device_name,
                    kind: map_kind(input.kind),
                    raw: input.raw,
                    normalized: input.normalized,
                    canonical: input.canonical,
                    evidence: input.evidence,
                    normalizer_version: input.normalizer_version,
                })
                .await
                .map_err(adapter_err)?;
            Ok(Value::Null)
        })
    }

    fn latest_observations(
        &self,
        device_name: &str,
        kind: &str,
        limit: usize,
    ) -> AppResult<Vec<GraphObservationRow>> {
        let rows = self
            .0
            .store()
            .latest_observations(device_name, kind, None, None, limit)
            .map_err(|e| AppError::storage(e.to_string()))?;
        Ok(rows
            .into_iter()
            .map(|r| GraphObservationRow {
                device_name: r.device_name,
                raw: r.raw,
                canonical: r.canonical,
            })
            .collect())
    }

    fn query_network<'a>(&'a self, query_json: Value) -> GraphFuture<'a, AppResult<Value>> {
        Box::pin(async move {
            let query: mikomai_adapters::graph::GraphQuery = serde_json::from_value(query_json)
                .map_err(|e| AppError::invalid_input(format!("Invalid GraphQuery: {e}")))?;
            let out = self.0.query_network(query).await.map_err(adapter_err)?;
            serde_json::to_value(out).map_err(|e| AppError::internal(e.to_string()))
        })
    }

    fn get_subgraph<'a>(&'a self, request_json: Value) -> GraphFuture<'a, AppResult<Value>> {
        Box::pin(async move {
            let req = serde_json::from_value(request_json)
                .map_err(|e| AppError::invalid_input(format!("Invalid get_subgraph: {e}")))?;
            let out = self.0.get_subgraph(req).await.map_err(adapter_err)?;
            serde_json::to_value(out).map_err(|e| AppError::internal(e.to_string()))
        })
    }

    fn graph_neighbors<'a>(&'a self, request_json: Value) -> GraphFuture<'a, AppResult<Value>> {
        Box::pin(async move {
            let req: mikomai_adapters::graph::NeighborsRequest =
                serde_json::from_value(request_json).map_err(|e| {
                    AppError::invalid_input(format!("Invalid graph_neighbors: {e}"))
                })?;
            let out = self.0.graph_neighbors(req).await.map_err(adapter_err)?;
            serde_json::to_value(out).map_err(|e| AppError::internal(e.to_string()))
        })
    }

    fn graph_path<'a>(&'a self, request_json: Value) -> GraphFuture<'a, AppResult<Value>> {
        Box::pin(async move {
            let req: mikomai_adapters::graph::PathRequest = serde_json::from_value(request_json)
                .map_err(|e| AppError::invalid_input(format!("Invalid graph_path: {e}")))?;
            let out = self.0.graph_path(req).await.map_err(adapter_err)?;
            serde_json::to_value(out).map_err(|e| AppError::internal(e.to_string()))
        })
    }

    fn graph_impact<'a>(&'a self, request_json: Value) -> GraphFuture<'a, AppResult<Value>> {
        Box::pin(async move {
            let req: mikomai_adapters::graph::ImpactRequest = serde_json::from_value(request_json)
                .map_err(|e| AppError::invalid_input(format!("Invalid graph_impact: {e}")))?;
            let out = self.0.graph_impact(req).await.map_err(adapter_err)?;
            serde_json::to_value(out).map_err(|e| AppError::internal(e.to_string()))
        })
    }

    fn graph_route_impact<'a>(&'a self, request_json: Value) -> GraphFuture<'a, AppResult<Value>> {
        Box::pin(async move {
            let req: mikomai_core::network::graph::RouteImpactRequest =
                serde_json::from_value(request_json).map_err(|e| {
                    AppError::invalid_input(format!("Invalid graph_route_impact: {e}"))
                })?;
            let out = self.0.graph_route_impact(req).await.map_err(adapter_err)?;
            serde_json::to_value(out).map_err(|e| AppError::internal(e.to_string()))
        })
    }

    fn graph_common_transit<'a>(
        &'a self,
        request_json: Value,
    ) -> GraphFuture<'a, AppResult<Value>> {
        Box::pin(async move {
            let req: mikomai_core::network::graph::CommonTransitRequest =
                serde_json::from_value(request_json).map_err(|e| {
                    AppError::invalid_input(format!("Invalid graph_common_transit: {e}"))
                })?;
            let out = self
                .0
                .graph_common_transit(req)
                .await
                .map_err(adapter_err)?;
            serde_json::to_value(out).map_err(|e| AppError::internal(e.to_string()))
        })
    }

    fn graph_vlan_continuity<'a>(
        &'a self,
        request_json: Value,
    ) -> GraphFuture<'a, AppResult<Value>> {
        Box::pin(async move {
            let req: mikomai_core::network::graph::VlanContinuityRequest =
                serde_json::from_value(request_json).map_err(|e| {
                    AppError::invalid_input(format!("Invalid graph_vlan_continuity: {e}"))
                })?;
            let out = self
                .0
                .graph_vlan_continuity(req)
                .await
                .map_err(adapter_err)?;
            serde_json::to_value(out).map_err(|e| AppError::internal(e.to_string()))
        })
    }

    fn render_topology_svg(&self, title: Option<&str>) -> AppResult<Option<String>> {
        let net = self.0.build_network_graph().map_err(adapter_err)?;
        if net.devices().next().is_none() && net.interfaces().next().is_none() {
            return Ok(None);
        }
        let svg = mikomai_topology::render_network_graph_svg(&net, title.map(str::to_owned))
            .map_err(|e| AppError::internal(e.message))?;
        Ok(Some(svg))
    }

    fn locate_endpoint<'a>(&'a self, request_json: Value) -> GraphFuture<'a, AppResult<Value>> {
        Box::pin(async move {
            let req: mikomai_adapters::graph::LocateEndpointRequest =
                serde_json::from_value(request_json).map_err(|e| {
                    AppError::invalid_input(format!("Invalid locate_endpoint: {e}"))
                })?;
            let out = self.0.locate_endpoint(req).await.map_err(adapter_err)?;
            serde_json::to_value(out).map_err(|e| AppError::internal(e.to_string()))
        })
    }

    fn find_endpoint<'a>(
        &'a self,
        lookup: &'a str,
        value: &'a str,
        device: Option<&'a str>,
    ) -> GraphFuture<'a, AppResult<Value>> {
        Box::pin(async move {
            use mikomai_adapters::graph::EndpointLookup;
            let kind = match lookup {
                "ip_by_mac" => EndpointLookup::IpByMac,
                "mac_by_ip" => EndpointLookup::MacByIp,
                _ => EndpointLookup::InterfaceByMac,
            };
            let out = self
                .0
                .find_endpoint(kind, value, device)
                .await
                .map_err(adapter_err)?;
            serde_json::to_value(out).map_err(|e| AppError::internal(e.to_string()))
        })
    }

    fn execute_state<'a>(
        &'a self,
        tool: &'a str,
        args: &'a Value,
    ) -> GraphFuture<'a, AppResult<Value>> {
        Box::pin(async move {
            mikomai_adapters::state::execute(&self.0, tool, args)
                .await
                .map_err(adapter_err)
        })
    }

    fn get_arp_state<'a>(
        &'a self,
        device: &'a str,
        os_type: &'a str,
        collect: &'a CollectArpFn<'a>,
        infer: &'a InferFn<'a>,
        decision: Option<&'a (dyn mikomai_core::nev::DecisionPort + Send + Sync)>,
    ) -> GraphFuture<'a, AppResult<Value>> {
        Box::pin(async move {
            let state = mikomai_adapters::arp_state::GraphArpState {
                graph: &self.0,
                collect,
                infer,
                os_type,
                decision,
                policy: mikomai_core::nev::NevPolicy::from_env(),
            };
            mikomai_core::network::arp_state::get_state(&state, device)
                .await
                .map_err(AppError::from)
        })
    }

    fn get_interface_state<'a>(
        &'a self,
        device: &'a str,
        interface: &'a str,
        refresh: bool,
        os_type: &'a str,
        collect: &'a CollectResourceFn<'a>,
        infer: &'a InferFn<'a>,
    ) -> GraphFuture<'a, AppResult<Value>> {
        Box::pin(async move {
            let state = mikomai_adapters::interface_state::GraphInterfaceState {
                graph: &self.0,
                collect,
                infer,
                os_type,
            };
            mikomai_core::network::interface_state::get_state(&state, device, interface, refresh)
                .await
                .map_err(AppError::from)
        })
    }

    fn get_router_state<'a>(
        &'a self,
        device: &'a str,
        resource: &'a str,
        refresh: bool,
        os_type: &'a str,
        collect: &'a CollectResourceFn<'a>,
        infer: &'a InferFn<'a>,
    ) -> GraphFuture<'a, AppResult<Value>> {
        Box::pin(async move {
            let adapter_collect = |name: &str, _res: &str| collect(name).map_err(core_to_adapter);
            let adapter_infer = |p: &str, g: &str| infer(p, g).map_err(core_to_adapter);
            let state = mikomai_adapters::router_state::GraphRouterState {
                graph: &self.0,
                collect: &adapter_collect,
                infer: &adapter_infer,
                os_type,
            };
            state
                .get_state(device, resource, refresh)
                .await
                .map_err(adapter_err)
        })
    }

    fn seed_builtin_mibs<'a>(&'a self) -> GraphFuture<'a, AppResult<()>> {
        Box::pin(async move {
            self.0
                .seed_builtin_mibs()
                .await
                .map(|_| ())
                .map_err(adapter_err)
        })
    }

    fn load_all_mib_objects<'a>(&'a self) -> GraphFuture<'a, AppResult<Vec<MibObjectRecord>>> {
        Box::pin(async move { self.0.load_all_mib_objects().await.map_err(adapter_err) })
    }

    fn list_mib_modules<'a>(&'a self) -> GraphFuture<'a, AppResult<Vec<MibModuleRecord>>> {
        Box::pin(async move { self.0.list_mib_modules().await.map_err(adapter_err) })
    }

    fn install_mib_module<'a>(
        &'a self,
        module: &'a MibModuleRecord,
        objects: &'a [MibObjectRecord],
    ) -> GraphFuture<'a, AppResult<()>> {
        Box::pin(async move {
            self.0
                .install_mib_module(module, objects)
                .await
                .map_err(adapter_err)
        })
    }

    fn delete_mib_module<'a>(&'a self, module_name: &'a str) -> GraphFuture<'a, AppResult<()>> {
        Box::pin(async move {
            self.0
                .delete_mib_module(module_name)
                .await
                .map_err(adapter_err)
        })
    }

    fn create_rag(
        &self,
        embedder: Arc<dyn mikomai_llm::TextEmbedder>,
    ) -> Arc<dyn mikomai_core::port::RagPort> {
        Arc::new(mikomai_adapters::rag::PortableRag::new(
            self.0.clone(),
            Arc::new(TextEmbedderBridge(embedder)),
        ))
    }

    fn fact_intent(&self) -> Option<Arc<dyn mikomai_core::domain::fact_intent::FactIntentPort>> {
        Some(self.0.fact_intent_port())
    }

    fn observation_analytics_port(
        &self,
    ) -> Option<Arc<dyn mikomai_core::domain::observation_analytics::ObservationAnalyticsPort>>
    {
        Some(self.0.observation_analytics_port())
    }
}

struct DefaultGraphFactory;
impl GraphFactory for DefaultGraphFactory {
    fn initialize_at<'a>(
        &'a self,
        path: &'a Path,
    ) -> GraphFuture<'a, AppResult<Arc<dyn GraphPort>>> {
        Box::pin(async move {
            let graph = PortableGraph::initialize_at(path)
                .await
                .map_err(adapter_err)?;
            Ok(Arc::new(GraphAdapter(graph)) as Arc<dyn GraphPort>)
        })
    }
}

struct WorkerAdapter(Arc<DeviceWorker>);
impl DeviceWorkerPort for WorkerAdapter {
    fn execute<'a>(
        &'a self,
        request: Value,
        secrets: &'a [String],
        cancel: tokio::sync::watch::Receiver<bool>,
    ) -> WorkerFuture<'a, AppResult<WorkerResult>> {
        Box::pin(async move {
            let res = self
                .0
                .execute(request, secrets, cancel)
                .await
                .map_err(adapter_err)?;
            Ok(WorkerResult {
                status: res.status,
                payload: res.payload,
            })
        })
    }
}

struct WorkerPoolAdapter(WorkerPool);
impl DeviceWorkerPoolPort for WorkerPoolAdapter {
    fn next(&self) -> Arc<dyn DeviceWorkerPort> {
        Arc::new(WorkerAdapter(self.0.next()))
    }
}

/// Wire all default concrete `mikomai-adapters` implementations into a `MikomaiService`.
pub fn wire_default_adapters(mut service: MikomaiService) -> MikomaiService {
    service = service
        .with_host_network_instance(Arc::new(mikomai_adapters::host_network::SystemHostNetwork))
        .with_secrets(Arc::new(mikomai_adapters::ports::OsSecretPort))
        .with_snmp_transport(Arc::new(mikomai_adapters::ports::UdpSnmpTransport))
        .with_doc_ingest(Arc::new(mikomai_adapters::ports::DefaultDocIngestPort))
        .with_transfer(Arc::new(mikomai_adapters::ports::DefaultTransferPort))
        .with_canonicalizer(Arc::new(mikomai_adapters::ports::DefaultCanonicalizerPort))
        .with_graph_factory(Arc::new(DefaultGraphFactory));
    #[cfg(target_os = "macos")]
    {
        service =
            service.with_apple_factory(Arc::new(mikomai_adapters::ports::DefaultAppleModelFactory));
    }
    if let Ok(path) = mikomai_adapters::device_worker::bundled_path() {
        service = service.with_device_workers(Arc::new(WorkerPoolAdapter(WorkerPool::new(&path))));
    }
    service
}
