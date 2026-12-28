use crate::error::{CoreError, CoreResult};
use chrono::{DateTime, Utc};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::net::IpAddr;
use std::sync::OnceLock;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct UniversalArpTable {
    pub version: String,
    pub metadata: ArpMetadata,
    pub arp_table: Vec<ArpEntry>,
}

impl UniversalArpTable {
    pub fn validate(&self) -> CoreResult<()> {
        if self.version != "1.0" {
            return Err(CoreError::internal("version: invalid_version"));
        }
        self.metadata.validate()?;
        for (idx, entry) in self.arp_table.iter().enumerate() {
            entry
                .validate()
                .map_err(|err| CoreError::internal(format!("arp_table[{idx}].{err}")))?;
        }
        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct ArpMetadata {
    pub generated_at: DateTime<Utc>,
    pub source_device: String,
    pub os_type: String,
}

impl ArpMetadata {
    pub fn validate(&self) -> CoreResult<()> {
        if self.source_device.is_empty() {
            return Err(CoreError::internal(
                "metadata.source_device: must not be empty",
            ));
        }
        if self.os_type.is_empty() {
            return Err(CoreError::internal("metadata.os_type: must not be empty"));
        }
        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct ArpEntry {
    pub ip_address: String,
    pub mac_address: Option<String>,
    pub r#type: ArpEntryType,
    pub interface: Option<String>,
    pub age_seconds: Option<u32>,
}

impl ArpEntry {
    pub fn validate(&self) -> CoreResult<()> {
        if self.ip_address.parse::<IpAddr>().is_err() {
            return Err(CoreError::internal("ip_address: invalid_ip"));
        }
        if let Some(mac) = &self.mac_address {
            if !is_valid_mac_address(mac) {
                return Err(CoreError::internal("mac_address: invalid_mac_address"));
            }
        }
        if let Some(interface) = &self.interface {
            if interface.is_empty() {
                return Err(CoreError::internal("interface: must not be empty"));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ArpEntryType {
    Dynamic,
    Static,
    Incomplete,
    Permanent,
}

fn is_valid_mac_address(val: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"^([0-9a-f]{2}:){5}[0-9a-f]{2}$").unwrap());
    re.is_match(val)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_universal_arp_validation_success() {
        let yaml_content = r#"
version: "1.0"
metadata:
  generated_at: "2026-06-13T13:51:38Z"
  source_device: "Core-Router-01"
  os_type: "routeros"
arp_table:
  - ip_address: "192.168.1.1"
    mac_address: "00:11:22:33:44:55"
    type: "dynamic"
    interface: "Ethernet1"
    age_seconds: 120
  - ip_address: "10.0.0.1"
    mac_address: "aa:bb:cc:dd:ee:ff"
    type: "static"
    interface: "Ethernet2"
"#;
        let parsed: UniversalArpTable = serde_yaml::from_str(yaml_content).unwrap();
        assert!(parsed.validate().is_ok());

        assert_eq!(parsed.version, "1.0");
        assert_eq!(parsed.metadata.source_device, "Core-Router-01");
        assert_eq!(parsed.arp_table[0].ip_address, "192.168.1.1");
        assert_eq!(
            parsed.arp_table[0].mac_address.as_deref(),
            Some("00:11:22:33:44:55")
        );
        assert_eq!(parsed.arp_table[0].r#type, ArpEntryType::Dynamic);
        assert_eq!(parsed.arp_table[0].interface.as_deref(), Some("Ethernet1"));
        assert_eq!(parsed.arp_table[0].age_seconds, Some(120));

        assert_eq!(parsed.arp_table[1].ip_address, "10.0.0.1");
        assert_eq!(
            parsed.arp_table[1].mac_address.as_deref(),
            Some("aa:bb:cc:dd:ee:ff")
        );
        assert_eq!(parsed.arp_table[1].r#type, ArpEntryType::Static);
        assert_eq!(parsed.arp_table[1].interface.as_deref(), Some("Ethernet2"));
        assert_eq!(parsed.arp_table[1].age_seconds, None);
    }

    #[test]
    fn test_universal_arp_validation_fail_invalid_mac() {
        let yaml_content = r#"
version: "1.0"
metadata:
  generated_at: "2026-06-13T13:51:38Z"
  source_device: "Core-Router-01"
  os_type: "routeros"
arp_table:
  - ip_address: "192.168.1.1"
    mac_address: "00-11-22-33-44-55" # invalid separator
    type: "dynamic"
    interface: "Ethernet1"
"#;
        let parsed: UniversalArpTable = serde_yaml::from_str(yaml_content).unwrap();
        let validation_res = parsed.validate();
        assert!(validation_res.is_err());
        let errors = validation_res.unwrap_err().to_string();
        assert!(errors.contains("mac_address"));
    }

    #[test]
    fn test_universal_arp_validation_fail_uppercase_mac() {
        let yaml_content = r#"
version: "1.0"
metadata:
  generated_at: "2026-06-13T13:51:38Z"
  source_device: "Core-Router-01"
  os_type: "routeros"
arp_table:
  - ip_address: "192.168.1.1"
    mac_address: "00:11:22:33:44:AA" # uppercase not allowed
    type: "dynamic"
    interface: "Ethernet1"
"#;
        let parsed: UniversalArpTable = serde_yaml::from_str(yaml_content).unwrap();
        let validation_res = parsed.validate();
        assert!(validation_res.is_err());
    }

    #[test]
    fn test_universal_arp_validation_fail_invalid_ip() {
        let yaml_content = r#"
version: "1.0"
metadata:
  generated_at: "2026-06-13T13:51:38Z"
  source_device: "Core-Router-01"
  os_type: "routeros"
arp_table:
  - ip_address: "999.999.999.999" # invalid IP
    mac_address: "00:11:22:33:44:55"
    type: "dynamic"
    interface: "Ethernet1"
"#;
        let parsed: UniversalArpTable = serde_yaml::from_str(yaml_content).unwrap();
        let validation_res = parsed.validate();
        assert!(validation_res.is_err());
    }

    #[test]
    fn test_universal_arp_validation_fail_invalid_version() {
        let yaml_content = r#"
version: "2.0" # only "1.0" allowed
metadata:
  generated_at: "2026-06-13T13:51:38Z"
  source_device: "Core-Router-01"
  os_type: "routeros"
arp_table:
  - ip_address: "192.168.1.1"
    mac_address: "00:11:22:33:44:55"
    type: "dynamic"
    interface: "Ethernet1"
"#;
        let parsed: UniversalArpTable = serde_yaml::from_str(yaml_content).unwrap();
        let validation_res = parsed.validate();
        assert!(validation_res.is_err());
    }

    #[test]
    fn test_universal_arp_validation_fail_invalid_timestamp() {
        let yaml_content = r#"
version: "1.0"
metadata:
  generated_at: "2026-06-13 13:51:38" # not ISO 8601 / RFC 3339 format
  source_device: "Core-Router-01"
  os_type: "routeros"
arp_table:
  - ip_address: "192.168.1.1"
    mac_address: "00:11:22:33:44:55"
    type: "dynamic"
    interface: "Ethernet1"
"#;
        let parsed_res: Result<UniversalArpTable, _> = serde_yaml::from_str(yaml_content);
        assert!(parsed_res.is_err());
    }
}
