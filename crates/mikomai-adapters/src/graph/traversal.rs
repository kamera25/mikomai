//! Cross-device graph traversal & reachability APIs delegated to `mikomai-core::network::graph`.
//!
//! - `graph_neighbors`
//! - `graph_path`
//! - `graph_impact`
//! - `locate_endpoint`
//! - `graph_route_impact`
//! - `graph_common_transit`
//! - `graph_vlan_continuity`

use super::{types::*, PortableGraph};
use crate::error::{AdapterError, AdapterResult};
use mikomai_core::network::graph::{
    CommonTransitRequest, ImpactRequest as CoreImpactRequest,
    LocateEndpointRequest as CoreLocateEndpointRequest, NeighborsRequest as CoreNeighborsRequest,
    PathRequest as CorePathRequest, RouteImpactRequest, VlanContinuityRequest,
};
use serde_json::Value;

impl PortableGraph {
    /// BFS traversal across cross-device peer edges starting at `request.device`.
    pub async fn graph_neighbors(&self, request: NeighborsRequest) -> AdapterResult<Value> {
        let root_name = request.device.trim();
        if root_name.is_empty() {
            return Err(AdapterError::invalid_input(
                "graph_neighbors requires a non-empty device name",
            ));
        }
        let graph = self.build_network_graph()?;
        let envelope = graph.neighbors(&CoreNeighborsRequest {
            device: root_name.to_owned(),
            depth: request.depth,
            relations: request.relations,
            include_stale: request.include_stale,
        });
        serde_json::to_value(envelope).map_err(|e| AdapterError::internal(e.to_string()))
    }

    /// Shortest hop-by-hop path across peer edges (preferring higher-confidence links).
    pub async fn graph_path(&self, request: PathRequest) -> AdapterResult<Value> {
        let src = request.src.trim();
        let dst = request.dst.trim();
        if src.is_empty() || dst.is_empty() {
            return Err(AdapterError::invalid_input(
                "graph_path requires non-empty src and dst device names",
            ));
        }
        let graph = self.build_network_graph()?;
        let envelope = graph.shortest_path(&CorePathRequest {
            src: src.to_owned(),
            dst: dst.to_owned(),
            max_hops: request.max_hops,
            include_stale: request.include_stale,
        });
        serde_json::to_value(envelope).map_err(|e| AdapterError::internal(e.to_string()))
    }

    /// UC1: Cascading port-shutdown / device-failure impact analysis.
    pub async fn graph_impact(&self, request: ImpactRequest) -> AdapterResult<Value> {
        let target = request.device.trim();
        if target.is_empty() {
            return Err(AdapterError::invalid_input(
                "graph_impact requires a non-empty device name",
            ));
        }
        let graph = self.build_network_graph()?;
        let envelope = graph.analyze_impact(&CoreImpactRequest {
            device: target.to_owned(),
            interface: request.interface,
            include_stale: request.include_stale,
        });
        serde_json::to_value(envelope).map_err(|e| AdapterError::internal(e.to_string()))
    }

    /// UC2: Locate the edge access port(s) where an IP or MAC endpoint is connected.
    pub async fn locate_endpoint(&self, request: LocateEndpointRequest) -> AdapterResult<Value> {
        let has_ip = request.ip.as_deref().is_some_and(|s| !s.trim().is_empty());
        let has_mac = request.mac.as_deref().is_some_and(|s| !s.trim().is_empty());
        if !has_ip && !has_mac {
            return Err(AdapterError::invalid_input(
                "locate_endpoint requires an ip or mac address",
            ));
        }
        let graph = self.build_network_graph()?;
        let envelope = graph.locate_endpoint(&CoreLocateEndpointRequest {
            ip: request.ip,
            mac: request.mac,
            vrf: None,
            include_stale: request.include_stale,
        });
        serde_json::to_value(envelope).map_err(|e| AdapterError::internal(e.to_string()))
    }

    /// UC3: Route disappearance what-if impact analysis.
    pub async fn graph_route_impact(&self, request: RouteImpactRequest) -> AdapterResult<Value> {
        let graph = self.build_network_graph()?;
        let envelope = graph.analyze_route_impact(&request);
        serde_json::to_value(envelope).map_err(|e| AdapterError::internal(e.to_string()))
    }

    /// UC4: Common transit device / bottleneck analysis.
    pub async fn graph_common_transit(
        &self,
        request: CommonTransitRequest,
    ) -> AdapterResult<Value> {
        let graph = self.build_network_graph()?;
        let envelope = graph.analyze_common_transit(&request);
        serde_json::to_value(envelope).map_err(|e| AdapterError::internal(e.to_string()))
    }

    /// UC5: L2 VLAN continuity and island detection.
    pub async fn graph_vlan_continuity(
        &self,
        request: VlanContinuityRequest,
    ) -> AdapterResult<Value> {
        let graph = self.build_network_graph()?;
        let envelope = graph.analyze_vlan_continuity(&request);
        serde_json::to_value(envelope).map_err(|e| AdapterError::internal(e.to_string()))
    }
}
