//! UC3: Route-disappearance what-if impact analysis across devices and VRFs.
//!
//! Removes matching RIB entries and re-evaluates LPM on the affected devices and
//! upstream devices referencing their next-hop, distinguishing `blackholed_scopes`
//! from `fallback_scopes` (ECMP / alternate route / default route) and detecting loops.

use super::builder::NetworkGraph;
use super::model::*;
use super::prefix::IpPrefix;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::net::IpAddr;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteImpactRequest {
    pub prefix: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vrf: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_hop: Option<String>,
    #[serde(default)]
    pub include_stale: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteScopeOutcome {
    pub device: String,
    pub vrf: String,
    pub removed_prefix: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed_next_hop: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed_out_interface: Option<String>,
    pub status: String, // "blackhole" | "fallback" | "loop_risk"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback_prefix: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback_next_hop: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback_out_interface: Option<String>,
    pub is_upstream_cascade: bool,
    pub affected_endpoints: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteImpactResult {
    pub prefix: String,
    pub removed_count: usize,
    pub blackholed_scopes: Vec<RouteScopeOutcome>,
    pub fallback_scopes: Vec<RouteScopeOutcome>,
    pub loop_risk_scopes: Vec<RouteScopeOutcome>,
}

impl NetworkGraph {
    pub fn analyze_route_impact(
        &self,
        req: &RouteImpactRequest,
    ) -> AnalysisEnvelope<RouteImpactResult> {
        let mut stale_nodes = BTreeSet::new();
        let mut missing = BTreeSet::new();
        let unresolved = BTreeSet::new();
        let mut citations = BTreeSet::new();

        let Some(target_prefix) = IpPrefix::parse_loose(&req.prefix) else {
            missing.insert(MissingResource {
                device: req.device.clone().unwrap_or_else(|| "*".to_string()),
                resource: "route_prefix".to_string(),
                detail: Some(format!("invalid CIDR prefix: {}", req.prefix)),
            });
            return AnalysisEnvelope::build(
                Certainty::Unknown,
                stale_nodes,
                missing,
                unresolved,
                citations,
                RouteImpactResult {
                    prefix: req.prefix.clone(),
                    removed_count: 0,
                    blackholed_scopes: Vec::new(),
                    fallback_scopes: Vec::new(),
                    loop_risk_scopes: Vec::new(),
                },
            );
        };

        let device_filter = req
            .device
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let vrf_filter = req.vrf.as_deref().map(str::trim).filter(|s| !s.is_empty());
        let nh_filter: Option<IpAddr> = req
            .next_hop
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .and_then(|s| s.parse().ok());

        // Step 1: Identify matching routes to virtually remove.
        let mut removed_indices = BTreeSet::new();
        let mut removed_devices = BTreeSet::new();
        for (idx, r) in self.routes.iter().enumerate() {
            if !r.active || (!req.include_stale && !r.fresh) {
                continue;
            }
            let prefix_matches = if target_prefix.is_default() {
                r.prefix.is_default() && r.prefix.is_v4() == target_prefix.is_v4()
            } else {
                target_prefix.covers(&r.prefix)
            };
            if !prefix_matches {
                continue;
            }
            if let Some(df) = device_filter {
                if !r.device.eq_ignore_ascii_case(df) {
                    continue;
                }
            }
            if let Some(vf) = vrf_filter {
                if r.vrf != vf {
                    continue;
                }
            }
            if let Some(nh) = nh_filter {
                if r.next_hop_ip != Some(nh) {
                    continue;
                }
            }
            removed_indices.insert(idx);
            removed_devices.insert(r.device.clone());
        }

        if self.routes.is_empty() {
            missing.insert(MissingResource {
                device: device_filter.unwrap_or("*").to_string(),
                resource: "route".to_string(),
                detail: Some("no routes present in graph".to_string()),
            });
            return AnalysisEnvelope::build(
                Certainty::Unknown,
                stale_nodes,
                missing,
                unresolved,
                citations,
                RouteImpactResult {
                    prefix: target_prefix.to_string(),
                    removed_count: 0,
                    blackholed_scopes: Vec::new(),
                    fallback_scopes: Vec::new(),
                    loop_risk_scopes: Vec::new(),
                },
            );
        }

        let probe_ip = target_prefix.representative_ip();
        let mut blackholed_scopes = Vec::new();
        let mut fallback_scopes = Vec::new();
        let mut loop_risk_scopes = Vec::new();

        // Step 2: Re-evaluate LPM on directly affected (device, vrf) entries.
        let mut evaluated_scopes = BTreeSet::new();
        for &idx in &removed_indices {
            let r = &self.routes[idx];
            if !evaluated_scopes.insert((r.device.clone(), r.vrf.clone())) {
                continue;
            }
            let outcome = self.evaluate_lpm_after_removal(
                &r.device,
                &r.vrf,
                probe_ip,
                &r.prefix,
                r.next_hop_ip,
                r.out_interface.as_deref(),
                &removed_indices,
                false,
                req.include_stale,
            );
            if let Some(dev) = self.devices.get(&r.device) {
                if !dev.fresh {
                    stale_nodes.insert(dev.name.clone());
                }
                citations.insert(self.citation_for_device(dev));
            }
            match outcome.status.as_str() {
                "blackhole" => blackholed_scopes.push(outcome),
                "loop_risk" => loop_risk_scopes.push(outcome),
                _ => fallback_scopes.push(outcome),
            }
        }

        // Step 3: Check upstream devices whose LPM next-hop points to a removed device that became blackholed.
        let blackholed_devs: BTreeSet<String> =
            blackholed_scopes.iter().map(|s| s.device.clone()).collect();
        if !blackholed_devs.is_empty() {
            for (dev, vrf) in self.routes_by_device_vrf.keys() {
                if evaluated_scopes.contains(&(dev.clone(), vrf.clone())) {
                    continue;
                }
                let current =
                    self.lpm_routes(dev, vrf, probe_ip, &BTreeSet::new(), req.include_stale);
                for (_, cr) in current {
                    if let Some(nh) = cr.next_hop_ip {
                        if let Some(nh_dev) = self.device_for_ip(nh) {
                            if blackholed_devs.contains(nh_dev) {
                                let outcome = RouteScopeOutcome {
                                    device: dev.clone(),
                                    vrf: vrf.clone(),
                                    removed_prefix: cr.prefix.to_string(),
                                    removed_next_hop: Some(nh.to_string()),
                                    removed_out_interface: cr.out_interface.clone(),
                                    status: "blackhole".to_string(),
                                    fallback_prefix: None,
                                    fallback_next_hop: None,
                                    fallback_out_interface: None,
                                    is_upstream_cascade: true,
                                    affected_endpoints: self.endpoints_in_prefix(&cr.prefix),
                                };
                                blackholed_scopes.push(outcome);
                                if let Some(d) = self.devices.get(dev) {
                                    if !d.fresh {
                                        stale_nodes.insert(d.name.clone());
                                    }
                                    citations.insert(self.citation_for_device(d));
                                }
                                break;
                            }
                        }
                    }
                }
            }
        }

        let certainty = if removed_indices.is_empty() {
            Certainty::Inferred
        } else {
            Certainty::Confirmed
        };

        AnalysisEnvelope::build(
            certainty,
            stale_nodes,
            missing,
            unresolved,
            citations,
            RouteImpactResult {
                prefix: target_prefix.to_string(),
                removed_count: removed_indices.len(),
                blackholed_scopes,
                fallback_scopes,
                loop_risk_scopes,
            },
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn evaluate_lpm_after_removal(
        &self,
        device: &str,
        vrf: &str,
        probe_ip: IpAddr,
        removed_prefix: &IpPrefix,
        removed_nh: Option<IpAddr>,
        removed_out_if: Option<&str>,
        excluded: &BTreeSet<usize>,
        is_upstream: bool,
        include_stale: bool,
    ) -> RouteScopeOutcome {
        let fallbacks = self.lpm_routes(device, vrf, probe_ip, excluded, include_stale);
        let endpoints = self.endpoints_in_prefix(removed_prefix);
        let Some((_, fb)) = fallbacks.first() else {
            return RouteScopeOutcome {
                device: device.to_string(),
                vrf: vrf.to_string(),
                removed_prefix: removed_prefix.to_string(),
                removed_next_hop: removed_nh.map(|ip| ip.to_string()),
                removed_out_interface: removed_out_if.map(str::to_string),
                status: "blackhole".to_string(),
                fallback_prefix: None,
                fallback_next_hop: None,
                fallback_out_interface: None,
                is_upstream_cascade: is_upstream,
                affected_endpoints: endpoints,
            };
        };

        if fb.is_blackhole {
            return RouteScopeOutcome {
                device: device.to_string(),
                vrf: vrf.to_string(),
                removed_prefix: removed_prefix.to_string(),
                removed_next_hop: removed_nh.map(|ip| ip.to_string()),
                removed_out_interface: removed_out_if.map(str::to_string),
                status: "blackhole".to_string(),
                fallback_prefix: Some(fb.prefix.to_string()),
                fallback_next_hop: None,
                fallback_out_interface: fb.out_interface.clone(),
                is_upstream_cascade: is_upstream,
                affected_endpoints: endpoints,
            };
        }

        // Detect simple 2-hop forwarding loop on fallback next-hop.
        let mut is_loop = false;
        if let Some(nh_ip) = fb.next_hop_ip {
            if let Some(nh_dev) = self.device_for_ip(nh_ip) {
                let peer_lpm = self.lpm_routes(nh_dev, vrf, probe_ip, excluded, include_stale);
                if let Some((_, pr)) = peer_lpm.first() {
                    if let Some(pnh) = pr.next_hop_ip {
                        if self.device_for_ip(pnh) == Some(device) {
                            is_loop = true;
                        }
                    }
                }
            }
        }

        RouteScopeOutcome {
            device: device.to_string(),
            vrf: vrf.to_string(),
            removed_prefix: removed_prefix.to_string(),
            removed_next_hop: removed_nh.map(|ip| ip.to_string()),
            removed_out_interface: removed_out_if.map(str::to_string),
            status: if is_loop {
                "loop_risk".to_string()
            } else {
                "fallback".to_string()
            },
            fallback_prefix: Some(fb.prefix.to_string()),
            fallback_next_hop: fb.next_hop_ip.map(|ip| ip.to_string()),
            fallback_out_interface: fb.out_interface.clone(),
            is_upstream_cascade: is_upstream,
            affected_endpoints: endpoints,
        }
    }

    fn endpoints_in_prefix(&self, prefix: &IpPrefix) -> Vec<String> {
        let mut out = BTreeSet::new();
        for e in &self.arp_ndp {
            if prefix.contains_ip(e.ip) {
                out.insert(e.ip.to_string());
            }
        }
        out.into_iter().collect()
    }
}
