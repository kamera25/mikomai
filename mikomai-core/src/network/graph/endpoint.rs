//! UC2: Locate the switch and edge access port(s) where an IP or MAC endpoint is connected.
//!
//! Resolution pipeline:
//! IPv4 (`arp`) / IPv6 (`ndp`) -> MAC -> `mac_entry` -> exclude LLDP & LAG uplinks ->
//! trace L2 path from L3 gateway to edge port (flagging `unresolved_peer` when present).

use super::builder::NetworkGraph;
use super::model::*;
use super::prefix::normalize_mac;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::net::IpAddr;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocateEndpointRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mac: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vrf: Option<String>,
    #[serde(default)]
    pub include_stale: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArpHitView {
    pub device_name: String,
    pub vrf: String,
    pub ip_address: String,
    pub mac_address: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interface: Option<String>,
    pub source_kind: String,
    pub fresh: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age_minutes: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EndpointSightingView {
    pub device_name: String,
    pub interface: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vlan: Option<u16>,
    pub mac_address: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_address: Option<String>,
    pub is_uplink_port: bool,
    pub role: String, // "edge_port" | "uplink"
    pub behind_unresolved_peer: bool,
    pub fresh: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age_minutes: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocateEndpointResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_ip: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_mac: Option<String>,
    pub found: bool,
    pub edge_ports: Vec<EndpointSightingView>,
    pub sightings: Vec<EndpointSightingView>,
    pub arp_hits: Vec<ArpHitView>,
    pub l2_trace: Vec<String>,
}

impl NetworkGraph {
    pub fn locate_endpoint(
        &self,
        req: &LocateEndpointRequest,
    ) -> AnalysisEnvelope<LocateEndpointResult> {
        let mut target_ip: Option<IpAddr> = req
            .ip
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .and_then(|s| s.parse().ok());
        let mut target_mac: Option<String> = req.mac.as_deref().and_then(normalize_mac);
        let vrf_filter = req.vrf.as_deref().map(str::trim).filter(|s| !s.is_empty());

        let mut stale_nodes = BTreeSet::new();
        let mut missing = BTreeSet::new();
        let mut unresolved = BTreeSet::new();
        let mut citations = BTreeSet::new();
        let mut certainty = Certainty::Confirmed;

        let mut arp_hits = Vec::new();
        let mut gw_device: Option<String> = None;

        if let Some(ip) = target_ip {
            if let Some(idxs) = self.arp_by_ip.get(&ip) {
                for &idx in idxs {
                    let e = &self.arp_ndp[idx];
                    if let Some(v) = vrf_filter {
                        if e.vrf != v {
                            continue;
                        }
                    }
                    if !req.include_stale && !e.fresh {
                        continue;
                    }
                    if !e.fresh {
                        stale_nodes.insert(e.device.clone());
                    }
                    if target_mac.is_none() {
                        target_mac = Some(e.mac.clone());
                    }
                    if gw_device.is_none() {
                        gw_device = Some(e.device.clone());
                    }
                    arp_hits.push(ArpHitView {
                        device_name: e.device.clone(),
                        vrf: e.vrf.clone(),
                        ip_address: e.ip.to_string(),
                        mac_address: e.mac.clone(),
                        interface: e.interface.clone(),
                        source_kind: e.source_kind.clone(),
                        fresh: e.fresh,
                        age_minutes: e.age_minutes,
                    });
                    citations.insert(Citation {
                        device_name: e.device.clone(),
                        kind: e.source_kind.clone(),
                        observation_id: e.observation_id.clone(),
                        collected_at: e.observed_at.clone(),
                        age_minutes: e.age_minutes,
                    });
                }
            }
        } else if let Some(mac) = target_mac.as_deref() {
            if let Some(idxs) = self.arp_by_mac.get(mac) {
                for &idx in idxs {
                    let e = &self.arp_ndp[idx];
                    if let Some(v) = vrf_filter {
                        if e.vrf != v {
                            continue;
                        }
                    }
                    if !req.include_stale && !e.fresh {
                        continue;
                    }
                    if !e.fresh {
                        stale_nodes.insert(e.device.clone());
                    }
                    if target_ip.is_none() {
                        target_ip = Some(e.ip);
                    }
                    if gw_device.is_none() {
                        gw_device = Some(e.device.clone());
                    }
                    arp_hits.push(ArpHitView {
                        device_name: e.device.clone(),
                        vrf: e.vrf.clone(),
                        ip_address: e.ip.to_string(),
                        mac_address: e.mac.clone(),
                        interface: e.interface.clone(),
                        source_kind: e.source_kind.clone(),
                        fresh: e.fresh,
                        age_minutes: e.age_minutes,
                    });
                    citations.insert(Citation {
                        device_name: e.device.clone(),
                        kind: e.source_kind.clone(),
                        observation_id: e.observation_id.clone(),
                        collected_at: e.observed_at.clone(),
                        age_minutes: e.age_minutes,
                    });
                }
            }
        }

        // Index ports facing unresolved peers so we can flag inferred behind-unmanaged-switch sightings.
        let mut unresolved_facing_ports: BTreeSet<(String, String)> = BTreeSet::new();
        for u in self.unresolved_peers.values() {
            for p in &u.seen_from {
                if let Some(intf) = &p.interface {
                    unresolved_facing_ports.insert((p.device.clone(), intf.clone()));
                }
            }
        }

        let mut sightings = Vec::new();
        if let Some(mac) = target_mac.as_deref() {
            if let Some(idxs) = self.mac_by_addr.get(mac) {
                for &idx in idxs {
                    let s = &self.mac_entries[idx];
                    if let Some(v) = vrf_filter {
                        if s.vrf != v {
                            continue;
                        }
                    }
                    if !req.include_stale && !s.fresh {
                        continue;
                    }
                    if !s.fresh {
                        stale_nodes.insert(s.device.clone());
                    }
                    let is_uplink = self.is_uplink_port(&s.device, &s.interface);
                    let behind_unres =
                        unresolved_facing_ports.contains(&(s.device.clone(), s.interface.clone()));
                    if behind_unres {
                        certainty = certainty.combine(Certainty::Inferred);
                        for u in self.unresolved_peers.values() {
                            if u.seen_from.iter().any(|p| {
                                p.device == s.device && p.interface.as_deref() == Some(&s.interface)
                            }) {
                                unresolved.insert(UnresolvedPeerRef {
                                    id: u.id.clone(),
                                    name: u.name.clone(),
                                    mgmt_ip: u.mgmt_ip.clone(),
                                });
                            }
                        }
                    }
                    sightings.push(EndpointSightingView {
                        device_name: s.device.clone(),
                        interface: s.interface.clone(),
                        vlan: s.vlan_id,
                        mac_address: s.mac.clone(),
                        ip_address: target_ip.map(|ip| ip.to_string()),
                        is_uplink_port: is_uplink,
                        role: if is_uplink {
                            "uplink".to_string()
                        } else {
                            "edge_port".to_string()
                        },
                        behind_unresolved_peer: behind_unres,
                        fresh: s.fresh,
                        age_minutes: s.age_minutes,
                    });
                    citations.insert(Citation {
                        device_name: s.device.clone(),
                        kind: "mac_entry".to_string(),
                        observation_id: s.observation_id.clone(),
                        collected_at: s.observed_at.clone(),
                        age_minutes: s.age_minutes,
                    });
                }
            }
        }

        // Edge ports first, then fresh before stale, then deterministic device/port order.
        sightings.sort_by(|a, b| {
            a.is_uplink_port
                .cmp(&b.is_uplink_port)
                .then_with(|| a.behind_unresolved_peer.cmp(&b.behind_unresolved_peer))
                .then_with(|| b.fresh.cmp(&a.fresh))
                .then_with(|| a.device_name.cmp(&b.device_name))
                .then_with(|| a.interface.cmp(&b.interface))
        });

        let edge_ports: Vec<EndpointSightingView> = sightings
            .iter()
            .filter(|s| !s.is_uplink_port)
            .cloned()
            .collect();

        // Build L2 trace path from gateway (if known) to the best edge port.
        let mut l2_trace = Vec::new();
        if let Some(edge) = edge_ports.first() {
            if let Some(gw) = &gw_device {
                if gw != &edge.device_name {
                    let path = self.shortest_path(&super::traversal::PathRequest {
                        src: gw.clone(),
                        dst: edge.device_name.clone(),
                        max_hops: 8,
                        include_stale: req.include_stale,
                    });
                    if path.result.found {
                        l2_trace.push(gw.clone());
                        for hop in path.result.hops {
                            l2_trace.push(hop.to);
                        }
                    } else {
                        l2_trace.push(gw.clone());
                        l2_trace.push(edge.device_name.clone());
                        certainty = certainty.combine(Certainty::Inferred);
                    }
                } else {
                    l2_trace.push(edge.device_name.clone());
                }
            } else {
                l2_trace.push(edge.device_name.clone());
            }
        }

        if target_mac.is_none() {
            missing.insert(MissingResource {
                device: "*".to_string(),
                resource: "arp".to_string(),
                detail: Some("no ARP/NDP entry resolved for target IP".to_string()),
            });
            certainty = Certainty::Unknown;
        } else if sightings.is_empty() {
            missing.insert(MissingResource {
                device: "*".to_string(),
                resource: "mac_entry".to_string(),
                detail: Some("no MAC table sighting found for resolved MAC".to_string()),
            });
            certainty = Certainty::Unknown;
        } else if edge_ports.is_empty() {
            certainty = certainty.combine(Certainty::Inferred);
        }

        let found = !edge_ports.is_empty() || !sightings.is_empty() || !arp_hits.is_empty();

        AnalysisEnvelope::build(
            certainty,
            stale_nodes,
            missing,
            unresolved,
            citations,
            LocateEndpointResult {
                resolved_ip: target_ip.map(|ip| ip.to_string()),
                resolved_mac: target_mac,
                found,
                edge_ports,
                sightings,
                arp_hits,
                l2_trace,
            },
        )
    }
}
