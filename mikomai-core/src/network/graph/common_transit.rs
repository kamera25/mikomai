//! UC4: Common transit device and bottleneck analysis across multiple flows or failed targets.

use super::builder::NetworkGraph;
use super::endpoint::LocateEndpointRequest;
use super::model::*;
use super::traversal::PathRequest;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::net::IpAddr;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlowSpec {
    pub src: String,
    pub dst: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vrf: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommonTransitRequest {
    #[serde(default)]
    pub flows: Vec<FlowSpec>,
    #[serde(default)]
    pub targets: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor_src: Option<String>,
    #[serde(default)]
    pub include_stale: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedFlowPath {
    pub src: String,
    pub dst: String,
    pub hops: Vec<String>,
    pub resolution_mode: String, // "lpm_rib" | "topology_shortest_path" | "unresolved"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransitCandidate {
    pub device: String,
    pub hit_count: usize,
    pub total_flows: usize,
    pub ratio: f64,
    pub is_common_to_all: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommonTransitResult {
    pub total_flows: usize,
    pub dominators: Vec<TransitCandidate>,
    pub partial_overlaps: Vec<TransitCandidate>,
    pub flow_paths: Vec<ResolvedFlowPath>,
}

impl NetworkGraph {
    pub fn analyze_common_transit(
        &self,
        req: &CommonTransitRequest,
    ) -> AnalysisEnvelope<CommonTransitResult> {
        let mut stale_nodes = BTreeSet::new();
        let mut missing = BTreeSet::new();
        let unresolved = BTreeSet::new();
        let mut citations = BTreeSet::new();
        let mut certainty = Certainty::Confirmed;

        let mut specs: Vec<FlowSpec> = req.flows.clone();
        if specs.is_empty() && !req.targets.is_empty() {
            let anchor = req
                .anchor_src
                .clone()
                .or_else(|| self.infer_core_anchor())
                .unwrap_or_default();
            for t in &req.targets {
                specs.push(FlowSpec {
                    src: anchor.clone(),
                    dst: t.clone(),
                    vrf: None,
                });
            }
        }

        let mut flow_paths = Vec::new();
        let mut device_hits: BTreeMap<String, usize> = BTreeMap::new();

        for spec in &specs {
            let vrf = spec.vrf.as_deref().unwrap_or("default");
            let src_dev = self.resolve_node_to_device(&spec.src, req.include_stale);
            let dst_dev = self.resolve_node_to_device(&spec.dst, req.include_stale);
            let dst_ip: Option<IpAddr> = spec.dst.trim().parse().ok();

            let (hops, mode) = match (src_dev.as_deref(), dst_dev.as_deref()) {
                (Some(s), Some(d)) => {
                    if let Some(ip) = dst_ip {
                        if let Some(rib_hops) =
                            self.trace_lpm_path(s, d, vrf, ip, req.include_stale)
                        {
                            (rib_hops, "lpm_rib".to_string())
                        } else {
                            certainty = certainty.combine(Certainty::Inferred);
                            let topo = self.shortest_path(&PathRequest {
                                src: s.to_string(),
                                dst: d.to_string(),
                                max_hops: 12,
                                include_stale: req.include_stale,
                            });
                            if topo.result.found {
                                let mut h = vec![s.to_string()];
                                for hop in topo.result.hops {
                                    if h.last().map(String::as_str) != Some(&hop.to) {
                                        h.push(hop.to);
                                    }
                                }
                                (h, "topology_shortest_path".to_string())
                            } else {
                                (Vec::new(), "unresolved".to_string())
                            }
                        }
                    } else {
                        let topo = self.shortest_path(&PathRequest {
                            src: s.to_string(),
                            dst: d.to_string(),
                            max_hops: 12,
                            include_stale: req.include_stale,
                        });
                        if topo.result.found {
                            let mut h = vec![s.to_string()];
                            for hop in topo.result.hops {
                                if h.last().map(String::as_str) != Some(&hop.to) {
                                    h.push(hop.to);
                                }
                            }
                            certainty = certainty.combine(Certainty::Inferred);
                            (h, "topology_shortest_path".to_string())
                        } else {
                            (Vec::new(), "unresolved".to_string())
                        }
                    }
                }
                _ => {
                    missing.insert(MissingResource {
                        device: format!("{}->{}", spec.src, spec.dst),
                        resource: "device_or_endpoint".to_string(),
                        detail: Some("could not resolve flow endpoints in graph".to_string()),
                    });
                    certainty = certainty.combine(Certainty::Unknown);
                    (Vec::new(), "unresolved".to_string())
                }
            };

            let unique_hops: BTreeSet<String> = hops.iter().cloned().collect();
            for dev_name in unique_hops {
                *device_hits.entry(dev_name.clone()).or_insert(0) += 1;
                if let Some(d) = self.devices.get(&dev_name) {
                    if !d.fresh {
                        stale_nodes.insert(d.name.clone());
                    }
                    citations.insert(self.citation_for_device(d));
                }
            }

            flow_paths.push(ResolvedFlowPath {
                src: spec.src.clone(),
                dst: spec.dst.clone(),
                hops,
                resolution_mode: mode,
            });
        }

        let total_flows = specs.len();
        let mut all_candidates: Vec<TransitCandidate> = device_hits
            .into_iter()
            .map(|(device, hit_count)| TransitCandidate {
                device,
                hit_count,
                total_flows,
                ratio: if total_flows == 0 {
                    0.0
                } else {
                    (hit_count as f64) / (total_flows as f64)
                },
                is_common_to_all: total_flows > 0 && hit_count == total_flows,
            })
            .collect();
        all_candidates.sort_by(|a, b| {
            b.hit_count
                .cmp(&a.hit_count)
                .then_with(|| a.device.cmp(&b.device))
        });

        let dominators: Vec<TransitCandidate> = all_candidates
            .iter()
            .filter(|c| c.is_common_to_all)
            .cloned()
            .collect();
        let partial_overlaps: Vec<TransitCandidate> = all_candidates
            .into_iter()
            .filter(|c| !c.is_common_to_all && c.hit_count > 1)
            .collect();

        AnalysisEnvelope::build(
            certainty,
            stale_nodes,
            missing,
            unresolved,
            citations,
            CommonTransitResult {
                total_flows,
                dominators,
                partial_overlaps,
                flow_paths,
            },
        )
    }

    fn resolve_node_to_device(&self, token: &str, include_stale: bool) -> Option<String> {
        if let Some(d) = self.get_device(token) {
            return Some(d.name.clone());
        }
        if let Ok(ip) = token.trim().parse::<IpAddr>() {
            if let Some(dev) = self.device_for_ip(ip) {
                return Some(dev.to_string());
            }
            let loc = self.locate_endpoint(&LocateEndpointRequest {
                ip: Some(ip.to_string()),
                mac: None,
                vrf: None,
                include_stale,
            });
            if let Some(edge) = loc.result.edge_ports.first() {
                return Some(edge.device_name.clone());
            }
            if let Some(arp) = loc.result.arp_hits.first() {
                return Some(arp.device_name.clone());
            }
        }
        None
    }

    fn trace_lpm_path(
        &self,
        src: &str,
        dst: &str,
        vrf: &str,
        dst_ip: IpAddr,
        include_stale: bool,
    ) -> Option<Vec<String>> {
        let mut hops = vec![src.to_string()];
        let mut visited = BTreeSet::new();
        visited.insert(src.to_string());
        let mut curr = src.to_string();
        let empty = BTreeSet::new();

        for _ in 0..16 {
            if curr == dst {
                return Some(hops);
            }
            let routes = self.lpm_routes(&curr, vrf, dst_ip, &empty, include_stale);
            let Some((_, best)) = routes.first() else {
                return None;
            };
            let nh_ip = best.next_hop_ip?;
            let next_dev = self.device_for_ip(nh_ip)?.to_string();
            if !visited.insert(next_dev.clone()) {
                return None;
            }
            hops.push(next_dev.clone());
            curr = next_dev;
        }
        None
    }

    /// Infer the most central device (highest degree) as default anchor for target lists.
    fn infer_core_anchor(&self) -> Option<String> {
        self.devices
            .keys()
            .max_by_key(|name| self.adj_by_device.get(*name).map(|v| v.len()).unwrap_or(0))
            .cloned()
    }
}
