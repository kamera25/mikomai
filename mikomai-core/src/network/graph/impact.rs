//! UC1: Cascading port-shutdown and device-failure impact analysis.
//!
//! Evaluates:
//! - L1/L2 LAG degradation vs full LAG down
//! - Lost LLDP/L3 peers and affected VLANs
//! - Invalidated RIB routes and LPM fallback alternatives
//! - VRRP failover availability
//! - Connected components (SPOF detection) and affected endpoints

use super::builder::NetworkGraph;
use super::model::*;
use crate::domain::OperationPlan;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImpactRequest {
    pub device: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interface: Option<String>,
    #[serde(default)]
    pub include_stale: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImpactSeverity {
    None,
    Degraded,
    Outage,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LagImpact {
    pub aggregate_interface: String,
    pub total_members: usize,
    pub active_before: usize,
    pub active_after: usize,
    pub min_links: Option<usize>,
    pub aggregate_down: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LostPeer {
    pub device: String,
    pub kind: String,
    pub local_interface: Option<String>,
    pub remote_interface: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteImpactEntry {
    pub vrf: String,
    pub prefix: String,
    pub out_interface: Option<String>,
    pub next_hop_ip: Option<String>,
    pub fallback_prefix: Option<String>,
    pub fallback_out_interface: Option<String>,
    pub fallback_next_hop: Option<String>,
    pub blackholed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VrrpFailoverInfo {
    pub vrf: String,
    pub vrid: u8,
    pub interface: String,
    pub virtual_ips: Vec<String>,
    pub backup_devices: Vec<String>,
    pub failover_available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AffectedEndpoint {
    pub mac_address: String,
    pub ip_addresses: Vec<String>,
    pub device_name: String,
    pub interface: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vlan: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImpactResult {
    pub device: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interface: Option<String>,
    pub found: bool,
    pub severity: ImpactSeverity,
    pub directly_adjacent: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lag_impact: Option<LagImpact>,
    pub lost_peers: Vec<LostPeer>,
    pub affected_subnets: Vec<String>,
    pub affected_vlans: Vec<u16>,
    pub invalidated_routes: Vec<RouteImpactEntry>,
    pub vrrp_failover: Vec<VrrpFailoverInfo>,
    pub component_count_after_failure: usize,
    pub is_single_point_of_failure: bool,
    pub isolated_devices: Vec<String>,
    pub affected_endpoints: Vec<AffectedEndpoint>,
}

/// Compact summary designed for future `write_gate` approval UI integration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImpactSummary {
    pub device: String,
    pub interface: Option<String>,
    pub severity: ImpactSeverity,
    pub is_single_point_of_failure: bool,
    pub isolated_device_count: usize,
    pub affected_endpoint_count: usize,
    pub blackholed_route_count: usize,
    pub affected_vlan_count: usize,
    pub certainty: Certainty,
}

impl NetworkGraph {
    pub fn analyze_impact(&self, req: &ImpactRequest) -> AnalysisEnvelope<ImpactResult> {
        let target_raw = req.device.trim();
        let target_if = req
            .interface
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());

        let mut stale_nodes = BTreeSet::new();
        let mut missing = BTreeSet::new();
        let unresolved = BTreeSet::new();
        let mut citations = BTreeSet::new();

        let Some(target_dev) = self.get_device(target_raw) else {
            missing.insert(MissingResource {
                device: target_raw.to_string(),
                resource: "device".to_string(),
                detail: Some("device not found in graph".to_string()),
            });
            return AnalysisEnvelope::build(
                Certainty::Unknown,
                stale_nodes,
                missing,
                unresolved,
                citations,
                ImpactResult {
                    device: target_raw.to_string(),
                    interface: target_if.map(str::to_string),
                    found: false,
                    severity: ImpactSeverity::None,
                    directly_adjacent: Vec::new(),
                    lag_impact: None,
                    lost_peers: Vec::new(),
                    affected_subnets: Vec::new(),
                    affected_vlans: Vec::new(),
                    invalidated_routes: Vec::new(),
                    vrrp_failover: Vec::new(),
                    component_count_after_failure: 0,
                    is_single_point_of_failure: false,
                    isolated_devices: Vec::new(),
                    affected_endpoints: Vec::new(),
                },
            );
        };

        let target = &target_dev.name;
        let mut certainty = Certainty::Confirmed;
        let mut down_interfaces: BTreeSet<String> = BTreeSet::new();
        let mut lag_impact: Option<LagImpact> = None;

        if let Some(intf) = target_if {
            let canonical_if = self
                .interfaces_by_device
                .get(target)
                .and_then(|list| list.iter().find(|n| n.eq_ignore_ascii_case(intf)))
                .cloned()
                .unwrap_or_else(|| intf.to_string());
            down_interfaces.insert(canonical_if.clone());
            if let Some(agg_name) = self
                .member_to_lag
                .get(&(target.clone(), canonical_if.clone()))
            {
                if let Some(lag) = self.lags.get(&(target.clone(), agg_name.clone())) {
                    let active_before = lag.members.iter().filter(|m| m.active).count();
                    let active_after = lag
                        .members
                        .iter()
                        .filter(|m| {
                            m.active && !m.member_interface.eq_ignore_ascii_case(&canonical_if)
                        })
                        .count();
                    let threshold = lag.min_links.unwrap_or(1);
                    let agg_down = active_after < threshold;
                    if agg_down {
                        down_interfaces.insert(agg_name.clone());
                    }
                    lag_impact = Some(LagImpact {
                        aggregate_interface: agg_name.clone(),
                        total_members: lag.members.len(),
                        active_before,
                        active_after,
                        min_links: lag.min_links,
                        aggregate_down: agg_down,
                    });
                }
            }
        } else if let Some(ifs) = self.interfaces_by_device.get(target) {
            for name in ifs {
                down_interfaces.insert(name.clone());
            }
        }

        // Determine affected connected subnets and VLANs from downed access/trunk ports & SVIs.
        let mut affected_prefixes = Vec::new();
        let mut affected_subnets_set = BTreeSet::new();
        let mut affected_vlans = BTreeSet::new();
        for intf_name in &down_interfaces {
            if let Some(iface) = self.interfaces.get(&(target.clone(), intf_name.clone())) {
                for pfx in iface.ipv4_addrs.iter().chain(iface.ipv6_addrs.iter()) {
                    affected_prefixes.push(*pfx);
                    affected_subnets_set.insert(pfx.to_string());
                }
                if let Some(vid) = iface.vlan_id {
                    affected_vlans.insert(vid);
                }
                if let Some(sp) = &iface.switchport {
                    match sp.mode {
                        SwitchportMode::Access => {
                            if let Some(v) = sp.access_vlan {
                                affected_vlans.insert(v);
                            }
                        }
                        SwitchportMode::Trunk => {
                            if let Some(allowed) = &sp.trunk_allowed_vlans {
                                match allowed {
                                    VlanSet::List(set) => {
                                        for &v in set {
                                            affected_vlans.insert(v);
                                        }
                                    }
                                    VlanSet::All => {
                                        for &(ref d, vid) in self.vlans.keys() {
                                            if d == target {
                                                affected_vlans.insert(vid);
                                            }
                                        }
                                    }
                                    VlanSet::None => {}
                                }
                            } else {
                                missing.insert(MissingResource {
                                    device: target.clone(),
                                    resource: "switchport_vlan".to_string(),
                                    detail: Some(format!(
                                        "trunk allowed VLANs unknown on {intf_name}"
                                    )),
                                });
                                certainty = certainty.combine(Certainty::Inferred);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        // Build surviving adjacency graph and record lost peers.
        let mut adj: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut lost_peers = Vec::new();
        let mut directly_adjacent = BTreeSet::new();
        let lag_survived = lag_impact.as_ref().is_some_and(|l| !l.aggregate_down);

        for edge in &self.edges {
            if !req.include_stale && !edge.fresh {
                continue;
            }
            let from_dev = self.get_device(&edge.from.device).map(|d| &d.name);
            let to_dev = self.get_device(&edge.to.device).map(|d| &d.name);
            let (Some(fd), Some(td)) = (from_dev, to_dev) else {
                continue;
            };
            if fd == td {
                continue;
            }

            let is_cut = if target_if.is_none() {
                fd == target || td == target
            } else {
                let from_hit = fd == target
                    && edge
                        .from
                        .interface
                        .as_deref()
                        .is_some_and(|i| down_interfaces.contains(i));
                let to_hit = td == target
                    && edge
                        .to
                        .interface
                        .as_deref()
                        .is_some_and(|i| down_interfaces.contains(i));
                from_hit || to_hit
            };

            if is_cut {
                let (peer_name, local_if, remote_if) = if fd == target {
                    (td, &edge.from.interface, &edge.to.interface)
                } else {
                    (fd, &edge.to.interface, &edge.from.interface)
                };
                directly_adjacent.insert(peer_name.clone());
                lost_peers.push(LostPeer {
                    device: peer_name.clone(),
                    kind: edge.kind.as_str().to_string(),
                    local_interface: local_if.clone(),
                    remote_interface: remote_if.clone(),
                });
                continue;
            }

            if fd == target || td == target {
                let peer = if fd == target { td } else { fd };
                directly_adjacent.insert(peer.clone());
            }

            if !edge.confidence.is_confirmed() {
                certainty = certainty.combine(Certainty::Inferred);
            }

            adj.entry(fd.clone()).or_default().insert(td.clone());
            adj.entry(td.clone()).or_default().insert(fd.clone());
        }

        // Connected components after failure.
        let remaining: Vec<String> = self
            .devices
            .keys()
            .filter(|name| target_if.is_some() || *name != target)
            .cloned()
            .collect();
        let mut components: Vec<Vec<String>> = Vec::new();
        let mut seen = BTreeSet::new();
        for start in &remaining {
            if !seen.insert(start.clone()) {
                continue;
            }
            let mut comp = Vec::new();
            let mut q = VecDeque::new();
            q.push_back(start.clone());
            while let Some(curr) = q.pop_front() {
                comp.push(curr.clone());
                if let Some(nbs) = adj.get(&curr) {
                    for nb in nbs {
                        if target_if.is_none() && nb == target {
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
            Vec::new()
        };

        // Evaluate invalidated RIB routes on target and check LPM fallback.
        // Match either explicit out_interface OR connected-subnet/next-hop match (when out_interface is empty).
        let mut invalidated_routes = Vec::new();
        let mut excluded_indices = BTreeSet::new();
        for (idx, r) in self.routes.iter().enumerate() {
            if &r.device != target || (!req.include_stale && !r.fresh) {
                continue;
            }
            let by_if = r
                .out_interface
                .as_deref()
                .is_some_and(|i| down_interfaces.iter().any(|d| d.eq_ignore_ascii_case(i)));
            let by_subnet = r.out_interface.is_none()
                && affected_prefixes.iter().any(|ap| {
                    ap.covers(&r.prefix) || r.next_hop_ip.is_some_and(|nh| ap.contains_ip(nh))
                });
            let hit = target_if.is_none() || by_if || by_subnet;
            if hit {
                excluded_indices.insert(idx);
            }
        }
        for &idx in &excluded_indices {
            let r = &self.routes[idx];
            let is_connected_subnet = affected_prefixes.iter().any(|ap| ap == &r.prefix);
            let fallbacks = self.lpm_routes(
                target,
                &r.vrf,
                r.prefix.representative_ip(),
                &excluded_indices,
                req.include_stale,
            );
            // A default route (0.0.0.0/0 or ::/0) is NOT a valid failover for a directly
            // connected LAN subnet that just went down (traffic would be misrouted upstream).
            let best_fb = fallbacks
                .first()
                .map(|(_, fb)| *fb)
                .filter(|fb| !(is_connected_subnet && fb.prefix.is_default()));
            let blackholed = best_fb.is_none() || best_fb.is_some_and(|fb| fb.is_blackhole);
            invalidated_routes.push(RouteImpactEntry {
                vrf: r.vrf.clone(),
                prefix: r.prefix.to_string(),
                out_interface: r.out_interface.clone(),
                next_hop_ip: r.next_hop_ip.map(|ip| ip.to_string()),
                fallback_prefix: best_fb.map(|fb| fb.prefix.to_string()),
                fallback_out_interface: best_fb.and_then(|fb| fb.out_interface.clone()),
                fallback_next_hop: best_fb.and_then(|fb| fb.next_hop_ip.map(|ip| ip.to_string())),
                blackholed,
            });
        }

        // VRRP failover evaluation.
        let mut vrrp_failover = Vec::new();
        for vg in &self.vrrp_groups {
            if &vg.device != target {
                continue;
            }
            if target_if.is_some() && !down_interfaces.contains(&vg.interface) {
                continue;
            }
            let backup_devices: Vec<String> = self
                .vrrp_by_vrid
                .get(&(vg.vrf.clone(), vg.vrid))
                .map(|idxs| {
                    idxs.iter()
                        .map(|&i| &self.vrrp_groups[i])
                        .filter(|other| other.device != *target && other.state != VrrpState::Init)
                        .map(|other| other.device.clone())
                        .collect()
                })
                .unwrap_or_default();
            let failover_available = !backup_devices.is_empty();
            vrrp_failover.push(VrrpFailoverInfo {
                vrf: vg.vrf.clone(),
                vrid: vg.vrid,
                interface: vg.interface.clone(),
                virtual_ips: vg.virtual_ips.iter().map(|ip| ip.to_string()).collect(),
                backup_devices,
                failover_available,
            });
        }

        // Affected endpoints (from MAC sightings on downed ports or isolated devices).
        let mut affected_dev_set: BTreeSet<String> = isolated_devices.iter().cloned().collect();
        if target_if.is_none() {
            affected_dev_set.insert(target.clone());
        }
        let mut affected_endpoints = Vec::new();
        let mut seen_ep = BTreeSet::new();
        for mac in &self.mac_entries {
            if !req.include_stale && !mac.fresh {
                continue;
            }
            let dev_hit = affected_dev_set.contains(&mac.device);
            let port_hit = target_if.is_some()
                && mac.device == *target
                && down_interfaces
                    .iter()
                    .any(|d| d.eq_ignore_ascii_case(&mac.interface));
            if !dev_hit && !port_hit {
                continue;
            }
            if !seen_ep.insert((mac.device.clone(), mac.interface.clone(), mac.mac.clone())) {
                continue;
            }
            let ips: Vec<String> = self
                .arp_by_mac
                .get(&mac.mac)
                .map(|idxs| {
                    idxs.iter()
                        .map(|&i| self.arp_ndp[i].ip.to_string())
                        .collect::<BTreeSet<_>>()
                        .into_iter()
                        .collect()
                })
                .unwrap_or_default();
            affected_endpoints.push(AffectedEndpoint {
                mac_address: mac.mac.clone(),
                ip_addresses: ips,
                device_name: mac.device.clone(),
                interface: mac.interface.clone(),
                vlan: mac.vlan_id,
            });
        }
        // Also include ARP/NDP endpoints observed directly on downed interfaces or affected subnets.
        for arp in &self.arp_ndp {
            if !req.include_stale && !arp.fresh {
                continue;
            }
            if arp.device != *target && !affected_dev_set.contains(&arp.device) {
                continue;
            }
            let if_match = arp
                .interface
                .as_deref()
                .is_some_and(|i| down_interfaces.iter().any(|d| d.eq_ignore_ascii_case(i)));
            let subnet_match = affected_prefixes.iter().any(|ap| ap.contains_ip(arp.ip));
            if target_if.is_some()
                && !if_match
                && !subnet_match
                && !affected_dev_set.contains(&arp.device)
            {
                continue;
            }
            let iface_label = arp
                .interface
                .clone()
                .unwrap_or_else(|| target_if.unwrap_or("unknown").to_string());
            if !seen_ep.insert((arp.device.clone(), iface_label.clone(), arp.mac.clone())) {
                continue;
            }
            affected_endpoints.push(AffectedEndpoint {
                mac_address: arp.mac.clone(),
                ip_addresses: vec![arp.ip.to_string()],
                device_name: arp.device.clone(),
                interface: iface_label,
                vlan: None,
            });
        }

        // Report missing observation layers so callers never mistake missing data for "no impact".
        let has_arp = self.arp_ndp.iter().any(|e| e.device == *target);
        let has_mac = self.mac_entries.iter().any(|e| e.device == *target);
        let has_lldp = self.adj_by_device.get(target).is_some_and(|idxs| {
            idxs.iter()
                .any(|&i| self.edges[i].kind == EdgeKind::LldpLink)
        });
        if !has_arp {
            missing.insert(MissingResource {
                device: target.clone(),
                resource: "arp".to_string(),
                detail: Some(
                    "ARP/NDP table not collected; connected IP endpoints on this interface are unverified"
                        .to_string(),
                ),
            });
            certainty = Certainty::Unknown;
        }
        if !has_mac {
            missing.insert(MissingResource {
                device: target.clone(),
                resource: "mac_entry".to_string(),
                detail: Some(
                    "MAC/FDB table not collected; L2 downstream endpoints are unverified"
                        .to_string(),
                ),
            });
            certainty = Certainty::Unknown;
        }
        if !has_lldp && self.devices.len() <= 1 {
            missing.insert(MissingResource {
                device: target.clone(),
                resource: "lldp".to_string(),
                detail: Some(
                    "LLDP/neighbor topology not collected; downstream switches or peers are unverified"
                        .to_string(),
                ),
            });
            certainty = Certainty::Unknown;
        }

        // Overall severity classification.
        let has_blackhole = invalidated_routes.iter().any(|r| r.blackholed);
        let has_vrrp_loss = vrrp_failover.iter().any(|v| !v.failover_available);
        let has_unbacked_subnet =
            !affected_subnets_set.is_empty() && !vrrp_failover.iter().any(|v| v.failover_available);
        let severity = if is_spof
            || has_blackhole
            || has_vrrp_loss
            || has_unbacked_subnet
            || !affected_endpoints.is_empty()
        {
            ImpactSeverity::Outage
        } else if lag_survived
            || !invalidated_routes.is_empty()
            || !vrrp_failover.is_empty()
            || !lost_peers.is_empty()
            || !affected_vlans.is_empty()
            || !affected_subnets_set.is_empty()
        {
            ImpactSeverity::Degraded
        } else {
            ImpactSeverity::None
        };

        for dev in self.devices.values() {
            if !dev.fresh {
                stale_nodes.insert(dev.name.clone());
            }
            citations.insert(self.citation_for_device(dev));
        }

        AnalysisEnvelope::build(
            certainty,
            stale_nodes,
            missing,
            unresolved,
            citations,
            ImpactResult {
                device: target.clone(),
                interface: target_if.map(str::to_string),
                found: true,
                severity,
                directly_adjacent: directly_adjacent.into_iter().collect(),
                lag_impact,
                lost_peers,
                affected_subnets: affected_subnets_set.into_iter().collect(),
                affected_vlans: affected_vlans.into_iter().collect(),
                invalidated_routes,
                vrrp_failover,
                component_count_after_failure: components.len(),
                is_single_point_of_failure: is_spof,
                isolated_devices,
                affected_endpoints,
            },
        )
    }
}

/// Extension point for future `write_gate` pre-execution impact checks.
///
/// Inspects an `OperationPlan` and, when it targets a device interface shutdown,
/// returns a compact deterministic `ImpactSummary`.
pub fn evaluate_operation_impact(
    graph: &NetworkGraph,
    plan: &OperationPlan,
) -> Option<ImpactSummary> {
    let device = plan.target.as_deref()?;
    let interface = plan
        .args
        .get("interface")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
    let analysis = graph.analyze_impact(&ImpactRequest {
        device: device.to_string(),
        interface: interface.clone(),
        include_stale: true,
    });
    if !analysis.result.found {
        return None;
    }
    Some(ImpactSummary {
        device: analysis.result.device,
        interface,
        severity: analysis.result.severity,
        is_single_point_of_failure: analysis.result.is_single_point_of_failure,
        isolated_device_count: analysis.result.isolated_devices.len(),
        affected_endpoint_count: analysis.result.affected_endpoints.len(),
        blackholed_route_count: analysis
            .result
            .invalidated_routes
            .iter()
            .filter(|r| r.blackholed)
            .count(),
        affected_vlan_count: analysis.result.affected_vlans.len(),
        certainty: analysis.certainty,
    })
}
