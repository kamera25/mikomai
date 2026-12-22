//! Rust-owned OS and device execution, including immutable approval and credentials.
use mikomai_adapters::device_worker::{WorkerPool, WorkerResult};
use mikomai_core::{domain::OperationGate, OperationStatus};
use serde_json::{json, Value};
use std::ffi::{c_char, c_void, CStr};
use tokio::sync::watch;

pub fn connection(target: &str) -> Result<Value, String> {
    let records = crate::shared_service()
        .load_document("connections")?
        .unwrap_or(json!([]));
    records
        .as_array()
        .ok_or("invalid connections schema")?
        .iter()
        .find(|v| {
            ["id", "name", "host"].iter().any(|k| {
                v[*k]
                    .as_str()
                    .is_some_and(|s| s.eq_ignore_ascii_case(target))
            })
        })
        .cloned()
        .ok_or_else(|| "registered device not found".into())
}
pub fn snapshot(connection: &Value) -> Result<Value, String> {
    let mut value = connection.clone();
    let id = value["id"].as_str().ok_or("credential reference missing")?;
    value["credentialsFingerprint"] = json!(mikomai_adapters::secrets::fingerprint(id)?);
    value["connectionType"] = json!(connection["connectionType"].as_str().unwrap_or("SSH"));
    value["port"] = json!(connection["port"].as_str().unwrap_or(""));
    Ok(value)
}
fn pool() -> Result<std::sync::Arc<WorkerPool>, String> {
    crate::shared_service()
        .device_workers
        .get_or_init(|| {
            mikomai_adapters::device_worker::bundled_path()
                .map(|p| std::sync::Arc::new(WorkerPool::new(&p)))
        })
        .as_ref()
        .cloned()
        .map_err(Clone::clone)
}
pub async fn read_task(
    task_id: &str,
    connection: &Value,
    commands: Vec<String>,
    timeout: u32,
    cancel: &mut watch::Receiver<bool>,
    scheduler: &crate::scheduling::TaskScheduler,
) -> Result<WorkerResult, String> {
    let transport = connection["connectionType"].as_str().unwrap_or("SSH");
    let serial =
        transport.eq_ignore_ascii_case("console") || transport.eq_ignore_ascii_case("serial");
    let key = if serial {
        format!("serial:{}", connection["host"].as_str().unwrap_or(""))
    } else {
        format!(
            "device:{}",
            uuid::Uuid::parse_str(connection["id"].as_str().ok_or("device ID missing")?)
                .map_err(|_| "invalid device ID")?
        )
    };
    let _lease = crate::api::current_engine()
        .wait_device(task_id, &key, false, serial, cancel)
        .await?;
    let _permit = scheduler.acquire(cancel).await?;
    device_locked(
        connection,
        "show",
        json!(commands),
        timeout as f64,
        cancel.clone(),
    )
    .await
}

fn normalized_protocol_label(connection_type: Option<&str>) -> &'static str {
    match connection_type
        .unwrap_or("SSH")
        .to_ascii_lowercase()
        .as_str()
    {
        "console" | "serial" => "Console",
        "telnet" => "Telnet",
        _ => "SSH",
    }
}

pub(crate) fn format_connection_test_result(
    connection: &crate::connections::ConnectionRecord,
    result: &WorkerResult,
) -> (bool, String) {
    let protocol = normalized_protocol_label(connection.connection_type.as_deref());
    let target = if protocol == "Console" {
        format!("{protocol}・{}", connection.host)
    } else {
        let port = connection
            .port
            .parse::<u16>()
            .ok()
            .filter(|p| *p > 0)
            .unwrap_or(if protocol == "Telnet" { 23 } else { 22 });
        format!("{protocol}・{}:{port}", connection.host)
    };
    if result.status == "completed" && result.payload["success"].as_bool() == Some(true) {
        let enable_checked = result.payload["enable_checked"].as_bool() == Some(true);
        let message = if enable_checked {
            format!("ログインに成功しました（{target}、Enable確認済み）")
        } else {
            format!("ログインに成功しました（{target}）")
        };
        return (true, message);
    }
    let reason = result.payload["reason"].as_str().unwrap_or("");
    let stage = result.payload["stage"].as_str().unwrap_or("");
    let error = result.payload["error"].as_str().unwrap_or("");
    let message = match (stage, reason) {
        ("enable", _) | (_, "enable_failed") => {
            "ログインには成功しましたが、Enable モードへの移行に失敗しました。Enable パスワードを確認してください。".to_string()
        }
        (_, "auth_failed") => {
            "認証に失敗しました。ユーザー名またはパスワードを確認してください。".to_string()
        }
        (_, "timeout") => {
            format!("接続がタイムアウトしました（{target}）。ホスト、ポート、ネットワーク到達性を確認してください。")
        }
        (_, "connection_refused") => {
            format!("接続が拒否されました（{target}）。ポート番号や機器側の {protocol} サービスを確認してください。")
        }
        (_, "dns_failed") => {
            format!("ホスト名を解決できませんでした（{}）。ホスト名または DNS 設定を確認してください。", connection.host)
        }
        (_, "ssh_error") => {
            "SSH 接続のネゴシエーションに失敗しました。機器タイプや SSH 設定を確認してください。".to_string()
        }
        (_, "unsupported_device_type") => {
            "指定された機器タイプはこの接続方式に対応していません。機器タイプを確認してください。".to_string()
        }
        (_, "serial_error") => {
            format!("シリアルデバイスを開けませんでした（{}）。ケーブル接続とポート名を確認してください。", connection.host)
        }
        ("login", _) => {
            "接続後のログイン確認（プロンプト検出）に失敗しました。機器タイプや資格情報を確認してください。".to_string()
        }
        _ if error.contains("deadline exceeded") => {
            format!("接続テストがタイムアウトしました（{target}）。ホスト、ポート、資格情報を確認してください。")
        }
        _ => {
            format!("接続テストに失敗しました（{target}）。接続設定と資格情報を確認してください。")
        }
    };
    (false, message)
}

pub async fn test_connection_task(
    task_id: &str,
    request: crate::connections::ConnectionTestRequest,
    cancel: &mut watch::Receiver<bool>,
    scheduler: &crate::scheduling::TaskScheduler,
) -> Result<(bool, String), String> {
    let connection = &request.connection;
    let protocol = normalized_protocol_label(connection.connection_type.as_deref());
    let transport = match protocol {
        "Console" => "serial",
        "Telnet" => "telnet",
        _ => "ssh",
    };
    let key = if transport == "serial" {
        format!("serial:{}", connection.host)
    } else {
        format!(
            "device:{}",
            uuid::Uuid::parse_str(&connection.id).map_err(|_| "invalid device ID")?
        )
    };
    let _lease = crate::api::current_engine()
        .wait_device(task_id, &key, false, transport == "serial", cancel)
        .await?;
    let _permit = scheduler.acquire(cancel).await?;

    let mut credentials = mikomai_adapters::secrets::load(&connection.id)?;
    let mut secret_values = Vec::new();
    if let Some(value) = credentials["password"].as_str().filter(|s| !s.is_empty()) {
        secret_values.push(value.to_owned());
    }
    if let Some(value) = credentials["enablePassword"]
        .as_str()
        .filter(|s| !s.is_empty())
    {
        secret_values.push(value.to_owned());
    }
    if let Some(override_password) = request.password.as_deref() {
        if !override_password.is_empty() {
            secret_values.push(override_password.to_owned());
        }
        credentials["password"] = json!(override_password);
    }
    if let Some(override_enable) = request.enable_password.as_deref() {
        if !override_enable.is_empty() {
            secret_values.push(override_enable.to_owned());
        }
        credentials["enablePassword"] = json!(override_enable);
    }
    let secrets = zeroize::Zeroizing::new(secret_values);
    let port = connection
        .port
        .parse::<u16>()
        .ok()
        .filter(|p| *p > 0)
        .unwrap_or(if transport == "telnet" { 23 } else { 22 });
    let worker_request = json!({
        "op": "test_connection",
        "transport": transport,
        "device_type": crate::native_features::canonical_device_id(&connection.device_type),
        "host": connection.host,
        "username": connection.username,
        "port": port,
        "credentials": credentials,
        "timeout": request.timeout_seconds as f64
    });
    mikomai_adapters::secrets::wipe(&mut credentials);
    let result = pool()?.next().execute(worker_request, &secrets, cancel.clone()).await?;
    if result.status == "cancelled" {
        return Err("cancelled".into());
    }
    Ok(format_connection_test_result(connection, &result))
}
pub async fn device(
    connection: &Value,
    op: &str,
    commands: Value,
    timeout: f64,
    watch_run: bool,
    cancel: &mut watch::Receiver<bool>,
) -> Result<WorkerResult, String> {
    let transport = match connection["connectionType"]
        .as_str()
        .unwrap_or("SSH")
        .to_ascii_lowercase()
        .as_str()
    {
        "console" | "serial" => "serial",
        "telnet" => "telnet",
        _ => "ssh",
    };
    let id = connection["id"]
        .as_str()
        .ok_or("registered device ID missing")?;
    let key = if transport == "serial" {
        format!("serial:{}", connection["host"].as_str().unwrap_or(""))
    } else {
        format!(
            "device:{}",
            uuid::Uuid::parse_str(id).map_err(|_| "invalid device ID")?
        )
    };
    let change = matches!(op, "config" | "console");
    let locks = crate::shared_service()
        .device_locks
        .get_or_init(Default::default)
        .clone();
    let slot = crate::api::current_task_slot();
    crate::api::release_task_slot();
    let _lease = if !watch_run {
        if let Some(task_id) = crate::api::current_task_id() {
            crate::api::current_engine()
                .wait_device(&task_id, &key, change, transport == "serial", cancel)
                .await?
        } else {
            locks
                .acquire(
                    &key,
                    change,
                    transport == "serial",
                    false,
                    crate::runtime_support::portable_app_data_dir()?.join("locks"),
                    cancel,
                )
                .await?
        }
    } else {
        match locks
            .acquire(
                &key,
                change,
                transport == "serial",
                true,
                crate::runtime_support::portable_app_data_dir()?.join("locks"),
                cancel,
            )
            .await
        {
            Ok(lease) => lease,
            Err(error) => {
                crate::api::lock_audit(&key, "watch_skipped_busy", 0)?;
                return Err(error);
            }
        }
    };
    let standalone = slot.is_none();
    crate::api::reclaim_task_slot(slot, cancel).await?;
    let _permit = if standalone {
        Some(
            crate::api::current_engine()
                .scheduler
                .acquire(cancel)
                .await?,
        )
    } else {
        None
    };
    device_locked(connection, op, commands, timeout, cancel.clone()).await
}
async fn device_locked(
    connection: &Value,
    op: &str,
    commands: Value,
    timeout: f64,
    cancel: watch::Receiver<bool>,
) -> Result<WorkerResult, String> {
    if op == "show" {
        validate_show(&commands)?;
    }
    let id = connection["id"]
        .as_str()
        .ok_or("credential reference missing")?;
    let mut credentials = mikomai_adapters::secrets::load(id)?;
    let secrets = zeroize::Zeroizing::new(
        credentials
            .as_object()
            .map(|obj| {
                obj.values()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default(),
    );
    let transport = match connection["connectionType"]
        .as_str()
        .unwrap_or("SSH")
        .to_ascii_lowercase()
        .as_str()
    {
        "console" | "serial" => "serial",
        "telnet" => "telnet",
        _ => "ssh",
    };
    let request = json!({"op":op,"transport":transport,"device_type":crate::native_features::canonical_device_id(connection["deviceType"].as_str().unwrap_or("cisco_ios")),"host":connection["host"],"username":connection["username"],"port":connection["port"].as_str().and_then(|s|s.parse::<u16>().ok()).unwrap_or(if transport=="telnet" {23} else {22}),"commands":commands,"credentials":credentials,"timeout":timeout});
    mikomai_adapters::secrets::wipe(&mut credentials);
    pool()?.next().execute(request, &secrets, cancel).await
}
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
    let resource = args["resource"].as_str().unwrap_or("");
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
    let result = crate::shared_service().run(device(
        &connection,
        "show",
        json!([command]),
        60.,
        args["watch_run"].as_bool().unwrap_or(false),
        &mut cancel,
    ))??;
    if result.status != "completed" {
        return Err(result.payload.to_string());
    }
    let output = result.payload["output"].as_str().unwrap_or("").to_owned();
    if resource == "cpu" {
        return cpu_usage(&output).map(|v| json!({"usage":v}).to_string());
    }
    Ok(output)
}
fn show_config(connection: &Value) -> &str {
    match connection["deviceType"].as_str().unwrap_or("") {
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
fn resource_command(resource: &str, connection: &Value, args: &Value) -> Result<String, String> {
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
fn validate_show(commands: &Value) -> Result<(), String> {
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
                    filter.trim().split_whitespace().next(),
                    Some("include" | "exclude" | "begin" | "section" | "match" | "count")
                )
            })
        {
            return Err("only a single bounded read-only show command is allowed".into());
        }
    }
    Ok(())
}

fn host_tool(tool: &str, args: &Value) -> Result<String, String> {
    let connections = crate::shared_service()
        .load_document("connections")?
        .unwrap_or(json!([]));
    let resolved =
        crate::native_features::diagnostic_host(args["host"].as_str().unwrap_or(""), &connections)?;
    let host = resolved.as_str();
    if tool == "self_network_route"
        && !["default", "destination", "table"]
            .contains(&args["scope"].as_str().unwrap_or("default"))
    {
        return Err("invalid route scope".into());
    }
    if matches!(tool, "self_network_ping" | "self_network_traceroute")
        && (host.is_empty()
            || host.starts_with('-')
            || !host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._:%-".contains(c)))
    {
        return Err("invalid host".into());
    }
    if matches!(tool,"self_network_route"|"self_network_ndp") {
        use mikomai_core::host_network::{HostNetworkRequest,RouteScope};
        let request=if tool=="self_network_ndp" {HostNetworkRequest::Neighbors} else {
            let scope=match args["scope"].as_str().unwrap_or("default") {"default"=>RouteScope::Default,"destination"=>RouteScope::Destination,"table"=>RouteScope::Table,_=>return Err("invalid route scope".into())};
            HostNetworkRequest::Routes {scope,destination:args["destination"].as_str().map(str::to_owned)}
        };
        let result=crate::shared_service().host_network().read(&request).map_err(|e|e.to_string())?;
        return if result.succeeded {Ok(result.stdout)} else {Err(result.stderr)};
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
                        return Err("invalid ping packet size".into());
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
                    serde_json::from_value(arguments).map_err(|_| "invalid ping arguments")?,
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
                    .ok_or("invalid port")?,
                3000,
            )
        }
        _ => return Err("unsupported host tool".into()),
    };
    let output = std::process::Command::new(path)
        .args(arguments)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into())
}
fn serialport_names() -> String {
    mikomai_adapters::host_network::list_serial_ports().join("\n")
}

/// Publish an execution claim only after the canonical store accepts it.
fn claim_operation(
    plans: &mut std::collections::HashMap<String, mikomai_core::OperationPlan>,
    id: &str,
    hash: &str,
    persist: impl FnOnce(
        &std::collections::HashMap<String, mikomai_core::OperationPlan>,
    ) -> Result<(), String>,
) -> Result<(), String> {
    let mut candidate = plans.clone();
    OperationGate::begin_execution(candidate.get_mut(id).ok_or("plan missing")?, hash)?;
    persist(&candidate)?;
    *plans = candidate;
    Ok(())
}

pub fn execute_approved_with_cancel(
    id: &str,
    hash: &str,
    mut cancel: watch::Receiver<bool>,
) -> Result<crate::operation_result::OperationExecutionRecord, String> {
    if *cancel.borrow() {
        return Err("cancelled".into());
    }
    let canonical_id = crate::operations::validate_plan_id(id)?;
    let id = canonical_id.as_str();
    let plan = crate::operations::stored_plan(&crate::shared_service(), id)?;
    crate::operations::operation_plans()?
        .lock()
        .map_err(|_| "operation state unavailable")?
        .insert(id.to_owned(), plan.clone());
    if plan.status != OperationStatus::Approved {
        return Err("operation requires an unclaimed approval".into());
    }
    // Exact hash authorization happens before acquiring the device or changing status.
    if plan.plan_hash != hash {
        return Err("approval hash mismatch".into());
    }
    let approved = &plan.args["deviceSnapshot"];
    let connection = connection(approved["id"].as_str().ok_or("device ID missing")?)?;
    let current = snapshot(&connection)?;
    for key in [
        "id",
        "name",
        "host",
        "username",
        "deviceType",
        "connectionType",
        "port",
        "credentialsFingerprint",
    ] {
        if current[key] != approved[key] {
            return Err("device metadata or credentials changed; create a new plan".into());
        }
    }
    let connection_type = connection["connectionType"].as_str().unwrap_or("SSH");
    let serial = connection_type.eq_ignore_ascii_case("console")
        || connection_type.eq_ignore_ascii_case("serial");
    let key = if serial {
        format!("serial:{}", connection["host"].as_str().unwrap_or(""))
    } else {
        format!(
            "device:{}",
            uuid::Uuid::parse_str(connection["id"].as_str().ok_or("device ID missing")?)
                .map_err(|_| "invalid device ID")?
        )
    };
    let locks = crate::shared_service()
        .device_locks
        .get_or_init(Default::default)
        .clone();
    let _lease = if let Some(task_id) = crate::api::current_task_id() {
        crate::shared_service().run(crate::api::current_engine().wait_device(
            &task_id,
            &key,
            true,
            serial,
            &mut cancel,
        ))??
    } else {
        crate::shared_service().run(locks.acquire(
            &key,
            true,
            serial,
            false,
            crate::runtime_support::portable_app_data_dir()?.join("locks"),
            &mut cancel,
        ))??
    };
    let _permit = crate::shared_service()
        .run(crate::api::current_engine().scheduler.acquire(&mut cancel))??;
    let refreshed = crate::native_execution::connection(
        approved["id"].as_str().ok_or("approved device ID missing")?,
    )?;
    let refreshed_snapshot = snapshot(&refreshed)?;
    for key in [
        "id",
        "name",
        "host",
        "username",
        "deviceType",
        "connectionType",
        "port",
        "credentialsFingerprint",
    ] {
        if refreshed_snapshot[key] != approved[key] {
            return Err(
                "device metadata or credentials changed while waiting; nothing sent".into(),
            );
        }
    }
    let connection = refreshed;
    if plan.tool_id == "network_config" {
        for command in plan.args["commands"].as_array().ok_or("commands missing")? {
            crate::operations::validate_native_config_command(
                command.as_str().ok_or("invalid command")?,
            )?;
        }
    }
    // A failed preflight/read cannot claim or send a configuration change.
    let before = if plan.tool_id == "network_config" {
        let result = crate::shared_service().run(device_locked(
            &connection,
            "show",
            json!([show_config(&connection)]),
            60.,
            cancel.clone(),
        ))??;
        if result.status != "completed" {
            return Err("pre-change configuration could not be read; nothing sent".into());
        }
        result.payload["output"].as_str().unwrap_or("").to_owned()
    } else {
        String::new()
    };
    {
        let plans_owner = crate::operations::operation_plans()?;
        let mut plans = plans_owner
            .lock()
            .map_err(|_| "operation state unavailable")?;
        claim_operation(&mut plans, id, hash, |_| {
            crate::shared_service()
                .run(crate::shared_service().graph()?.claim_operation(id, hash))??;
            Ok(())
        })?;
        crate::audit::operation_audit_log()?.append(&mikomai_core::audit::record(
            plan.tool_id.clone(),
            plan.target.clone(),
            plan.operation_class,
            "started",
            &json!({"plan_hash":hash}),
        ))?;
    }
    let mut outcome = if plan.tool_id == "network_config" {
        for command in plan.args["commands"].as_array().ok_or("commands missing")? {
            crate::operations::validate_native_config_command(
                command.as_str().ok_or("invalid command")?,
            )?;
        }
        crate::shared_service()
            .run(device_locked(
                &connection,
                "config",
                plan.args["commands"].clone(),
                120.,
                cancel.clone(),
            ))
            .and_then(|result| result)
    } else {
        let secrets = mikomai_adapters::secrets::load(
            connection["id"].as_str().ok_or("device ID missing")?,
        )?;
        crate::shared_service()
            .run(crate::operations::execute_approved_operation(
                id.into(),
                hash.into(),
                secrets.to_string(),
            ))?
            .map(|output| WorkerResult {
                status: "completed".into(),
                payload: json!({"output":output}),
            })
    };
    if plan.tool_id == "network_config" {
        if let Ok(result) = &mut outcome {
            if result.status == "completed" {
                let output = result.payload["output"].as_str().unwrap_or("").to_owned();
                static REJECTED_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
                let rejected = REJECTED_RE
                    .get_or_init(|| {
                        regex::Regex::new(
                            r"(?im)^\s*%\s*(invalid|incomplete|ambiguous|error)|syntax error",
                        )
                        .expect("valid static config rejection regex")
                    })
                    .is_match(&output);
                let after = crate::shared_service()
                    .run(device_locked(
                        &connection,
                        "show",
                        json!([show_config(&connection)]),
                        60.,
                        cancel.clone(),
                    ))
                    .and_then(|result| result);
                match after {
                    Ok(after) if after.status == "completed" && !rejected => {
                        let text = after.payload["output"].as_str().unwrap_or("");
                        result.payload = json!({"output":output,"before_config":before,"after_config":text,"verification":"configuration_read_back","diff":line_diff(&before,text)});
                    }
                    _ => {
                        result.status = "unknown".into();
                        result.payload = json!({"output":output,"error":"configuration was sent but verification did not complete; inspect device before creating a new plan"});
                    }
                }
            }
        }
    }
    let status = match &outcome {
        Ok(v) if v.status == "completed" => OperationStatus::Executed,
        Ok(v) if v.status == "unknown" => OperationStatus::Unknown,
        Err(_) if plan.tool_id != "network_config" => OperationStatus::Unknown,
        _ => OperationStatus::Failed,
    };
    let worker_cancelled = matches!(&outcome, Ok(result) if result.status == "cancelled");
    let save_result = (|| -> Result<(), String> {
        let plans_owner = crate::operations::operation_plans()?;
        let mut plans = plans_owner
            .lock()
            .map_err(|_| "operation state unavailable")?;
        plans.get_mut(id).ok_or("plan missing")?.status = status;
        crate::operations::persist_operation_plans(&plans)
    })();
    use crate::operation_result::{
        OperationExecutionRecord, OperationOutcome, OperationVerification,
    };
    let (output, mut message, after_config, diff, verified) = match outcome {
        Ok(result) => (
            result.payload["output"].as_str().unwrap_or("").to_owned(),
            result.payload["error"].as_str().unwrap_or("").to_owned(),
            result.payload["after_config"].as_str().map(str::to_owned),
            result.payload["diff"]
                .as_array()
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default(),
            result.payload["verification"] == "configuration_read_back",
        ),
        Err(error) => (String::new(), error, None, Vec::new(), false),
    };
    let outcome = if save_result.is_err() || status == OperationStatus::Unknown {
        OperationOutcome::Unknown
    } else if status == OperationStatus::Executed {
        OperationOutcome::Completed
    } else if worker_cancelled || *cancel.borrow() {
        OperationOutcome::Cancelled
    } else {
        OperationOutcome::Failed
    };
    if let Err(error) = save_result {
        message =
            format!("operation result could not be saved; inspect device before retrying: {error}");
    }
    Ok(OperationExecutionRecord {
        plan_id: id.into(),
        outcome,
        output,
        message,
        before_config: (plan.tool_id == "network_config").then_some(before),
        after_config,
        diff,
        verification: if plan.tool_id != "network_config" {
            OperationVerification::NotRequired
        } else if verified {
            OperationVerification::ConfigurationReadBack
        } else {
            OperationVerification::Incomplete
        },
    })
}
/// Executes a read-only native tool via the legacy C callback ABI.
///
/// # Safety
/// `tool`, `target`, and `args` must be valid NUL-terminated C strings, and `output`
/// must point to a writable buffer of at least `capacity` bytes (or be null).
pub unsafe extern "C" fn tool_callback(
    tool: *const c_char,
    target: *const c_char,
    args: *const c_char,
    output: *mut c_char,
    capacity: usize,
    _context: *mut c_void,
) -> i32 {
    unsafe {
        let call = std::panic::catch_unwind(|| {
            execute_tool(
                CStr::from_ptr(tool).to_str().unwrap_or(""),
                &serde_json::from_str(CStr::from_ptr(target).to_str().unwrap_or("{}"))
                    .unwrap_or(Value::Null),
                &serde_json::from_str(CStr::from_ptr(args).to_str().unwrap_or("{}"))
                    .unwrap_or(Value::Null),
            )
        });
        let result = call.unwrap_or_else(|_| Err("native tool failed".into()));
        let name = CStr::from_ptr(tool).to_str().unwrap_or("");
        crate::debug_trace::emit(
            "tool_response",
            json!({"tool":name,"success":result.is_ok(),"output":match &result{Ok(value)=>value,Err(error)=>error}}),
        );
        let payload = match result {
            Ok(text) => json!({"success":true,"output":text}),
            Err(error) => json!({"success":false,"output":error}),
        }
        .to_string();
        copy_output(&payload, output, capacity)
    }
}
unsafe fn copy_output(text: &str, output: *mut c_char, capacity: usize) -> i32 {
    if output.is_null() || text.len() + 1 > capacity {
        return 1;
    }
    std::ptr::copy_nonoverlapping(text.as_ptr(), output as *mut u8, text.len());
    *output.add(text.len()) = 0;
    0
}

fn line_diff(before: &str, after: &str) -> Vec<String> {
    let old = before.lines().collect::<Vec<_>>();
    let new = after.lines().collect::<Vec<_>>();
    old.iter()
        .filter(|line| !new.contains(line))
        .map(|line| format!("- {line}"))
        .chain(
            new.iter()
                .filter(|line| !old.contains(line))
                .map(|line| format!("+ {line}")),
        )
        .collect()
}
/// Shared stored-state entry point used by CLI and native callers.
pub fn execute_stored_state(tool: &str, args: &Value) -> Result<Value, String> {
    let graph = crate::runtime_support::portable_graph()?;
    crate::shared_service().run(mikomai_adapters::state::execute(&graph, tool, args))?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canonical_save_failure_does_not_publish_claim_or_send() {
        let test_engine = crate::api::test_engine();
        test_engine.with_scope(|| {
            let path =
                std::env::temp_dir().join(format!("mikomai-gate-failed-{}", uuid::Uuid::new_v4()));
            std::fs::write(&path, "not a database directory").unwrap();
            let service = crate::service::MikomaiService::at(&path);
            let mut plan = mikomai_core::OperationPlan::new(
                "network_config",
                Some("fixture".into()),
                json!({"commands":["hostname fixture"]}),
                "test",
            )
            .unwrap();
            let hash = plan.plan_hash.clone();
            OperationGate::approve(&mut plan, &hash).unwrap();
            let id = plan.id.to_string();
            let mut plans = std::collections::HashMap::from([(id.clone(), plan)]);
            let mut sends = 0;
            if claim_operation(&mut plans, &id, &hash, |candidate| {
                service.save_internal("operations", &serde_json::to_value(candidate).unwrap())
            })
            .is_ok()
            {
                sends += 1;
            }
            assert_eq!(sends, 0);
            assert_eq!(plans[&id].status, OperationStatus::Approved);
            assert!(claim_operation(&mut plans, &id, "wrong", |_| Ok(())).is_err());
            std::fs::remove_file(path).unwrap();
        })
    }
    #[test]
    fn read_only_commands_reject_redirection_controls_and_writes() {
        let test_engine = crate::api::test_engine();
        test_engine.with_scope(|| {
            for command in [
                "show running-config | redirect flash:bad",
                "show version;reload",
                "show version\nconfigure terminal",
                "show version > bad",
                "configure terminal",
            ] {
                assert!(validate_show(&json!([command])).is_err(), "{command}");
            }
            assert!(validate_show(&json!(["show running-config | section interface"])).is_ok());
        })
    }
    #[test]
    fn connection_test_result_formats_success_and_error_reasons_clearly() {
        let ssh = crate::connections::ConnectionRecord {
            id: uuid::Uuid::new_v4().to_string(),
            source_id: None,
            name: "r1".into(),
            host: "192.0.2.1".into(),
            port: "".into(),
            connection_type: Some("SSH".into()),
            username: "admin".into(),
            device_type: "cisco_ios".into(),
            has_password: true,
            has_enable_password: false,
        };
        let ok = WorkerResult {
            status: "completed".into(),
            payload: json!({"success": true, "transport": "ssh", "enable_checked": false}),
        };
        let (succeeded, msg) = format_connection_test_result(&ssh, &ok);
        assert!(succeeded && msg.contains("SSH・192.0.2.1:22") && !msg.contains("Enable"));

        let ok_enable = WorkerResult {
            status: "completed".into(),
            payload: json!({"success": true, "transport": "ssh", "enable_checked": true}),
        };
        let (succeeded, msg) = format_connection_test_result(&ssh, &ok_enable);
        assert!(succeeded && msg.contains("Enable確認済み"));

        let cases = [
            (json!({"success": false, "stage": "enable", "reason": "enable_failed"}), "Enable"),
            (json!({"success": false, "stage": "connect", "reason": "auth_failed"}), "認証"),
            (json!({"success": false, "stage": "connect", "reason": "timeout"}), "タイムアウト"),
            (json!({"success": false, "stage": "connect", "reason": "connection_refused"}), "拒否"),
            (json!({"success": false, "stage": "connect", "reason": "dns_failed"}), "解決"),
            (json!({"success": false, "stage": "connect", "reason": "ssh_error"}), "SSH"),
            (json!({"success": false, "stage": "connect", "reason": "unsupported_device_type"}), "機器タイプ"),
            (json!({"success": false, "stage": "connect", "reason": "serial_error"}), "シリアル"),
            (json!({"success": false, "stage": "login", "reason": "connect_failed"}), "プロンプト"),
            (json!({"error": "worker deadline exceeded"}), "タイムアウト"),
        ];
        for (payload, expected) in cases {
            let (succeeded, msg) = format_connection_test_result(
                &ssh,
                &WorkerResult {
                    status: "failed".into(),
                    payload,
                },
            );
            assert!(!succeeded, "expected failure for {expected}");
            assert!(msg.contains(expected), "expected '{expected}' in '{msg}'");
        }

        let console = crate::connections::ConnectionRecord {
            connection_type: Some("Console".into()),
            host: "/dev/tty.usbserial-0001".into(),
            port: "22".into(),
            ..ssh
        };
        let (succeeded, msg) = format_connection_test_result(&console, &ok);
        assert!(succeeded && msg.contains("Console・/dev/tty.usbserial-0001") && !msg.contains(":22"));
    }
}
