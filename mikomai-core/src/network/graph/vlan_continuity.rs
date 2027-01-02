//! UC5: L2 VLAN continuity, trunk mismatch, and isolated VLAN island detection.

use super::builder::NetworkGraph;
use super::model::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VlanContinuityRequest {
    pub vlan_id: u16,
    #[serde(default)]
    pub devices: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub src_device: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dst_device: Option<String>,
    #[serde(default)]
    pub include_stale: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VlanBreakReason {
    TrunkVlanNotAllowed,
    VlanNotDefinedOnSwitch,
    PortDown,
    NativeVlanMismatch,
    ModeMismatch,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VlanBreak {
    pub from_device: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_interface: Option<String>,
    pub to_device: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_interface: Option<String>,
    pub reason: VlanBreakReason,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VlanContinuityResult {
    pub vlan_id: u16,
    pub participating_devices: Vec<String>,
    pub is_continuous: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub src_dst_reachable: Option<bool>,
    pub islands: Vec<Vec<String>>,
    pub breaks: Vec<VlanBreak>,
    pub unknown_links: Vec<VlanBreak>,
}

impl NetworkGraph {
    pub fn analyze_vlan_continuity(
        &self,
        req: &VlanContinuityRequest,
    ) -> AnalysisEnvelope<VlanContinuityResult> {
        let vid = req.vlan_id;
        let mut stale_nodes = BTreeSet::new();
        let mut missing = BTreeSet::new();
        let unresolved = BTreeSet::new();
        let mut citations = BTreeSet::new();
        let mut certainty = Certainty::Confirmed;

        if !(1..=4094).contains(&vid) {
            missing.insert(MissingResource {
                device: "*".to_string(),
                resource: "vlan".to_string(),
                detail: Some(format!("VLAN ID {vid} out of valid range 1..=4094")),
            });
            return AnalysisEnvelope::build(
                Certainty::Unknown,
                stale_nodes,
                missing,
                unresolved,
                citations,
                VlanContinuityResult {
                    vlan_id: vid,
                    participating_devices: Vec::new(),
                    is_continuous: false,
                    src_dst_reachable: None,
                    islands: Vec::new(),
                    breaks: Vec::new(),
                    unknown_links: Vec::new(),
                },
            );
        }

        // Step 1: Gather all devices participating in this VLAN.
        let mut participants: BTreeSet<String> = BTreeSet::new();
        if !req.devices.is_empty() {
            for d in &req.devices {
                if let Some(dev) = self.get_device(d) {
                    participants.insert(dev.name.clone());
                } else {
                    missing.insert(MissingResource {
                        device: d.clone(),
                        resource: "device".to_string(),
                        detail: Some("device not found in graph".to_string()),
                    });
                }
            }
        } else {
            for (dev_name, v) in self.vlans.keys() {
                if *v == vid {
                    participants.insert(dev_name.clone());
                }
            }
            for iface in self.interfaces.values() {
                if iface.vlan_id == Some(vid) {
                    participants.insert(iface.device.clone());
                }
                if let Some(sp) = &iface.switchport {
                    if sp.access_vlan == Some(vid) || sp.native_vlan == Some(vid) {
                        participants.insert(iface.device.clone());
                    }
                }
            }
            for mac in &self.mac_entries {
                if mac.vlan_id == Some(vid) && (req.include_stale || mac.fresh) {
                    participants.insert(mac.device.clone());
                }
            }
        }
        if let Some(s) = req.src_device.as_deref().and_then(|n| self.get_device(n)) {
            participants.insert(s.name.clone());
        }
        if let Some(d) = req.dst_device.as_deref().and_then(|n| self.get_device(n)) {
            participants.insert(d.name.clone());
        }

        for name in &participants {
            if let Some(dev) = self.devices.get(name) {
                if !dev.fresh {
                    stale_nodes.insert(dev.name.clone());
                }
                citations.insert(self.citation_for_device(dev));
            }
        }

        // Step 2: Check every L2 link between participating devices (and check missing VLAN defs).
        let mut ok_adj: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut breaks = Vec::new();
        let mut unknown_links = Vec::new();
        let mut checked_links = BTreeSet::new();

        for edge in &self.edges {
            if !edge.kind.is_physical_or_l2() {
                continue;
            }
            if !req.include_stale && !edge.fresh {
                continue;
            }
            let (Some(fd), Some(td)) = (
                self.get_device(&edge.from.device),
                self.get_device(&edge.to.device),
            ) else {
                continue;
            };
            if fd.name == td.name {
                continue;
            }
            if !participants.contains(&fd.name) && !participants.contains(&td.name) {
                continue;
            }
            // Only evaluate links where both endpoints are participants, OR where one side
            // explicitly carries VLAN traffic toward a transit switch missing the VLAN DB entry.
            let both_participate =
                participants.contains(&fd.name) && participants.contains(&td.name);
            let canonical_pair = if fd.name <= td.name {
                (
                    fd.name.clone(),
                    edge.from.interface.clone(),
                    td.name.clone(),
                    edge.to.interface.clone(),
                )
            } else {
                (
                    td.name.clone(),
                    edge.to.interface.clone(),
                    fd.name.clone(),
                    edge.from.interface.clone(),
                )
            };
            if !checked_links.insert(canonical_pair) {
                continue;
            }

            let from_if = edge
                .from
                .interface
                .as_ref()
                .and_then(|i| self.interfaces.get(&(fd.name.clone(), i.clone())));
            let to_if = edge
                .to
                .interface
                .as_ref()
                .and_then(|i| self.interfaces.get(&(td.name.clone(), i.clone())));

            // Port down check.
            let from_down = from_if.is_some_and(|i| i.status == LinkStatus::Down);
            let to_down = to_if.is_some_and(|i| i.status == LinkStatus::Down);
            if from_down || to_down {
                if both_participate {
                    breaks.push(VlanBreak {
                        from_device: fd.name.clone(),
                        from_interface: edge.from.interface.clone(),
                        to_device: td.name.clone(),
                        to_interface: edge.to.interface.clone(),
                        reason: VlanBreakReason::PortDown,
                        detail: "one or both link interfaces are down".to_string(),
                    });
                }
                continue;
            }

            let from_sp = from_if.and_then(|i| i.switchport.as_ref());
            let to_sp = to_if.and_then(|i| i.switchport.as_ref());

            let (Some(fsp), Some(tsp)) = (from_sp, to_sp) else {
                if both_participate {
                    let missing_dev = if from_sp.is_none() {
                        &fd.name
                    } else {
                        &td.name
                    };
                    missing.insert(MissingResource {
                        device: missing_dev.clone(),
                        resource: "switchport_vlan".to_string(),
                        detail: Some(format!("switchport config missing for VLAN {vid} check")),
                    });
                    unknown_links.push(VlanBreak {
                        from_device: fd.name.clone(),
                        from_interface: edge.from.interface.clone(),
                        to_device: td.name.clone(),
                        to_interface: edge.to.interface.clone(),
                        reason: VlanBreakReason::Unknown,
                        detail: "switchport VLAN config not yet collected".to_string(),
                    });
                    certainty = Certainty::Unknown;
                }
                continue;
            };

            // Mode mismatch check.
            if matches!(
                (fsp.mode, tsp.mode),
                (SwitchportMode::Access, SwitchportMode::Trunk)
                    | (SwitchportMode::Trunk, SwitchportMode::Access)
            ) {
                if both_participate {
                    breaks.push(VlanBreak {
                        from_device: fd.name.clone(),
                        from_interface: edge.from.interface.clone(),
                        to_device: td.name.clone(),
                        to_interface: edge.to.interface.clone(),
                        reason: VlanBreakReason::ModeMismatch,
                        detail: format!("port mode mismatch: {:?} vs {:?}", fsp.mode, tsp.mode),
                    });
                }
                continue;
            }

            // Native VLAN mismatch on trunk links.
            if fsp.mode == SwitchportMode::Trunk && tsp.mode == SwitchportMode::Trunk {
                if let (Some(fnv), Some(tnv)) = (fsp.native_vlan, tsp.native_vlan) {
                    if fnv != tnv && both_participate {
                        breaks.push(VlanBreak {
                            from_device: fd.name.clone(),
                            from_interface: edge.from.interface.clone(),
                            to_device: td.name.clone(),
                            to_interface: edge.to.interface.clone(),
                            reason: VlanBreakReason::NativeVlanMismatch,
                            detail: format!("native VLAN mismatch: {fnv} vs {tnv}"),
                        });
                        continue;
                    }
                }
            }

            let from_allows = fsp.allows_vlan(vid);
            let to_allows = tsp.allows_vlan(vid);
            match (from_allows, to_allows) {
                (Some(true), Some(true)) => {
                    // Check if VLAN is defined on switches that have a VLAN table populated.
                    let fd_has_vlans = self.vlans.keys().any(|(d, _)| d == &fd.name);
                    let td_has_vlans = self.vlans.keys().any(|(d, _)| d == &td.name);
                    let fd_def = !fd_has_vlans || self.vlans.contains_key(&(fd.name.clone(), vid));
                    let td_def = !td_has_vlans || self.vlans.contains_key(&(td.name.clone(), vid));
                    if !fd_def || !td_def {
                        let missing_sw = if !fd_def { &fd.name } else { &td.name };
                        breaks.push(VlanBreak {
                            from_device: fd.name.clone(),
                            from_interface: edge.from.interface.clone(),
                            to_device: td.name.clone(),
                            to_interface: edge.to.interface.clone(),
                            reason: VlanBreakReason::VlanNotDefinedOnSwitch,
                            detail: format!("VLAN {vid} is not defined on {missing_sw}"),
                        });
                    } else {
                        ok_adj
                            .entry(fd.name.clone())
                            .or_default()
                            .insert(td.name.clone());
                        ok_adj
                            .entry(td.name.clone())
                            .or_default()
                            .insert(fd.name.clone());
                    }
                }
                (Some(false), _) | (_, Some(false)) => {
                    if both_participate {
                        let blocked_dev = if from_allows == Some(false) {
                            &fd.name
                        } else {
                            &td.name
                        };
                        breaks.push(VlanBreak {
                            from_device: fd.name.clone(),
                            from_interface: edge.from.interface.clone(),
                            to_device: td.name.clone(),
                            to_interface: edge.to.interface.clone(),
                            reason: VlanBreakReason::TrunkVlanNotAllowed,
                            detail: format!("VLAN {vid} not allowed on {blocked_dev}"),
                        });
                    }
                }
                _ => {
                    if both_participate {
                        unknown_links.push(VlanBreak {
                            from_device: fd.name.clone(),
                            from_interface: edge.from.interface.clone(),
                            to_device: td.name.clone(),
                            to_interface: edge.to.interface.clone(),
                            reason: VlanBreakReason::Unknown,
                            detail: "VLAN allow-list incomplete on link".to_string(),
                        });
                        certainty = Certainty::Unknown;
                    }
                }
            }
        }

        // Step 3: Build VLAN islands (connected components across verified OK links).
        let mut islands: Vec<Vec<String>> = Vec::new();
        let mut seen = BTreeSet::new();
        for start in &participants {
            if !seen.insert(start.clone()) {
                continue;
            }
            let mut comp = Vec::new();
            let mut q = VecDeque::new();
            q.push_back(start.clone());
            while let Some(curr) = q.pop_front() {
                comp.push(curr.clone());
                if let Some(nbs) = ok_adj.get(&curr) {
                    for nb in nbs {
                        if participants.contains(nb) && seen.insert(nb.clone()) {
                            q.push_back(nb.clone());
                        }
                    }
                }
            }
            comp.sort();
            islands.push(comp);
        }
        islands.sort_by_key(|c| std::cmp::Reverse(c.len()));

        let src_dst_reachable = match (
            req.src_device.as_deref().and_then(|n| self.get_device(n)),
            req.dst_device.as_deref().and_then(|n| self.get_device(n)),
        ) {
            (Some(s), Some(d)) => Some(
                islands
                    .iter()
                    .any(|isle| isle.contains(&s.name) && isle.contains(&d.name)),
            ),
            _ => None,
        };

        let is_continuous = !participants.is_empty()
            && islands.len() <= 1
            && breaks.is_empty()
            && unknown_links.is_empty();

        if participants.is_empty() {
            certainty = Certainty::Unknown;
        }

        AnalysisEnvelope::build(
            certainty,
            stale_nodes,
            missing,
            unresolved,
            citations,
            VlanContinuityResult {
                vlan_id: vid,
                participating_devices: participants.into_iter().collect(),
                is_continuous,
                src_dst_reachable,
                islands,
                breaks,
                unknown_links,
            },
        )
    }
}
