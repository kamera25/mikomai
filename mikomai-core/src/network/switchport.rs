//! Deterministic parsers for switchport VLAN membership across Cisco / Yamaha / Fitelnet outputs.

use crate::network::graph::{SwitchportConfig, SwitchportMode, VlanSet};
use std::collections::BTreeMap;

/// Parse Cisco IOS/NX-OS `show interfaces switchport` output into per-interface `SwitchportConfig`.
pub fn parse_cisco_switchport(raw: &str) -> BTreeMap<String, SwitchportConfig> {
    let mut out = BTreeMap::new();
    let mut current_name: Option<String> = None;
    let mut current = default_sp();

    let flush = |name_opt: &mut Option<String>,
                 cfg: &mut SwitchportConfig,
                 map: &mut BTreeMap<String, SwitchportConfig>| {
        if let Some(name) = name_opt.take() {
            map.insert(name, cfg.clone());
        }
        *cfg = default_sp();
    };

    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Name:") {
            flush(&mut current_name, &mut current, &mut out);
            let name = rest.trim();
            if !name.is_empty() {
                current_name = Some(name.to_string());
            }
            continue;
        }
        if current_name.is_none() {
            continue;
        }
        if let Some(rest) = trimmed
            .strip_prefix("Operational Mode:")
            .or_else(|| trimmed.strip_prefix("Administrative Mode:"))
        {
            let lower = rest.trim().to_ascii_lowercase();
            if lower.contains("trunk") {
                current.mode = SwitchportMode::Trunk;
            } else if lower.contains("access") {
                if current.mode == SwitchportMode::Unknown {
                    current.mode = SwitchportMode::Access;
                }
            } else if lower.contains("routed")
                || lower.contains("down") && current.mode == SwitchportMode::Unknown
            {
                // Keep unknown on down unless explicitly configured.
            }
        } else if let Some(rest) = trimmed.strip_prefix("Access Mode VLAN:") {
            if let Some(vid) = parse_first_vlan(rest) {
                current.access_vlan = Some(vid);
            }
        } else if let Some(rest) = trimmed.strip_prefix("Trunking Native Mode VLAN:") {
            if let Some(vid) = parse_first_vlan(rest) {
                current.native_vlan = Some(vid);
            }
        } else if let Some(rest) = trimmed.strip_prefix("Trunking VLANs Enabled:") {
            let spec = rest.trim();
            if !spec.is_empty() {
                current.trunk_allowed_vlans = Some(VlanSet::parse_spec(spec));
            }
        }
    }
    flush(&mut current_name, &mut current, &mut out);
    out
}

/// Parse Cisco IOS `show interfaces trunk` output.
pub fn parse_cisco_trunk(raw: &str) -> BTreeMap<String, SwitchportConfig> {
    let mut out: BTreeMap<String, SwitchportConfig> = BTreeMap::new();
    let mut section = "";

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("port") && lower.contains("native vlan") {
            section = "native";
            continue;
        }
        if lower.starts_with("port") && lower.contains("vlans allowed on trunk") {
            section = "allowed";
            continue;
        }
        if lower.starts_with("port") && lower.contains("vlans allowed and active") {
            section = "active";
            continue;
        }
        if lower.starts_with("port") {
            section = "";
            continue;
        }

        let cols: Vec<&str> = trimmed.split_whitespace().collect();
        if cols.len() < 2 {
            continue;
        }
        let port = cols[0].to_string();
        match section {
            "native" if cols.len() >= 5 => {
                let entry = out.entry(port).or_insert_with(default_sp);
                entry.mode = SwitchportMode::Trunk;
                if let Ok(vid) = cols[4].parse::<u16>() {
                    if (1..=4094).contains(&vid) {
                        entry.native_vlan = Some(vid);
                    }
                }
            }
            "allowed" => {
                let entry = out.entry(port).or_insert_with(default_sp);
                entry.mode = SwitchportMode::Trunk;
                entry.trunk_allowed_vlans = Some(VlanSet::parse_spec(cols[1]));
            }
            _ => {}
        }
    }
    out
}

/// Parse interface-block CLI configuration (Cisco / Fitelnet style `switchport ...` lines).
pub fn parse_switchport_config(raw: &str) -> BTreeMap<String, SwitchportConfig> {
    let mut out: BTreeMap<String, SwitchportConfig> = BTreeMap::new();
    let mut current_if: Option<String> = None;

    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("interface ") {
            let name = rest.trim();
            if !name.is_empty() {
                current_if = Some(name.to_string());
            }
            continue;
        }
        if trimmed == "!" || trimmed == "exit" {
            current_if = None;
            continue;
        }
        let Some(iface) = current_if.as_deref() else {
            continue;
        };
        let lower = trimmed.to_ascii_lowercase();
        if lower == "switchport mode access" {
            out.entry(iface.to_string()).or_insert_with(default_sp).mode = SwitchportMode::Access;
        } else if lower == "switchport mode trunk" {
            out.entry(iface.to_string()).or_insert_with(default_sp).mode = SwitchportMode::Trunk;
        } else if lower == "no switchport" {
            out.entry(iface.to_string()).or_insert_with(default_sp).mode = SwitchportMode::Routed;
        } else if let Some(rest) = lower.strip_prefix("switchport access vlan ") {
            if let Some(vid) = parse_first_vlan(rest) {
                let entry = out.entry(iface.to_string()).or_insert_with(default_sp);
                entry.mode = SwitchportMode::Access;
                entry.access_vlan = Some(vid);
            }
        } else if let Some(rest) = lower.strip_prefix("switchport trunk native vlan ") {
            if let Some(vid) = parse_first_vlan(rest) {
                let entry = out.entry(iface.to_string()).or_insert_with(default_sp);
                entry.mode = SwitchportMode::Trunk;
                entry.native_vlan = Some(vid);
            }
        } else if let Some(rest) = lower.strip_prefix("switchport trunk allowed vlan ") {
            let spec = rest.trim().strip_prefix("add ").unwrap_or(rest.trim());
            let entry = out.entry(iface.to_string()).or_insert_with(default_sp);
            entry.mode = SwitchportMode::Trunk;
            entry.trunk_allowed_vlans = Some(VlanSet::parse_spec(spec));
        }
    }
    out
}

fn default_sp() -> SwitchportConfig {
    SwitchportConfig {
        mode: SwitchportMode::Unknown,
        access_vlan: None,
        native_vlan: None,
        trunk_allowed_vlans: None,
    }
}

fn parse_first_vlan(raw: &str) -> Option<u16> {
    raw.split_whitespace()
        .next()
        .and_then(|tok| tok.parse::<u16>().ok())
        .filter(|v| (1..=4094).contains(v))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::graph::{
        DeviceNode, EdgeConfidence, EdgeKind, GraphEdge, InterfaceKind, InterfaceNode, LinkStatus,
        NetworkGraph, NetworkGraphSnapshot, PortRef, VlanBreakReason, VlanContinuityRequest,
        VlanDefinition,
    };

    #[test]
    fn cisco_switchport_parser_and_vlan_continuity_e2e() {
        let sw1_raw = "\
Name: Gi0/24
Switchport: Enabled
Administrative Mode: trunk
Operational Mode: trunk
Trunking Native Mode VLAN: 1 (default)
Trunking VLANs Enabled: 1,10,20
";
        let sw2_raw = "\
Name: Gi0/1
Switchport: Enabled
Administrative Mode: trunk
Operational Mode: trunk
Trunking Native Mode VLAN: 1 (default)
Trunking VLANs Enabled: 1,10
";
        let sw1_sp = parse_cisco_switchport(sw1_raw);
        let sw2_sp = parse_cisco_switchport(sw2_raw);

        let mut snap = NetworkGraphSnapshot::default();
        for name in ["SW1", "SW2"] {
            snap.devices.push(DeviceNode {
                id: name.into(),
                name: name.into(),
                vendor: Some("cisco_ios".into()),
                observation_id: None,
                observed_at: None,
                fresh: true,
                age_minutes: Some(0),
            });
            snap.vlans.push(VlanDefinition {
                device: name.into(),
                vlan_id: 20,
                name: Some("SERVERS".into()),
                status: LinkStatus::Up,
                observation_id: None,
                observed_at: None,
                fresh: true,
            });
        }
        snap.interfaces.push(InterfaceNode {
            device: "SW1".into(),
            name: "Gi0/24".into(),
            kind: InterfaceKind::Physical,
            status: LinkStatus::Up,
            vrf: "default".into(),
            ipv4_addrs: Vec::new(),
            ipv6_addrs: Vec::new(),
            vlan_id: None,
            switchport: sw1_sp.get("Gi0/24").cloned(),
            lag_parent: None,
            observation_id: None,
            observed_at: None,
            fresh: true,
        });
        snap.interfaces.push(InterfaceNode {
            device: "SW2".into(),
            name: "Gi0/1".into(),
            kind: InterfaceKind::Physical,
            status: LinkStatus::Up,
            vrf: "default".into(),
            ipv4_addrs: Vec::new(),
            ipv6_addrs: Vec::new(),
            vlan_id: None,
            switchport: sw2_sp.get("Gi0/1").cloned(),
            lag_parent: None,
            observation_id: None,
            observed_at: None,
            fresh: true,
        });
        snap.edges.push(GraphEdge {
            key: "lldp:SW1:Gi0/24:SW2:Gi0/1".into(),
            kind: EdgeKind::LldpLink,
            from: PortRef::with_interface("SW1", "Gi0/24"),
            to: PortRef::with_interface("SW2", "Gi0/1"),
            confidence: EdgeConfidence::ObservedLldp,
            subnet: None,
            observation_id: None,
            observed_at: None,
            fresh: true,
        });

        let g = NetworkGraph::from_snapshot(snap);
        let res = g.analyze_vlan_continuity(&VlanContinuityRequest {
            vlan_id: 20,
            devices: Vec::new(),
            src_device: Some("SW1".into()),
            dst_device: Some("SW2".into()),
            include_stale: false,
        });
        assert!(!res.result.is_continuous);
        assert_eq!(res.result.breaks.len(), 1);
        assert_eq!(
            res.result.breaks[0].reason,
            VlanBreakReason::TrunkVlanNotAllowed
        );
    }

    #[test]
    fn cisco_trunk_and_config_parsers_extract_vlans() {
        let trunk_raw = "\
Port        Mode             Encapsulation  Status        Native vlan
Gi0/1       on               802.1q         trunking      99

Port        Vlans allowed on trunk
Gi0/1       1,10-20,99
";
        let trunk = parse_cisco_trunk(trunk_raw);
        let cfg = trunk.get("Gi0/1").unwrap();
        assert_eq!(cfg.mode, SwitchportMode::Trunk);
        assert_eq!(cfg.native_vlan, Some(99));
        assert_eq!(cfg.allows_vlan(15), Some(true));
        assert_eq!(cfg.allows_vlan(30), Some(false));

        let cli_cfg = "\
interface GigabitEthernet0/1
 switchport mode access
 switchport access vlan 10
!
interface GigabitEthernet0/24
 switchport mode trunk
 switchport trunk native vlan 1
 switchport trunk allowed vlan 1,10,20
!
";
        let parsed = parse_switchport_config(cli_cfg);
        assert_eq!(parsed["GigabitEthernet0/1"].access_vlan, Some(10));
        assert_eq!(parsed["GigabitEthernet0/24"].allows_vlan(20), Some(true));
        assert_eq!(parsed["GigabitEthernet0/24"].allows_vlan(99), Some(false));
    }
}
