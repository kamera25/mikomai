use super::{types::*, PortableGraph};
use crate::error::{AdapterError, AdapterResult};
use crate::router_schema::{self, ROUTER_RESOURCES};
use chrono::{DateTime, Duration, Utc};
use mikomai_core::graph_identity::record_key;
pub(super) use mikomai_core::network::graph::normalize_mac;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashSet};
use std::net::IpAddr;

pub(super) fn mac_table_ports(raw: &str, mac: &str) -> Vec<String> {
    let mut ports = vec![];
    for line in raw.lines() {
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.len() < 2
            || !fields
                .iter()
                .any(|f| normalize_mac(f).as_deref() == Some(mac))
        {
            continue;
        }
        if let Some(port) = fields.last() {
            if normalize_mac(port).is_none() && !ports.iter().any(|p| p == port) {
                ports.push((*port).to_owned());
            }
        }
    }
    ports
}

impl PortableGraph {
    pub async fn query_network(&self, query: GraphQuery) -> AdapterResult<GraphQueryResult> {
        let citations: Vec<Value> = if let Some(device) = &query.device_name {
            self.store
                .observations_for_device(device, 10)?
                .into_iter()
                .map(|row| {
                    json!({
                        "id": row.id,
                        "source_id": row.source_id,
                        "device_name": row.device_name,
                        "kind": row.kind,
                        "collected_at": row.collected_at,
                        "raw": row.raw,
                        "normalized": row.normalized,
                        "canonical": row.canonical,
                        "evidence": row.evidence,
                        "normalizer_version": row.normalizer_version,
                    })
                })
                .collect()
        } else {
            vec![]
        };
        let latest = citations
            .first()
            .and_then(|v| v.get("collected_at"))
            .and_then(Value::as_str)
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|d| d.with_timezone(&Utc));
        let mut fresh = latest
            .map(|t| Utc::now() - t <= Duration::minutes(GRAPH_TTL_MINUTES))
            .unwrap_or(false);
        let mut facts = Vec::new();
        if let Some(device) = &query.device_name {
            facts.extend(self.store.devices_by_name(device)?);
            if router_schema::resource_schema(query.query.trim()).is_ok() {
                let resources = self.router_facts(query.query.trim(), device).await?;
                fresh = !resources.is_empty()
                    && resources.iter().all(|row| {
                        row["observed_at"]
                            .as_str()
                            .and_then(|t| DateTime::parse_from_rfc3339(t).ok())
                            .is_some_and(|t| {
                                let age = Utc::now() - t.with_timezone(&Utc);
                                age >= Duration::zero()
                                    && age <= Duration::minutes(GRAPH_TTL_MINUTES)
                            })
                    });
                facts.extend(resources);
            }
        }
        if let Some(ip) = &query.ip_address {
            facts.extend(self.store.entities_by_field("ip_address", "address", ip)?);
        }
        if let Some(vlan) = query.vlan {
            facts.extend(
                self.store
                    .entities_by_field("vlan", "entity_key", &vlan.to_string())?,
            );
        }
        if let Some(acl) = &query.acl {
            facts.extend(self.store.entities_by_field("acl", "name", acl)?);
        }
        if facts.is_empty() && !query.query.trim().is_empty() {
            facts.extend(self.store.devices_containing(&query.query)?);
        }
        let relationships = if let Some(device) = &query.device_name {
            self.store
                .edges_from(&record_key(device))?
                .into_iter()
                .map(|e| {
                    json!({
                        "id": e.id,
                        "key": e.key,
                        "kind": e.kind,
                        "from": e.from_id,
                        "to": e.to_id,
                        "observation_id": e.observation_id,
                        "updated_at": e.updated_at,
                    })
                })
                .collect()
        } else {
            vec![]
        };
        let canonical = citations
            .iter()
            .filter_map(|item| item.get("canonical").filter(|v| !v.is_null()).cloned())
            .collect();
        let candidate_devices = if let Some(ip) = &query.ip_address {
            self.devices_for_ip(ip).await?
        } else {
            vec![]
        };
        Ok(GraphQueryResult {
            fresh,
            requires_refresh: !fresh && query.device_name.is_some(),
            facts,
            relationships,
            citations,
            canonical,
            candidate_devices,
        })
    }

    async fn devices_for_ip(&self, ip: &str) -> AdapterResult<Vec<Value>> {
        let Ok(target) = ip.parse::<IpAddr>() else {
            return Ok(vec![]);
        };
        let graph = self.build_network_graph()?;
        Ok(graph
            .devices_for_ip(target)
            .into_iter()
            .map(|(dev, iface, pfx, observed_at)| {
                json!({
                    "device_name": dev,
                    "interface": iface,
                    "subnet": pfx.to_string(),
                    "collected_at": observed_at,
                })
            })
            .collect())
    }

    /// Resolve IP/MAC/port matches via `NetworkGraph` (IPv4 ARP + IPv6 NDP + canonical FDB),
    /// falling back to raw `mac_table` text scan only when no canonical `mac_entry` exists.
    pub async fn find_endpoint(
        &self,
        lookup: EndpointLookup,
        value: &str,
        device: Option<&str>,
    ) -> AdapterResult<Value> {
        let graph = self.build_network_graph()?;
        let mut matches = vec![];
        match lookup {
            EndpointLookup::InterfaceByMac => {
                let needle = normalize_mac(value).ok_or_else(|| {
                    AdapterError::invalid_input("A valid MAC address is required")
                })?;
                for s in graph.mac_sightings_for(&needle, device) {
                    matches.push(json!({
                        "device_name": s.device,
                        "mac_address": s.mac,
                        "interface": s.interface,
                        "vlan": s.vlan_id,
                        "collected_at": s.observed_at,
                        "source_id": s.observation_id,
                        "source": "mac_entry",
                    }));
                }
                if !matches.is_empty() {
                    return Ok(json!({
                        "query": value,
                        "matches": matches,
                        "found": true,
                        "resource": "mac_entry",
                        "requires_refresh": false,
                    }));
                }
                let observations = self.store.observations_by_kind("mac_table", 200)?;
                let mut seen = HashSet::new();
                for row in observations {
                    let name = &row.device_name;
                    if device.is_some_and(|d| !d.eq_ignore_ascii_case(name)) {
                        continue;
                    }
                    if !seen.insert(name.clone()) {
                        continue;
                    }
                    let Ok(timestamp_parsed) = DateTime::parse_from_rfc3339(&row.collected_at)
                    else {
                        continue;
                    };
                    if Utc::now() - timestamp_parsed.with_timezone(&Utc)
                        > Duration::minutes(GRAPH_TTL_MINUTES)
                    {
                        continue;
                    }
                    for port in mac_table_ports(&row.raw, &needle) {
                        matches.push(json!({
                            "device_name": name,
                            "mac_address": needle,
                            "interface": port,
                            "collected_at": row.collected_at,
                            "source_id": row.source_id,
                        }));
                    }
                }
                Ok(json!({
                    "query": value,
                    "matches": matches,
                    "found": !matches.is_empty(),
                    "resource": "mac_table",
                    "requires_refresh": matches.is_empty(),
                }))
            }
            EndpointLookup::MacByIp => {
                let ip = value
                    .parse::<IpAddr>()
                    .map_err(|_| AdapterError::internal("A valid IP address is required"))?;
                for e in graph.arp_ndp_for_ip(ip, device) {
                    matches.push(json!({
                        "device_name": e.device,
                        "ip_address": e.ip.to_string(),
                        "mac_address": e.mac,
                        "interface": e.interface,
                        "collected_at": e.observed_at,
                        "source_id": e.observation_id,
                        "source": e.source_kind,
                    }));
                }
                Ok(json!({
                    "query": value,
                    "matches": matches,
                    "found": !matches.is_empty(),
                    "resource": "arp",
                    "requires_refresh": matches.is_empty(),
                }))
            }
            EndpointLookup::IpByMac => {
                let needle = normalize_mac(value).ok_or_else(|| {
                    AdapterError::invalid_input("A valid MAC address is required")
                })?;
                for e in graph.arp_ndp_for_mac(&needle, device) {
                    matches.push(json!({
                        "device_name": e.device,
                        "ip_address": e.ip.to_string(),
                        "mac_address": e.mac,
                        "interface": e.interface,
                        "collected_at": e.observed_at,
                        "source_id": e.observation_id,
                        "source": e.source_kind,
                    }));
                }
                Ok(json!({
                    "query": value,
                    "matches": matches,
                    "found": !matches.is_empty(),
                    "resource": "arp",
                    "requires_refresh": matches.is_empty(),
                }))
            }
        }
    }

    pub async fn get_subgraph(&self, request: SubgraphRequest) -> AdapterResult<SubgraphResult> {
        request.validate()?;
        let mut result = SubgraphResult {
            nodes: vec![],
            edges: vec![],
            missing_roots: vec![],
        };
        let mut visited = BTreeSet::new();
        for root in request.roots.iter().collect::<BTreeSet<_>>() {
            if self.store.devices_by_name(root)?.is_empty() {
                result.missing_roots.push(root.clone());
            } else {
                visited.insert(record_key(root));
            }
        }
        let kinds: Vec<String> = request.relations.iter().flat_map(|r| r.kinds()).collect();
        let mut frontier = visited.clone();
        let mut edge_keys = BTreeSet::new();
        for _ in 0..request.depth {
            if frontier.is_empty() {
                break;
            }
            let frontier_vec: Vec<String> = frontier.into_iter().collect();
            let edges = self.store.edges_matching(&kinds, &frontier_vec, 2001)?;
            if edges.len() > 2000 {
                return Err(AdapterError::internal(
                    "Subgraph exceeds 2000 edges; reduce roots or depth",
                ));
            }
            frontier = BTreeSet::new();
            for edge in edges {
                if visited.insert(edge.from_id.clone()) {
                    frontier.insert(edge.from_id.clone());
                }
                if visited.insert(edge.to_id.clone()) {
                    frontier.insert(edge.to_id.clone());
                }
                if edge_keys.insert(edge.key.clone()) {
                    result.edges.push(json!({
                        "id": edge.id,
                        "key": edge.key,
                        "kind": edge.kind,
                        "from": edge.from_id,
                        "to": edge.to_id,
                        "observation_id": edge.observation_id,
                        "updated_at": edge.updated_at,
                        "data": edge.data,
                        "valid": edge.valid,
                    }));
                }
            }
            if visited.len() > 1000 || result.edges.len() > 2000 {
                return Err(AdapterError::invalid_input(
                    "Subgraph exceeds 1000 nodes or 2000 edges; reduce roots or depth",
                ));
            }
        }
        let tables: Vec<&str> = [
            "device",
            "interface",
            "bgp",
            "vrf",
            "route",
            "unresolved_peer",
            "endpoint",
            "device_alias",
        ]
        .into_iter()
        .chain(ROUTER_RESOURCES.iter().map(|r| r.table.as_str()))
        .collect();
        let ids: Vec<String> = visited.into_iter().collect();
        for (id, table, record) in self.store.nodes_for_ids(&tables, &ids)? {
            result.nodes.push(json!({
                "node_id": id,
                "type": table,
                "record": record,
            }));
        }
        Ok(result)
    }
}
