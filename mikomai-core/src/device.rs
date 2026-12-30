//! Portable, read-only device execution boundary for native clients.
//!
//! This module deliberately knows nothing about a keychain or a
//! particular SSH library. The caller supplies credentials per invocation;
//! the registry and tool descriptors contain only non-secret target metadata.
use crate::error::{CoreError, CoreResult};
use crate::port::ToolResult;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;

pub use crate::agent::RegisteredDevice;

fn zeroize_string(s: &mut String) {
    // SAFETY: replacing UTF-8 bytes with ASCII 0x00 preserves valid UTF-8.
    unsafe { s.as_bytes_mut().fill(0) };
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
    s.clear();
}

/// Credentials are deliberately neither serializable nor cloneable. Keep the
/// keychain boundary at the caller and pass these only to a transport call.
pub struct DeviceCredentials {
    pub username: String,
    pub password: Option<String>,
    pub enable_password: Option<String>,
    pub private_key: Option<String>,
    pub passphrase: Option<String>,
}

impl fmt::Debug for DeviceCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeviceCredentials")
            .field("username", &"[redacted]")
            .field("password", &self.password.as_ref().map(|_| "[redacted]"))
            .field(
                "enable_password",
                &self.enable_password.as_ref().map(|_| "[redacted]"),
            )
            .field(
                "private_key",
                &self.private_key.as_ref().map(|_| "[redacted]"),
            )
            .field(
                "passphrase",
                &self.passphrase.as_ref().map(|_| "[redacted]"),
            )
            .finish()
    }
}

impl Drop for DeviceCredentials {
    fn drop(&mut self) {
        zeroize_string(&mut self.username);
        if let Some(value) = &mut self.password {
            zeroize_string(value);
        }
        if let Some(value) = &mut self.enable_password {
            zeroize_string(value);
        }
        if let Some(value) = &mut self.private_key {
            zeroize_string(value);
        }
        if let Some(value) = &mut self.passphrase {
            zeroize_string(value);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadOnlyDeviceTool {
    GetState,
    FetchConfig,
    FetchRouting,
    FetchArp,
    NetworkShow,
    SelfNetworkPing,
    SelfNetworkTraceroute,
    SelfNetworkTestConnection,
    SelfNetworkRoute,
    NetworkGetIpInfo,
    NetworkListSerialPorts,
    KnowledgeSearch,
    NetworkPacketAnalyze,
    NetworkPacketPrepare,
    NetworkPacketSafety,
    SelfNetworkNwdiag,
    SelfNetworkPortDiagram,
    ValidateCiscoConfig,
}

impl ReadOnlyDeviceTool {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GetState => "get_state",
            Self::FetchConfig => "fetch_config",
            Self::FetchRouting => "fetch_routing",
            Self::FetchArp => "fetch_arp",
            Self::NetworkShow => "network_show",
            Self::SelfNetworkPing => "self_network_ping",
            Self::SelfNetworkTraceroute => "self_network_traceroute",
            Self::SelfNetworkTestConnection => "self_network_test_connection",
            Self::SelfNetworkRoute => "self_network_route",
            Self::NetworkGetIpInfo => "network_get_ip_info",
            Self::NetworkListSerialPorts => "network_list_serial_ports",
            Self::KnowledgeSearch => "query_nw_db",
            Self::NetworkPacketAnalyze => "network_packet_analyze",
            Self::NetworkPacketPrepare => "network_packet_prepare",
            Self::NetworkPacketSafety => "network_packet_safety",
            Self::SelfNetworkNwdiag => "self_network_nwdiag",
            Self::SelfNetworkPortDiagram => "self_network_port_diagram",
            Self::ValidateCiscoConfig => "validate_cisco_config",
        }
    }

    pub fn parse(tool: &str) -> CoreResult<Self> {
        match tool {
            "get_state" => Ok(Self::GetState),
            "fetch_config" => Ok(Self::FetchConfig),
            "fetch_routing" => Ok(Self::FetchRouting),
            "fetch_arp" => Ok(Self::FetchArp),
            "network_show" => Ok(Self::NetworkShow),
            "self_network_ping" => Ok(Self::SelfNetworkPing),
            "self_network_traceroute" => Ok(Self::SelfNetworkTraceroute),
            "self_network_test_connection" | "self_network_test_net_connection" => {
                Ok(Self::SelfNetworkTestConnection)
            }
            "self_network_route" => Ok(Self::SelfNetworkRoute),
            "network_get_ip_info" => Ok(Self::NetworkGetIpInfo),
            "network_list_serial_ports" => Ok(Self::NetworkListSerialPorts),
            "query_nw_db" | "network_query_nw_db" | "query_rag" => Ok(Self::KnowledgeSearch),
            "network_packet_analyze" => Ok(Self::NetworkPacketAnalyze),
            "network_packet_prepare" => Ok(Self::NetworkPacketPrepare),
            "network_packet_safety" => Ok(Self::NetworkPacketSafety),
            "self_network_nwdiag" => Ok(Self::SelfNetworkNwdiag),
            "self_network_port_diagram" => Ok(Self::SelfNetworkPortDiagram),
            "validate_cisco_config" => Ok(Self::ValidateCiscoConfig),
            _ => Err(CoreError::not_found(format!(
                "tool is not available in the portable read-only registry: {tool}"
            ))),
        }
    }
}

/// Public metadata for a tool. It never contains target credentials.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReadOnlyToolDescriptor {
    pub id: String,
    pub read_only: bool,
}

pub trait CredentialedReadOnlyTransport: Send + Sync {
    fn execute_read_only(
        &self,
        target: &RegisteredDevice,
        credentials: &DeviceCredentials,
        tool: ReadOnlyDeviceTool,
        args: &Value,
    ) -> CoreResult<String>;
}

impl<T: CredentialedReadOnlyTransport + ?Sized> CredentialedReadOnlyTransport
    for std::sync::Arc<T>
{
    fn execute_read_only(
        &self,
        target: &RegisteredDevice,
        credentials: &DeviceCredentials,
        tool: ReadOnlyDeviceTool,
        args: &Value,
    ) -> CoreResult<String> {
        (**self).execute_read_only(target, credentials, tool, args)
    }
}

/// An allow-listed inventory. Call `from_json` with only public device fields;
/// unknown JSON fields (including legacy embedded credentials) are discarded.
#[derive(Debug, Clone, Default)]
pub struct ReadOnlyToolRegistry {
    devices: Vec<RegisteredDevice>,
}

impl ReadOnlyToolRegistry {
    pub fn new(devices: Vec<RegisteredDevice>) -> CoreResult<Self> {
        if devices
            .iter()
            .any(|device| device.hostname.trim().is_empty())
        {
            return Err(CoreError::invalid_input(
                "registered device hostname cannot be empty",
            ));
        }
        Ok(Self { devices })
    }

    pub fn from_json(json: &str) -> CoreResult<Self> {
        let devices: Vec<RegisteredDevice> = serde_json::from_str(json).map_err(|error| {
            CoreError::invalid_input(format!("invalid device registry: {error}"))
        })?;
        Self::new(devices)
    }

    pub fn devices(&self) -> &[RegisteredDevice] {
        &self.devices
    }

    pub fn tools(&self) -> Vec<ReadOnlyToolDescriptor> {
        let mut tools: Vec<_> = [
            ReadOnlyDeviceTool::GetState,
            ReadOnlyDeviceTool::FetchConfig,
            ReadOnlyDeviceTool::FetchRouting,
            ReadOnlyDeviceTool::FetchArp,
            ReadOnlyDeviceTool::NetworkShow,
            ReadOnlyDeviceTool::SelfNetworkPing,
            ReadOnlyDeviceTool::SelfNetworkTraceroute,
            ReadOnlyDeviceTool::SelfNetworkTestConnection,
            ReadOnlyDeviceTool::SelfNetworkRoute,
            ReadOnlyDeviceTool::NetworkGetIpInfo,
            ReadOnlyDeviceTool::NetworkListSerialPorts,
            ReadOnlyDeviceTool::KnowledgeSearch,
            ReadOnlyDeviceTool::NetworkPacketAnalyze,
            ReadOnlyDeviceTool::NetworkPacketPrepare,
            ReadOnlyDeviceTool::NetworkPacketSafety,
            ReadOnlyDeviceTool::SelfNetworkNwdiag,
            ReadOnlyDeviceTool::SelfNetworkPortDiagram,
            ReadOnlyDeviceTool::ValidateCiscoConfig,
        ]
        .into_iter()
        .map(|tool| ReadOnlyToolDescriptor {
            id: tool.as_str().into(),
            read_only: true,
        })
        .collect();
        tools.extend(
            [
                "network_query_nw_db",
                "query_rag",
                "query_state",
                "diff_state",
                "self_network_test_net_connection",
            ]
            .into_iter()
            .map(|id| ReadOnlyToolDescriptor {
                id: id.into(),
                read_only: true,
            }),
        );
        tools
    }

    /// Executes a single read-only device tool against a registered device.
    /// Writes and unregistered destinations are rejected before transport use.
    pub fn execute<T: CredentialedReadOnlyTransport + ?Sized>(
        &self,
        transport: &T,
        tool_id: &str,
        target_id: &str,
        args: &Value,
        credentials: &DeviceCredentials,
    ) -> CoreResult<ToolResult> {
        let tool = ReadOnlyDeviceTool::parse(tool_id)?;
        let mut resolved_args = args.clone();
        if matches!(
            tool,
            ReadOnlyDeviceTool::SelfNetworkPing
                | ReadOnlyDeviceTool::SelfNetworkTraceroute
                | ReadOnlyDeviceTool::SelfNetworkTestConnection
        ) {
            if let Some(host) = args.get("host").and_then(Value::as_str) {
                let matches = self
                    .devices
                    .iter()
                    .filter(|device| {
                        device.hostname.trim().eq_ignore_ascii_case(host.trim())
                            || device.id.as_deref() == Some(host.trim())
                    })
                    .collect::<Vec<_>>();
                if matches.len() > 1 {
                    return Err(CoreError::invalid_input(
                        "registered diagnostic target is ambiguous",
                    ));
                }
                if let Some(device) = matches.first() {
                    let ip = device
                        .ip
                        .as_deref()
                        .filter(|ip| !ip.trim().is_empty())
                        .ok_or_else(|| {
                            CoreError::invalid_input(
                                "registered diagnostic target has no IP address",
                            )
                        })?;
                    let ip = ip.trim().parse::<std::net::IpAddr>().map_err(|_| {
                        CoreError::invalid_input(
                            "registered diagnostic target has an invalid IP address; DNS lookup is disabled for registered devices",
                        )
                    })?;
                    resolved_args["host"] = ip.to_string().into();
                }
            }
        }
        let args = &resolved_args;
        validate_tool_args(tool, args)?;
        if tool == ReadOnlyDeviceTool::GetState
            && args["resource"] == "ndp"
            && args["device"] == "localhost"
            && target_id != "localhost"
        {
            return Err(CoreError::invalid_input(
                "NDP target does not match requested localhost",
            ));
        }
        let local_ndp = tool == ReadOnlyDeviceTool::GetState
            && args["resource"] == "ndp"
            && target_id == "localhost";
        if local_ndp
            && (target_id != "localhost"
                || args["device"]
                    .as_str()
                    .is_some_and(|device| device != "localhost"))
        {
            return Err(CoreError::invalid_input(
                "NDP observation is supported only on localhost",
            ));
        }
        let target = if is_local_tool_id(tool_id) || local_ndp {
            RegisteredDevice {
                id: None,
                hostname: target_id.to_owned(),
                ip: None,
                device_type: None,
            }
        } else {
            self.devices
                .iter()
                .find(|device| {
                    device.id.as_deref() == Some(target_id)
                        || device.hostname == target_id
                        || device.ip.as_deref() == Some(target_id)
                })
                .cloned()
                .ok_or_else(|| CoreError::not_found("device target is not registered"))?
        };
        let output = transport
            .execute_read_only(&target, credentials, tool, args)
            .map_err(|e| CoreError::protocol(e.to_string()))?;
        Ok(ToolResult {
            success: true,
            output,
        })
    }
}

fn validate_tool_args(tool: ReadOnlyDeviceTool, args: &Value) -> CoreResult<()> {
    if !args.is_object() {
        return Err(CoreError::invalid_input(
            "tool arguments must be a JSON object",
        ));
    }
    if matches!(
        tool,
        ReadOnlyDeviceTool::SelfNetworkPing
            | ReadOnlyDeviceTool::SelfNetworkTraceroute
            | ReadOnlyDeviceTool::SelfNetworkTestConnection
    ) {
        let host = args
            .get("host")
            .and_then(Value::as_str)
            .ok_or_else(|| CoreError::invalid_input("network diagnostic requires a host"))?;
        if host.is_empty()
            || host.len() > 255
            || host.starts_with('-')
            || !host
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ".-:%".contains(ch))
        {
            return Err(CoreError::invalid_input(
                "host must be a DNS name or IP address",
            ));
        }
        if tool == ReadOnlyDeviceTool::SelfNetworkTestConnection {
            if args
                .get("protocol")
                .is_some_and(|p| p.as_str().is_none_or(|p| !p.eq_ignore_ascii_case("tcp")))
            {
                return Err(CoreError::invalid_input("port check supports TCP only"));
            }
            let port = args
                .get("port")
                .and_then(Value::as_u64)
                .ok_or_else(|| CoreError::invalid_input("connection test requires a port"))?;
            if !(1..=65535).contains(&port) {
                return Err(CoreError::invalid_input("port must be between 1 and 65535"));
            }
        }
    } else if tool == ReadOnlyDeviceTool::NetworkShow {
        let command = args
            .get("command")
            .and_then(Value::as_str)
            .ok_or_else(|| CoreError::invalid_input("network_show requires a command"))?;
        let normalized = command.trim();
        let lower = normalized.to_ascii_lowercase();
        if !lower.starts_with("show ")
            || normalized.len() > 256
            || normalized
                .chars()
                .any(|ch| ch.is_control() || ";|&$`()<>\\\"'".contains(ch))
        {
            return Err(CoreError::invalid_input(
                "network_show accepts one bounded read-only show command",
            ));
        }
    } else if tool == ReadOnlyDeviceTool::NetworkPacketAnalyze {
        let frame = args
            .get("frame_hex")
            .or_else(|| args.get("frameHex"))
            .and_then(Value::as_str)
            .ok_or_else(|| CoreError::invalid_input("network_packet_analyze requires frame_hex"))?;
        if frame.len() > 3_072 {
            return Err(CoreError::invalid_input(
                "frame_hex exceeds the portable packet-analysis limit",
            ));
        }
    } else if matches!(
        tool,
        ReadOnlyDeviceTool::NetworkPacketPrepare | ReadOnlyDeviceTool::NetworkPacketSafety
    ) {
        if serde_json::to_vec(args).map_or(usize::MAX, |encoded| encoded.len()) > 8_192 {
            return Err(CoreError::invalid_input(
                "packet request exceeds the portable packet-worker limit",
            ));
        }
    } else if tool == ReadOnlyDeviceTool::SelfNetworkNwdiag {
        if args
            .get("schema")
            .or_else(|| args.get("nwdiag"))
            .and_then(Value::as_str)
            .is_none_or(|schema| schema.is_empty() || schema.len() > 128 * 1024)
        {
            return Err(CoreError::invalid_input(
                "nwdiag schema must contain 1–131,072 characters",
            ));
        }
    } else if tool == ReadOnlyDeviceTool::SelfNetworkPortDiagram {
        if serde_json::to_vec(args).map_or(usize::MAX, |encoded| encoded.len()) > 128 * 1024 {
            return Err(CoreError::invalid_input(
                "port diagram spec exceeds the portable limit",
            ));
        }
    } else if tool == ReadOnlyDeviceTool::ValidateCiscoConfig {
        if args
            .get("config")
            .and_then(Value::as_str)
            .is_none_or(|config| config.is_empty() || config.len() > 512 * 1024)
        {
            return Err(CoreError::invalid_input(
                "config must contain 1–524,288 characters",
            ));
        }
    } else if args.get("command").is_some() {
        return Err(CoreError::invalid_input(
            "command override is not accepted for this tool",
        ));
    }
    Ok(())
}

pub fn is_local_tool_id(tool_id: &str) -> bool {
    let Ok(tool) = ReadOnlyDeviceTool::parse(tool_id) else {
        return false;
    };
    matches!(
        tool,
        ReadOnlyDeviceTool::SelfNetworkPing
            | ReadOnlyDeviceTool::SelfNetworkTraceroute
            | ReadOnlyDeviceTool::SelfNetworkTestConnection
            | ReadOnlyDeviceTool::SelfNetworkRoute
            | ReadOnlyDeviceTool::NetworkGetIpInfo
            | ReadOnlyDeviceTool::NetworkListSerialPorts
            | ReadOnlyDeviceTool::KnowledgeSearch
            | ReadOnlyDeviceTool::NetworkPacketAnalyze
            | ReadOnlyDeviceTool::NetworkPacketPrepare
            | ReadOnlyDeviceTool::NetworkPacketSafety
            | ReadOnlyDeviceTool::SelfNetworkNwdiag
            | ReadOnlyDeviceTool::SelfNetworkPortDiagram
            | ReadOnlyDeviceTool::ValidateCiscoConfig
    )
}
