//! Graph/RAG/MIB/document persistence port implemented by `mikomai-adapters` composition roots.
use crate::error::AppResult;
use chrono::{DateTime, Utc};
use mikomai_core::mib::{MibModuleRecord, MibObjectRecord};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;

pub type GraphFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GraphDataKind {
    Arp,
    Ndp,
    Interfaces,
    Routing,
    Routes,
    System,
    Lldp,
    MacTable,
    Bgp,
    Ospf,
    Config,
    Other,
}

impl GraphDataKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Arp => "arp",
            Self::Ndp => "ndp",
            Self::Interfaces => "interfaces",
            Self::Routing => "routing",
            Self::Routes => "routes",
            Self::System => "system",
            Self::Lldp => "lldp",
            Self::MacTable => "mac_table",
            Self::Bgp => "bgp",
            Self::Ospf => "ospf",
            Self::Config => "config",
            Self::Other => "other",
        }
    }
}

#[derive(Debug, Clone)]
pub struct GraphIngestInput {
    pub source_id: String,
    pub collected_at: DateTime<Utc>,
    pub device_name: String,
    pub kind: GraphDataKind,
    pub raw: String,
    pub normalized: Option<Value>,
    pub canonical: Option<Value>,
    pub evidence: Option<Value>,
    pub normalizer_version: String,
}

#[derive(Debug, Clone)]
pub struct GraphObservationRow {
    pub device_name: String,
    pub raw: String,
    pub canonical: Option<Value>,
}

pub type CollectArpFn<'a> =
    dyn Fn(&str) -> mikomai_core::error::CoreResult<String> + Send + Sync + 'a;
pub type CollectResourceFn<'a> =
    dyn Fn(&str) -> mikomai_core::error::CoreResult<String> + Send + Sync + 'a;
pub type InferFn<'a> =
    dyn Fn(&str, &str) -> mikomai_core::error::CoreResult<String> + Send + Sync + 'a;

pub trait GraphPort: Send + Sync {
    // App documents & operations
    fn load_app_document<'a>(
        &'a self,
        collection: &'a str,
    ) -> GraphFuture<'a, AppResult<Option<Value>>>;
    fn save_app_document<'a>(
        &'a self,
        collection: &'a str,
        value: &'a Value,
    ) -> GraphFuture<'a, AppResult<()>>;
    fn merge_app_document<'a>(
        &'a self,
        collection: &'a str,
        previous: &'a Value,
        next: &'a Value,
    ) -> GraphFuture<'a, AppResult<()>>;
    fn touch_connection_last_connected<'a>(
        &'a self,
        id: &'a str,
        timestamp: &'a str,
    ) -> GraphFuture<'a, AppResult<()>>;
    fn save_operation_state<'a>(&'a self, payload: &'a Value) -> GraphFuture<'a, AppResult<()>>;
    fn approve_operation<'a>(
        &'a self,
        id: &'a str,
        hash: &'a str,
    ) -> GraphFuture<'a, AppResult<Value>>;
    fn reject_operation<'a>(
        &'a self,
        id: &'a str,
        hash: &'a str,
    ) -> GraphFuture<'a, AppResult<Value>>;
    fn claim_operation<'a>(
        &'a self,
        id: &'a str,
        hash: &'a str,
    ) -> GraphFuture<'a, AppResult<Value>>;

    // Ingest & raw observation lookup
    fn ingest<'a>(&'a self, input: GraphIngestInput) -> GraphFuture<'a, AppResult<Value>>;
    fn latest_observations(
        &self,
        device_name: &str,
        kind: &str,
        limit: usize,
    ) -> AppResult<Vec<GraphObservationRow>>;

    // Query & traversal tools (JSON boundary keeps adapter DTOs out of mikomai-app)
    fn query_network<'a>(&'a self, query_json: Value) -> GraphFuture<'a, AppResult<Value>>;
    fn get_subgraph<'a>(&'a self, request_json: Value) -> GraphFuture<'a, AppResult<Value>>;
    fn graph_neighbors<'a>(&'a self, request_json: Value) -> GraphFuture<'a, AppResult<Value>>;
    fn graph_path<'a>(&'a self, request_json: Value) -> GraphFuture<'a, AppResult<Value>>;
    fn graph_impact<'a>(&'a self, request_json: Value) -> GraphFuture<'a, AppResult<Value>>;
    fn graph_route_impact<'a>(&'a self, _request_json: Value) -> GraphFuture<'a, AppResult<Value>> {
        Box::pin(async move {
            Err(crate::error::AppError::invalid_input(
                "graph_route_impact is not supported by this graph backend",
            ))
        })
    }
    fn graph_common_transit<'a>(
        &'a self,
        _request_json: Value,
    ) -> GraphFuture<'a, AppResult<Value>> {
        Box::pin(async move {
            Err(crate::error::AppError::invalid_input(
                "graph_common_transit is not supported by this graph backend",
            ))
        })
    }
    fn graph_vlan_continuity<'a>(
        &'a self,
        _request_json: Value,
    ) -> GraphFuture<'a, AppResult<Value>> {
        Box::pin(async move {
            Err(crate::error::AppError::invalid_input(
                "graph_vlan_continuity is not supported by this graph backend",
            ))
        })
    }
    fn locate_endpoint<'a>(&'a self, request_json: Value) -> GraphFuture<'a, AppResult<Value>>;
    /// Project the live `NetworkGraph` directly into a standalone SVG topology diagram
    /// without going through intermediate `nwdiag` DSL text scraping.
    fn render_topology_svg(&self, _title: Option<&str>) -> AppResult<Option<String>> {
        Ok(None)
    }
    fn find_endpoint<'a>(
        &'a self,
        lookup: &'a str,
        value: &'a str,
        device: Option<&'a str>,
    ) -> GraphFuture<'a, AppResult<Value>>;

    // State query/diff & canonical observation helpers
    fn execute_state<'a>(
        &'a self,
        tool: &'a str,
        args: &'a Value,
    ) -> GraphFuture<'a, AppResult<Value>>;
    fn get_arp_state<'a>(
        &'a self,
        device: &'a str,
        os_type: &'a str,
        collect: &'a CollectArpFn<'a>,
        infer: &'a InferFn<'a>,
        decision: Option<&'a (dyn mikomai_core::nev::DecisionPort + Send + Sync)>,
    ) -> GraphFuture<'a, AppResult<Value>>;
    fn get_interface_state<'a>(
        &'a self,
        device: &'a str,
        interface: &'a str,
        refresh: bool,
        os_type: &'a str,
        collect: &'a CollectResourceFn<'a>,
        infer: &'a InferFn<'a>,
    ) -> GraphFuture<'a, AppResult<Value>>;
    fn get_router_state<'a>(
        &'a self,
        device: &'a str,
        resource: &'a str,
        refresh: bool,
        os_type: &'a str,
        collect: &'a CollectResourceFn<'a>,
        infer: &'a InferFn<'a>,
    ) -> GraphFuture<'a, AppResult<Value>>;

    // MIB database
    fn seed_builtin_mibs<'a>(&'a self) -> GraphFuture<'a, AppResult<()>>;
    fn load_all_mib_objects<'a>(&'a self) -> GraphFuture<'a, AppResult<Vec<MibObjectRecord>>>;
    fn list_mib_modules<'a>(&'a self) -> GraphFuture<'a, AppResult<Vec<MibModuleRecord>>>;
    fn install_mib_module<'a>(
        &'a self,
        module: &'a MibModuleRecord,
        objects: &'a [MibObjectRecord],
    ) -> GraphFuture<'a, AppResult<()>>;
    fn delete_mib_module<'a>(&'a self, module_name: &'a str) -> GraphFuture<'a, AppResult<()>>;

    // Optional default RAG port bound to this graph instance and an embedder
    fn create_rag(
        &self,
        embedder: Arc<dyn mikomai_llm::TextEmbedder>,
    ) -> Arc<dyn mikomai_core::port::RagPort>;

    // Optional DB-driven fact/intent store port backed by the same SQLite store
    fn fact_intent(&self) -> Option<Arc<dyn mikomai_core::domain::fact_intent::FactIntentPort>> {
        None
    }

    // Optional SQLite-backed observation analytics port for table aggregations,
    // ARP x NDP joins, and default-route extraction
    fn observation_analytics_port(
        &self,
    ) -> Option<Arc<dyn mikomai_core::domain::observation_analytics::ObservationAnalyticsPort>>
    {
        None
    }
}

pub trait GraphFactory: Send + Sync {
    fn initialize_at<'a>(
        &'a self,
        path: &'a Path,
    ) -> GraphFuture<'a, AppResult<Arc<dyn GraphPort>>>;
}
