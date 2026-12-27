//! Extract SNMP configuration hints from device running-config text.
//!
//! Used to pre-fill the one-time SNMP registration prompt when a config is read or dropped.
//! Values are returned only as user-editable suggestions and are never persisted automatically.

use regex::Regex;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigSnmpHint {
    pub detected: bool,
    pub version: Option<String>,
    pub community: Option<String>,
    pub v3_username: Option<String>,
    pub v3_security_level: Option<String>,
    pub v3_auth_protocol: Option<String>,
    pub v3_priv_protocol: Option<String>,
    pub summary: String,
}

/// Detect whether `text` looks like a network device configuration.
pub fn looks_like_device_config(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let markers = [
        "interface ",
        "hostname ",
        "snmp-server ",
        "snmp host ",
        "snmp community ",
        "ip route ",
        "vlan ",
        "version ",
        "set system ",
        "ip lan",
    ];
    let hits = markers.iter().filter(|m| lower.contains(*m)).count();
    hits >= 2 || lower.contains("snmp-server community") || lower.contains("snmp community read")
}

/// Parse SNMP settings from Cisco IOS/NX-OS, Arista, Yamaha, Furukawa Fitelnet, or Juniper configs.
pub fn extract_snmp_hints_from_config(text: &str) -> ConfigSnmpHint {
    let mut hint = ConfigSnmpHint::default();

    // 1. Cisco / Arista / Fitelnet: `snmp-server community <comm> [RO|RW]`
    if let Ok(re) = Regex::new(r"(?im)^\s*snmp-server\s+community\s+([^\s]+)(?:\s+(RO|RW|ro|rw))?")
    {
        if let Some(cap) = re.captures(text) {
            hint.detected = true;
            hint.version = Some("v2c".into());
            hint.community = Some(cap[1].trim_matches('"').to_string());
        }
    }

    // 2. Yamaha: `snmp community read-only <comm>` / `snmp community read-write <comm>`
    if hint.community.is_none() {
        if let Ok(re) =
            Regex::new(r"(?im)^\s*snmp\s+community\s+(?:read-only|read-write)\s+([^\s]+)")
        {
            if let Some(cap) = re.captures(text) {
                hint.detected = true;
                hint.version = Some("v2c".into());
                hint.community = Some(cap[1].trim_matches('"').to_string());
            }
        }
    }

    // 3. Juniper Junos: `set snmp community <comm>`
    if hint.community.is_none() {
        if let Ok(re) = Regex::new(r"(?im)^\s*set\s+snmp\s+community\s+([^\s]+)") {
            if let Some(cap) = re.captures(text) {
                hint.detected = true;
                hint.version = Some("v2c".into());
                hint.community = Some(cap[1].trim_matches('"').to_string());
            }
        }
    }

    // 4. Cisco / Arista SNMPv3: `snmp-server user <user> <group> v3 [auth md5|sha|sha256 ...] [priv des|aes 128 ...]`
    if let Ok(re) = Regex::new(r"(?im)^\s*snmp-server\s+user\s+([^\s]+)\s+[^\s]+\s+v3(?:\s+(.*))?$")
    {
        if let Some(cap) = re.captures(text) {
            hint.detected = true;
            hint.version = Some("v3".into());
            hint.v3_username = Some(cap[1].to_string());
            let rest = cap
                .get(2)
                .map(|m| m.as_str().to_ascii_lowercase())
                .unwrap_or_default();
            if rest.contains("priv ") {
                hint.v3_security_level = Some("authPriv".into());
            } else if rest.contains("auth ") {
                hint.v3_security_level = Some("authNoPriv".into());
            } else {
                hint.v3_security_level = Some("noAuthNoPriv".into());
            }
            if rest.contains("sha256") || rest.contains("sha-256") {
                hint.v3_auth_protocol = Some("SHA256".into());
            } else if rest.contains("sha") {
                hint.v3_auth_protocol = Some("SHA1".into());
            } else if rest.contains("md5") {
                hint.v3_auth_protocol = Some("MD5".into());
            }
            if rest.contains("aes") {
                hint.v3_priv_protocol = Some("AES128".into());
            } else if rest.contains("des") {
                hint.v3_priv_protocol = Some("DES".into());
            }
        }
    }

    if hint.detected {
        let mut parts = Vec::new();
        if let Some(v) = &hint.version {
            parts.push(format!("version={v}"));
        }
        if hint.community.is_some() {
            parts.push("community=検出済み".into());
        }
        if let Some(u) = &hint.v3_username {
            parts.push(format!("v3_user={u}"));
        }
        hint.summary = format!(
            "Config から SNMP 設定候補を検出しました（{}）",
            parts.join(", ")
        );
    }
    hint
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_cisco_v2c_and_v3_hints() {
        let cfg = r#"
hostname edge-sw1
interface GigabitEthernet0/1
snmp-server community MyReadOnly RO
"#;
        assert!(looks_like_device_config(cfg));
        let h = extract_snmp_hints_from_config(cfg);
        assert!(h.detected);
        assert_eq!(h.version.as_deref(), Some("v2c"));
        assert_eq!(h.community.as_deref(), Some("MyReadOnly"));

        let v3_cfg = "hostname core-rtr\nsnmp-server user opsuser ROGRP v3 auth sha256 xxx priv aes 128 yyy\n";
        let h3 = extract_snmp_hints_from_config(v3_cfg);
        assert!(h3.detected);
        assert_eq!(h3.version.as_deref(), Some("v3"));
        assert_eq!(h3.v3_username.as_deref(), Some("opsuser"));
        assert_eq!(h3.v3_security_level.as_deref(), Some("authPriv"));
        assert_eq!(h3.v3_auth_protocol.as_deref(), Some("SHA256"));
        assert_eq!(h3.v3_priv_protocol.as_deref(), Some("AES128"));
    }

    #[test]
    fn extracts_yamaha_and_junos_community() {
        let yamaha = "ip lan1 address 192.168.100.1/24\nsnmp community read-only yamahaRO\n";
        let hy = extract_snmp_hints_from_config(yamaha);
        assert_eq!(hy.community.as_deref(), Some("yamahaRO"));

        let junos = "set system host-name qfx1\nset snmp community junosRO\n";
        let hj = extract_snmp_hints_from_config(junos);
        assert_eq!(hj.community.as_deref(), Some("junosRO"));
    }
}
