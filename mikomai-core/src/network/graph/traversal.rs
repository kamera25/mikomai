//! Basic BFS neighbor discovery and confidence-weighted shortest path traversal.

use super::builder::NetworkGraph;
use super::model::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeighborsRequest {
    pub device: String,
    #[serde(default = "default_depth")]
    pub depth: u8,
    #[serde(default)]
    pub relations: Vec<String>,
    #[serde(default)]
    pub include_stale: bool,
}

fn default_depth() -> u8 {
    2
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeighborEntry {
    pub device: String,
    pub depth: u8,
    pub relations: Vec<String>,
    pub confidence: String,
    pub fresh: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age_minutes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collected_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EdgeView {
    pub kind: String,
    pub from: String,
    pub to: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_interface: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_interface: Option<String>,
    pub confidence: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subnet: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    pub fresh: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeighborsResult {
    pub root: String,
    pub depth: u8,
    pub neighbors: Vec<NeighborEntry>,
    pub edges: Vec<EdgeView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PathRequest {
    pub src: String,
    pub dst: String,
    #[serde(default = "default_max_hops")]
    pub max_hops: u8,
    #[serde(default)]
    pub include_stale: bool,
}

fn default_max_hops() -> u8 {
    8
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PathHop {
    pub from: String,
    pub to: String,
    pub kind: String,
    pub confidence: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subnet: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_interface: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_interface: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PathResult {
    pub src: String,
    pub dst: String,
    pub found: bool,
    pub hop_count: usize,
    pub hops: Vec<PathHop>,
}

impl NetworkGraph {
    pub fn neighbors(&self, req: &NeighborsRequest) -> AnalysisEnvelope<NeighborsResult> {
        let root_name = req.device.trim();
        let depth = req.depth.min(8);
        let rel_filter: Option<BTreeSet<String>> = if req.relations.is_empty() {
            None
        } else {
            Some(req.relations.iter().cloned().collect())
        };

        let mut stale_nodes = BTreeSet::new();
        let mut missing = BTreeSet::new();
        let mut unresolved = BTreeSet::new();
        let mut citations = BTreeSet::new();

        let Some(root_dev) = self.get_device(root_name) else {
            missing.insert(MissingResource {
                device: root_name.to_string(),
                resource: "device".to_string(),
                detail: Some("device not found in graph".to_string()),
            });
            return AnalysisEnvelope::build(
                Certainty::Unknown,
                stale_nodes,
                missing,
                unresolved,
                citations,
                NeighborsResult {
                    root: root_name.to_string(),
                    depth,
                    neighbors: Vec::new(),
                    edges: Vec::new(),
                },
            );
        };

        if !root_dev.fresh {
            stale_nodes.insert(root_dev.name.clone());
        }
        citations.insert(self.citation_for_device(root_dev));

        let mut visited: BTreeMap<String, u8> = BTreeMap::new();
        visited.insert(root_dev.name.clone(), 0);
        let mut frontier = vec![root_dev.name.clone()];
        let mut seen_edges = BTreeSet::new();
        let mut edge_views = Vec::new();
        let mut best_conf: BTreeMap<String, EdgeConfidence> = BTreeMap::new();
        let mut via_kinds: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut certainty = Certainty::Confirmed;

        for step in 1..=depth {
            if frontier.is_empty() {
                break;
            }
            let mut next_frontier = Vec::new();
            for dev_name in &frontier {
                let Some(edge_indices) = self.adj_by_device.get(dev_name) else {
                    continue;
                };
                for &idx in edge_indices {
                    let edge = &self.edges[idx];
                    if let Some(filter) = &rel_filter {
                        if !filter.contains(edge.kind.as_str()) {
                            continue;
                        }
                    }
                    if !req.include_stale && !edge.fresh {
                        continue;
                    }
                    if !seen_edges.insert(edge.key.clone()) {
                        continue;
                    }
                    if !edge.confidence.is_confirmed() {
                        certainty = certainty.combine(Certainty::Inferred);
                    }
                    let from_label = self.label_for_endpoint(&edge.from.device);
                    let to_label = self.label_for_endpoint(&edge.to.device);
                    edge_views.push(EdgeView {
                        kind: edge.kind.as_str().to_string(),
                        from: from_label,
                        to: to_label,
                        from_interface: edge.from.interface.clone(),
                        to_interface: edge.to.interface.clone(),
                        confidence: edge.confidence.as_str().to_string(),
                        subnet: edge.subnet.clone(),
                        observation_id: edge.observation_id.clone(),
                        updated_at: edge.observed_at.clone(),
                        fresh: edge.fresh,
                    });

                    for port in [&edge.from, &edge.to] {
                        if let Some(unres) = self.unresolved_peers.get(&port.device) {
                            unresolved.insert(UnresolvedPeerRef {
                                id: unres.id.clone(),
                                name: unres.name.clone(),
                                mgmt_ip: unres.mgmt_ip.clone(),
                            });
                            missing.insert(MissingResource {
                                device: unres.name.clone(),
                                resource: "device".to_string(),
                                detail: Some("unresolved_peer".to_string()),
                            });
                            certainty = certainty.combine(Certainty::Inferred);
                            continue;
                        }
                        if let Some(peer_dev) = self.get_device(&port.device) {
                            if peer_dev.name != root_dev.name {
                                via_kinds
                                    .entry(peer_dev.name.clone())
                                    .or_default()
                                    .insert(edge.kind.as_str().to_string());
                                best_conf
                                    .entry(peer_dev.name.clone())
                                    .and_modify(|c| {
                                        if edge.confidence.rank() < c.rank() {
                                            *c = edge.confidence;
                                        }
                                    })
                                    .or_insert(edge.confidence);
                            }
                            if let std::collections::btree_map::Entry::Vacant(e) =
                                visited.entry(peer_dev.name.clone())
                            {
                                e.insert(step);
                                if !peer_dev.fresh {
                                    stale_nodes.insert(peer_dev.name.clone());
                                }
                                citations.insert(self.citation_for_device(peer_dev));
                                next_frontier.push(peer_dev.name.clone());
                            }
                        }
                    }
                }
            }
            frontier = next_frontier;
        }

        let mut neighbors: Vec<NeighborEntry> = visited
            .into_iter()
            .filter(|(name, _)| name != &root_dev.name)
            .filter_map(|(name, d)| {
                let dev = self.devices.get(&name)?;
                Some(NeighborEntry {
                    device: dev.name.clone(),
                    depth: d,
                    relations: via_kinds
                        .remove(&name)
                        .map(|s| s.into_iter().collect())
                        .unwrap_or_default(),
                    confidence: best_conf
                        .get(&name)
                        .copied()
                        .unwrap_or(EdgeConfidence::InferredSubnet)
                        .as_str()
                        .to_string(),
                    fresh: dev.fresh,
                    age_minutes: dev.age_minutes,
                    observation_id: dev.observation_id.clone(),
                    collected_at: dev.observed_at.clone(),
                })
            })
            .collect();
        neighbors.sort_by(|a, b| a.depth.cmp(&b.depth).then_with(|| a.device.cmp(&b.device)));

        AnalysisEnvelope::build(
            certainty,
            stale_nodes,
            missing,
            unresolved,
            citations,
            NeighborsResult {
                root: root_dev.name.clone(),
                depth,
                neighbors,
                edges: edge_views,
            },
        )
    }

    pub fn shortest_path(&self, req: &PathRequest) -> AnalysisEnvelope<PathResult> {
        let src = req.src.trim();
        let dst = req.dst.trim();
        let max_hops = req.max_hops.min(16) as usize;
        let mut stale_nodes = BTreeSet::new();
        let mut missing = BTreeSet::new();
        let unresolved = BTreeSet::new();
        let mut citations = BTreeSet::new();

        let src_dev = self.get_device(src);
        let dst_dev = self.get_device(dst);
        if src_dev.is_none() {
            missing.insert(MissingResource {
                device: src.to_string(),
                resource: "device".to_string(),
                detail: Some("source device not found".to_string()),
            });
        }
        if dst_dev.is_none() {
            missing.insert(MissingResource {
                device: dst.to_string(),
                resource: "device".to_string(),
                detail: Some("destination device not found".to_string()),
            });
        }
        let (Some(src_dev), Some(dst_dev)) = (src_dev, dst_dev) else {
            return AnalysisEnvelope::build(
                Certainty::Unknown,
                stale_nodes,
                missing,
                unresolved,
                citations,
                PathResult {
                    src: src.to_string(),
                    dst: dst.to_string(),
                    found: false,
                    hop_count: 0,
                    hops: Vec::new(),
                },
            );
        };

        if src_dev.name == dst_dev.name {
            if !src_dev.fresh {
                stale_nodes.insert(src_dev.name.clone());
            }
            citations.insert(self.citation_for_device(src_dev));
            return AnalysisEnvelope::build(
                Certainty::Confirmed,
                stale_nodes,
                missing,
                unresolved,
                citations,
                PathResult {
                    src: src_dev.name.clone(),
                    dst: dst_dev.name.clone(),
                    found: true,
                    hop_count: 0,
                    hops: vec![PathHop {
                        from: src_dev.name.clone(),
                        to: dst_dev.name.clone(),
                        kind: "self".to_string(),
                        confidence: "exact".to_string(),
                        subnet: None,
                        from_interface: None,
                        to_interface: None,
                        observation_id: src_dev.observation_id.clone(),
                        updated_at: src_dev.observed_at.clone(),
                    }],
                },
            );
        }

        let mut queue = VecDeque::new();
        let mut depth_map: BTreeMap<String, usize> = BTreeMap::new();
        let mut parent: BTreeMap<String, (String, usize)> = BTreeMap::new();
        queue.push_back(src_dev.name.clone());
        depth_map.insert(src_dev.name.clone(), 0);
        let mut found = false;

        while let Some(curr) = queue.pop_front() {
            let d = depth_map[&curr];
            if d >= max_hops {
                continue;
            }
            let Some(edge_indices) = self.adj_by_device.get(&curr) else {
                continue;
            };
            let mut candidates: Vec<(String, usize, u8)> = Vec::new();
            for &idx in edge_indices {
                let edge = &self.edges[idx];
                if !req.include_stale && !edge.fresh {
                    continue;
                }
                let Some(peer_port) = self.peer_of(edge, &curr) else {
                    continue;
                };
                if let Some(peer_dev) = self.get_device(&peer_port.device) {
                    candidates.push((peer_dev.name.clone(), idx, edge.confidence.rank()));
                }
            }
            candidates.sort_by(|a, b| a.2.cmp(&b.2).then_with(|| a.0.cmp(&b.0)));

            for (next, edge_idx, _) in candidates {
                if !depth_map.contains_key(&next) {
                    depth_map.insert(next.clone(), d + 1);
                    parent.insert(next.clone(), (curr.clone(), edge_idx));
                    if next == dst_dev.name {
                        found = true;
                        break;
                    }
                    queue.push_back(next);
                }
            }
            if found {
                break;
            }
        }

        if !found {
            return AnalysisEnvelope::build(
                Certainty::Unknown,
                stale_nodes,
                missing,
                unresolved,
                citations,
                PathResult {
                    src: src_dev.name.clone(),
                    dst: dst_dev.name.clone(),
                    found: false,
                    hop_count: 0,
                    hops: Vec::new(),
                },
            );
        }

        let mut hops = Vec::new();
        let mut certainty = Certainty::Confirmed;
        let mut cursor = dst_dev.name.clone();
        while cursor != src_dev.name {
            let (prev, edge_idx) = &parent[&cursor];
            let edge = &self.edges[*edge_idx];
            if !edge.confidence.is_confirmed() {
                certainty = certainty.combine(Certainty::Inferred);
            }
            if let Some(d) = self.devices.get(prev) {
                if !d.fresh {
                    stale_nodes.insert(d.name.clone());
                }
                citations.insert(self.citation_for_device(d));
            }
            if let Some(d) = self.devices.get(&cursor) {
                if !d.fresh {
                    stale_nodes.insert(d.name.clone());
                }
                citations.insert(self.citation_for_device(d));
            }
            let from_if = self.local_of(edge, prev).and_then(|p| p.interface.clone());
            let to_if = self
                .local_of(edge, &cursor)
                .and_then(|p| p.interface.clone());
            hops.push(PathHop {
                from: prev.clone(),
                to: cursor.clone(),
                kind: edge.kind.as_str().to_string(),
                confidence: edge.confidence.as_str().to_string(),
                subnet: edge.subnet.clone(),
                from_interface: from_if,
                to_interface: to_if,
                observation_id: edge.observation_id.clone(),
                updated_at: edge.observed_at.clone(),
            });
            cursor = prev.clone();
        }
        hops.reverse();

        AnalysisEnvelope::build(
            certainty,
            stale_nodes,
            missing,
            unresolved,
            citations,
            PathResult {
                src: src_dev.name.clone(),
                dst: dst_dev.name.clone(),
                found: true,
                hop_count: hops.len(),
                hops,
            },
        )
    }
}
