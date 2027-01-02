use crate::error::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct UniversalInterfaceTable {
    pub version: String,
    pub metadata: InterfaceMetadata,
    pub interfaces: Vec<InterfaceEntry>,
}

impl UniversalInterfaceTable {
    pub fn validate(&self) -> CoreResult<()> {
        if self.version != "1.0" {
            return Err(CoreError::internal("version: invalid_version"));
        }
        self.metadata.validate()?;
        for (idx, iface) in self.interfaces.iter().enumerate() {
            iface
                .validate()
                .map_err(|err| CoreError::internal(format!("interfaces[{idx}].{err}")))?;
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
    pub fn validate(&self) -> CoreResult<()> {
        if self.generated_at.is_empty() {
            return Err(CoreError::internal(
                "metadata.generated_at: must not be empty",
            ));
        }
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

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct InterfaceEntry {
    pub name: String,
    pub status: InterfaceStatus,
    pub ipv4_addresses: Vec<String>,
    pub prefix_len: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duplex: Option<InterfaceDuplex>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub switchport: Option<crate::network::graph::SwitchportConfig>,
}

impl InterfaceEntry {
    pub fn validate(&self) -> CoreResult<()> {
        if self.name.is_empty() {
            return Err(CoreError::internal("name: must not be empty"));
        }
        for value in &self.ipv4_addresses {
            let address = value.split('/').next().unwrap_or(value);
            if address.parse::<std::net::Ipv4Addr>().is_err() {
                return Err(CoreError::internal("ipv4_addresses: invalid_ipv4"));
            }
        }
        if let Some(prefix_len) = self.prefix_len {
            if prefix_len > 32 {
                return Err(CoreError::internal("prefix_len: must be between 0 and 32"));
            }
        }
        if let Some(speed) = &self.speed {
            if speed.trim().is_empty() {
                return Err(CoreError::internal("speed: must not be empty"));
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

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum InterfaceDuplex {
    Full,
    Half,
    Auto,
    Unknown,
}
