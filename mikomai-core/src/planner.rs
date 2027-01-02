//! Portable structured planner decision DTO and JSON parser (`PlannerDecision`).
//! Multi-step agent planning orchestration lives in `crate::agent::planner::AgentPlanner`.
use crate::domain::ActionType;
use crate::error::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

const GET_STATE_RESOURCES: &[&str] = &[
    "arp",
    "ndp",
    "routes",
    "interfaces",
    "lldp",
    "mac_table",
    "mac_entry",
    "bgp",
    "ospf",
    "ospf_neighbor",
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
    "system",
    "ipsec_connection",
    "ike_sa",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlannerDecision {
    #[serde(rename = "action_type")]
    pub action: ActionType,
    pub objective: String,
    #[serde(default)]
    pub tool: Option<String>,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default)]
    pub parameters: serde_json::Value,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reason: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub expected_observation: Vec<String>,
    #[serde(default)]
    pub final_answer: Option<String>,
}

impl PlannerDecision {
    pub fn parse(raw: &str) -> CoreResult<Self> {
        let body = extract_json(raw)
            .ok_or_else(|| CoreError::invalid_input("planner did not return a JSON decision"))?;
        let mut value: serde_json::Value = match serde_json::from_str(body) {
            Ok(value) => value,
            Err(error) => {
                let sanitized = sanitize_invalid_json_escapes(body);
                match serde_json::from_str(&sanitized) {
                    Ok(value) => value,
                    Err(_) => {
                        let repaired = repair_planner_json_commas(&sanitized);
                        serde_json::from_str(&repaired).map_err(|_| {
                            CoreError::internal(format!("invalid planner JSON: {error}"))
                        })?
                    }
                }
            }
        };
        if let Some(inner) = value.get("decision").or_else(|| value.get("Decision")) {
            if inner.is_object() {
                value = inner.clone();
            }
        }
        let top_device = value
            .get("device")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned);
        let top_resource = value
            .get("resource")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned);
        let top_command = value
            .get("command")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        // Local models occasionally emit structured final_answer objects/arrays
        // (e.g. per-interface maps) instead of a string. Preserve the content as
        // compact JSON text so downstream presentation can format it safely.
        if let Some(map) = value.as_object_mut() {
            if let Some(answer) = map.get_mut("final_answer") {
                match answer {
                    serde_json::Value::Null | serde_json::Value::String(_) => {}
                    serde_json::Value::Object(obj) if obj.is_empty() => {
                        *answer = serde_json::Value::Null;
                    }
                    serde_json::Value::Array(arr) if arr.is_empty() => {
                        *answer = serde_json::Value::Null;
                    }
                    ref other => {
                        let serialized = serde_json::to_string(other).map_err(|error| {
                            CoreError::internal(format!("invalid final_answer JSON: {error}"))
                        })?;
                        *answer = serde_json::Value::String(serialized);
                    }
                }
            }
        }
        let mut decision: Self = serde_json::from_value(value)
            .map_err(|error| CoreError::internal(format!("invalid planner decision: {error}")))?;
        if decision.objective.trim().is_empty() {
            decision.objective = "処理完了/状態確認".to_string();
        }
        if decision.action == ActionType::Finish {
            decision.reason.clear();
        }
        if !decision.parameters.is_null() && !decision.parameters.is_object() {
            return Err(CoreError::internal(
                "planner decision parameters must be an object or null",
            ));
        }
        // Some local models nest read-only probe tools alongside their arguments.
        // Recover these known tools; the normal allow-list still validates them.
        if matches!(decision.action, ActionType::Observe | ActionType::Verify) {
            let nested = decision
                .parameters
                .get("tool")
                .and_then(serde_json::Value::as_str);
            if decision.tool.is_none()
                && matches!(
                    nested,
                    Some(
                        "self_network_test_connection"
                            | "self_network_test_net_connection"
                            | "self_network_ping"
                            | "self_network_traceroute"
                            | "get_state"
                            | "fetch_config"
                            | "fetch_routing"
                            | "fetch_arp"
                            | "network_show"
                    )
                )
            {
                decision.tool = nested.map(str::to_owned);
                if let Some(map) = decision.parameters.as_object_mut() {
                    map.remove("tool");
                }
            }
            if decision.tool.is_none() {
                let param_resource = decision
                    .parameters
                    .get("resource")
                    .and_then(serde_json::Value::as_str)
                    .or(top_resource.as_deref())
                    .map(str::trim);
                if param_resource.is_some_and(|r| GET_STATE_RESOURCES.contains(&r)) {
                    decision.tool = Some("get_state".to_string());
                } else if decision
                    .parameters
                    .get("command")
                    .and_then(serde_json::Value::as_str)
                    .or(top_command.as_deref())
                    .map(str::trim)
                    .is_some_and(|c| c.to_ascii_lowercase().starts_with("show "))
                {
                    decision.tool = Some("network_show".to_string());
                } else if decision
                    .parameters
                    .get("family")
                    .and_then(serde_json::Value::as_str)
                    .map(str::trim)
                    .is_some_and(|f| !f.is_empty())
                {
                    decision.tool = Some("fetch_routing".to_string());
                }
            }
            if decision.tool.as_deref() == Some("get_state")
                && decision.target.is_none()
                && decision.parameters.get("device").is_none()
            {
                if let Some(ref device) = top_device {
                    if decision.parameters.is_null() {
                        decision.parameters = serde_json::json!({});
                    }
                    decision.parameters["device"] = device.clone().into();
                }
            }
            if decision.tool.as_deref() == Some("get_state")
                && decision.parameters.get("resource").is_none()
            {
                if let Some(resource) = top_resource {
                    if GET_STATE_RESOURCES.contains(&resource.as_str()) {
                        if decision.parameters.is_null() {
                            decision.parameters = serde_json::json!({});
                        }
                        decision.parameters["resource"] = resource.into();
                    }
                }
            }
            if decision.tool.as_deref() == Some("get_state") && decision.target.is_none() {
                if let Some(target) = decision.parameters["target"].as_str().map(str::to_owned) {
                    decision.target = Some(target);
                    if let Some(map) = decision.parameters.as_object_mut() {
                        map.remove("target");
                    }
                }
            }
            if decision.tool.as_deref() == Some("network_show")
                && decision.parameters.get("command").is_none()
            {
                if let Some(command) = top_command {
                    if decision.parameters.is_null() {
                        decision.parameters = serde_json::json!({});
                    }
                    decision.parameters["command"] = command.into();
                }
            }
            if matches!(
                decision.tool.as_deref(),
                Some("fetch_config" | "fetch_routing" | "fetch_arp" | "network_show")
            ) && decision.target.is_none()
            {
                let candidate = decision
                    .parameters
                    .get("target")
                    .and_then(serde_json::Value::as_str)
                    .or_else(|| {
                        decision
                            .parameters
                            .get("device")
                            .and_then(serde_json::Value::as_str)
                    })
                    .or(top_device.as_deref())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                if let Some(target) = candidate {
                    decision.target = Some(target);
                    if let Some(map) = decision.parameters.as_object_mut() {
                        map.remove("target");
                    }
                }
            }
            if matches!(
                decision.tool.as_deref(),
                Some("self_network_ping" | "self_network_traceroute")
            ) && decision.parameters.get("host").is_none()
            {
                let host = decision
                    .parameters
                    .get("device")
                    .and_then(serde_json::Value::as_str)
                    .or(decision.target.as_deref())
                    .filter(|host| !host.trim().is_empty() && *host != "localhost")
                    .map(str::to_owned);
                if let Some(host) = host {
                    decision.parameters["host"] = host.into();
                }
            }
            if matches!(
                decision.tool.as_deref(),
                Some("self_network_test_connection" | "self_network_test_net_connection")
            ) {
                if decision.parameters.is_null() {
                    decision.parameters = serde_json::json!({});
                }
                let host = decision
                    .parameters
                    .get("host")
                    .and_then(serde_json::Value::as_str)
                    .or_else(|| {
                        decision
                            .parameters
                            .get("ip")
                            .and_then(serde_json::Value::as_str)
                    })
                    .or_else(|| {
                        decision
                            .parameters
                            .get("device")
                            .and_then(serde_json::Value::as_str)
                    })
                    .or(decision.target.as_deref())
                    .map(str::to_owned);
                if let Some(host) = host {
                    decision.parameters["host"] = host.into();
                }
                crate::service_ports::normalize_parameters(&mut decision.parameters)?;
            }
        }
        // Recover target / commands for configuration proposals from common local-model shapes.
        if matches!(
            decision.action,
            ActionType::Configure | ActionType::Rollback
        ) {
            if decision.target.is_none() {
                let candidate = decision
                    .parameters
                    .get("target")
                    .and_then(serde_json::Value::as_str)
                    .or_else(|| {
                        decision
                            .parameters
                            .get("device")
                            .and_then(serde_json::Value::as_str)
                    })
                    .or(top_device.as_deref())
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned);
                if let Some(target) = candidate {
                    decision.target = Some(target);
                    if let Some(map) = decision.parameters.as_object_mut() {
                        map.remove("target");
                    }
                }
            }
            if decision.parameters.get("commands").is_none() {
                if let Some(command) = decision
                    .parameters
                    .get("command")
                    .and_then(serde_json::Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                {
                    if decision.parameters.is_null() {
                        decision.parameters = serde_json::json!({});
                    }
                    decision.parameters["commands"] = serde_json::json!([command]);
                }
            }
        }
        Ok(decision)
    }

    pub fn validate(&self, allowed_tools: &[String]) -> CoreResult<()> {
        if self.objective.trim().is_empty() {
            return Err(CoreError::internal("decision objective cannot be empty"));
        }
        if let Some(tool) = self.tool.as_deref() {
            if !allowed_tools.iter().any(|allowed| allowed == tool) {
                return Err(CoreError::internal(format!("unknown tool: {tool}")));
            }
        }
        if matches!(
            self.tool.as_deref(),
            Some("self_network_test_connection" | "self_network_test_net_connection")
        ) {
            if !self.parameters["port"]
                .as_u64()
                .is_some_and(|p| (1..=65535).contains(&p))
            {
                return Err(CoreError::internal(
                    "TCP port check requires port between 1 and 65535",
                ));
            }
            if self
                .parameters
                .get("protocol")
                .is_some_and(|p| p.as_str().is_none_or(|p| !p.eq_ignore_ascii_case("tcp")))
            {
                return Err(CoreError::validation(
                    "port check supports TCP only; UDP cannot be checked with a TCP connection",
                ));
            }
            if self.parameters["host"]
                .as_str()
                .is_none_or(|host| host.trim().is_empty())
            {
                return Err(CoreError::internal("TCP port check requires a host"));
            }
        }
        if matches!(self.action, ActionType::Observe | ActionType::Verify)
            && self.tool.as_deref() == Some("get_state")
            && self.parameters["resource"].as_str().is_none()
        {
            return Err(CoreError::internal("state observation requires a resource"));
        }
        if matches!(self.action, ActionType::Observe | ActionType::Verify)
            && self.tool.as_deref() == Some("get_state")
            && self.parameters["resource"] == "interfaces"
            && self
                .target
                .as_deref()
                .or_else(|| self.parameters["device"].as_str())
                .is_none_or(|target| target.trim().is_empty())
        {
            return Err(CoreError::internal(
                "interface state requires a target device",
            ));
        }
        if matches!(self.action, ActionType::Observe | ActionType::Verify)
            && self.tool.as_deref() == Some("network_get_ip_info")
        {
            let non_local_target = self
                .target
                .as_deref()
                .or_else(|| {
                    self.parameters
                        .get("device")
                        .and_then(serde_json::Value::as_str)
                })
                .or_else(|| {
                    self.parameters
                        .get("host")
                        .and_then(serde_json::Value::as_str)
                })
                .map(str::trim)
                .is_some_and(|v| !v.is_empty() && !v.eq_ignore_ascii_case("localhost"));
            if non_local_target {
                return Err(CoreError::validation(
                    "network_get_ip_info only inspects localhost; use get_state or fetch_config for remote devices",
                ));
            }
        }
        if matches!(self.action, ActionType::Observe | ActionType::Verify)
            && matches!(
                self.tool.as_deref(),
                Some("fetch_config" | "fetch_routing" | "fetch_arp" | "network_show")
            )
            && self
                .target
                .as_deref()
                .or_else(|| self.parameters["device"].as_str())
                .is_none_or(|target| target.trim().is_empty())
        {
            return Err(CoreError::validation(
                "device observation requires a target device",
            ));
        }
        if matches!(self.action, ActionType::Observe | ActionType::Verify)
            && self.tool.as_deref() == Some("network_show")
        {
            let command = self
                .parameters
                .get("command")
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .unwrap_or("");
            let lower = command.to_ascii_lowercase();
            if !lower.starts_with("show ")
                || command.len() > 256
                || command
                    .chars()
                    .any(|ch| ch.is_control() || ";|&$`()<>\\\"'".contains(ch))
            {
                return Err(CoreError::validation(
                    "network_show accepts one bounded read-only show command",
                ));
            }
        }
        if matches!(self.action, ActionType::Observe | ActionType::Verify)
            && self.tool.as_deref() == Some("get_operation_plan")
            && self
                .parameters
                .get("id")
                .or_else(|| self.parameters.get("plan_id"))
                .or_else(|| self.parameters.get("planId"))
                .and_then(serde_json::Value::as_str)
                .is_none_or(|id| id.trim().is_empty())
        {
            return Err(CoreError::validation(
                "get_operation_plan requires an existing operation plan id",
            ));
        }
        match self.action {
            ActionType::Observe | ActionType::Verify if self.tool.is_none() => Err(
                CoreError::validation(format!("action {:?} requires a tool", self.action)),
            ),
            ActionType::Configure | ActionType::Rollback if self.target.is_none() => Err(
                CoreError::internal(format!("action {:?} requires a target device", self.action)),
            ),
            _ => Ok(()),
        }
    }
}

/// Repairs stray invalid backslash escapes (e.g. `\|`, `\'`, `\s`) emitted by
/// local models inside JSON string literals without altering valid escapes.
pub(crate) fn sanitize_invalid_json_escapes(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    let mut in_string = false;
    while let Some(ch) = chars.next() {
        if !in_string {
            if ch == '"' {
                in_string = true;
            }
            out.push(ch);
            continue;
        }
        match ch {
            '"' => {
                in_string = false;
                out.push('"');
            }
            '\\' => match chars.peek().copied() {
                None => out.push_str("\\\\"),
                Some('"' | '\\' | '/' | 'b' | 'f' | 'n' | 'r' | 't') => {
                    out.push('\\');
                    out.push(chars.next().unwrap());
                }
                Some('u') => {
                    let mut lookahead = chars.clone();
                    lookahead.next(); // consume 'u'
                    let valid_hex =
                        (0..4).all(|_| lookahead.next().is_some_and(|hex| hex.is_ascii_hexdigit()));
                    if valid_hex {
                        out.push('\\');
                        out.push(chars.next().unwrap());
                    } else {
                        out.push_str("\\\\");
                        out.push(chars.next().unwrap());
                    }
                }
                Some(_) => {
                    out.push_str("\\\\");
                    out.push(chars.next().unwrap());
                }
            },
            _ => out.push(ch),
        }
    }
    out
}

/// Repairs trailing commas before `]` / `}` and missing commas between
/// consecutive JSON values/properties emitted by local models.
pub(crate) fn repair_planner_json_commas(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 16);
    let mut in_string = false;
    let mut escaped = false;
    let mut prev_ended_value = false;
    let mut saw_ws_since_prev = false;
    let mut last_non_ws: Option<char> = None;
    let mut last_comma_out_idx: Option<usize> = None;

    for ch in raw.chars() {
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
                prev_ended_value = true;
                saw_ws_since_prev = false;
                last_non_ws = Some('"');
                last_comma_out_idx = None;
            }
            continue;
        }
        if ch.is_whitespace() {
            saw_ws_since_prev = true;
            out.push(ch);
            continue;
        }
        if matches!(ch, ']' | '}') {
            if let Some(comma_idx) = last_comma_out_idx.take() {
                out.remove(comma_idx);
            }
            out.push(ch);
            prev_ended_value = true;
            saw_ws_since_prev = false;
            last_non_ws = Some(ch);
            continue;
        }
        if ch == ',' || ch == ':' {
            out.push(ch);
            last_comma_out_idx = (ch == ',').then_some(out.len() - 1);
            prev_ended_value = false;
            saw_ws_since_prev = false;
            last_non_ws = Some(ch);
            continue;
        }
        let starts_value = matches!(ch, '"' | '{' | '[' | '-' | '0'..='9' | 't' | 'f' | 'n');
        let prev_delimited = saw_ws_since_prev || matches!(last_non_ws, Some('"' | '}' | ']'));
        if prev_ended_value && prev_delimited && starts_value {
            out.push(',');
        }
        last_comma_out_idx = None;
        if ch == '"' {
            in_string = true;
            prev_ended_value = false;
        } else if matches!(ch, '{' | '[') {
            prev_ended_value = false;
        } else {
            prev_ended_value = ch.is_ascii_alphanumeric();
        }
        out.push(ch);
        saw_ws_since_prev = false;
        last_non_ws = Some(ch);
    }
    out
}

pub(crate) fn extract_json(raw: &str) -> Option<&str> {
    if let Some(start) = raw.find('{') {
        let bytes = raw.as_bytes();
        let mut depth = 0i32;
        let mut quoted = false;
        let mut escaped = false;
        for index in start..bytes.len() {
            let byte = bytes[index];
            if quoted {
                if escaped {
                    escaped = false;
                } else if byte == b'\\' {
                    escaped = true;
                } else if byte == b'"' {
                    quoted = false;
                }
                continue;
            }
            match byte {
                b'"' => quoted = true,
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return std::str::from_utf8(&bytes[start..=index]).ok();
                    }
                }
                _ => {}
            }
        }
    }
    None
}

/// Builds the model's structured decision output schema from runtime-owned
/// device and tool names. Device secrets must never be passed here.
pub fn build_decision_schema(devices: &[String], tools: &[String]) -> String {
    let tool_enum: Vec<serde_json::Value> = tools
        .iter()
        .cloned()
        .map(serde_json::Value::String)
        .chain([serde_json::Value::Null])
        .collect();
    let target_schema = if devices.is_empty() {
        serde_json::json!({"type":["string","null"]})
    } else {
        serde_json::json!({"anyOf":[{"type":"string","enum":devices},{"type":"null"}]})
    };
    let mut schema = serde_json::json!({
        "type":"object",
        "properties":{
            "action_type":{"type":"string","enum":["OBSERVE","VERIFY","CONFIGURE","ROLLBACK","ASK_HUMAN","FINISH"]},
            "objective":{"type":"string"},
            "tool":{"enum":tool_enum},
            "target":target_schema,
            "parameters":{"type":"object","properties":{
                "device":target_schema.clone(),
                "resource":{"type":"string","enum":["arp","ndp","routes","interfaces","lldp","mac_table","bgp","ospf","ospf_neighbor","isis","bfd","vrrp","lacp","tunnel","routing_policy","prefix_set","policy_forwarding","acl_entry","acl_binding","nat","dhcp_relay","qos","qos_interface","pim","igmp","mpls","dns_server","syslog_server","aaa_server","snmp","telemetry_subscription","platform_component","system","mac_entry","ipsec_connection","ike_sa"]},
                "refresh":{"type":"boolean"},
                "roots":{"type":"array","items":{"type":"string","minLength":1},"minItems":1,"maxItems":32},
                "depth":{"type":"integer","minimum":0,"maximum":8},
                "relations":{"type":"array","items":{"type":"string","enum":["interface","bgp","vrf","route","ospf","ospf_neighbor","isis","bfd","lldp","ndp","vrrp","lacp","tunnel","routing_policy","prefix_set","policy_forwarding","acl_entry","acl_binding","nat","dhcp_relay","qos","qos_interface","pim","igmp","mpls","dns_server","syslog_server","aaa_server","snmp","telemetry_subscription","platform_component","system","mac_entry","ipsec_connection","ike_sa"]},"minItems":1},
                "service":{"type":"string"},"query":{"type":"string"},"fact_id":{"type":"string"},"ip":{"type":"string"},"mac":{"type":"string"},
                "port":{"type":["integer","string"],"minimum":1,"maximum":65535,"description":"Port number or service name; e.g. ssh, dns, tcp/22"},
                "protocol":{"type":"string","enum":["tcp"]},
                "command":{"type":"string"},"commands":{"type":"array","items":{"type":"string","minLength":1}},"family":{"type":"string","enum":["ipv4","ipv6","all"]},"host":{"type":"string"},"id":{"type":"string"},
                "intent":{"type":"string","enum":["analyze_broadcast","analyze_dhcp_response","prepare_dhcp_request","dhcp_request_probe"]},
                "frame_hex":{"type":"string"},"client_mac":{"type":"string"},"transaction_id":{"type":"string"},
                "requested_ip":{"type":"string"},"server_identifier":{"type":"string"},"interface":{"type":"string"},
                "vlan":{"type":"integer","minimum":1,"maximum":4094}
            }},
            "reason":{"type":"array","items":{"type":"string"}},
            "expected_observation":{"type":"array","items":{"type":"string"}},
            "final_answer":{"type":["string","null"]}
        },
        "required":["action_type","objective"]
    });
    let state_properties = serde_json::json!({
        "device":{"type":"string","minLength":1,"maxLength":256},
        "snapshot_id":{"type":"string"},"before":{"type":"string"},"after":{"type":"string"},
        "scope":{"type":"string"},"limit":{"type":"integer","minimum":1,"maximum":1000},
        "fields":{"type":"array","items":{"type":"string"}},
        "filter":{"type":"object","additionalProperties":{"type":["string","number","boolean","null"]}}
    });
    if let (Some(dst), Some(src)) = (
        schema["properties"]["parameters"]["properties"].as_object_mut(),
        state_properties.as_object(),
    ) {
        dst.extend(src.clone());
    }
    schema.to_string()
}

/// Builds the runtime schema and narrows MAC address queries to the legacy
/// deterministic ARP lookup tools.
pub fn build_goal_decision_schema(devices: &[String], tools: &[String], goal: &str) -> String {
    let lower = goal.to_lowercase();
    let mut targets = devices.to_vec();
    if ["ndp", "近隣", "隣接", "neighbor"]
        .iter()
        .any(|term| lower.contains(term))
        && !targets.iter().any(|target| target == "localhost")
    {
        targets.push("localhost".into());
    }
    let mut schema: serde_json::Value =
        serde_json::from_str(&build_decision_schema(&targets, tools))
            .expect("generated decision schema is valid JSON");
    if let Some(host) = crate::agent::ping_statistics_target(goal) {
        schema["properties"]["tool"] = serde_json::json!({"enum":["self_network_ping", null]});
        schema["properties"]["parameters"] = serde_json::json!({
            "type":"object", "properties":{
                "host":{"type":"string","enum":[host]},
                "count":{"type":"integer","minimum":1,"maximum":100},
                "size":{"type":"integer","minimum":1,"maximum":65507},
                "dont_fragment":{"type":"boolean"}
            }
        });
    }
    if let Some(mac) = crate::dispatch::arp_mac_target(goal)
        .or_else(|| {
            crate::dispatch::mac_address_in_goal(goal)
                .filter(|_| crate::dispatch::mac_lookup_requires_ping(goal))
        })
        .filter(|_| !crate::intent::is_configuration_change_request(goal))
    {
        let allowed: Vec<&str> = if crate::dispatch::mac_lookup_requires_ping(goal) {
            vec!["find_ip_by_mac", "get_state", "self_network_ping"]
        } else {
            vec!["find_ip_by_mac", "get_state"]
        };
        schema["properties"]["tool"] =
            serde_json::json!({"anyOf":[{"type":"string","enum":allowed},{"type":"null"}]});
        let parameters = &mut schema["properties"]["parameters"];
        if let Some(properties) = parameters["properties"].as_object_mut() {
            properties
                .retain(|key, _| ["device", "resource", "mac", "host"].contains(&key.as_str()));
            properties.insert(
                "mac".into(),
                serde_json::json!({"type":"string","enum":[mac]}),
            );
            properties.insert(
                "resource".into(),
                serde_json::json!({"type":"string","enum":["arp"]}),
            );
        }
        parameters["additionalProperties"] = serde_json::Value::Bool(false);
    }
    if !crate::intent::is_configuration_change_request(goal) {
        let lower = goal.to_lowercase();
        let is_locate = (lower.contains("どのスイッチ")
            || lower.contains("どのポート")
            || lower.contains("つながって")
            || lower.contains("繋がって")
            || lower.contains("収容")
            || lower.contains("which switch")
            || lower.contains("which port")
            || lower.contains("locate"))
            && (crate::dispatch::mac_address_in_goal(goal).is_some() || goal_contains_ip(goal));
        let is_neighbors = lower.contains("隣接")
            || lower.contains("つながっている機器")
            || lower.contains("隣り合")
            || lower.contains("neighbors")
            || lower.contains("neighbour")
            || lower.contains("adjacent");
        let is_route_impact = (lower.contains("経路が消失")
            || lower.contains("経路消失")
            || lower.contains("ルートが消")
            || lower.contains("route disappear")
            || lower.contains("route impact"))
            && !lower.contains("traceroute");
        let is_common_transit = lower.contains("共通する経由")
            || lower.contains("共通経由")
            || lower.contains("共通の経由")
            || lower.contains("common transit")
            || lower.contains("bottleneck");
        let is_vlan_continuity = lower.contains("途中") && lower.contains("vlan")
            || lower.contains("vlan")
                && (lower.contains("途切れ")
                    || lower.contains("連続")
                    || lower.contains("continuity"));
        let is_impact = lower.contains("影響範囲")
            || lower.contains("止めると影響")
            || lower.contains("shutdown")
            || lower.contains("落ちたら")
            || lower.contains("単一障害点")
            || lower.contains("spof")
            || lower.contains("impact");
        let is_graph_path = (lower.contains("までの経路") || lower.contains("path between"))
            && !lower.contains("traceroute")
            && !lower.contains("trace ");
        let graph_allowed: Option<Vec<&str>> = if is_locate {
            Some(vec![
                "locate_endpoint",
                "find_ip_by_mac",
                "find_interface_by_mac",
                "get_state",
            ])
        } else if is_route_impact {
            Some(vec!["graph_route_impact", "graph_impact", "get_state"])
        } else if is_common_transit {
            Some(vec!["graph_common_transit", "graph_path", "get_state"])
        } else if is_vlan_continuity {
            Some(vec![
                "graph_vlan_continuity",
                "graph_neighbors",
                "get_state",
            ])
        } else if is_impact {
            Some(vec!["graph_impact", "graph_neighbors", "get_state"])
        } else if is_graph_path {
            Some(vec!["graph_path", "graph_neighbors", "get_state"])
        } else if is_neighbors {
            Some(vec!["graph_neighbors", "get_subgraph", "get_state"])
        } else {
            None
        };
        if let Some(allowed) = graph_allowed {
            schema["properties"]["tool"] =
                serde_json::json!({"anyOf":[{"type":"string","enum":allowed},{"type":"null"}]});
            let parameters = &mut schema["properties"]["parameters"];
            if let Some(properties) = parameters["properties"].as_object_mut() {
                properties
                    .entry("device")
                    .or_insert_with(|| serde_json::json!({"type":"string"}));
                properties.entry("depth").or_insert_with(
                    || serde_json::json!({"type":"integer","minimum":1,"maximum":8}),
                );
                properties
                    .entry("src")
                    .or_insert_with(|| serde_json::json!({"type":"string"}));
                properties
                    .entry("dst")
                    .or_insert_with(|| serde_json::json!({"type":"string"}));
                properties
                    .entry("ip")
                    .or_insert_with(|| serde_json::json!({"type":"string"}));
                properties
                    .entry("mac")
                    .or_insert_with(|| serde_json::json!({"type":"string"}));
                properties
                    .entry("include_stale")
                    .or_insert_with(|| serde_json::json!({"type":"boolean"}));
                properties
                    .entry("interface")
                    .or_insert_with(|| serde_json::json!({"type":"string"}));
            }
        }
    }
    schema.to_string()
}

fn goal_contains_ip(goal: &str) -> bool {
    goal.split(|c: char| !(c.is_ascii_hexdigit() || c == '.' || c == ':'))
        .filter(|tok| !tok.is_empty())
        .any(|tok| tok.parse::<std::net::IpAddr>().is_ok())
}

#[cfg(test)]
mod tests {

    #[test]
    fn normalizes_service_names_in_planner_arguments() {
        let allowed = vec!["self_network_test_connection".into()];
        for parameters in [
            serde_json::json!({"host":"router","port":"ssh"}),
            serde_json::json!({"host":"router","query":"tcp/22"}),
            serde_json::json!({"host":"router","service":"SSH"}),
        ] {
            let raw = serde_json::json!({"action_type":"VERIFY","objective":"check","tool":allowed[0],"parameters":parameters}).to_string();
            let decision = super::PlannerDecision::parse(&raw).unwrap();
            decision.validate(&allowed).unwrap();
            assert_eq!(decision.parameters["port"], 22);
            assert_eq!(decision.parameters["protocol"], "tcp");
        }
        let raw = serde_json::json!({"action_type":"VERIFY","objective":"check","tool":allowed[0],"parameters":{"host":"router","query":"udp/22"}}).to_string();
        let decision = super::PlannerDecision::parse(&raw).unwrap();
        assert_eq!(decision.parameters["protocol"], "udp");
        assert!(decision.validate(&allowed).is_err());
    }

    #[test]
    fn recovers_logged_tcp_decision_and_rejects_udp_and_bad_ports() {
        let allowed = vec!["self_network_test_connection".into()];
        let decision = super::PlannerDecision::parse(r#"{"action_type":"VERIFY","objective":"check","parameters":{"device":"NakaokuGW","tool":"self_network_test_connection","ip":null,"query":"22/tcp"}}"#).unwrap();
        decision.validate(&allowed).unwrap();
        assert_eq!(
            decision.tool.as_deref(),
            Some("self_network_test_connection")
        );
        assert_eq!(decision.parameters["host"], "NakaokuGW");
        assert_eq!(decision.parameters["port"], 22);
        for (port, protocol) in [(0, "tcp"), (65536, "tcp"), (53, "udp")] {
            let raw = serde_json::json!({"action_type":"VERIFY","objective":"check","tool":"self_network_test_connection","parameters":{"host":"router","port":port,"protocol":protocol}}).to_string();
            assert!(super::PlannerDecision::parse(&raw)
                .unwrap()
                .validate(&allowed)
                .is_err());
        }
        let schema: serde_json::Value =
            serde_json::from_str(&super::build_decision_schema(&[], &allowed)).unwrap();
        assert_eq!(
            schema["properties"]["parameters"]["properties"]["port"]["maximum"],
            65535
        );
    }

    use super::*;

    #[test]
    fn nested_ping_and_natural_statistics_schema_remain_read_only() {
        let decision = PlannerDecision::parse(r#"{"action_type":"OBSERVE","objective":"packet statistics","parameters":{"tool":"self_network_ping","device":"127.0.0.1"}}"#).unwrap();
        decision.validate(&["self_network_ping".into()]).unwrap();
        assert_eq!(decision.tool.as_deref(), Some("self_network_ping"));
        assert_eq!(decision.parameters["host"], "127.0.0.1");
        let schema: serde_json::Value = serde_json::from_str(&build_goal_decision_schema(
            &[],
            &[
                "self_network_ping".into(),
                "self_network_test_connection".into(),
            ],
            "127.0.0.1への疎通を調べて、損失率を教えてください",
        ))
        .unwrap();
        assert_eq!(
            schema["properties"]["tool"]["enum"],
            serde_json::json!(["self_network_ping", null])
        );
        assert_eq!(
            schema["properties"]["parameters"]["properties"]["host"]["enum"],
            serde_json::json!(["127.0.0.1"])
        );
        assert!(schema["properties"]["parameters"]["properties"]
            .get("port")
            .is_none());
    }

    #[test]
    fn parses_wrapped_finish_and_hides_planner_reason() {
        let decision = PlannerDecision::parse(r#"```json
{"decision":{"action_type":"FINISH","objective":"done","reason":["private"],"final_answer":"answer"}}
```"#).unwrap();
        assert_eq!(decision.action, ActionType::Finish);
        assert!(decision.reason.is_empty());
        assert_eq!(decision.final_answer.as_deref(), Some("answer"));
    }

    #[test]
    fn rejects_unknown_tools_and_malformed_action_requirements() {
        let decision = PlannerDecision::parse(
            r#"{"action_type":"OBSERVE","objective":"check","tool":"fake"}"#,
        )
        .unwrap();
        assert!(decision
            .validate(&["get_state".into()])
            .unwrap_err()
            .message
            .contains("unknown tool"));
    }

    #[test]
    fn nested_read_only_state_tool_and_target_are_normalized_then_validated() {
        let d = PlannerDecision::parse(r#"{"action_type":"OBSERVE","objective":"link state","resource":"interfaces","parameters":{"tool":"get_state","target":"gw","interface":"LAN2","refresh":true}}"#).unwrap();
        assert_eq!(d.tool.as_deref(), Some("get_state"));
        assert_eq!(d.target.as_deref(), Some("gw"));
        assert_eq!(d.parameters["resource"], "interfaces");
        assert!(d.parameters.get("tool").is_none() && d.parameters.get("target").is_none());
        assert!(d.validate(&["get_state".into()]).is_ok());
        assert!(d.validate(&["self_network_ping".into()]).is_err());
        let d=PlannerDecision::parse(r#"{"action_type":"OBSERVE","objective":"link state","device":"gw","resource":"interfaces","tool":"get_state","parameters":{"interface":"LAN2"}}"#).unwrap();
        assert_eq!(d.parameters["device"], "gw");
        assert!(d.validate(&["get_state".into()]).is_ok());
        let finished=PlannerDecision::parse(r#"{"action_type":"FINISH","objective":"observed link","tool":"get_state","parameters":{"resource":"interfaces"},"final_answer":"upです"}"#).unwrap();
        assert!(finished.validate(&["get_state".into()]).is_ok());
        let ndp_top = PlannerDecision::parse(r#"{"action_type":"OBSERVE","objective":"check ndp","tool":"get_state","target":"NakaokuGW","resource":"ndp","parameters":{}}"#).unwrap();
        assert_eq!(ndp_top.parameters["resource"], "ndp");
        assert!(ndp_top.validate(&["get_state".into()]).is_ok());
    }

    #[test]
    fn creates_runtime_schema_without_secret_values() {
        let schema = build_decision_schema(&["router-1".into()], &["get_state".into()]);
        let value: serde_json::Value = serde_json::from_str(&schema).unwrap();
        assert!(value["properties"]["tool"]["enum"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!("get_state")));
        assert!(value["properties"]["target"]["anyOf"][0]["enum"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!("router-1")));
    }

    #[test]
    fn configuration_schema_includes_commands_and_normalizes_target_and_single_command() {
        let allowed = vec!["network_config".into()];
        let schema: serde_json::Value =
            serde_json::from_str(&build_decision_schema(&["router-1".into()], &allowed)).unwrap();
        assert_eq!(
            schema["properties"]["parameters"]["properties"]["commands"]["type"],
            "array"
        );
        let decision = PlannerDecision::parse(
            r#"{"action_type":"CONFIGURE","objective":"hostname変更","tool":"network_config","parameters":{"device":"router-1","command":"hostname r1"}}"#,
        )
        .unwrap();
        assert_eq!(decision.target.as_deref(), Some("router-1"));
        assert_eq!(
            decision.parameters["commands"],
            serde_json::json!(["hostname r1"])
        );
        decision.validate(&allowed).unwrap();
    }

    #[test]
    fn narrows_mac_lookup_schema_to_arp_and_optional_reachability_tools() {
        let schema: serde_json::Value = serde_json::from_str(&build_goal_decision_schema(
            &["router-1".into()],
            &[
                "get_state".into(),
                "find_ip_by_mac".into(),
                "query_nw_db".into(),
            ],
            "router-1のARPテーブルにea-f1-92-50-7b-c3は存在する？",
        ))
        .unwrap();
        let tools = &schema["properties"]["tool"]["anyOf"][0]["enum"];
        assert!(tools
            .as_array()
            .unwrap()
            .contains(&serde_json::json!("find_ip_by_mac")));
        assert!(!tools
            .as_array()
            .unwrap()
            .contains(&serde_json::json!("query_nw_db")));
        assert_eq!(
            schema["properties"]["parameters"]["properties"]["mac"]["enum"][0],
            "ea:f1:92:50:7b:c3"
        );
    }

    #[test]
    fn fetch_config_recovers_target_and_requires_device() {
        let allowed = vec!["fetch_config".into()];
        let from_params = PlannerDecision::parse(
            r#"{"action_type":"OBSERVE","objective":"check ipv6 config","tool":"fetch_config","parameters":{"device":"NakaokuGW"}}"#,
        )
        .unwrap();
        assert_eq!(from_params.target.as_deref(), Some("NakaokuGW"));
        assert!(from_params.validate(&allowed).is_ok());

        let missing_target = PlannerDecision::parse(
            r#"{"action_type":"OBSERVE","objective":"check ipv6 config","tool":"fetch_config","parameters":{}}"#,
        )
        .unwrap();
        assert_eq!(
            missing_target.validate(&allowed).unwrap_err().message,
            "device observation requires a target device"
        );
    }

    #[test]
    fn network_get_ip_info_rejects_remote_device_target() {
        let allowed = vec!["network_get_ip_info".into()];
        let remote = PlannerDecision::parse(
            r#"{"action_type":"OBSERVE","objective":"check gw ip","tool":"network_get_ip_info","parameters":{"device":"NakaokuGW"}}"#,
        )
        .unwrap();
        assert!(remote
            .validate(&allowed)
            .unwrap_err()
            .message
            .contains("only inspects localhost"));

        let local = PlannerDecision::parse(
            r#"{"action_type":"OBSERVE","objective":"check local ip","tool":"network_get_ip_info","parameters":{}}"#,
        )
        .unwrap();
        assert!(local.validate(&allowed).is_ok());
    }

    #[test]
    fn normalizes_structured_final_answer_to_string() {
        let map_decision = PlannerDecision::parse(
            r#"{"action_type":"FINISH","objective":"IPv6 config summary","tool":null,"target":null,"parameters":{},"final_answer":{"lan1":"dhcp-prefix@lan2::1/64","lan2":"dhcp"}}"#,
        )
        .unwrap();
        assert_eq!(map_decision.action, ActionType::Finish);
        let parsed: serde_json::Value =
            serde_json::from_str(map_decision.final_answer.as_deref().unwrap()).unwrap();
        assert_eq!(parsed["lan1"], "dhcp-prefix@lan2::1/64");
        assert_eq!(parsed["lan2"], "dhcp");

        let arr_decision = PlannerDecision::parse(
            r#"{"action_type":"FINISH","objective":"list","final_answer":["lan1","lan2"]}"#,
        )
        .unwrap();
        assert_eq!(
            arr_decision.final_answer.as_deref(),
            Some(r#"["lan1","lan2"]"#)
        );

        let empty_obj = PlannerDecision::parse(
            r#"{"action_type":"FINISH","objective":"done","final_answer":{}}"#,
        )
        .unwrap();
        assert_eq!(empty_obj.final_answer, None);

        let empty_arr = PlannerDecision::parse(
            r#"{"action_type":"FINISH","objective":"done","final_answer":[]}"#,
        )
        .unwrap();
        assert_eq!(empty_arr.final_answer, None);
    }

    #[test]
    fn repairs_invalid_json_escapes_and_validates_network_show_command() {
        let allowed = vec!["network_show".into()];
        let piped = PlannerDecision::parse(
            r#"{"action_type":"OBSERVE","objective":"check status","tool":"network_show","target":"NakaokuGW","parameters":{"command":"show status \| grep version"}}"#,
        )
        .unwrap();
        assert_eq!(piped.parameters["command"], "show status \\| grep version");
        assert_eq!(
            piped.validate(&allowed).unwrap_err().message,
            "network_show accepts one bounded read-only show command"
        );

        let valid = PlannerDecision::parse(
            r#"{"action_type":"OBSERVE","objective":"check routes","tool":"network_show","target":"NakaokuGW","parameters":{"command":"show ipv6 route"}}"#,
        )
        .unwrap();
        assert!(valid.validate(&allowed).is_ok());
    }

    #[test]
    fn repairs_missing_and_trailing_commas_in_planner_json() {
        let missing_array_comma = "{\n  \"action_type\": \"FINISH\",\n  \"objective\": \"MACとARPの対応表\",\n  \"tool\": null,\n  \"target\": null,\n  \"parameters\": {},\n  \"reason\": [\n    \"MAC取得済み\"\n    \"ARP取得済み\"\n  ],\n  \"final_answer\": \"確認完了です。\",\n}";
        let decision = PlannerDecision::parse(missing_array_comma).unwrap();
        assert_eq!(decision.action, ActionType::Finish);
        assert_eq!(decision.final_answer.as_deref(), Some("確認完了です。"));
    }

    #[test]
    fn observe_without_tool_rejects_even_with_target_and_recovers_when_resource_present() {
        let allowed = vec![
            "get_state".into(),
            "network_show".into(),
            "fetch_routing".into(),
        ];
        let missing_tool = PlannerDecision::parse(
            r#"{"action_type":"OBSERVE","objective":"check device","tool":null,"target":"NakaokuGW","parameters":{}}"#,
        )
        .unwrap();
        assert_eq!(
            missing_tool.validate(&allowed).unwrap_err().message,
            "action Observe requires a tool"
        );

        let with_resource = PlannerDecision::parse(
            r#"{"action_type":"OBSERVE","objective":"check interfaces","tool":null,"target":"NakaokuGW","parameters":{"resource":"interfaces"}}"#,
        )
        .unwrap();
        assert_eq!(with_resource.tool.as_deref(), Some("get_state"));
        assert!(with_resource.validate(&allowed).is_ok());

        let with_command = PlannerDecision::parse(
            r#"{"action_type":"OBSERVE","objective":"check ipv6 route","tool":null,"target":"NakaokuGW","parameters":{"command":"show ipv6 route"}}"#,
        )
        .unwrap();
        assert_eq!(with_command.tool.as_deref(), Some("network_show"));
        assert!(with_command.validate(&allowed).is_ok());

        let op_plan = PlannerDecision::parse(
            r#"{"action_type":"OBSERVE","objective":"plan checks","tool":"get_operation_plan","target":"NakaokuGW","parameters":{"device":"NakaokuGW"}}"#,
        )
        .unwrap();
        assert_eq!(
            op_plan
                .validate(&["get_operation_plan".into()])
                .unwrap_err()
                .message,
            "get_operation_plan requires an existing operation plan id"
        );
    }

    #[test]
    fn narrows_graph_traversal_schemas() {
        let tools = vec![
            "locate_endpoint".into(),
            "graph_neighbors".into(),
            "graph_path".into(),
            "graph_impact".into(),
            "get_subgraph".into(),
            "get_state".into(),
            "find_ip_by_mac".into(),
            "find_interface_by_mac".into(),
        ];
        let locate: serde_json::Value = serde_json::from_str(&super::build_goal_decision_schema(
            &["CoreSW".into()],
            &tools,
            "198.51.100.20 はどのスイッチのどのポートにつながってる？",
        ))
        .unwrap();
        assert!(locate["properties"]["tool"]["anyOf"][0]["enum"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!("locate_endpoint")));

        let neighbors: serde_json::Value =
            serde_json::from_str(&super::build_goal_decision_schema(
                &["CoreSW".into()],
                &tools,
                "CoreSW に隣接している機器を一覧して",
            ))
            .unwrap();
        assert!(neighbors["properties"]["tool"]["anyOf"][0]["enum"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!("graph_neighbors")));

        let impact: serde_json::Value = serde_json::from_str(&super::build_goal_decision_schema(
            &["CoreSW".into()],
            &tools,
            "CoreSW を止めると影響する機器は？",
        ))
        .unwrap();
        assert!(impact["properties"]["tool"]["anyOf"][0]["enum"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!("graph_impact")));

        let path: serde_json::Value = serde_json::from_str(&super::build_goal_decision_schema(
            &["EdgeGW".into(), "BranchSW".into()],
            &tools,
            "EdgeGW から BranchSW までの経路は？",
        ))
        .unwrap();
        assert!(path["properties"]["tool"]["anyOf"][0]["enum"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!("graph_path")));
    }
}
