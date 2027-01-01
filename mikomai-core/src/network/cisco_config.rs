//! Pure-Rust Cisco IOS configuration validation helpers.
//!
//! Replaces the legacy Python `config_helper.py` (`ciscoconfparse2`) helper so
//! validation works identically without a Python runtime or bundled worker.

use serde::{Deserialize, Serialize};
use std::net::Ipv4Addr;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigValidationResult {
    pub success: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

/// Validates a Cisco IOS configuration text and returns structured warnings.
///
/// Matches the behavior of the legacy `config_helper.py::validate_config`:
/// - checks for `hostname <name>`
/// - checks for `service password-encryption`
/// - checks each `interface <name>` section for `description` (except `Null0`)
/// - checks `ip address <ip> <mask>` octets for valid IPv4 syntax
///
/// `success` is always `true` because validation produces advisory warnings.
pub fn validate_cisco_config(config_text: &str) -> ConfigValidationResult {
    let errors = Vec::new();
    let mut warnings = Vec::new();

    let mut has_hostname = false;
    let mut has_password_encryption = false;
    let mut current_interface: Option<(String, bool)> = None;

    let flush_interface = |state: &mut Option<(String, bool)>, warnings: &mut Vec<String>| {
        if let Some((name, has_description)) = state.take() {
            if !has_description && !name.eq_ignore_ascii_case("null0") {
                warnings.push(format!(
                    "インターフェース {name} に description が設定されていません。"
                ));
            }
        }
    };

    for line in config_text.lines() {
        let is_indented = line.starts_with(' ') || line.starts_with('\t');
        let trimmed = line.trim();

        if !is_indented {
            if trimmed.is_empty() {
                continue;
            }
            flush_interface(&mut current_interface, &mut warnings);

            if starts_with_keyword(trimmed, "hostname") {
                has_hostname = true;
            } else if is_service_password_encryption(trimmed) {
                has_password_encryption = true;
            } else if let Some(name) = parse_interface_name(trimmed) {
                current_interface = Some((name.to_owned(), false));
            }
            continue;
        }

        if let Some((ref name, ref mut has_description)) = current_interface {
            if trimmed.starts_with("description") {
                *has_description = true;
            }
            if trimmed.starts_with("ip address") {
                let mut parts = trimmed.split_whitespace();
                let _ip_kw = parts.next();
                let _addr_kw = parts.next();
                if let (Some(ip), Some(mask)) = (parts.next(), parts.next()) {
                    if !is_valid_ipv4_octets(ip) {
                        warnings.push(format!(
                            "インターフェース {name} に無効なIPアドレス '{ip}' が設定されています。"
                        ));
                    }
                    if !is_valid_ipv4_octets(mask) {
                        warnings.push(format!(
                            "インターフェース {name} に無効なサブネットマスク '{mask}' が設定されています。"
                        ));
                    }
                }
            }
        }
    }

    flush_interface(&mut current_interface, &mut warnings);

    if !has_hostname {
        warnings.push("hostnameが設定されていません。".to_owned());
    }
    if !has_password_encryption {
        warnings.push(
            "セキュリティ警告: 'service password-encryption' が有効になっていません。".to_owned(),
        );
    }

    ConfigValidationResult {
        success: true,
        errors,
        warnings,
    }
}

fn starts_with_keyword(line: &str, keyword: &str) -> bool {
    line.strip_prefix(keyword)
        .is_some_and(|rest| rest.starts_with(char::is_whitespace))
}

fn is_service_password_encryption(line: &str) -> bool {
    let mut parts = line.split_whitespace();
    parts.next() == Some("service") && parts.next() == Some("password-encryption")
}

fn parse_interface_name(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("interface")?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    rest.split_whitespace().next()
}

fn is_valid_ipv4_octets(value: &str) -> bool {
    value.parse::<Ipv4Addr>().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_config_produces_no_warnings() {
        let cfg = "\
hostname r1
service password-encryption
!
interface GigabitEthernet0/0
 description Uplink
 ip address 192.0.2.1 255.255.255.0
!
interface Null0
 no ip unreachables
!
";
        let result = validate_cisco_config(cfg);
        assert!(result.success);
        assert!(result.errors.is_empty());
        assert!(result.warnings.is_empty(), "{:?}", result.warnings);
    }

    #[test]
    fn missing_hostname_password_encryption_and_description_warn() {
        let cfg = "\
interface GigabitEthernet0/1
 ip address 198.51.100.1 255.255.255.0
!
";
        let result = validate_cisco_config(cfg);
        assert!(result.success);
        assert_eq!(result.warnings.len(), 3, "{:?}", result.warnings);
        assert!(result.warnings.iter().any(|w| w.contains("hostname")));
        assert!(result
            .warnings
            .iter()
            .any(|w| w.contains("service password-encryption")));
        assert!(result
            .warnings
            .iter()
            .any(|w| w.contains("GigabitEthernet0/1") && w.contains("description")));
    }

    #[test]
    fn invalid_ip_and_mask_report_warnings() {
        let cfg = "\
hostname r1
service password-encryption
interface GigabitEthernet0/2
 description Bad IP
 ip address 999.0.2.1 255.255.300.0
";
        let result = validate_cisco_config(cfg);
        assert!(result.success);
        assert!(result
            .warnings
            .iter()
            .any(|w| w.contains("GigabitEthernet0/2") && w.contains("999.0.2.1")));
        assert!(result
            .warnings
            .iter()
            .any(|w| w.contains("GigabitEthernet0/2") && w.contains("255.255.300.0")));
    }

    #[test]
    fn dhcp_and_non_address_ip_lines_do_not_false_positive() {
        let cfg = "\
hostname r1
service password-encryption
interface GigabitEthernet0/3
 description WAN
 ip address dhcp
";
        let result = validate_cisco_config(cfg);
        assert!(result.success);
        assert!(result.warnings.is_empty(), "{:?}", result.warnings);
    }
}
