use crate::error::{AppError, AppResult};
use serde_json::{json, Value};

pub(super) fn host_tool_for(
    service: &crate::MikomaiService,
    tool: &str,
    args: &Value,
) -> AppResult<String> {
    let connections = service
        .load_document("connections")
        .map_err(AppError::storage)?
        .unwrap_or(json!([]));
    let resolved =
        crate::native_features::diagnostic_host(args["host"].as_str().unwrap_or(""), &connections)
            .map_err(AppError::invalid_input)?;
    let host = resolved.as_str();
    if tool == "self_network_route"
        && !["default", "destination", "table"]
            .contains(&args["scope"].as_str().unwrap_or("default"))
    {
        return Err(AppError::invalid_input("invalid route scope"));
    }
    if matches!(tool, "self_network_ping" | "self_network_traceroute")
        && (host.is_empty()
            || host.starts_with('-')
            || !host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._:%-".contains(c)))
    {
        return Err(AppError::invalid_input("invalid host"));
    }
    if matches!(tool, "self_network_route" | "self_network_ndp") {
        use mikomai_core::host_network::{HostNetworkRequest, RouteScope};
        let request = if tool == "self_network_ndp" {
            HostNetworkRequest::Neighbors
        } else {
            let scope = match args["scope"].as_str().unwrap_or("default") {
                "default" => RouteScope::Default,
                "destination" => RouteScope::Destination,
                "table" => RouteScope::Table,
                _ => return Err(AppError::invalid_input("invalid route scope")),
            };
            HostNetworkRequest::Routes {
                scope,
                destination: args["destination"].as_str().map(str::to_owned),
            }
        };
        let result = service
            .host_network()
            .read(&request)
            .map_err(|e| AppError::internal(e.to_string()))?;
        return if result.succeeded {
            Ok(result.stdout)
        } else {
            Err(AppError::internal(result.stderr))
        };
    }
    let (path, arguments): (&str, Vec<String>) = match tool {
        "self_network_ping" => {
            let mut request = args.clone();
            request["host"] = json!(host);
            #[cfg(target_os = "windows")]
            {
                let count = request["count"].as_i64().unwrap_or(4).clamp(1, 10);
                let mut arguments = vec!["-n".to_owned(), count.to_string()];
                if let Some(size) = request["size"].as_i64() {
                    if !(1..=65500).contains(&size) {
                        return Err(AppError::invalid_input("invalid ping packet size"));
                    }
                    arguments.extend(["-l".into(), size.to_string()]);
                }
                if request["df"] == true {
                    arguments.push("-f".into());
                }
                arguments.push(host.into());
                ("ping.exe", arguments)
            }
            #[cfg(not(target_os = "windows"))]
            {
                let arguments = crate::native_features::ping_arguments(&request);
                (
                    "/sbin/ping",
                    serde_json::from_value(arguments)
                        .map_err(|_| AppError::invalid_input("invalid ping arguments"))?,
                )
            }
        }
        "self_network_traceroute" => {
            #[cfg(target_os = "windows")]
            {
                (
                    "tracert.exe",
                    vec![
                        "-d".into(),
                        "-w".into(),
                        "2000".into(),
                        "-h".into(),
                        "15".into(),
                        host.into(),
                    ],
                )
            }
            #[cfg(not(target_os = "windows"))]
            {
                (
                    "/usr/sbin/traceroute",
                    vec![
                        "-w".into(),
                        "2".into(),
                        "-m".into(),
                        "15".into(),
                        host.into(),
                    ],
                )
            }
        }
        "network_get_ip_info" => {
            #[cfg(target_os = "windows")]
            {
                ("ipconfig.exe", vec!["/all".into()])
            }
            #[cfg(not(target_os = "windows"))]
            {
                ("/sbin/ifconfig", vec!["-a".into()])
            }
        }
        "network_list_serial_ports" => return Ok(serialport_names()),
        "self_network_test_connection" | "self_network_test_net_connection" => {
            return crate::test_tcp_connection_core(
                host,
                args["port"]
                    .as_u64()
                    .and_then(|v| u16::try_from(v).ok())
                    .filter(|p| *p > 0)
                    .ok_or_else(|| AppError::invalid_input("invalid port"))?,
                3000,
            )
            .map_err(AppError::from_legacy_message)
        }
        _ => return Err(AppError::invalid_input("unsupported host tool")),
    };
    let output = std::process::Command::new(path)
        .args(arguments)
        .output()
        .map_err(|e| AppError::internal(e.to_string()))?;
    if !output.status.success() {
        return Err(AppError::internal(String::from_utf8_lossy(&output.stderr)));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into())
}
fn serialport_names() -> String {
    mikomai_adapters::host_network::list_serial_ports().join("\n")
}
