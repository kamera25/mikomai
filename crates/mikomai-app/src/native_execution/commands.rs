use super::host::host_tool;
use super::{connection, device, execute_stored_state, pool};
use serde_json::{json, Value};
use tokio::sync::watch;

pub fn execute_tool(tool: &str, target: &Value, args: &Value) -> Result<String, String> {
    let (_send, default) = watch::channel(false);
    let mut cancel = crate::scheduling::current_cancellation().unwrap_or(default);
    if matches!(
        tool,
        "validate_cisco_config" | "convert_cisco_config" | "self_network_nwdiag"
    ) {
        let mut request = args.clone();
        request["op"] = json!(match tool {
            "validate_cisco_config" => "config_validate",
            "convert_cisco_config" => "config_convert",
            _ => "nwdiag_render",
        });
        request["timeout"] = json!(30);
        let result =
            crate::shared_service().run(pool()?.next().execute(request, &[], cancel))??;
        if result.status != "completed" {
            return Err(result.payload.to_string());
        }
        if let Some(svg) = result.payload["svg"].as_str() {
            use base64::Engine;
            return Ok(format!(
                "__PORTABLE_ARTIFACT__![Network Diagram](data:image/svg+xml;base64,{})",
                base64::engine::general_purpose::STANDARD.encode(svg)
            ));
        }
        return Ok(result.payload.to_string());
    }
    if matches!(tool, "query_state" | "diff_state") {
        return execute_stored_state(tool, args).map(|value| value.to_string());
    }
    if tool.starts_with("self_network_")
        || matches!(tool, "network_get_ip_info" | "network_list_serial_ports")
    {
        return host_tool(tool, args);
    }
    let name = target["id"]
        .as_str()
        .or_else(|| target["hostname"].as_str())
        .ok_or("target missing")?;
    let connection = connection(name)?;
    if matches!(tool, "snmp_get" | "snmp_walk") {
        return crate::snmp_service::execute_snmp_tool(tool, &connection, args);
    }
    let resource = args["resource"].as_str().unwrap_or("");
    let prefer_snmp = args["transport"]
        .as_str()
        .is_some_and(|t| t.eq_ignore_ascii_case("snmp"))
        || args["protocol"]
            .as_str()
            .is_some_and(|t| t.eq_ignore_ascii_case("snmp"));
    if prefer_snmp {
        if let Some(oid) = crate::snmp_service::resource_to_snmp_oid(resource) {
            let mut snmp_args = args.clone();
            snmp_args["oid"] = json!(oid);
            return crate::snmp_service::execute_snmp_tool("snmp_walk", &connection, &snmp_args);
        }
    }
    let command = match tool {
        "network_show" => args["command"]
            .as_str()
            .ok_or("show command missing")?
            .to_owned(),
        "fetch_config" => show_config(&connection).into(),
        "fetch_routing" => "show ip route".into(),
        "fetch_arp" => arp_command(&connection).into(),
        "get_state" => resource_command(resource, &connection, args)?,
        _ => return Err("unsupported read-only tool".into()),
    };
    let result = match crate::shared_service().run(device(
        &connection,
        "show",
        json!([command]),
        60.,
        args["watch_run"].as_bool().unwrap_or(false),
        &mut cancel,
    )) {
        Ok(Ok(res)) => res,
        Ok(Err(err)) | Err(err) => {
            // Fall back to SNMP for supported resources when SSH/Telnet fails and SNMP is enabled.
            if connection["snmp"]["enabled"].as_bool() == Some(true) {
                if let Some(oid) = crate::snmp_service::resource_to_snmp_oid(resource) {
                    let mut snmp_args = args.clone();
                    snmp_args["oid"] = json!(oid);
                    if let Ok(output) =
                        crate::snmp_service::execute_snmp_tool("snmp_walk", &connection, &snmp_args)
                    {
                        return Ok(output);
                    }
                }
            }
            return Err(err);
        }
    };
    if result.status != "completed" {
        if connection["snmp"]["enabled"].as_bool() == Some(true) {
            if let Some(oid) = crate::snmp_service::resource_to_snmp_oid(resource) {
                let mut snmp_args = args.clone();
                snmp_args["oid"] = json!(oid);
                if let Ok(output) =
                    crate::snmp_service::execute_snmp_tool("snmp_walk", &connection, &snmp_args)
                {
                    return Ok(output);
                }
            }
        }
        return Err(result.payload.to_string());
    }
    let output = result.payload["output"].as_str().unwrap_or("").to_owned();
    if resource == "cpu" {
        return cpu_usage(&output).map(|v| json!({"usage":v}).to_string());
    }
    Ok(output)
}
pub(crate) fn show_config(connection: &Value) -> &str {
    match crate::native_features::canonical_device_id(
        connection["deviceType"].as_str().unwrap_or(""),
    )
    .as_str()
    {
        "juniper_junos" => "show configuration",
        "yamaha" => "show config",
        _ => "show running-config",
    }
}
pub(crate) fn arp_command(connection: &Value) -> &str {
    let kind = connection["deviceType"].as_str().unwrap_or("");
    if kind.contains("juniper") || kind.contains("yamaha") {
        "show arp"
    } else {
        "show ip arp"
    }
}
pub(crate) fn cpu_command(connection: &Value) -> &str {
    let kind = connection["deviceType"].as_str().unwrap_or("");
    if kind.contains("juniper") {
        "show system processes extensive | match CPU"
    } else if kind.contains("arista") {
        "show processes top once"
    } else if kind.contains("yamaha") {
        "show status cpu"
    } else if kind.contains("furukawa") || kind.contains("fitel") {
        "show cpu"
    } else {
        "show processes cpu"
    }
}
pub(super) fn resource_command(
    resource: &str,
    connection: &Value,
    args: &Value,
) -> Result<String, String> {
    if resource == "interfaces" {
        return crate::native_features::interface_command(
            connection["deviceType"].as_str().unwrap_or(""),
            args["interface"].as_str(),
        );
    }
    Ok(match resource {
        "config" => show_config(connection),
        "routes" => "show ip route",
        "arp" => arp_command(connection),
        "ndp" => "show ipv6 neighbors",
        "interfaces" => "show interfaces",
        "lldp" => "show lldp neighbors detail",
        "mac_table" | "mac_entry" => "show mac address-table",
        "system" => "show version",
        "bgp" => "show ip bgp summary",
        "ospf" => "show ip ospf",
        "ospf_neighbor" => "show ip ospf neighbor detail",
        "cpu" => cpu_command(connection),
        "isis" => "show isis neighbors detail",
        "bfd" => "show bfd neighbors details",
        "vrrp" => "show vrrp",
        "lacp" => "show lacp neighbor",
        "tunnel" => "show interfaces tunnel",
        "routing_policy" => "show route-map",
        "prefix_set" => "show ip prefix-list",
        "policy_forwarding" => "show ip policy",
        "acl_entry" => "show access-lists",
        "acl_binding" => "show ip interface",
        "nat" => "show ip nat translations verbose",
        "dhcp_relay" => "show running-config | section interface",
        "qos" => "show policy-map",
        "qos_interface" => "show policy-map interface",
        "pim" => "show ip pim interface",
        "igmp" => "show ip igmp groups detail",
        "mpls" => "show mpls forwarding-table",
        "dns_server" => "show hosts",
        "syslog_server" => "show logging",
        "aaa_server" => "show aaa servers",
        "snmp" => "show snmp",
        "telemetry_subscription" => "show telemetry ietf subscription all",
        "platform_component" => "show inventory",
        "ipsec_connection" => "show crypto ipsec sa",
        "ike_sa" => "show crypto ikev2 sa detail",
        _ => return Err(format!("unsupported device resource: {resource}")),
    }
    .to_owned()
        + if resource == "interfaces" {
            args["interface"]
                .as_str()
                .filter(|s| {
                    !s.is_empty()
                        && s.chars()
                            .all(|c| c.is_ascii_alphanumeric() || "/.-:".contains(c))
                })
                .map(|s| format!(" {s}"))
                .unwrap_or_default()
        } else {
            String::new()
        }
        .as_str())
}
pub(crate) fn cpu_usage(text: &str) -> Result<f64, String> {
    for pattern in [
        r"(?i)cpu\s+utilization[^\n:]*:\s*(\d+(?:\.\d+)?)\s*%",
        r"(?i)cpu[^\n]*?\b(\d+(?:\.\d+)?)\s*(?:%|percent)",
    ] {
        let re = regex::Regex::new(pattern).map_err(|e| e.to_string())?;
        if let Some(value) = re
            .captures(text)
            .and_then(|c| c.get(1))
            .and_then(|n| n.as_str().parse::<f64>().ok())
            .filter(|n| n.is_finite() && (0.0..=100.0).contains(n))
        {
            return Ok(value);
        }
    }
    Err("CPU usage was not present in device output".into())
}
pub(super) fn validate_show(commands: &Value) -> Result<(), String> {
    let commands = commands
        .as_array()
        .filter(|v| !v.is_empty())
        .ok_or("show commands missing")?;
    for value in commands {
        let command = value.as_str().ok_or("show command invalid")?;
        if !command.trim().to_ascii_lowercase().starts_with("show ")
            || command.len() > 2048
            || command
                .chars()
                .any(|c| c.is_control() || ";&<>`$\\".contains(c))
            || command.split('|').skip(1).any(|filter| {
                !matches!(
                    filter.split_whitespace().next(),
                    Some("include" | "exclude" | "begin" | "section" | "match" | "count")
                )
            })
        {
            return Err("only a single bounded read-only show command is allowed".into());
        }
    }
    Ok(())
}
