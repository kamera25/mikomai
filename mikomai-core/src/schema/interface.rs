use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct UniversalInterfaceTable {
    pub version: String,
    pub metadata: InterfaceMetadata,
    pub interfaces: Vec<InterfaceEntry>,
}

impl UniversalInterfaceTable {
    pub fn validate(&self) -> Result<(), String> {
        if self.version != "1.0" {
            return Err("version: invalid_version".to_owned());
        }
        self.metadata.validate()?;
        for (idx, iface) in self.interfaces.iter().enumerate() {
            iface
                .validate()
                .map_err(|err| format!("interfaces[{idx}].{err}"))?;
        }
        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct InterfaceMetadata {
    pub generated_at: String,
    pub source_device: String,
    pub os_type: String,
}

impl InterfaceMetadata {
    pub fn validate(&self) -> Result<(), String> {
        if self.generated_at.is_empty() {
            return Err("metadata.generated_at: must not be empty".to_owned());
        }
        if self.source_device.is_empty() {
            return Err("metadata.source_device: must not be empty".to_owned());
        }
        if self.os_type.is_empty() {
            return Err("metadata.os_type: must not be empty".to_owned());
        }
        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct InterfaceEntry {
    pub name: String,
    pub status: InterfaceStatus,
    pub ipv4_addresses: Vec<String>,
    pub prefix_len: Option<u8>,
}

impl InterfaceEntry {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.is_empty() {
            return Err("name: must not be empty".to_owned());
        }
        for value in &self.ipv4_addresses {
            let address = value.split('/').next().unwrap_or(value);
            if address.parse::<std::net::Ipv4Addr>().is_err() {
                return Err("ipv4_addresses: invalid_ipv4".to_owned());
            }
        }
        if let Some(prefix_len) = self.prefix_len {
            if prefix_len > 32 {
                return Err("prefix_len: must be between 0 and 32".to_owned());
            }
        }
        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum InterfaceStatus {
    Up,
    Down,
    Unknown,
}
