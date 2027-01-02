//! Data-driven multi-vendor driver registry for Mikomai.
//!
//! All vendor definitions live declaratively in [`vendors.json`](vendors.json).
//! Adding a new vendor only requires adding a profile entry in that file
//! without introducing per-vendor Rust structs or `match` branches.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

const DEFAULT_SHOW_CONFIG: &str = "show running-config";
const DEFAULT_ARP: &str = "show ip arp";
const DEFAULT_NDP: &str = "show ipv6 neighbors";
const DEFAULT_IPV4_ROUTE: &str = "show ip route";
const DEFAULT_IPV6_ROUTE: &str = "show ipv6 route";
const DEFAULT_CPU: &str = "show processes cpu";
const DEFAULT_MAC_TABLE: &str = "show mac address-table";
const DEFAULT_TUNNEL: &str = "show interfaces tunnel";
const DEFAULT_FORBIDDEN: &[&str] = &[
    "erase ",
    "format ",
    "write erase",
    "reload",
    "delete flash:",
];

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

    pub fn display_name(self) -> &'static str {
        all_drivers()
            .iter()
            .find(|d| d.id() == self)
            .map(|d| d.metadata().display_name)
            .unwrap_or("Generic")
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

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VendorError {
    pub message: String,
}

impl VendorError {
    pub fn invalid_interface(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl std::fmt::Display for VendorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for VendorError {}

impl From<VendorError> for String {
    fn from(error: VendorError) -> Self {
        error.message
    }
}

/// Self-contained contract implemented by every supported network OS vendor.
pub trait VendorDriver: Send + Sync {
    fn id(&self) -> VendorId {
        self.metadata().id
    }

    fn metadata(&self) -> &'static VendorMetadata;

    fn show_config_command(&self) -> &'static str {
        DEFAULT_SHOW_CONFIG
    }

    fn arp_command(&self) -> &'static str {
        DEFAULT_ARP
    }

    fn ndp_command(&self) -> &'static str {
        DEFAULT_NDP
    }

    fn ipv4_route_command(&self) -> &'static str {
        DEFAULT_IPV4_ROUTE
    }

    fn ipv6_route_command(&self) -> &'static str {
        DEFAULT_IPV6_ROUTE
    }

    fn routing_commands(&self, family: Option<&str>) -> Vec<String> {
        match family
            .map(str::trim)
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("ipv4" | "v4" | "ip") => vec![self.ipv4_route_command().into()],
            Some("ipv6" | "v6") => vec![self.ipv6_route_command().into()],
            _ => {
                let v4 = self.ipv4_route_command();
                let v6 = self.ipv6_route_command();
                if v4 == v6 {
                    vec![v4.into()]
                } else {
                    vec![v4.into(), v6.into()]
                }
            }
        }
    }

    fn cpu_command(&self) -> &'static str {
        DEFAULT_CPU
    }

    /// Read-only command that prints the forwarding/MAC address table.
    fn mac_table_command(&self) -> &'static str {
        DEFAULT_MAC_TABLE
    }

    /// Read-only command(s) that inspect tunnel interfaces/status.
    fn tunnel_command(&self) -> &'static str {
        DEFAULT_TUNNEL
    }

    fn tunnel_commands(&self) -> Vec<String> {
        vec![self.tunnel_command().into()]
    }

    fn interface_command(&self, _interface: Option<&str>) -> Result<String, VendorError> {
        Ok("show interfaces".into())
    }

    fn interface_commands(&self, interface: Option<&str>) -> Result<Vec<String>, VendorError> {
        Ok(vec![self.interface_command(interface)?])
    }

    /// Returns human-readable warnings for obviously destructive CLI lines.
    fn forbidden_config_patterns(&self) -> &'static [&'static str] {
        DEFAULT_FORBIDDEN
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

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum SnmpHintStyle {
    #[default]
    None,
    Cisco,
    Junos,
    Yamaha,
}

#[derive(Debug, Deserialize)]
struct InterfaceCommandProfile {
    #[serde(default)]
    all_commands: Vec<String>,
    pattern: String,
    template: String,
    error: String,
}

#[derive(Debug, Deserialize)]
struct RawVendorProfile {
    id: VendorId,
    display_name: String,
    #[serde(default)]
    query_keywords: Vec<String>,
    #[serde(default)]
    device_type_aliases: Vec<String>,
    #[serde(default)]
    path_markers: Vec<String>,
    default_netmiko_ssh: String,
    show_config_command: Option<String>,
    arp_command: Option<String>,
    ndp_command: Option<String>,
    ipv4_route_command: Option<String>,
    ipv6_route_command: Option<String>,
    cpu_command: Option<String>,
    mac_table_command: Option<String>,
    tunnel_commands: Option<Vec<String>>,
    interface_command: Option<InterfaceCommandProfile>,
    forbidden_config_patterns: Option<Vec<String>>,
    #[serde(default)]
    snmp_hint_style: SnmpHintStyle,
}

#[derive(Debug, Deserialize)]
struct RawVendorCatalog {
    vendors: Vec<RawVendorProfile>,
}

struct CompiledInterfaceCommand {
    all_commands: &'static [&'static str],
    regex: Regex,
    template: &'static str,
    error: &'static str,
}

struct DataDrivenDriver {
    metadata: &'static VendorMetadata,
    show_config_command: &'static str,
    arp_command: &'static str,
    ndp_command: &'static str,
    ipv4_route_command: &'static str,
    ipv6_route_command: &'static str,
    cpu_command: &'static str,
    mac_table_command: &'static str,
    tunnel_commands: &'static [&'static str],
    interface_command: Option<CompiledInterfaceCommand>,
    forbidden_config_patterns: &'static [&'static str],
    snmp_hint_style: SnmpHintStyle,
}

fn leak_str(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn leak_str_slice(items: Vec<String>) -> &'static [&'static str] {
    let leaked: Vec<&'static str> = items.into_iter().map(leak_str).collect();
    Box::leak(leaked.into_boxed_slice())
}

impl VendorDriver for DataDrivenDriver {
    fn metadata(&self) -> &'static VendorMetadata {
        self.metadata
    }

    fn show_config_command(&self) -> &'static str {
        self.show_config_command
    }

    fn arp_command(&self) -> &'static str {
        self.arp_command
    }

    fn ndp_command(&self) -> &'static str {
        self.ndp_command
    }

    fn ipv4_route_command(&self) -> &'static str {
        self.ipv4_route_command
    }

    fn ipv6_route_command(&self) -> &'static str {
        self.ipv6_route_command
    }

    fn cpu_command(&self) -> &'static str {
        self.cpu_command
    }

    fn mac_table_command(&self) -> &'static str {
        self.mac_table_command
    }

    fn tunnel_command(&self) -> &'static str {
        self.tunnel_commands
            .first()
            .copied()
            .unwrap_or(DEFAULT_TUNNEL)
    }

    fn tunnel_commands(&self) -> Vec<String> {
        if self.tunnel_commands.is_empty() {
            vec![DEFAULT_TUNNEL.into()]
        } else {
            self.tunnel_commands.iter().map(|s| (*s).into()).collect()
        }
    }

    fn interface_command(&self, interface: Option<&str>) -> Result<String, VendorError> {
        let Some(rule) = &self.interface_command else {
            return Ok("show interfaces".into());
        };
        let name = interface.unwrap_or("").trim().to_ascii_lowercase();
        if !rule.regex.is_match(&name) {
            return Err(VendorError::invalid_interface(rule.error));
        }
        Ok(rule.template.replace("{interface}", &name))
    }

    fn interface_commands(&self, interface: Option<&str>) -> Result<Vec<String>, VendorError> {
        let Some(rule) = &self.interface_command else {
            return Ok(vec!["show interfaces".into()]);
        };
        let name = interface.unwrap_or("").trim().to_ascii_lowercase();
        if (name.is_empty() || name == "all") && !rule.all_commands.is_empty() {
            return Ok(rule.all_commands.iter().map(|s| (*s).into()).collect());
        }
        Ok(vec![self.interface_command(interface)?])
    }

    fn forbidden_config_patterns(&self) -> &'static [&'static str] {
        self.forbidden_config_patterns
    }

    fn extract_snmp_hint(&self, text: &str) -> Option<SnmpHintFragment> {
        match self.snmp_hint_style {
            SnmpHintStyle::None => None,
            SnmpHintStyle::Cisco => extract_cisco_style_snmp(text),
            SnmpHintStyle::Junos => extract_junos_snmp(text),
            SnmpHintStyle::Yamaha => extract_yamaha_snmp(text),
        }
    }
}

fn extract_junos_snmp(text: &str) -> Option<SnmpHintFragment> {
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

fn extract_yamaha_snmp(text: &str) -> Option<SnmpHintFragment> {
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

fn load_catalog() -> &'static [&'static dyn VendorDriver] {
    static DRIVERS: LazyLock<&'static [&'static dyn VendorDriver]> = LazyLock::new(|| {
        let catalog: RawVendorCatalog =
            serde_json::from_str(include_str!("vendors.json")).expect("valid vendors.json");
        let mut drivers: Vec<&'static dyn VendorDriver> = Vec::with_capacity(catalog.vendors.len());
        for raw in catalog.vendors {
            let metadata: &'static VendorMetadata = Box::leak(Box::new(VendorMetadata {
                id: raw.id,
                display_name: leak_str(raw.display_name),
                query_keywords: leak_str_slice(raw.query_keywords),
                device_type_aliases: leak_str_slice(raw.device_type_aliases),
                path_markers: leak_str_slice(raw.path_markers),
                default_netmiko_ssh: leak_str(raw.default_netmiko_ssh),
            }));
            let interface_command = raw.interface_command.map(|ic| CompiledInterfaceCommand {
                all_commands: leak_str_slice(ic.all_commands),
                regex: Regex::new(&ic.pattern).expect("valid vendor interface regex"),
                template: leak_str(ic.template),
                error: leak_str(ic.error),
            });
            let driver: &'static DataDrivenDriver = Box::leak(Box::new(DataDrivenDriver {
                metadata,
                show_config_command: raw
                    .show_config_command
                    .map(leak_str)
                    .unwrap_or(DEFAULT_SHOW_CONFIG),
                arp_command: raw.arp_command.map(leak_str).unwrap_or(DEFAULT_ARP),
                ndp_command: raw.ndp_command.map(leak_str).unwrap_or(DEFAULT_NDP),
                ipv4_route_command: raw
                    .ipv4_route_command
                    .map(leak_str)
                    .unwrap_or(DEFAULT_IPV4_ROUTE),
                ipv6_route_command: raw
                    .ipv6_route_command
                    .map(leak_str)
                    .unwrap_or(DEFAULT_IPV6_ROUTE),
                cpu_command: raw.cpu_command.map(leak_str).unwrap_or(DEFAULT_CPU),
                mac_table_command: raw
                    .mac_table_command
                    .map(leak_str)
                    .unwrap_or(DEFAULT_MAC_TABLE),
                tunnel_commands: raw
                    .tunnel_commands
                    .filter(|cmds| !cmds.is_empty())
                    .map(leak_str_slice)
                    .unwrap_or(&[DEFAULT_TUNNEL]),
                interface_command,
                forbidden_config_patterns: raw
                    .forbidden_config_patterns
                    .map(leak_str_slice)
                    .unwrap_or(DEFAULT_FORBIDDEN),
                snmp_hint_style: raw.snmp_hint_style,
            }));
            drivers.push(driver);
        }
        Box::leak(drivers.into_boxed_slice())
    });
    *DRIVERS
}

/// Returns all registered vendor drivers (specific vendors first, Generic last).
pub fn all_drivers() -> &'static [&'static dyn VendorDriver] {
    load_catalog()
}

fn generic_driver() -> &'static dyn VendorDriver {
    all_drivers()
        .iter()
        .copied()
        .find(|d| d.id() == VendorId::Generic)
        .expect("vendors.json must define generic vendor")
}

/// Resolve a device_type or alias string to its registered `VendorDriver`.
pub fn driver_for_device_type(device_type: &str) -> &'static dyn VendorDriver {
    let raw = device_type.trim().to_lowercase();
    let normalized = raw.replace([' ', '-', '/'], "_");
    let drivers = all_drivers();
    for driver in drivers {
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
    for driver in drivers {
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
    generic_driver()
}

/// Infer the canonical RAG brand string from a user query or prompt.
pub fn infer_rag_brand(query: &str) -> Option<&'static str> {
    let lower = query.to_lowercase();
    for driver in all_drivers() {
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
    for driver in all_drivers() {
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

/// Extract SNMP configuration hints by checking every vendor driver.
pub fn extract_snmp_hints(config_text: &str) -> Option<SnmpHintFragment> {
    let mut merged = SnmpHintFragment::default();
    let mut detected = false;
    for driver in all_drivers() {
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
            driver_for_device_type("yamaha").ndp_command(),
            "show ipv6 neighbor cache"
        );
        assert_eq!(
            driver_for_device_type("cisco_ios").ndp_command(),
            "show ipv6 neighbors"
        );
        assert_eq!(
            driver_for_device_type("yamaha").routing_commands(None),
            vec!["show ip route", "show ipv6 route"]
        );
        assert_eq!(
            driver_for_device_type("yamaha").routing_commands(Some("ipv4")),
            vec!["show ip route"]
        );
        assert_eq!(
            driver_for_device_type("yamaha").routing_commands(Some("ipv6")),
            vec!["show ipv6 route"]
        );
        assert_eq!(
            driver_for_device_type("juniper_junos").routing_commands(None),
            vec!["show route table inet.0", "show route table inet6.0"]
        );
        assert_eq!(
            driver_for_device_type("furukawa_fitelnet").mac_table_command(),
            "show mac-address-table"
        );
        assert_eq!(
            driver_for_device_type("yamaha").tunnel_commands(),
            vec!["show status ipip"]
        );
        assert_eq!(
            driver_for_device_type("nec_ix").tunnel_commands(),
            vec!["show tunnel status"]
        );
        assert_eq!(
            driver_for_device_type("furukawa_fitelnet").tunnel_commands(),
            vec!["show interface tunnel"]
        );
        assert_eq!(
            driver_for_device_type("cisco_ios").tunnel_commands(),
            vec!["show interfaces tunnel"]
        );
        assert_eq!(
            driver_for_device_type("yamaha")
                .interface_commands(None)
                .unwrap(),
            vec![
                "show status lan1",
                "show status lan2",
                "show status lan3",
                "show status wan1"
            ]
        );
        assert_eq!(
            driver_for_device_type("yamaha")
                .interface_commands(Some("all"))
                .unwrap(),
            vec![
                "show status lan1",
                "show status lan2",
                "show status lan3",
                "show status wan1"
            ]
        );
        assert_eq!(
            driver_for_device_type("yamaha")
                .interface_commands(Some("LAN1"))
                .unwrap(),
            vec!["show status lan1"]
        );
        assert!(driver_for_device_type("yamaha")
            .interface_command(None)
            .is_err());
        assert!(driver_for_device_type("yamaha")
            .interface_command(Some("LAN1"))
            .is_ok());
        assert!(driver_for_device_type("yamaha")
            .interface_command(Some("Gi0/1"))
            .is_err());
        assert!(driver_for_device_type("yamaha")
            .interface_command(Some("lan1\nsave"))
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

    #[test]
    fn vendors_json_loads_all_seven_profiles() {
        assert_eq!(all_drivers().len(), 7);
        assert_eq!(VendorId::Yamaha.display_name(), "Yamaha RTX / NVR");
    }
}
