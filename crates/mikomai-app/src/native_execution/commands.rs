use super::host::host_tool_for;
use super::{connection_for, device, execute_stored_state_for};
use crate::error::{AppError, AppResult};
use serde_json::{json, Value};
use tokio::sync::watch;

pub fn execute_tool_for(
    service: &crate::MikomaiService,
    tool: &str,
    target: &Value,
    args: &Value,
) -> AppResult<String> {
    let (_send, default) = watch::channel(false);
    let mut cancel = crate::scheduling::current_cancellation().unwrap_or(default);
    if tool == "self_network_nwdiag" {
        let schema = args
            .get("schema")
            .or_else(|| args.get("nwdiag"))
            .and_then(Value::as_str)
            .ok_or_else(|| AppError::invalid_input("nwdiag schema is required"))?;
        let svg = mikomai_topology::render_nwdiag_svg(schema)?;
        use base64::Engine;
        return Ok(format!(
            "__PORTABLE_ARTIFACT__![Network Diagram](data:image/svg+xml;base64,{})",
            base64::engine::general_purpose::STANDARD.encode(svg)
        ));
    }
    if tool == "self_network_port_diagram" {
        let spec_value = args.get("spec").unwrap_or(args);
        let mut spec: mikomai_topology::port_diagram::PortDiagramSpec =
            serde_json::from_value(spec_value.clone())
                .map_err(|e| AppError::invalid_input(format!("invalid port diagram spec: {e}")))?;
        let mut candidates = Vec::<String>::new();
        if let Some(h) = spec.hostname.as_deref().filter(|s| !s.trim().is_empty()) {
            candidates.push(h.to_owned());
        }
        if let Some(id) = target["id"].as_str().filter(|s| !s.trim().is_empty()) {
            candidates.push(id.to_owned());
        }
        if let Some(h) = target["hostname"].as_str().filter(|s| !s.trim().is_empty()) {
            candidates.push(h.to_owned());
        }
        let candidate_refs: Vec<&str> = candidates.iter().map(String::as_str).collect();
        let needs_model = spec
            .model
            .as_deref()
            .map(str::trim)
            .is_none_or(str::is_empty);
        let needs_hostname = spec
            .hostname
            .as_deref()
            .map(str::trim)
            .is_none_or(str::is_empty);
        if (needs_model || needs_hostname) && !candidate_refs.is_empty() {
            if let Some((device_name, info)) =
                super::version::latest_system_info_for(service, &candidate_refs)
            {
                if needs_model {
                    spec.model = info.model;
                }
                if needs_hostname {
                    spec.hostname = info.hostname.or(Some(device_name));
                }
            }
        }
        // Hydrate/enrich Yamaha physical sub-ports, IP addresses, and descriptions
        // from the latest raw `interfaces` observation stored in the graph DB.
        if !candidate_refs.is_empty() {
            if let Some(raw_if) =
                super::version::latest_interfaces_raw_for(service, &candidate_refs)
            {
                super::version::hydrate_yamaha_port_spec(&mut spec, &raw_if);
            }
        }
        let user_catalog = service.data_dir().map(|d| d.join("port_layouts.json"));
        let svg = mikomai_topology::port_diagram::render_port_diagram_svg_with_user_file(
            &spec,
            user_catalog.as_deref(),
        )
        .map_err(|e| AppError::invalid_input(e.to_string()))?;
        use base64::Engine;
        return Ok(format!(
            "__PORTABLE_ARTIFACT__![ポート収容図](data:image/svg+xml;base64,{})",
            base64::engine::general_purpose::STANDARD.encode(svg)
        ));
    }
    if tool == "validate_cisco_config" {
        let mut request = args.clone();
        request["op"] = json!("config_validate");
        request["timeout"] = json!(30);
        let result = service.run(super::pool_for(service)?.next().execute(
            request,
            &[],
            cancel,
        ))??;
        if result.status != "completed" {
            return Err(AppError::internal(result.payload.to_string()));
        }
        return Ok(result.payload.to_string());
    }
    if matches!(tool, "query_state" | "diff_state") {
        return execute_stored_state_for(service, tool, args).map(|value| value.to_string());
    }
    if tool.starts_with("self_network_")
        || matches!(tool, "network_get_ip_info" | "network_list_serial_ports")
    {
        return host_tool_for(service, tool, args);
    }
    let name = target["id"]
        .as_str()
        .or_else(|| target["hostname"].as_str())
        .ok_or_else(|| AppError::invalid_input("target missing"))?;
    let connection = connection_for(service, name)?;
    if matches!(tool, "snmp_get" | "snmp_walk") {
        return crate::snmp_service::execute_snmp_tool(service, tool, &connection, args);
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
            return crate::snmp_service::execute_snmp_tool(
                service,
                "snmp_walk",
                &connection,
                &snmp_args,
            );
        }
    }
    let commands = match tool {
        "network_show" => vec![args["command"]
            .as_str()
            .ok_or_else(|| AppError::invalid_input("show command missing"))?
            .to_owned()],
        "fetch_config" => vec![show_config(&connection).into()],
        "fetch_routing" => routing_commands(&connection, args),
        "fetch_arp" => vec![arp_command(&connection).into()],
        "get_state" => resource_commands(resource, &connection, args)?,
        _ => return Err(AppError::internal("unsupported read-only tool")),
    };
    let result = match service.run(device(
        service,
        &connection,
        "show",
        json!(commands),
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
                    if let Ok(output) = crate::snmp_service::execute_snmp_tool(
                        service,
                        "snmp_walk",
                        &connection,
                        &snmp_args,
                    ) {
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
                if let Ok(output) = crate::snmp_service::execute_snmp_tool(
                    service,
                    "snmp_walk",
                    &connection,
                    &snmp_args,
                ) {
                    return Ok(output);
                }
            }
        }
        return Err(AppError::internal(result.payload.to_string()));
    }
    let output = sanitize_terminal_output(result.payload["output"].as_str().unwrap_or(""));
    if resource == "cpu" {
        return cpu_usage(&output).map(|v| json!({"usage":v}).to_string());
    }
    if resource == "dhcp_relay" {
        return Ok(extract_config_interface_sections(&output));
    }
    Ok(output)
}
pub(crate) fn show_config(connection: &Value) -> &str {
    mikomai_vendors::driver_for_device_type(connection["deviceType"].as_str().unwrap_or(""))
        .show_config_command()
}
pub(crate) fn arp_command(connection: &Value) -> &str {
    mikomai_vendors::driver_for_device_type(connection["deviceType"].as_str().unwrap_or(""))
        .arp_command()
}
pub(crate) fn ndp_command(connection: &Value) -> &str {
    mikomai_vendors::driver_for_device_type(connection["deviceType"].as_str().unwrap_or(""))
        .ndp_command()
}
pub(crate) fn routing_commands(connection: &Value, args: &Value) -> Vec<String> {
    let family = args
        .get("family")
        .or_else(|| args.get("ip_version"))
        .or_else(|| args.get("protocol"))
        .and_then(Value::as_str);
    mikomai_vendors::driver_for_device_type(connection["deviceType"].as_str().unwrap_or(""))
        .routing_commands(family)
}
pub(crate) fn tunnel_commands(connection: &Value) -> Vec<String> {
    mikomai_vendors::driver_for_device_type(connection["deviceType"].as_str().unwrap_or(""))
        .tunnel_commands()
}
pub(crate) fn cpu_command(connection: &Value) -> &str {
    mikomai_vendors::driver_for_device_type(connection["deviceType"].as_str().unwrap_or(""))
        .cpu_command()
}
pub(crate) fn version_command(connection: &Value) -> &str {
    let device_type = connection["deviceType"]
        .as_str()
        .unwrap_or("")
        .to_ascii_lowercase();
    if device_type.contains("yamaha") {
        "show environment"
    } else {
        "show version"
    }
}
pub(super) fn resource_commands(
    resource: &str,
    connection: &Value,
    args: &Value,
) -> AppResult<Vec<String>> {
    if resource == "interfaces" {
        return crate::native_features::interface_commands(
            connection["deviceType"].as_str().unwrap_or(""),
            args["interface"].as_str(),
        );
    }
    if resource == "routes" {
        return Ok(routing_commands(connection, args));
    }
    if resource == "tunnel" {
        return Ok(tunnel_commands(connection));
    }
    Ok(vec![resource_command(resource, connection, args)?])
}
pub(super) fn resource_command(
    resource: &str,
    connection: &Value,
    args: &Value,
) -> AppResult<String> {
    if resource == "interfaces" {
        return crate::native_features::interface_command(
            connection["deviceType"].as_str().unwrap_or(""),
            args["interface"].as_str(),
        );
    }
    let device_type = connection["deviceType"].as_str().unwrap_or("");
    Ok(match resource {
        "config" => show_config(connection),
        "routes" => "show ip route",
        "arp" => arp_command(connection),
        "ndp" => ndp_command(connection),
        "interfaces" => "show interfaces",
        "lldp" => "show lldp neighbors detail",
        "mac_table" | "mac_entry" => {
            mikomai_vendors::driver_for_device_type(device_type).mac_table_command()
        }
        "system" => version_command(connection),
        "bgp" => "show ip bgp summary",
        "ospf" => "show ip ospf",
        "ospf_neighbor" => "show ip ospf neighbor detail",
        "cpu" => cpu_command(connection),
        "isis" => "show isis neighbors detail",
        "bfd" => "show bfd neighbors details",
        "vrrp" => "show vrrp",
        "lacp" => "show lacp neighbor",
        "tunnel" => mikomai_vendors::driver_for_device_type(device_type).tunnel_command(),
        "routing_policy" => "show route-map",
        "prefix_set" => "show ip prefix-list",
        "policy_forwarding" => "show ip policy",
        "acl_entry" => "show access-lists",
        "acl_binding" => "show ip interface",
        "nat" => "show ip nat translations verbose",
        "dhcp_relay" => show_config(connection),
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
        _ => {
            return Err(AppError::invalid_input(format!(
                "unsupported device resource: {resource}"
            )))
        }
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
/// Remove terminal escape/control sequences (cursor moves, screen clears, ANSI
/// colors) from device output while preserving line breaks and tabs.
pub(super) fn sanitize_terminal_output(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' {
            match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    // CSI: parameter/intermediate bytes followed by final byte 0x40..=0x7e.
                    for next in chars.by_ref() {
                        if ('\u{40}'..='\u{7e}').contains(&next) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    chars.next();
                    // OSC: terminated by BEL or ST (ESC \).
                    while let Some(next) = chars.next() {
                        if next == '\u{07}' {
                            break;
                        }
                        if next == '\u{1b}' && chars.peek() == Some(&'\\') {
                            chars.next();
                            break;
                        }
                    }
                }
                Some(_) => {
                    chars.next();
                }
                None => {}
            }
        } else if ch == '\n' || ch == '\t' || !ch.is_control() {
            out.push(ch);
        }
    }
    out
}

pub(crate) fn cpu_usage(text: &str) -> AppResult<f64> {
    for pattern in [
        r"(?i)cpu\s+utilization[^\n:]*:\s*(\d+(?:\.\d+)?)\s*%",
        r"(?i)cpu[^\n]*?\b(\d+(?:\.\d+)?)\s*(?:%|percent)",
    ] {
        let re = regex::Regex::new(pattern).map_err(|e| AppError::internal(e.to_string()))?;
        if let Some(value) = re
            .captures(text)
            .and_then(|c| c.get(1))
            .and_then(|n| n.as_str().parse::<f64>().ok())
            .filter(|n| n.is_finite() && (0.0..=100.0).contains(n))
        {
            return Ok(value);
        }
    }
    Err(AppError::internal(
        "CPU usage was not present in device output",
    ))
}
/// Locally extracts `interface ...` configuration sections (replaces device-side
/// `| section interface` piping). Falls back to the original output if no
/// interface section headers match (e.g. non-IOS config syntax).
pub(crate) fn extract_config_interface_sections(config: &str) -> String {
    let mut extracted = Vec::<&str>::new();
    let mut in_section = false;
    for line in config.lines() {
        let trimmed = line.trim_start();
        let is_indented = line.starts_with(' ') || line.starts_with('\t');
        let is_interface_header = !is_indented
            && trimmed
                .to_ascii_lowercase()
                .starts_with("interface ");
        if is_interface_header {
            in_section = true;
            extracted.push(line);
        } else if in_section {
            if trimmed.is_empty() || trimmed == "!" || !is_indented {
                in_section = false;
                if trimmed == "!" {
                    extracted.push(line);
                }
            } else {
                extracted.push(line);
            }
        }
    }
    if extracted.is_empty() {
        config.to_owned()
    } else {
        extracted.join("\n")
    }
}

fn is_junos_device_type(device_type: &str) -> bool {
    let normalized = device_type.to_ascii_lowercase();
    normalized.contains("juniper") || normalized.contains("junos")
}

pub(super) fn validate_show(commands: &Value) -> AppResult<()> {
    validate_show_for_device(commands, "")
}

pub(super) fn validate_show_for_device(commands: &Value, device_type: &str) -> AppResult<()> {
    let commands = commands
        .as_array()
        .filter(|v| !v.is_empty())
        .ok_or_else(|| AppError::invalid_input("show commands missing"))?;
    let allow_junos_no_more = is_junos_device_type(device_type);
    for value in commands {
        let command = value
            .as_str()
            .ok_or_else(|| AppError::invalid_input("show command invalid"))?;
        let mut pipe_parts = command.split('|');
        let _base = pipe_parts.next();
        let pipes: Vec<&str> = pipe_parts.collect();
        let invalid_pipe = if allow_junos_no_more {
            pipes.len() > 1
                || pipes
                    .first()
                    .is_some_and(|filter| !filter.trim().eq_ignore_ascii_case("no-more"))
        } else {
            !pipes.is_empty()
        };
        if !command.trim().to_ascii_lowercase().starts_with("show ")
            || command.len() > 2048
            || command
                .chars()
                .any(|c| c.is_control() || ";&<>`$\\".contains(c))
            || invalid_pipe
        {
            return Err(AppError::internal(
                "only a single bounded read-only show command is allowed",
            ));
        }
    }
    Ok(())
}
