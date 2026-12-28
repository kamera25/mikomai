use super::types::TaskTool;
use crate::error::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

pub const ALLOWED_GET_STATE_RESOURCES: &[&str] = &[
    "config",
    "routes",
    "arp",
    "ndp",
    "interfaces",
    "lldp",
    "mac_table",
    "mac_entry",
    "system",
    "bgp",
    "ospf",
    "ospf_neighbor",
    "cpu",
    "isis",
    "bfd",
    "vrrp",
    "lacp",
    "tunnel",
    "routing_policy",
    "prefix_set",
    "policy_forwarding",
    "acl_entry",
    "acl_binding",
    "nat",
    "dhcp_relay",
    "qos",
    "qos_interface",
    "pim",
    "igmp",
    "mpls",
    "dns_server",
    "syslog_server",
    "aaa_server",
    "snmp",
    "telemetry_subscription",
    "platform_component",
    "ipsec_connection",
    "ike_sa",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TaskStep {
    pub id: String,
    pub tool: TaskTool,
    #[serde(default)]
    pub device: Option<String>,
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub resource: Option<String>,
    #[serde(default)]
    pub interface: Option<String>,
    #[serde(default)]
    pub host: Option<String>,
    #[serde(default)]
    pub destination: Option<String>,
    #[serde(default)]
    pub scope: Option<String>,
    #[serde(default)]
    pub count: Option<u32>,
    #[serde(default)]
    pub size: Option<u32>,
    #[serde(default)]
    pub df: Option<bool>,
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default)]
    pub params: Option<serde_json::Value>,
}

impl TaskStep {
    pub fn empty(id: impl Into<String>, tool: TaskTool) -> Self {
        Self {
            id: id.into(),
            tool,
            device: None,
            command: None,
            resource: None,
            interface: None,
            host: None,
            destination: None,
            scope: None,
            count: None,
            size: None,
            df: None,
            port: None,
            params: None,
        }
    }

    pub fn validate(&self) -> CoreResult<()> {
        if self.id.trim().is_empty() {
            return Err(CoreError::internal("Each step requires a non-empty id"));
        }
        if self.tool.requires_device()
            && self
                .device
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .is_empty()
        {
            return Err(CoreError::internal(format!(
                "step '{}' requires a device",
                self.id
            )));
        }
        match self.tool {
            TaskTool::NetworkShow => {
                let cmd = self
                    .command
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| {
                        CoreError::validation(format!("step '{}' requires a show command", self.id))
                    })?;
                if !is_read_only_show_command(cmd) {
                    return Err(CoreError::validation(format!(
                        "step '{}' command is not permitted (read-only show commands only)",
                        self.id
                    )));
                }
            }
            TaskTool::GetState => {
                let resource = self
                    .resource
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| {
                        CoreError::validation(format!("step '{}' requires a resource", self.id))
                    })?;
                if !ALLOWED_GET_STATE_RESOURCES.contains(&resource) {
                    return Err(CoreError::validation(format!(
                        "step '{}' uses unsupported get_state resource '{}'",
                        self.id, resource
                    )));
                }
            }
            TaskTool::SelfNetworkPing | TaskTool::SelfNetworkTraceroute => {
                let host = self
                    .host
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| {
                        CoreError::validation(format!("step '{}' requires a host", self.id))
                    })?;
                if host.starts_with('-')
                    || !host
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || "._:%-".contains(c))
                {
                    return Err(CoreError::internal(format!(
                        "step '{}' has an invalid host",
                        self.id
                    )));
                }
            }
            TaskTool::SelfNetworkTestConnection => {
                let host = self
                    .host
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| {
                        CoreError::validation(format!("step '{}' requires a host", self.id))
                    })?;
                if host.starts_with('-')
                    || !host
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || "._:%-".contains(c))
                {
                    return Err(CoreError::internal(format!(
                        "step '{}' has an invalid host",
                        self.id
                    )));
                }
                let port = self.port.filter(|p| *p > 0).ok_or_else(|| {
                    CoreError::validation(format!(
                        "step '{}' requires a port in 1..=65535",
                        self.id
                    ))
                })?;
                let _ = port;
            }
            TaskTool::QueryState | TaskTool::DiffState => {
                let params = self
                    .params
                    .as_ref()
                    .and_then(serde_json::Value::as_object)
                    .ok_or_else(|| {
                        CoreError::validation(format!("step '{}' requires object params", self.id))
                    })?;
                let device = params
                    .get("device")
                    .and_then(serde_json::Value::as_str)
                    .or(self.device.as_deref())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| {
                        CoreError::validation(format!("step '{}' requires a device", self.id))
                    })?;
                let resource = params
                    .get("resource")
                    .and_then(serde_json::Value::as_str)
                    .or(self.resource.as_deref())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| {
                        CoreError::validation(format!("step '{}' requires a resource", self.id))
                    })?;
                let _ = (device, resource);
            }
            TaskTool::SelfNetworkRoute => {
                let scope = self.scope.as_deref().unwrap_or("default");
                if !["default", "destination", "table"].contains(&scope) {
                    return Err(CoreError::internal(format!(
                        "step '{}' has an invalid route scope",
                        self.id
                    )));
                }
            }
            TaskTool::FetchConfig
            | TaskTool::FetchRouting
            | TaskTool::FetchArp
            | TaskTool::SelfNetworkNdp
            | TaskTool::NetworkGetIpInfo
            | TaskTool::NetworkListSerialPorts => {}
        }
        Ok(())
    }

    pub fn display_command(&self) -> String {
        match self.tool {
            TaskTool::NetworkShow => self.command.clone().unwrap_or_default(),
            TaskTool::GetState => {
                let resource = self.resource.as_deref().unwrap_or("");
                if let Some(iface) = self.interface.as_deref().filter(|s| !s.is_empty()) {
                    format!("get_state ({resource}: {iface})")
                } else {
                    format!("get_state ({resource})")
                }
            }
            TaskTool::FetchConfig => "fetch_config".into(),
            TaskTool::FetchRouting => "fetch_routing".into(),
            TaskTool::FetchArp => "fetch_arp".into(),
            TaskTool::SelfNetworkPing => {
                format!("ping {}", self.host.as_deref().unwrap_or(""))
            }
            TaskTool::SelfNetworkTraceroute => {
                format!("traceroute {}", self.host.as_deref().unwrap_or(""))
            }
            TaskTool::SelfNetworkRoute => {
                let scope = self.scope.as_deref().unwrap_or("default");
                if let Some(dest) = self.destination.as_deref().filter(|s| !s.is_empty()) {
                    format!("route ({scope}: {dest})")
                } else {
                    format!("route ({scope})")
                }
            }
            TaskTool::SelfNetworkNdp => "ndp".into(),
            TaskTool::NetworkGetIpInfo => "network_get_ip_info".into(),
            TaskTool::NetworkListSerialPorts => "network_list_serial_ports".into(),
            TaskTool::QueryState => {
                format!("query_state ({})", self.resource.as_deref().unwrap_or(""))
            }
            TaskTool::DiffState => {
                format!("diff_state ({})", self.resource.as_deref().unwrap_or(""))
            }
            TaskTool::SelfNetworkTestConnection => {
                format!(
                    "tcp_check {}:{}",
                    self.host.as_deref().unwrap_or(""),
                    self.port.unwrap_or(0)
                )
            }
        }
    }

    pub fn from_recorded_call(
        id: impl Into<String>,
        tool_name: &str,
        target: Option<&str>,
        args: Option<&serde_json::Value>,
    ) -> CoreResult<Self> {
        let mut tool = TaskTool::from_wire_name(tool_name)
            .ok_or_else(|| CoreError::validation(format!("unsupported tool '{tool_name}'")))?;
        let obj = args.and_then(serde_json::Value::as_object);
        let str_arg = |k: &str| {
            obj.and_then(|m| m.get(k))
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        };
        let target_clean = target
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let non_local_target = target_clean
            .as_deref()
            .filter(|t| !t.eq_ignore_ascii_case("localhost"))
            .map(str::to_owned);

        if tool == TaskTool::GetState
            && str_arg("resource").as_deref() == Some("ndp")
            && non_local_target.is_none()
            && str_arg("device").is_none()
        {
            tool = TaskTool::SelfNetworkNdp;
        }

        let mut step = Self::empty(id, tool);
        match tool {
            TaskTool::NetworkShow => {
                step.device = str_arg("device").or(non_local_target);
                step.command = str_arg("command");
            }
            TaskTool::GetState => {
                step.device = str_arg("device").or(non_local_target);
                step.resource = str_arg("resource");
                step.interface = str_arg("interface");
            }
            TaskTool::FetchConfig | TaskTool::FetchRouting | TaskTool::FetchArp => {
                step.device = str_arg("device").or(non_local_target);
            }
            TaskTool::SelfNetworkPing | TaskTool::SelfNetworkTraceroute => {
                step.host = str_arg("host").or(non_local_target);
                step.count = obj
                    .and_then(|m| m.get("count"))
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok());
                step.size = obj
                    .and_then(|m| m.get("size"))
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok());
                step.df = obj
                    .and_then(|m| m.get("df").or_else(|| m.get("dont_fragment")))
                    .and_then(serde_json::Value::as_bool);
            }
            TaskTool::SelfNetworkRoute => {
                step.scope = str_arg("scope").or_else(|| Some("default".into()));
                step.destination = str_arg("destination");
            }
            TaskTool::SelfNetworkNdp
            | TaskTool::NetworkGetIpInfo
            | TaskTool::NetworkListSerialPorts => {}
            TaskTool::SelfNetworkTestConnection => {
                step.host = str_arg("host").or(non_local_target);
                step.port = obj.and_then(|m| m.get("port")).and_then(parse_tcp_port);
            }
            TaskTool::QueryState | TaskTool::DiffState => {
                let mut params = obj.cloned().unwrap_or_default();
                if !params.contains_key("device") {
                    if let Some(dev) = target_clean.clone() {
                        params.insert("device".into(), serde_json::Value::String(dev));
                    }
                }
                step.device = params
                    .get("device")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned);
                step.resource = params
                    .get("resource")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned);
                step.params = Some(serde_json::Value::Object(params));
            }
        }
        step.validate()?;
        Ok(step)
    }

    pub fn execution_signature(&self) -> String {
        serde_json::json!({
            "tool": self.tool,
            "device": self.device,
            "command": self.command,
            "resource": self.resource,
            "interface": self.interface,
            "host": self.host,
            "destination": self.destination,
            "scope": self.scope,
            "count": self.count,
            "size": self.size,
            "df": self.df,
            "port": self.port,
            "params": self.params,
        })
        .to_string()
    }
}

fn parse_tcp_port(value: &serde_json::Value) -> Option<u16> {
    if let Some(n) = value.as_u64() {
        return u16::try_from(n).ok().filter(|p| *p > 0);
    }
    let text = value.as_str()?.trim().to_ascii_lowercase();
    if let Ok(n) = text.parse::<u16>() {
        return (n > 0).then_some(n);
    }
    match text.as_str() {
        "ssh" => Some(22),
        "telnet" => Some(23),
        "dns" => Some(53),
        "http" => Some(80),
        "https" => Some(443),
        "snmp" => Some(161),
        _ => None,
    }
}

/// Guards against config-changing or destructive commands in scheduled tasks.
pub fn is_read_only_show_command(command: &str) -> bool {
    let trimmed = command.trim();
    if trimmed.is_empty()
        || trimmed.contains('\n')
        || trimmed.contains('\r')
        || trimmed.contains(';')
        || trimmed.chars().any(|c| c.is_control())
        || trimmed.contains(['\\', '`', '$', '<', '>'])
    {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    let allowed_prefix = lower.starts_with("show ")
        || lower == "show"
        || lower.starts_with("sh ")
        || lower.starts_with("display ")
        || lower.starts_with("ping ")
        || lower.starts_with("traceroute ");
    if !allowed_prefix {
        return false;
    }
    let forbidden = [
        "conf ",
        "configure",
        "reload",
        "reboot",
        "erase",
        "delete",
        "format",
        "copy ",
        "write ",
        "clear ",
        "debug ",
        "shutdown",
        "no ",
    ];
    !forbidden.iter().any(|word| lower.contains(word))
}
