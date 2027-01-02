//! Cross-device graph traversal APIs:
//! - `graph_neighbors`
//! - `graph_path`
//! - `graph_impact`
//! - `locate_endpoint`

use super::{query::normalize_mac, types::*, PortableGraph};
use crate::error::{AdapterError, AdapterResult};
use chrono::{DateTime, Duration, Utc};
use mikomai_core::graph_identity::record_key;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

const DEFAULT_PEER_RELATIONS: &[&str] = &[
    "peer_lldp",
    "l3_adjacent",
    "peer_bgp",
    "peer_ospf",
    "peer_bfd",
    "peer_tunnel",
    "peer_ipsec",
];

fn is_fresh(observed_at: Option<&str>) -> bool {
    let Some(ts) = observed_at.and_then(|s| DateTime::parse_from_rfc3339(s).ok()) else {
        return false;
    };
    let age = Utc::now() - ts.with_timezone(&Utc);
    age >= Duration::zero() && age <= Duration::minutes(GRAPH_TTL_MINUTES)
}

fn age_minutes(observed_at: Option<&str>) -> Option<i64> {
    let ts = observed_at.and_then(|s| DateTime::parse_from_rfc3339(s).ok())?;
    Some((Utc::now() - ts.with_timezone(&Utc)).num_minutes().max(0))
}

type DeviceMeta = (String, Option<String>, Option<String>);
type AdjEntry = (String, String, Value, Option<String>, String);

impl PortableGraph {
    fn device_name_map(&self) -> AdapterResult<HashMap<String, DeviceMeta>> {
        let mut map = HashMap::new();
        for (id, name, obs_id, observed_at) in self.store.all_devices()? {
            map.insert(id, (name, obs_id, observed_at));
        }
        Ok(map)
    }

    fn unresolved_name_map(&self) -> AdapterResult<HashMap<String, Value>> {
        let mut map = HashMap::new();
        for (id, _key, _dev, data) in self.store.all_entities_by_table("unresolved_peer")? {
            map.insert(id, data);
        }
        Ok(map)
    }

    /// BFS traversal across cross-device peer edges starting at `request.device`.
    pub async fn graph_neighbors(&self, request: NeighborsRequest) -> AdapterResult<Value> {
        let root_name = request.device.trim();
        if root_name.is_empty() {
            return Err(AdapterError::invalid_input(
                "graph_neighbors requires a non-empty device name",
            ));
        }
        let depth = request.depth.min(8);
        let relations: Vec<String> = if request.relations.is_empty() {
            DEFAULT_PEER_RELATIONS
                .iter()
                .map(|s| (*s).to_owned())
                .collect()
        } else {
            request.relations.clone()
        };
        let device_map = self.device_name_map()?;
        let unresolved_map = self.unresolved_name_map()?;
        let root_id = record_key(root_name);
        if !device_map.contains_key(&root_id) {
            return Ok(json!({
                "root": root_name,
                "neighbors": [],
                "unresolved_peers": [],
                "edges": [],
                "fresh": false,
                "stale_nodes": [],
                "missing": [root_name],
                "refresh_candidates": [root_name],
                "citations": [],
            }));
        }

        let mut visited: BTreeSet<String> = BTreeSet::new();
        let mut depth_map: HashMap<String, u8> = HashMap::new();
        visited.insert(root_id.clone());
        depth_map.insert(root_id.clone(), 0);
        let mut frontier: Vec<String> = vec![root_id.clone()];
        let mut edge_keys = BTreeSet::new();
        let mut collected_edges = Vec::new();
        let mut stale_nodes = BTreeSet::new();
        let mut citations = Vec::new();
        let mut missing = BTreeSet::new();
        let mut unresolved_peers = Vec::new();
        let mut seen_unresolved = HashSet::new();

        if let Some((name, obs, ts)) = device_map.get(&root_id) {
            if !is_fresh(ts.as_deref()) {
                stale_nodes.insert(name.clone());
            }
            citations.push(json!({
                "device_name": name,
                "observation_id": obs,
                "collected_at": ts,
                "age_minutes": age_minutes(ts.as_deref()),
            }));
        }

        for step in 1..=depth {
            if frontier.is_empty() {
                break;
            }
            let edges = self.store.edges_matching(&relations, &frontier, 2001)?;
            if edges.len() > 2000 {
                return Err(AdapterError::invalid_input(
                    "graph_neighbors exceeds 2000 edges; reduce depth or relations",
                ));
            }
            let mut next_frontier = Vec::new();
            for edge in edges {
                if !edge_keys.insert(edge.key.clone()) {
                    continue;
                }
                let from_info = device_map.get(&edge.from_id);
                let to_info = device_map.get(&edge.to_id);
                let from_label = from_info
                    .map(|(n, _, _)| n.clone())
                    .or_else(|| {
                        unresolved_map
                            .get(&edge.from_id)
                            .and_then(|v| v.get("name").and_then(Value::as_str).map(str::to_owned))
                    })
                    .unwrap_or_else(|| edge.from_id.clone());
                let to_label = to_info
                    .map(|(n, _, _)| n.clone())
                    .or_else(|| {
                        unresolved_map
                            .get(&edge.to_id)
                            .and_then(|v| v.get("name").and_then(Value::as_str).map(str::to_owned))
                    })
                    .unwrap_or_else(|| edge.to_id.clone());

                let edge_fresh = is_fresh(Some(edge.updated_at.as_str()));
                if !request.include_stale && !edge_fresh {
                    continue;
                }
                collected_edges.push(json!({
                    "kind": edge.kind,
                    "from": from_label,
                    "to": to_label,
                    "observation_id": edge.observation_id,
                    "updated_at": edge.updated_at,
                    "fresh": edge_fresh,
                    "data": edge.data,
                }));

                for endpoint in [&edge.from_id, &edge.to_id] {
                    if let Some(unres) = unresolved_map.get(endpoint) {
                        if seen_unresolved.insert(endpoint.clone()) {
                            unresolved_peers.push(unres.clone());
                            if let Some(name) = unres.get("name").and_then(Value::as_str) {
                                missing.insert(name.to_owned());
                            }
                        }
                        continue;
                    }
                    if visited.insert(endpoint.clone()) {
                        depth_map.insert(endpoint.clone(), step);
                        if let Some((name, obs, ts)) = device_map.get(endpoint) {
                            if !is_fresh(ts.as_deref()) {
                                stale_nodes.insert(name.clone());
                            }
                            citations.push(json!({
                                "device_name": name,
                                "observation_id": obs,
                                "collected_at": ts,
                                "age_minutes": age_minutes(ts.as_deref()),
                            }));
                        }
                        next_frontier.push(endpoint.clone());
                    }
                    if visited.len() > 1000 {
                        return Err(AdapterError::invalid_input(
                            "graph_neighbors exceeds 1000 nodes; reduce depth",
                        ));
                    }
                }
            }
            frontier = next_frontier;
        }

        let mut neighbors = Vec::new();
        for id in &visited {
            if id == &root_id {
                continue;
            }
            if let Some((name, obs, ts)) = device_map.get(id) {
                let d = depth_map.get(id).copied().unwrap_or(0);
                let fresh = is_fresh(ts.as_deref());
                let via_kinds: BTreeSet<String> = collected_edges
                    .iter()
                    .filter(|e| e["from"] == *name || e["to"] == *name)
                    .filter_map(|e| e["kind"].as_str().map(str::to_owned))
                    .collect();
                let best_confidence = best_edge_confidence(&collected_edges, name);
                neighbors.push(json!({
                    "device": name,
                    "depth": d,
                    "relations": via_kinds.into_iter().collect::<Vec<_>>(),
                    "confidence": best_confidence,
                    "fresh": fresh,
                    "age_minutes": age_minutes(ts.as_deref()),
                    "observation_id": obs,
                    "collected_at": ts,
                }));
            }
        }
        neighbors.sort_by(|a, b| {
            a["depth"]
                .as_u64()
                .cmp(&b["depth"].as_u64())
                .then_with(|| a["device"].as_str().cmp(&b["device"].as_str()))
        });

        let stale_list: Vec<String> = stale_nodes.into_iter().collect();
        let refresh_candidates: Vec<String> = stale_list
            .iter()
            .take(MAX_AUTO_REFRESH_DEVICES)
            .cloned()
            .collect();
        let fresh = stale_list.is_empty() && missing.is_empty();

        Ok(json!({
            "root": root_name,
            "depth": depth,
            "neighbors": neighbors,
            "unresolved_peers": unresolved_peers,
            "edges": collected_edges,
            "fresh": fresh,
            "stale_nodes": stale_list,
            "missing": missing.into_iter().collect::<Vec<_>>(),
            "refresh_candidates": refresh_candidates,
            "max_auto_refresh": MAX_AUTO_REFRESH_DEVICES,
            "citations": citations,
        }))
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
        let max_hops = request.max_hops.min(16) as usize;
        let device_map = self.device_name_map()?;
        let src_id = record_key(src);
        let dst_id = record_key(dst);
        let mut missing = Vec::new();
        if !device_map.contains_key(&src_id) {
            missing.push(src.to_owned());
        }
        if !device_map.contains_key(&dst_id) {
            missing.push(dst.to_owned());
        }
        if !missing.is_empty() {
            return Ok(json!({
                "src": src,
                "dst": dst,
                "found": false,
                "hops": [],
                "fresh": false,
                "stale_nodes": [],
                "missing": missing,
                "citations": [],
            }));
        }
        if src_id == dst_id {
            let (name, obs, ts) = &device_map[&src_id];
            return Ok(json!({
                "src": src,
                "dst": dst,
                "found": true,
                "hops": [{ "from": name, "to": name, "kind": "self", "confidence": "exact" }],
                "fresh": is_fresh(ts.as_deref()),
                "stale_nodes": if is_fresh(ts.as_deref()) { vec![] } else { vec![name.clone()] },
                "missing": [],
                "citations": [{ "device_name": name, "observation_id": obs, "collected_at": ts }],
            }));
        }

        let kinds: Vec<String> = DEFAULT_PEER_RELATIONS
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        let edges = self.store.all_edges_of_kinds(&kinds, false)?;
        let mut adj: HashMap<String, Vec<AdjEntry>> = HashMap::new();
        for e in edges {
            if !device_map.contains_key(&e.from_id) || !device_map.contains_key(&e.to_id) {
                continue;
            }
            if !request.include_stale && !is_fresh(Some(e.updated_at.as_str())) {
                continue;
            }
            let data = e.data.unwrap_or_else(|| json!({}));
            adj.entry(e.from_id.clone()).or_default().push((
                e.to_id.clone(),
                e.kind.clone(),
                data.clone(),
                e.observation_id.clone(),
                e.updated_at.clone(),
            ));
            adj.entry(e.to_id.clone()).or_default().push((
                e.from_id.clone(),
                e.kind.clone(),
                data,
                e.observation_id.clone(),
                e.updated_at.clone(),
            ));
        }
        for list in adj.values_mut() {
            list.sort_by_key(|(_, kind, data, _, _)| edge_rank(kind, data));
        }

        let mut queue: VecDeque<String> = VecDeque::new();
        let mut parent: HashMap<String, (String, String, Value, Option<String>, String)> =
            HashMap::new();
        let mut depth: HashMap<String, usize> = HashMap::new();
        queue.push_back(src_id.clone());
        depth.insert(src_id.clone(), 0);
        let mut found = false;

        while let Some(curr) = queue.pop_front() {
            let d = depth[&curr];
            if d >= max_hops {
                continue;
            }
            if let Some(neighbors) = adj.get(&curr) {
                for (next, kind, data, obs, updated) in neighbors {
                    if !depth.contains_key(next) {
                        depth.insert(next.clone(), d + 1);
                        parent.insert(
                            next.clone(),
                            (
                                curr.clone(),
                                kind.clone(),
                                data.clone(),
                                obs.clone(),
                                updated.clone(),
                            ),
                        );
                        if next == &dst_id {
                            found = true;
                            break;
                        }
                        queue.push_back(next.clone());
                    }
                }
            }
            if found {
                break;
            }
        }

        if !found {
            return Ok(json!({
                "src": src,
                "dst": dst,
                "found": false,
                "hops": [],
                "fresh": false,
                "stale_nodes": [],
                "missing": [src, dst],
                "citations": [],
            }));
        }

        let mut rev_hops = Vec::new();
        let mut stale_nodes = BTreeSet::new();
        let mut citations = Vec::new();
        let mut cursor = dst_id.clone();
        while cursor != src_id {
            let (prev, kind, data, obs, updated) = &parent[&cursor];
            let from_name = device_map[prev].0.clone();
            let to_name = device_map[&cursor].0.clone();
            if !is_fresh(device_map[prev].2.as_deref()) {
                stale_nodes.insert(from_name.clone());
            }
            if !is_fresh(device_map[&cursor].2.as_deref()) {
                stale_nodes.insert(to_name.clone());
            }
            rev_hops.push(json!({
                "from": from_name,
                "to": to_name,
                "kind": kind,
                "confidence": data.get("confidence"),
                "subnet": data.get("subnet"),
                "from_interface": data.get("from_interface"),
                "to_interface": data.get("to_interface"),
                "observation_id": obs,
                "updated_at": updated,
            }));
            citations.push(json!({
                "device_name": from_name,
                "observation_id": obs,
                "collected_at": updated,
            }));
            cursor = prev.clone();
        }
        rev_hops.reverse();
        citations.reverse();
        let stale_list: Vec<String> = stale_nodes.into_iter().collect();

        Ok(json!({
            "src": src,
            "dst": dst,
            "found": true,
            "hop_count": rev_hops.len(),
            "hops": rev_hops,
            "fresh": stale_list.is_empty(),
            "stale_nodes": stale_list,
            "missing": [],
            "citations": citations,
        }))
    }

    /// Estimate devices and endpoints impacted if `request.device` (or a specific interface) fails.
    pub async fn graph_impact(&self, request: ImpactRequest) -> AdapterResult<Value> {
        let target = request.device.trim();
        if target.is_empty() {
            return Err(AdapterError::invalid_input(
                "graph_impact requires a non-empty device name",
            ));
        }
        let device_map = self.device_name_map()?;
        let target_id = record_key(target);
        if !device_map.contains_key(&target_id) {
            return Ok(json!({
                "device": target,
                "found": false,
                "directly_adjacent": [],
                "isolated_devices": [],
                "affected_endpoints": [],
                "is_single_point_of_failure": false,
                "fresh": false,
                "stale_nodes": [],
                "missing": [target],
                "citations": [],
            }));
        }

        let kinds: Vec<String> = DEFAULT_PEER_RELATIONS
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        let edges = self.store.all_edges_of_kinds(&kinds, false)?;
        let mut adj: HashMap<String, BTreeSet<String>> = HashMap::new();
        for e in &edges {
            if !device_map.contains_key(&e.from_id) || !device_map.contains_key(&e.to_id) {
                continue;
            }
            if !request.include_stale && !is_fresh(Some(e.updated_at.as_str())) {
                continue;
            }
            if let Some(intf_filter) = request.interface.as_deref() {
                let from_if = e
                    .data
                    .as_ref()
                    .and_then(|d| d.get("from_interface"))
                    .and_then(Value::as_str);
                let to_if = e
                    .data
                    .as_ref()
                    .and_then(|d| d.get("to_interface"))
                    .and_then(Value::as_str);
                if (e.from_id == target_id && from_if != Some(intf_filter))
                    && (e.to_id == target_id && to_if != Some(intf_filter))
                {
                    // Keep unrelated edges intact when simulating a single interface failure.
                } else if e.from_id == target_id || e.to_id == target_id {
                    continue;
                }
            }
            adj.entry(e.from_id.clone())
                .or_default()
                .insert(e.to_id.clone());
            adj.entry(e.to_id.clone())
                .or_default()
                .insert(e.from_id.clone());
        }

        let directly_adjacent: Vec<String> = adj
            .get(&target_id)
            .map(|s| {
                s.iter()
                    .filter_map(|id| device_map.get(id).map(|(n, _, _)| n.clone()))
                    .collect()
            })
            .unwrap_or_default();

        // Check connected components after removing target_id (when whole device fails).
        let remaining_nodes: Vec<String> = if request.interface.is_none() {
            device_map
                .keys()
                .filter(|id| *id != &target_id)
                .cloned()
                .collect()
        } else {
            device_map.keys().cloned().collect()
        };

        let mut components: Vec<Vec<String>> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for start in &remaining_nodes {
            if !seen.insert(start.clone()) {
                continue;
            }
            let mut comp = Vec::new();
            let mut q = VecDeque::new();
            q.push_back(start.clone());
            while let Some(curr) = q.pop_front() {
                comp.push(device_map[&curr].0.clone());
                if let Some(nbs) = adj.get(&curr) {
                    for nb in nbs {
                        if request.interface.is_none() && nb == &target_id {
                            continue;
                        }
                        if seen.insert(nb.clone()) {
                            q.push_back(nb.clone());
                        }
                    }
                }
            }
            comp.sort();
            components.push(comp);
        }
        components.sort_by_key(|c| std::cmp::Reverse(c.len()));
        let is_spof = components.len() > 1;
        let isolated_devices: Vec<String> = if components.len() > 1 {
            components.iter().skip(1).flatten().cloned().collect()
        } else {
            vec![]
        };

        // Find endpoints seen on target device or isolated devices.
        let mut affected_set: BTreeSet<String> = isolated_devices.iter().cloned().collect();
        affected_set.insert(target.to_owned());
        let ep_edges = self
            .store
            .all_edges_of_kinds(&["endpoint_seen_on".into()], false)?;
        let mut affected_endpoints = Vec::new();
        for e in ep_edges {
            if let Some(data) = &e.data {
                if let Some(dev) = data.get("device_name").and_then(Value::as_str) {
                    if affected_set.contains(dev) {
                        affected_endpoints.push(json!({
                            "mac_address": data.get("mac_address"),
                            "ip_addresses": data.get("ip_addresses"),
                            "device_name": dev,
                            "interface": data.get("interface"),
                            "vlan": data.get("vlan"),
                        }));
                    }
                }
            }
        }

        let mut stale_nodes = BTreeSet::new();
        let mut citations = Vec::new();
        for (name, obs, ts) in device_map.values() {
            if !is_fresh(ts.as_deref()) {
                stale_nodes.insert(name.clone());
            }
            citations.push(json!({
                "device_name": name,
                "observation_id": obs,
                "collected_at": ts,
            }));
        }
        let stale_list: Vec<String> = stale_nodes.into_iter().collect();

        Ok(json!({
            "device": target,
            "interface": request.interface,
            "found": true,
            "directly_adjacent": directly_adjacent,
            "component_count_after_failure": components.len(),
            "is_single_point_of_failure": is_spof,
            "isolated_devices": isolated_devices,
            "affected_endpoints": affected_endpoints,
            "fresh": stale_list.is_empty(),
            "stale_nodes": stale_list,
            "missing": [],
            "citations": citations,
        }))
    }

    /// Locate the edge access port(s) where an endpoint (IP or MAC) is connected
    /// by following ARP -> `mac_entry` -> LLDP (excluding trunk/uplink ports that face known peers).
    pub async fn locate_endpoint(&self, request: LocateEndpointRequest) -> AdapterResult<Value> {
        let mut target_mac = request.mac.as_deref().and_then(normalize_mac);
        let mut target_ip = request
            .ip
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        if target_mac.is_none() && target_ip.is_none() {
            return Err(AdapterError::invalid_input(
                "locate_endpoint requires an ip or mac address",
            ));
        }

        let mut arp_hits = Vec::new();
        let mut stale_nodes = BTreeSet::new();
        let mut citations = Vec::new();
        let arp_obs = self.store.observations_by_kind("arp", 200)?;
        let mut seen_arp = HashSet::new();
        for row in arp_obs {
            if !seen_arp.insert(row.device_name.clone()) {
                continue;
            }
            let fresh = is_fresh(Some(row.collected_at.as_str()));
            if !request.include_stale && !fresh {
                continue;
            }
            if !fresh {
                stale_nodes.insert(row.device_name.clone());
            }
            if let Some(entries) = row
                .canonical
                .as_ref()
                .and_then(|v| v.get("arp_table"))
                .and_then(Value::as_array)
            {
                for entry in entries {
                    let ip = entry.get("ip_address").and_then(Value::as_str);
                    let mac = entry
                        .get("mac_address")
                        .and_then(Value::as_str)
                        .and_then(normalize_mac);
                    let match_ip = target_ip.as_deref().is_some_and(|t| ip == Some(t));
                    let match_mac = target_mac
                        .as_deref()
                        .is_some_and(|t| mac.as_deref() == Some(t));
                    if match_ip || match_mac {
                        if target_mac.is_none() {
                            target_mac = mac.clone();
                        }
                        if target_ip.is_none() {
                            target_ip = ip.map(str::to_owned);
                        }
                        arp_hits.push(json!({
                            "device_name": row.device_name,
                            "ip_address": ip,
                            "mac_address": mac,
                            "interface": entry.get("interface"),
                            "collected_at": row.collected_at,
                            "fresh": fresh,
                            "age_minutes": age_minutes(Some(row.collected_at.as_str())),
                            "observation_id": row.id,
                        }));
                        citations.push(json!({
                            "device_name": row.device_name,
                            "kind": "arp",
                            "observation_id": row.id,
                            "collected_at": row.collected_at,
                        }));
                    }
                }
            }
        }

        // Identify uplink/inter-switch ports from LLDP so we can prioritize edge access ports.
        let lldp_edges = self
            .store
            .all_edges_of_kinds(&["peer_lldp".into()], false)?;
        let mut uplink_ports: BTreeSet<(String, String)> = BTreeSet::new();
        for e in &lldp_edges {
            if let Some(d) = &e.data {
                if let (Some(fd), Some(fi)) = (
                    d.get("from_device").and_then(Value::as_str),
                    d.get("from_interface").and_then(Value::as_str),
                ) {
                    uplink_ports.insert((fd.to_owned(), fi.to_owned()));
                }
                if let (Some(td), Some(ti)) = (
                    d.get("to_device").and_then(Value::as_str),
                    d.get("to_interface").and_then(Value::as_str),
                ) {
                    uplink_ports.insert((td.to_owned(), ti.to_owned()));
                }
            }
        }

        let mut sightings = Vec::new();
        if let Some(mac) = target_mac.as_deref() {
            let mac_rows = self.store.all_entities_by_table("mac_entry")?;
            for (_id, _key, dev_opt, record) in mac_rows {
                let Some(device) = dev_opt.as_deref() else {
                    continue;
                };
                let Some(row_mac) = record
                    .get("mac_address")
                    .and_then(Value::as_str)
                    .and_then(normalize_mac)
                else {
                    continue;
                };
                if row_mac != mac {
                    continue;
                }
                let intf = record
                    .get("interface")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown");
                let observed_at = record.get("observed_at").and_then(Value::as_str);
                let fresh = is_fresh(observed_at);
                if !request.include_stale && !fresh {
                    continue;
                }
                if !fresh {
                    stale_nodes.insert(device.to_owned());
                }
                let is_uplink = uplink_ports.contains(&(device.to_owned(), intf.to_owned()));
                sightings.push(json!({
                    "device_name": device,
                    "interface": intf,
                    "vlan": record.get("vlan"),
                    "mac_address": row_mac,
                    "ip_address": target_ip,
                    "is_uplink_port": is_uplink,
                    "role": if is_uplink { "uplink" } else { "edge_port" },
                    "fresh": fresh,
                    "age_minutes": age_minutes(observed_at),
                    "collected_at": observed_at,
                    "observation_id": record.get("observation_id"),
                }));
                citations.push(json!({
                    "device_name": device,
                    "kind": "mac_entry",
                    "observation_id": record.get("observation_id"),
                    "collected_at": observed_at,
                }));
            }
        }

        // Edge ports first, then fresh before stale.
        sightings.sort_by(|a, b| {
            a["is_uplink_port"]
                .as_bool()
                .cmp(&b["is_uplink_port"].as_bool())
                .then_with(|| b["fresh"].as_bool().cmp(&a["fresh"].as_bool()))
                .then_with(|| a["device_name"].as_str().cmp(&b["device_name"].as_str()))
        });

        let edge_candidates: Vec<Value> = sightings
            .iter()
            .filter(|s| s["is_uplink_port"] == false)
            .cloned()
            .collect();

        let mut missing = Vec::new();
        if target_mac.is_none() {
            missing.push("arp".to_owned());
        } else if sightings.is_empty() {
            missing.push("mac_entry".to_owned());
        }

        let stale_list: Vec<String> = stale_nodes.into_iter().collect();
        let refresh_candidates: Vec<String> = stale_list
            .iter()
            .take(MAX_AUTO_REFRESH_DEVICES)
            .cloned()
            .collect();
        let found = !edge_candidates.is_empty() || !sightings.is_empty() || !arp_hits.is_empty();

        Ok(json!({
            "query": {
                "ip": request.ip,
                "mac": request.mac,
            },
            "resolved_ip": target_ip,
            "resolved_mac": target_mac,
            "found": found,
            "edge_ports": edge_candidates,
            "sightings": sightings,
            "arp_hits": arp_hits,
            "fresh": stale_list.is_empty() && missing.is_empty(),
            "stale_nodes": stale_list,
            "missing": missing,
            "refresh_candidates": refresh_candidates,
            "max_auto_refresh": MAX_AUTO_REFRESH_DEVICES,
            "citations": citations,
        }))
    }

    /// UC3: Route disappearance what-if impact analysis delegated to `mikomai-core`.
    pub async fn graph_route_impact(
        &self,
        request: mikomai_core::network::graph::RouteImpactRequest,
    ) -> AdapterResult<Value> {
        let graph = self.build_network_graph()?;
        let envelope = graph.analyze_route_impact(&request);
        serde_json::to_value(envelope).map_err(|e| AdapterError::internal(e.to_string()))
    }

    /// UC4: Common transit device / bottleneck analysis delegated to `mikomai-core`.
    pub async fn graph_common_transit(
        &self,
        request: mikomai_core::network::graph::CommonTransitRequest,
    ) -> AdapterResult<Value> {
        let graph = self.build_network_graph()?;
        let envelope = graph.analyze_common_transit(&request);
        serde_json::to_value(envelope).map_err(|e| AdapterError::internal(e.to_string()))
    }

    /// UC5: L2 VLAN continuity and island detection delegated to `mikomai-core`.
    pub async fn graph_vlan_continuity(
        &self,
        request: mikomai_core::network::graph::VlanContinuityRequest,
    ) -> AdapterResult<Value> {
        let graph = self.build_network_graph()?;
        let envelope = graph.analyze_vlan_continuity(&request);
        serde_json::to_value(envelope).map_err(|e| AdapterError::internal(e.to_string()))
    }

    /// Enhanced Core-backed UC1 impact analysis (typed envelope).
    pub async fn graph_impact_v2(
        &self,
        request: mikomai_core::network::graph::ImpactRequest,
    ) -> AdapterResult<Value> {
        let graph = self.build_network_graph()?;
        let envelope = graph.analyze_impact(&request);
        serde_json::to_value(envelope).map_err(|e| AdapterError::internal(e.to_string()))
    }

    /// Enhanced Core-backed UC2 endpoint localization (typed envelope).
    pub async fn locate_endpoint_v2(
        &self,
        request: mikomai_core::network::graph::LocateEndpointRequest,
    ) -> AdapterResult<Value> {
        let graph = self.build_network_graph()?;
        let envelope = graph.locate_endpoint(&request);
        serde_json::to_value(envelope).map_err(|e| AdapterError::internal(e.to_string()))
    }
}

fn best_edge_confidence(edges: &[Value], device_name: &str) -> &'static str {
    let mut best_rank = 99u8;
    let mut best_label = "inferred_subnet";
    for e in edges {
        if e["from"] != device_name && e["to"] != device_name {
            continue;
        }
        let conf = e["data"]["confidence"].as_str().unwrap_or("");
        let (rank, label) = match conf {
            "confirmed_lldp_and_l3" => (0, "confirmed_lldp_and_l3"),
            "confirmed_bidirectional" => (1, "confirmed_bidirectional"),
            "observed_lldp_and_l3" => (2, "observed_lldp_and_l3"),
            "observed_lldp" => (3, "observed_lldp"),
            "observed_ospf" => (4, "observed_ospf"),
            "observed_bgp" => (4, "observed_bgp"),
            "observed_bfd" => (4, "observed_bfd"),
            "observed_tunnel" => (5, "observed_tunnel"),
            "observed_ipsec" => (5, "observed_ipsec"),
            _ => (6, "inferred_subnet"),
        };
        if rank < best_rank {
            best_rank = rank;
            best_label = label;
        }
    }
    best_label
}

fn edge_rank(kind: &str, data: &Value) -> u8 {
    match data.get("confidence").and_then(Value::as_str) {
        Some("confirmed_lldp_and_l3") => 0,
        Some("confirmed_bidirectional") => 1,
        Some("observed_lldp_and_l3") => 2,
        Some("observed_lldp") => 3,
        _ => match kind {
            "peer_lldp" => 3,
            "peer_ospf" | "peer_bgp" | "peer_bfd" => 4,
            "peer_tunnel" | "peer_ipsec" => 5,
            _ => 6,
        },
    }
}
