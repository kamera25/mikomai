//! Portable policies formerly owned by Swift. JSON is a temporary ABI envelope;
//! inputs and outputs retain UI DTO fields until the UniFFI migration.
use crate::error::{AppError, AppResult};
use serde_json::{json, Value};

pub fn query_for(
    service: &crate::MikomaiService,
    request: &Value,
) -> crate::error::AppResult<Value> {
    let text = |key: &str| request[key].as_str().unwrap_or("");
    Ok(match text("op") {
        "device_snapshot" => crate::native_execution::snapshot_for(
            service,
            &crate::native_execution::connection_for(service, text("id"))?,
        )?,
        "native_tool" => json!(crate::native_execution::execute_tool_for(
            service,
            text("tool"),
            &request["target"],
            &request["args"]
        )?),
        _ => {
            return Err(crate::error::AppError::invalid_input(
                "unknown native policy query",
            ))
        }
    })
}

pub fn canonical_device_id(value: &str) -> String {
    let catalog: Value =
        serde_json::from_str(include_str!("device_catalog.json")).expect("bundled catalog");
    if catalog["deviceTypes"]
        .as_array()
        .is_some_and(|types| types.iter().any(|id| id == value))
    {
        return value.to_owned();
    }
    if let Some((id, _)) = catalog["aliases"].as_object().and_then(|aliases| {
        aliases.iter().find(|(_, name)| {
            name.as_str()
                .is_some_and(|n| n.to_lowercase() == value.to_lowercase())
        })
    }) {
        return id.clone();
    }
    match value.to_lowercase().as_str() {
        "other" => "generic".into(),
        "f220" | "fitelnet" | "furukawa fitelnet" => "furukawa_fitelnet".into(),
        "ix" | "nec ix" | "nec univerge ix" | "ixルータ" | "ixルーター" => "nec_ix".into(),
        _ => value.to_lowercase().replace(' ', "_"),
    }
}

pub fn validate_connection(connection: &Value) -> Option<String> {
    let text = |key: &str| connection[key].as_str().unwrap_or("").to_string();
    crate::connections::ConnectionRecord {
        id: text("id"),
        source_id: connection["sourceID"].as_str().map(str::to_owned),
        name: text("name"),
        host: text("host"),
        port: text("port"),
        connection_type: connection["connectionType"].as_str().map(str::to_owned),
        username: text("username"),
        device_type: text("deviceType"),
        has_password: connection["hasPassword"].as_bool().unwrap_or(false),
        has_enable_password: connection["hasEnablePassword"].as_bool().unwrap_or(false),
        snmp: connection
            .get("snmp")
            .filter(|v| !v.is_null())
            .and_then(|v| serde_json::from_value(v.clone()).ok()),
        snmp_prompted: connection["snmpPrompted"].as_bool().unwrap_or(false),
        last_connected_at: connection["lastConnectedAt"].as_str().map(str::to_owned),
    }
    .issue()
    .map(|issue| issue.message)
}

pub fn accepts_dry_run(process_succeeded: bool, output: &str) -> bool {
    let Ok(value) = serde_json::from_str::<Value>(output) else {
        return false;
    };
    process_succeeded
        && value["success"] == true
        && value["results"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty() && rows.iter().all(|r| r["ok"] == true))
}

#[allow(clippy::items_after_test_module)]
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dry_run_cannot_authorize_empty_failed_or_malformed_results() {
        let test_engine = crate::api::test_engine();
        test_engine.with_scope(|| {
            for output in [
                "{}",
                "{\"success\":true,\"results\":[]}",
                "{\"success\":true,\"results\":[{\"ok\":false}]}",
                "invalid",
            ] {
                assert!(!accepts_dry_run(true, output));
            }
            let good = r#"{"success":true,"results":[{"ok":true}]}"#;
            assert!(accepts_dry_run(true, good));
            assert!(!accepts_dry_run(false, good));
        })
    }
    #[test]
    fn connection_rejects_shell_input_and_resolves_ipv6_and_telnet() {
        let test_engine = crate::api::test_engine();
        test_engine.with_scope(|| {

        let mut c = json!({"id":"00000000-0000-0000-0000-000000000001","name":"edge","host":"2001:db8::1","port":"23","username":"admin","deviceType":"cisco_xr","connectionType":"Telnet"});
        assert!(validate_connection(&c).is_none());
        assert_eq!(
            serde_json::to_value(serde_json::from_value::<crate::connections::ConnectionRecord>(c.clone()).unwrap().policy("cisco_xr_ssh")).unwrap()
                ["driver"],
            "cisco_xr_telnet"
        );
        c["host"] = json!("localhost;touch");
        assert!(validate_connection(&c).is_some());
        c["host"] = json!("localhost");
        c["port"] = json!("65536");
        assert!(validate_connection(&c).is_some());

        })
    }
}

pub(crate) fn public_ip(value: &str) -> bool {
    match value.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(ip)) => {
            let [a, b, _, _] = ip.octets();
            !matches!(a, 0 | 10 | 127 | 224..=255)
                && !(a == 172 && (16..=31).contains(&b))
                && !(a == 192 && b == 168)
                && !(a == 169 && b == 254)
        }
        Ok(std::net::IpAddr::V6(ip)) => {
            !ip.is_loopback()
                && !ip.is_unspecified()
                && ip.segments()[0] & 0xffc0 != 0xfe80
                && ip.segments()[0] & 0xfe00 != 0xfc00
                && !ip.is_multicast()
        }
        Err(_) => false,
    }
}
pub(crate) fn ping_arguments(command: &Value) -> Value {
    let host = command["host"].as_str().unwrap_or("");
    if host.is_empty()
        || host.starts_with('-')
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._:%-".contains(c))
    {
        return Value::Null;
    }
    let mut args = vec![
        "-c".to_owned(),
        command["count"]
            .as_i64()
            .unwrap_or(4)
            .clamp(1, 10)
            .to_string(),
    ];
    if let Some(size) = command["size"].as_i64() {
        if !(1..=65500).contains(&size) {
            return Value::Null;
        }
        args.extend(["-s".into(), size.to_string()]);
    }
    if command["df"] == true {
        args.push("-D".into());
    }
    args.push(host.into());
    json!(args)
}
pub(crate) fn parse_ping(text: &str) -> Value {
    let text = text.to_lowercase();
    let capture = |pattern: &str| {
        regex::Regex::new(pattern)
            .ok()?
            .captures(&text)?
            .get(1)
            .map(|m| m.as_str().to_owned())
    };
    let Some(host) = capture(r"(?:ping|ピン|ピング)\s+([a-zA-Z0-9.:-]+)")
        .or_else(|| capture(r"([a-zA-Z0-9.:-]+)\s*(?:に|へ)?\s*(?:ping|ピン|ピング)"))
    else {
        return Value::Null;
    };
    let size = capture(r"(?:size|サイズ)\s*(\d+)").and_then(|n| n.parse::<i64>().ok());
    let count = capture(r"(?:count|回数|回)\s*(\d+)")
        .or_else(|| capture(r"(\d+)\s*回(?:実行)?"))
        .and_then(|n| n.parse::<i64>().ok());
    json!({"host":host,"size":size,"count":count,"df":if ["df","フラグメント禁止","断片化禁止"].iter().any(|word|text.contains(word)){Some(true)}else{None}})
}
pub(crate) fn network_error(text: &str) -> Value {
    let lower = text.to_lowercase();
    for (kind, marker) in [
        ("invalidInput", "% invalid input"),
        ("incompleteCommand", "% incomplete command"),
        ("ambiguousCommand", "% ambiguous command"),
        ("syntaxError", "syntax error"),
        ("netmikoError", "netmiko error:"),
        ("deviceError", "error: device"),
    ] {
        if lower.contains(marker) {
            return json!({"kind":kind,"detail":marker});
        }
    }
    Value::Null
}
pub(crate) fn diagnostic_host(host: &str, connections: &Value) -> AppResult<String> {
    let connections: Vec<crate::queries::DeviceAddressRecord> =
        serde_json::from_value(connections.clone()).map_err(|_| AppError::internal("ambiguous"))?;
    use crate::queries::HostResolution as R;
    match crate::queries::resolve_host(host, &connections) {
        R::Resolved { host } => Ok(host),
        R::Ambiguous => Err(AppError::internal("ambiguous")),
        R::MissingAddress => Err(AppError::internal("missingAddress")),
        R::InvalidAddress => Err(AppError::internal("invalidAddress")),
    }
}
pub(crate) fn interface_command(
    device_type: &str,
    interface: Option<&str>,
) -> crate::error::AppResult<String> {
    mikomai_vendors::driver_for_device_type(device_type)
        .interface_command(interface)
        .map_err(crate::error::AppError::invalid_input)
}

pub(crate) fn interface_commands(
    device_type: &str,
    interface: Option<&str>,
) -> crate::error::AppResult<Vec<String>> {
    mikomai_vendors::driver_for_device_type(device_type)
        .interface_commands(interface)
        .map_err(crate::error::AppError::invalid_input)
}

/// Individual connection registration; no bulk file import path.
pub fn register_connection_for(service: &crate::MikomaiService, record: &Value) -> AppResult<()> {
    crate::service::validate_document("connections", &json!([record]))?;
    if let Some(error) = validate_connection(record) {
        return Err(AppError::invalid_input(error));
    }
    let id = record["id"]
        .as_str()
        .and_then(|id| uuid::Uuid::parse_str(id).ok())
        .ok_or_else(|| AppError::invalid_input("connection ID must be a UUID"))?;
    service.update_internal("connections", |value| {
        if !value.is_array() {
            *value = json!([]);
        }
        let records = value.as_array_mut().unwrap();
        if let Some(existing) = records
            .iter_mut()
            .find(|v| v["id"].as_str().and_then(|s| uuid::Uuid::parse_str(s).ok()) == Some(id))
        {
            *existing = record.clone();
        } else {
            records.push(record.clone());
        }
        Ok(())
    })
}
