//! Declarative multi-vendor driver registry for Mikomai.
//!
//! Centralizes vendor detection, RAG brand inference, CLI read-only commands,
//! interface command rules, config safety checks, and SNMP hint extraction so
//! adding a new network vendor happens in one self-contained module.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VendorId {
    CiscoIos,
    JuniperJunos,
    Yamaha,
    FurukawaFitelnet,
    NecIx,
    AristaEos,
    Generic,
}

impl VendorId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CiscoIos => "cisco_ios",
            Self::JuniperJunos => "juniper_junos",
            Self::Yamaha => "yamaha",
            Self::FurukawaFitelnet => "furukawa_fitelnet",
            Self::NecIx => "nec_ix",
            Self::AristaEos => "arista_eos",
            Self::Generic => "generic",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::CiscoIos => "Cisco IOS / IOS-XE / NX-OS",
            Self::JuniperJunos => "Juniper Junos",
            Self::Yamaha => "Yamaha RTX / NVR",
            Self::FurukawaFitelnet => "Furukawa FITELnet",
            Self::NecIx => "NEC UNIVERGE IX",
            Self::AristaEos => "Arista EOS",
            Self::Generic => "Generic",
        }
    }
}

#[derive(Debug, Clone)]
pub struct VendorMetadata {
    pub id: VendorId,
    pub display_name: &'static str,
    pub query_keywords: &'static [&'static str],
    pub device_type_aliases: &'static [&'static str],
    pub path_markers: &'static [&'static str],
    pub default_netmiko_ssh: &'static str,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnmpHintFragment {
    pub version: Option<String>,
    pub community: Option<String>,
    pub v3_username: Option<String>,
    pub v3_security_level: Option<String>,
    pub v3_auth_protocol: Option<String>,
    pub v3_priv_protocol: Option<String>,
}

/// Self-contained contract implemented by every supported network OS vendor.
pub trait VendorDriver: Send + Sync {
    fn id(&self) -> VendorId {
        self.metadata().id
    }

    fn metadata(&self) -> &'static VendorMetadata;

    fn show_config_command(&self) -> &'static str {
        "show running-config"
    }

    fn arp_command(&self) -> &'static str {
        "show ip arp"
    }

    fn cpu_command(&self) -> &'static str {
        "show processes cpu"
    }

    /// Read-only command that prints the forwarding/MAC address table.
    fn mac_table_command(&self) -> &'static str {
        "show mac address-table"
    }

    fn interface_command(&self, _interface: Option<&str>) -> Result<String, String> {
        Ok("show interfaces".into())
    }

    /// Returns human-readable warnings for obviously destructive CLI lines.
    fn forbidden_config_patterns(&self) -> &'static [&'static str] {
        &[
            "erase ",
            "format ",
            "write erase",
            "reload",
            "delete flash:",
        ]
    }

    fn validate_config_lines(&self, lines: &[String]) -> Vec<String> {
        let mut issues = Vec::new();
        for line in lines {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let lower = trimmed.to_ascii_lowercase();
            for forbidden in self.forbidden_config_patterns() {
                if lower.starts_with(forbidden) || lower.contains(&format!(" {forbidden}")) {
                    issues.push(format!(
                        "{}: destructive command rejected: {trimmed}",
                        self.metadata().display_name
                    ));
                }
            }
        }
        issues
    }

    fn extract_snmp_hint(&self, _text: &str) -> Option<SnmpHintFragment> {
        None
    }
}

struct CiscoDriver;
static CISCO_META: VendorMetadata = VendorMetadata {
    id: VendorId::CiscoIos,
    display_name: "Cisco IOS / IOS-XE / NX-OS",
    query_keywords: &[
        "cisco", "catalyst", "ios-xe", "ios xe", "nx-os", "nxos", "ios",
    ],
    device_type_aliases: &[
        "cisco",
        "cisco_ios",
        "cisco_xe",
        "cisco_xr",
        "cisco_nxos",
        "ios",
        "ios_xe",
        "catalyst",
    ],
    path_markers: &["/cisco/", "cisco_ios", "cisco_xe", "cisco_nxos"],
    default_netmiko_ssh: "cisco_ios",
};
impl VendorDriver for CiscoDriver {
    fn metadata(&self) -> &'static VendorMetadata {
        &CISCO_META
    }
    fn extract_snmp_hint(&self, text: &str) -> Option<SnmpHintFragment> {
        extract_cisco_style_snmp(text)
    }
}

struct JuniperDriver;
static JUNIPER_META: VendorMetadata = VendorMetadata {
    id: VendorId::JuniperJunos,
    display_name: "Juniper Junos",
    query_keywords: &["juniper", "junos", "srx", "qfx"],
    device_type_aliases: &["juniper", "juniper_junos", "junos"],
    path_markers: &["/juniper/", "juniper_junos"],
    default_netmiko_ssh: "juniper_junos",
};
impl VendorDriver for JuniperDriver {
    fn metadata(&self) -> &'static VendorMetadata {
        &JUNIPER_META
    }
    fn show_config_command(&self) -> &'static str {
        "show configuration"
    }
    fn arp_command(&self) -> &'static str {
        "show arp"
    }
    fn cpu_command(&self) -> &'static str {
        "show system processes extensive | match CPU"
    }
    fn forbidden_config_patterns(&self) -> &'static [&'static str] {
        &[
            "request system reboot",
            "request system zeroize",
            "request system halt",
        ]
    }
    fn extract_snmp_hint(&self, text: &str) -> Option<SnmpHintFragment> {
        static RE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?im)^\s*set\s+snmp\s+community\s+([^\s]+)").expect("valid junos snmp re")
        });
        let cap = RE.captures(text)?;
        Some(SnmpHintFragment {
            version: Some("v2c".into()),
            community: Some(cap[1].trim_matches('"').to_owned()),
            ..Default::default()
        })
    }
}

struct YamahaDriver;
static YAMAHA_META: VendorMetadata = VendorMetadata {
    id: VendorId::Yamaha,
    display_name: "Yamaha RTX / NVR",
    query_keywords: &["yamaha", "rtx", "nvr", "vrx", "ヤマハ"],
    device_type_aliases: &["yamaha", "yamaha_rtx", "rtx"],
    path_markers: &["/yamaha/", "yamaha_rtx"],
    default_netmiko_ssh: "yamaha",
};
impl VendorDriver for YamahaDriver {
    fn metadata(&self) -> &'static VendorMetadata {
        &YAMAHA_META
    }
    fn show_config_command(&self) -> &'static str {
        "show config"
    }
    fn arp_command(&self) -> &'static str {
        "show arp"
    }
    fn cpu_command(&self) -> &'static str {
        "show status cpu"
    }
    fn mac_table_command(&self) -> &'static str {
        "show status switching-hub macaddress"
    }
    fn interface_command(&self, interface: Option<&str>) -> Result<String, String> {
        static LAN_RE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^lan[1-9][0-9]{0,2}$").expect("valid yamaha lan re"));
        let name = interface.unwrap_or("").trim().to_ascii_lowercase();
        if !LAN_RE.is_match(&name) {
            return Err("ヤマハルータの確認対象LAN名（例: LAN1）を1つ指定してください。".into());
        }
        Ok(format!("show status {name}"))
    }
    fn forbidden_config_patterns(&self) -> &'static [&'static str] {
        &["restart", "cold start", "clear config", "delete "]
    }
    fn extract_snmp_hint(&self, text: &str) -> Option<SnmpHintFragment> {
        static RE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?im)^\s*snmp\s+community\s+(?:read-only|read-write)\s+([^\s]+)")
                .expect("valid yamaha snmp re")
        });
        let cap = RE.captures(text)?;
        Some(SnmpHintFragment {
            version: Some("v2c".into()),
            community: Some(cap[1].trim_matches('"').to_owned()),
            ..Default::default()
        })
    }
}

struct FitelnetDriver;
static FITELNET_META: VendorMetadata = VendorMetadata {
    id: VendorId::FurukawaFitelnet,
    display_name: "Furukawa FITELnet",
    query_keywords: &[
        "f220", "f221", "fx201", "fx310", "fitelnet", "furukawa", "fitel",
    ],
    device_type_aliases: &[
        "furukawa_fitelnet",
        "fitelnet",
        "furukawa",
        "f220",
        "f221",
        "fx201",
        "fx310",
    ],
    path_markers: &["/fitelnet/", "furukawa_fitelnet", "fitelnet"],
    default_netmiko_ssh: "furukawa_fitelnet",
};
impl VendorDriver for FitelnetDriver {
    fn metadata(&self) -> &'static VendorMetadata {
        &FITELNET_META
    }
    fn cpu_command(&self) -> &'static str {
        "show cpu"
    }
    fn mac_table_command(&self) -> &'static str {
        "show mac-address-table"
    }
    fn extract_snmp_hint(&self, text: &str) -> Option<SnmpHintFragment> {
        extract_cisco_style_snmp(text)
    }
}

struct NecIxDriver;
static NEC_IX_META: VendorMetadata = VendorMetadata {
    id: VendorId::NecIx,
    display_name: "NEC UNIVERGE IX",
    query_keywords: &[
        "nec_ix",
        "nec ix",
        "necルータ",
        "univerge ix",
        "ix2000",
        "ix3000",
        "ix2107",
        "ix2215",
        "ix2235",
        "ix2310",
        "ix3315",
        "ixルータ",
        "ixルーター",
    ],
    device_type_aliases: &[
        "nec_ix",
        "nec",
        "nec ix",
        "nec univerge ix",
        "univerge_ix",
        "ix",
        "ix2000",
        "ix3000",
        "ix2107",
        "ix2215",
        "ix2235",
        "ix2310",
        "ix3315",
        "ixルータ",
        "ixルーター",
    ],
    path_markers: &["/nec_ix", "nec_ix", "univerge_ix"],
    default_netmiko_ssh: "nec_ix",
};
impl VendorDriver for NecIxDriver {
    fn metadata(&self) -> &'static VendorMetadata {
        &NEC_IX_META
    }
    fn cpu_command(&self) -> &'static str {
        "show cpu"
    }
    fn extract_snmp_hint(&self, text: &str) -> Option<SnmpHintFragment> {
        extract_cisco_style_snmp(text)
    }
}

struct AristaDriver;
static ARISTA_META: VendorMetadata = VendorMetadata {
    id: VendorId::AristaEos,
    display_name: "Arista EOS",
    query_keywords: &["arista", "eos"],
    device_type_aliases: &["arista", "arista_eos"],
    path_markers: &["/arista/", "arista_eos"],
    default_netmiko_ssh: "arista_eos",
};
impl VendorDriver for AristaDriver {
    fn metadata(&self) -> &'static VendorMetadata {
        &ARISTA_META
    }
    fn cpu_command(&self) -> &'static str {
        "show processes top once"
    }
    fn extract_snmp_hint(&self, text: &str) -> Option<SnmpHintFragment> {
        extract_cisco_style_snmp(text)
    }
}

struct GenericDriver;
static GENERIC_META: VendorMetadata = VendorMetadata {
    id: VendorId::Generic,
    display_name: "Generic",
    query_keywords: &[],
    device_type_aliases: &["generic", "other"],
    path_markers: &[],
    default_netmiko_ssh: "generic",
};
impl VendorDriver for GenericDriver {
    fn metadata(&self) -> &'static VendorMetadata {
        &GENERIC_META
    }
}

fn extract_cisco_style_snmp(text: &str) -> Option<SnmpHintFragment> {
    static COMM_RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?im)^\s*snmp-server\s+community\s+([^\s]+)(?:\s+(RO|RW|ro|rw))?")
            .expect("valid cisco snmp community re")
    });
    static V3_RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?im)^\s*snmp-server\s+user\s+([^\s]+)\s+[^\s]+\s+v3(?:\s+(.*))?$")
            .expect("valid cisco snmp v3 re")
    });

    let mut hint = SnmpHintFragment::default();
    let mut found = false;

    if let Some(cap) = COMM_RE.captures(text) {
        found = true;
        hint.version = Some("v2c".into());
        hint.community = Some(cap[1].trim_matches('"').to_owned());
    }

    if let Some(cap) = V3_RE.captures(text) {
        found = true;
        hint.version = Some("v3".into());
        hint.v3_username = Some(cap[1].to_owned());
        let rest = cap
            .get(2)
            .map(|m| m.as_str().to_ascii_lowercase())
            .unwrap_or_default();
        hint.v3_security_level = Some(
            if rest.contains("priv ") {
                "authPriv"
            } else if rest.contains("auth ") {
                "authNoPriv"
            } else {
                "noAuthNoPriv"
            }
            .into(),
        );
        hint.v3_auth_protocol = if rest.contains("sha256") || rest.contains("sha-256") {
            Some("SHA256".into())
        } else if rest.contains("sha") {
            Some("SHA1".into())
        } else if rest.contains("md5") {
            Some("MD5".into())
        } else {
            None
        };
        hint.v3_priv_protocol = if rest.contains("aes") {
            Some("AES128".into())
        } else if rest.contains("des") {
            Some("DES".into())
        } else {
            None
        };
    }

    found.then_some(hint)
}

static DRIVERS: &[&dyn VendorDriver] = &[
    &FitelnetDriver,
    &NecIxDriver,
    &YamahaDriver,
    &JuniperDriver,
    &AristaDriver,
    &CiscoDriver,
    &GenericDriver,
];

/// Returns all registered vendor drivers (specific vendors first, Generic last).
pub fn all_drivers() -> &'static [&'static dyn VendorDriver] {
    DRIVERS
}

/// Resolve a device_type or alias string to its registered `VendorDriver`.
pub fn driver_for_device_type(device_type: &str) -> &'static dyn VendorDriver {
    let raw = device_type.trim().to_lowercase();
    let normalized = raw.replace([' ', '-', '/'], "_");
    for driver in DRIVERS {
        let meta = driver.metadata();
        if meta.id == VendorId::Generic {
            continue;
        }
        if meta
            .device_type_aliases
            .iter()
            .any(|alias| raw == *alias || normalized == *alias || normalized.starts_with(alias))
        {
            return *driver;
        }
    }
    // Fallback substring match for Netmiko variants like `cisco_xe_ssh`, `yamaha_telnet`.
    for driver in DRIVERS {
        let meta = driver.metadata();
        if meta.id == VendorId::Generic {
            continue;
        }
        if meta
            .device_type_aliases
            .iter()
            .any(|alias| alias.len() >= 4 && normalized.contains(alias))
        {
            return *driver;
        }
    }
    &GenericDriver
}

/// Infer the canonical RAG brand string from a user query or prompt.
pub fn infer_rag_brand(query: &str) -> Option<&'static str> {
    let lower = query.to_lowercase();
    for driver in DRIVERS {
        let meta = driver.metadata();
        if meta.id == VendorId::Generic {
            continue;
        }
        if meta.query_keywords.iter().any(|kw| lower.contains(kw)) {
            return Some(meta.id.as_str());
        }
    }
    None
}

/// Infer the canonical vendor brand from a document source path.
pub fn infer_brand_from_path(path: &str) -> Option<&'static str> {
    let norm = path.replace('\\', "/").to_ascii_lowercase();
    for driver in DRIVERS {
        let meta = driver.metadata();
        if meta.id == VendorId::Generic {
            continue;
        }
        if meta.path_markers.iter().any(|marker| norm.contains(marker)) {
            return Some(meta.id.as_str());
        }
    }
    None
}

/// Normalize an arbitrary brand/alias token into a canonical brand ID if known.
pub fn normalize_brand(raw: &str) -> Option<&'static str> {
    let lower = raw.trim().to_ascii_lowercase();
    let normalized = lower.replace([' ', '-', '/'], "_");
    if matches!(normalized.as_str(), "generic" | "openconfig") {
        return Some(match normalized.as_str() {
            "openconfig" => "openconfig",
            _ => "generic",
        });
    }
    let driver = driver_for_device_type(&lower);
    if driver.id() != VendorId::Generic {
        Some(driver.id().as_str())
    } else {
        None
    }
}

/// Extract SNMP configuration hints by checking every vendor driver.
pub fn extract_snmp_hints(config_text: &str) -> Option<SnmpHintFragment> {
    let mut merged = SnmpHintFragment::default();
    let mut detected = false;
    for driver in DRIVERS {
        if let Some(hint) = driver.extract_snmp_hint(config_text) {
            detected = true;
            if merged.version.is_none() {
                merged.version = hint.version;
            }
            if merged.community.is_none() {
                merged.community = hint.community;
            }
            if merged.v3_username.is_none() {
                merged.v3_username = hint.v3_username;
            }
            if merged.v3_security_level.is_none() {
                merged.v3_security_level = hint.v3_security_level;
            }
            if merged.v3_auth_protocol.is_none() {
                merged.v3_auth_protocol = hint.v3_auth_protocol;
            }
            if merged.v3_priv_protocol.is_none() {
                merged.v3_priv_protocol = hint.v3_priv_protocol;
            }
        }
    }
    detected.then_some(merged)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infers_all_major_vendor_brands_consistently() {
        assert_eq!(
            infer_rag_brand("F220のVLAN設定方法"),
            Some("furukawa_fitelnet")
        );
        assert_eq!(infer_rag_brand("Yamaha RTX1300 設定"), Some("yamaha"));
        assert_eq!(infer_rag_brand("NEC IX2215 BGP設定"), Some("nec_ix"));
        assert_eq!(infer_rag_brand("UNIVERGE IX3315"), Some("nec_ix"));
        assert_eq!(infer_rag_brand("Cisco Catalyst IOS-XE"), Some("cisco_ios"));
        assert_eq!(infer_rag_brand("Juniper Junos SRX"), Some("juniper_junos"));
        assert_eq!(infer_rag_brand("Arista EOS MLAG"), Some("arista_eos"));
        assert_eq!(infer_rag_brand("一般的なVLANの仕組み"), None);
    }

    #[test]
    fn driver_commands_and_yamaha_lan_validation_work() {
        assert_eq!(
            driver_for_device_type("yamaha").show_config_command(),
            "show config"
        );
        assert_eq!(
            driver_for_device_type("juniper_junos").show_config_command(),
            "show configuration"
        );
        assert_eq!(driver_for_device_type("nec_ix").cpu_command(), "show cpu");
        assert_eq!(
            driver_for_device_type("arista_eos").cpu_command(),
            "show processes top once"
        );
        assert_eq!(
            driver_for_device_type("cisco_ios").mac_table_command(),
            "show mac address-table"
        );
        assert_eq!(
            driver_for_device_type("yamaha").mac_table_command(),
            "show status switching-hub macaddress"
        );
        assert_eq!(
            driver_for_device_type("furukawa_fitelnet").mac_table_command(),
            "show mac-address-table"
        );
        assert!(driver_for_device_type("yamaha")
            .interface_command(Some("LAN1"))
            .is_ok());
        assert!(driver_for_device_type("yamaha")
            .interface_command(Some("Gi0/1"))
            .is_err());
    }

    #[test]
    fn extracts_snmp_hints_across_vendors() {
        let cisco =
            extract_snmp_hints("hostname sw1\nsnmp-server community ReadOnly RO\n").unwrap();
        assert_eq!(cisco.community.as_deref(), Some("ReadOnly"));

        let yamaha = extract_snmp_hints("snmp community read-only yamcomm\n").unwrap();
        assert_eq!(yamaha.community.as_deref(), Some("yamcomm"));

        let junos = extract_snmp_hints("set snmp community juncomm\n").unwrap();
        assert_eq!(junos.community.as_deref(), Some("juncomm"));
    }

    #[test]
    fn rejects_destructive_commands() {
        let issues = driver_for_device_type("cisco_ios")
            .validate_config_lines(&["hostname r1".into(), "write erase".into()]);
        assert_eq!(issues.len(), 1);
    }
}
