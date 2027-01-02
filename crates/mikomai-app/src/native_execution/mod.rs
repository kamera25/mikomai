//! Rust-owned OS and device execution, including immutable approval and credentials.
mod approved;
mod commands;
mod host;
#[cfg(test)]
mod tests;
mod version;

pub use approved::execute_approved_with_cancel;
pub use commands::execute_tool_for;
pub(crate) use commands::{arp_command, cpu_command, cpu_usage, show_config};
pub use version::{
    ingest_show_version_for, latest_system_info_for, parse_show_version, ParsedSystemInfo,
};

use crate::error::{AppError, AppResult};
use crate::worker_port::{DeviceWorkerPoolPort, WorkerResult};
use commands::validate_show_for_device;
use serde_json::{json, Value};
use tokio::sync::watch;

pub fn connection_for(
    service: &crate::MikomaiService,
    target: &str,
) -> crate::error::AppResult<Value> {
    let records = service
        .load_document("connections")
        .map_err(crate::error::AppError::storage)?
        .unwrap_or(json!([]));
    records
        .as_array()
        .ok_or_else(|| crate::error::AppError::storage("invalid connections schema"))?
        .iter()
        .find(|v| {
            ["id", "name", "host"].iter().any(|k| {
                v[*k]
                    .as_str()
                    .is_some_and(|s| s.eq_ignore_ascii_case(target))
            })
        })
        .cloned()
        .ok_or_else(|| crate::error::AppError::not_found("registered device not found"))
}
pub fn snapshot_for(
    service: &crate::MikomaiService,
    connection: &Value,
) -> crate::error::AppResult<Value> {
    let mut value = connection.clone();
    let id = value["id"]
        .as_str()
        .ok_or_else(|| crate::error::AppError::invalid_input("credential reference missing"))?;
    value["credentialsFingerprint"] = json!(service.secrets().fingerprint(id)?);
    value["connectionType"] = json!(connection["connectionType"].as_str().unwrap_or("SSH"));
    value["port"] = json!(connection["port"].as_str().unwrap_or(""));
    Ok(value)
}
fn worker_credentials_json(loaded: &mikomai_core::port::DeviceSecretValues) -> Value {
    json!({
        "password": loaded.password,
        "enable_password": loaded.enable_password,
        "private_key": loaded.private_key,
        "passphrase": loaded.passphrase,
    })
}

fn wipe_secret_json(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for entry in map.values_mut() {
                wipe_secret_json(entry);
            }
        }
        Value::Array(items) => {
            for item in items.iter_mut() {
                wipe_secret_json(item);
            }
        }
        Value::String(text) => {
            unsafe { text.as_bytes_mut().fill(0) };
            std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
            text.clear();
        }
        _ => {}
    }
}

fn pool_for(
    service: &crate::MikomaiService,
) -> crate::error::AppResult<std::sync::Arc<dyn DeviceWorkerPoolPort>> {
    service.device_workers.get().cloned().unwrap_or_else(|| {
        Err(AppError::invalid_state(
            "device worker pool is not configured",
        ))
    })
}
pub async fn read_task(
    engine: &crate::api::Engine,
    task_id: &str,
    connection: &Value,
    commands: Vec<String>,
    timeout: u32,
    cancel: &mut watch::Receiver<bool>,
    scheduler: &crate::scheduling::TaskScheduler,
) -> AppResult<WorkerResult> {
    let transport = connection["connectionType"].as_str().unwrap_or("SSH");
    let serial =
        transport.eq_ignore_ascii_case("console") || transport.eq_ignore_ascii_case("serial");
    let key = if serial {
        format!("serial:{}", connection["host"].as_str().unwrap_or(""))
    } else {
        format!(
            "device:{}",
            uuid::Uuid::parse_str(
                connection["id"]
                    .as_str()
                    .ok_or_else(|| AppError::invalid_input("device ID missing"))?
            )
            .map_err(|_| AppError::internal("invalid device ID"))?
        )
    };
    let _lease = engine
        .wait_device(task_id, &key, false, serial, cancel)
        .await?;
    let _permit = scheduler.acquire(cancel).await?;
    device_locked(
        engine.service(),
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
    let raw_reason = result.payload["reason"].as_str().unwrap_or("");
    let error_code = result.payload["error_code"].as_str().unwrap_or("");
    let is_os_error = result.payload["is_os_error"].as_bool().unwrap_or(false);
    let transport = match protocol {
        "Console" => "serial",
        "Telnet" => "telnet",
        _ => "ssh",
    };
    let classified_reason;
    let reason = if !raw_reason.is_empty() {
        raw_reason
    } else if !error_code.is_empty() {
        classified_reason = mikomai_core::network::worker_policy::classify_connection_error(
            error_code,
            transport,
            is_os_error,
        );
        classified_reason
    } else {
        ""
    };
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

pub(super) fn keyring_disabled_credential_error(
    keyring_disabled: bool,
    needs_password: bool,
    needs_enable: bool,
) -> Option<&'static str> {
    if keyring_disabled && (needs_password || needs_enable) {
        Some(
            "キーリング（Keychain）が無効になっており、.env / 環境変数にも必要な資格情報が見つかりませんでした。設定の「キーリング（Keychain）を無効にする」（disableKeyring）、環境変数 MIKOMAI_DISABLE_KEYRING、または .env（MIKOMAI_DEVICE_PASSWORD 等）を確認してください。",
        )
    } else {
        None
    }
}

pub async fn test_connection_task(
    engine: &crate::api::Engine,
    task_id: &str,
    request: crate::connections::ConnectionTestRequest,
    cancel: &mut watch::Receiver<bool>,
    scheduler: &crate::scheduling::TaskScheduler,
) -> AppResult<(bool, String)> {
    let connection = &request.connection;
    let keyring_disabled = engine.service().secrets().is_keyring_disabled();
    let fallback_loaded = if keyring_disabled {
        engine.service().secrets().load_device(&connection.id).ok()
    } else {
        None
    };
    let missing_password = connection.has_password
        && request.password.is_none()
        && fallback_loaded
            .as_ref()
            .map(|s| s.password.is_empty())
            .unwrap_or(true);
    let missing_enable = connection.has_enable_password
        && request.enable_password.is_none()
        && fallback_loaded
            .as_ref()
            .map(|s| s.enable_password.is_empty())
            .unwrap_or(true);
    if let Some(message) =
        keyring_disabled_credential_error(keyring_disabled, missing_password, missing_enable)
    {
        return Ok((false, message.to_string()));
    }
    let protocol = normalized_protocol_label(connection.connection_type.as_deref());
    let transport = match protocol {
        "Console" => "serial",
        "Telnet" => "telnet",
        _ => "ssh",
    };
    let resolved_host = if transport == "serial" {
        resolve_serial_host(engine.service(), &connection.host)?
    } else {
        connection.host.clone()
    };
    let key = if transport == "serial" {
        format!("serial:{resolved_host}")
    } else {
        format!(
            "device:{}",
            uuid::Uuid::parse_str(&connection.id)
                .map_err(|_| AppError::internal("invalid device ID"))?
        )
    };
    let _lease = engine
        .wait_device(task_id, &key, false, transport == "serial", cancel)
        .await?;
    let _permit = scheduler.acquire(cancel).await?;

    let mut loaded = engine.service().secrets().load_device(&connection.id)?;
    if let Some(override_password) = request.password.as_deref() {
        loaded.password = override_password.to_owned();
    }
    if let Some(override_enable) = request.enable_password.as_deref() {
        loaded.enable_password = override_enable.to_owned();
    }
    let secrets = zeroize::Zeroizing::new(loaded.secret_values());
    let credentials = worker_credentials_json(&loaded);
    let port = connection
        .port
        .parse::<u16>()
        .ok()
        .filter(|p| *p > 0)
        .unwrap_or(if transport == "telnet" { 23 } else { 22 });
    let device_type = mikomai_core::network::worker_policy::resolve_netmiko_driver(
        &crate::native_features::canonical_device_id(&connection.device_type),
        transport,
    );
    let mut worker_request = json!({
        "op": "test_connection",
        "transport": transport,
        "device_type": device_type,
        "host": resolved_host,
        "username": connection.username,
        "port": port,
        "baud_rate": 9600,
        "credentials": credentials,
        "timeout": request.timeout_seconds as f64
    });
    drop(loaded);
    let result = pool_for(engine.service())?
        .next()
        .execute(worker_request.clone(), &secrets, cancel.clone())
        .await?;
    wipe_secret_json(&mut worker_request);
    if result.status == "cancelled" {
        return Err(AppError::internal("cancelled"));
    }
    let formatted = format_connection_test_result(connection, &result);
    if formatted.0 {
        let _ = engine
            .service()
            .touch_connection_last_connected(&connection.id);
    }
    Ok(formatted)
}
pub async fn device(
    service: &crate::MikomaiService,
    connection: &Value,
    op: &str,
    commands: Value,
    timeout: f64,
    watch_run: bool,
    cancel: &mut watch::Receiver<bool>,
) -> AppResult<WorkerResult> {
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
        .ok_or_else(|| AppError::invalid_input("registered device ID missing"))?;
    let key = if transport == "serial" {
        let host = resolve_serial_host(service, connection["host"].as_str().unwrap_or(""))?;
        format!("serial:{host}")
    } else {
        format!(
            "device:{}",
            uuid::Uuid::parse_str(id).map_err(|_| AppError::internal("invalid device ID"))?
        )
    };
    let change = matches!(op, "config" | "console");
    let locks = service.device_locks.get_or_init(Default::default).clone();
    let slot = crate::api::current_task_slot();
    crate::api::release_task_slot();
    let _lease = if !watch_run {
        if let Some(context) = crate::api::TaskContext::current().filter(|ctx| !ctx.id.is_empty()) {
            context
                .engine
                .wait_device(&context.id, &key, change, transport == "serial", cancel)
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
        let engine = crate::api::TaskContext::current()
            .ok_or_else(|| AppError::invalid_state("task context missing"))?
            .engine;
        Some(engine.scheduler.acquire(cancel).await?)
    } else {
        None
    };
    device_locked(service, connection, op, commands, timeout, cancel.clone()).await
}
pub(super) async fn device_locked(
    service: &crate::MikomaiService,
    connection: &Value,
    op: &str,
    commands: Value,
    timeout: f64,
    cancel: watch::Receiver<bool>,
) -> AppResult<WorkerResult> {
    if op == "show" {
        let device_type = connection["deviceType"].as_str().unwrap_or("");
        validate_show_for_device(&commands, device_type)?;
    }
    let id = connection["id"]
        .as_str()
        .ok_or_else(|| AppError::invalid_input("credential reference missing"))?;
    let has_password = connection["hasPassword"].as_bool().unwrap_or(false);
    let has_enable = connection["hasEnablePassword"].as_bool().unwrap_or(false);
    let loaded = service.secrets().load_device(id)?;
    if let Some(message) = keyring_disabled_credential_error(
        service.secrets().is_keyring_disabled(),
        has_password && loaded.password.is_empty(),
        matches!(op, "config" | "console") && has_enable && loaded.enable_password.is_empty(),
    ) {
        return Err(AppError::invalid_state(message));
    }
    let secrets = zeroize::Zeroizing::new(loaded.secret_values());
    let mut credentials = worker_credentials_json(&loaded);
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
    let resolved_host = if transport == "serial" {
        resolve_serial_host(service, connection["host"].as_str().unwrap_or(""))?
    } else {
        connection["host"].as_str().unwrap_or("").to_string()
    };
    let device_type = mikomai_core::network::worker_policy::resolve_netmiko_driver(
        &crate::native_features::canonical_device_id(
            connection["deviceType"].as_str().unwrap_or("cisco_ios"),
        ),
        transport,
    );
    let request = json!({"op":op,"transport":transport,"device_type":device_type,"host":resolved_host,"username":connection["username"],"port":connection["port"].as_str().and_then(|s|s.parse::<u16>().ok()).unwrap_or(if transport=="telnet" {23} else {22}),"baud_rate":9600,"commands":commands,"credentials":credentials,"timeout":timeout});
    wipe_secret_json(&mut credentials);
    drop(loaded);
    let mut result: WorkerResult = pool_for(service)?
        .next()
        .execute(request, &secrets, cancel)
        .await?;
    if result.status == "completed" {
        if let Some(items) = result.payload.get("outputs").and_then(Value::as_array) {
            let refs: Vec<&str> = items.iter().filter_map(Value::as_str).collect();
            let joined = mikomai_core::network::worker_policy::join_command_outputs(&refs);
            if let Some(obj) = result.payload.as_object_mut() {
                obj.insert("output".to_owned(), Value::String(joined));
            }
        }
        let _ = service.touch_connection_last_connected(id);
    }
    Ok(result)
}

/// Extracts combined command output from a worker payload, preferring the
/// raw `outputs` array (joined in Rust) and falling back to legacy `output`.
pub(super) fn extract_worker_output(payload: &Value) -> String {
    if let Some(items) = payload.get("outputs").and_then(Value::as_array) {
        let refs: Vec<&str> = items.iter().filter_map(Value::as_str).collect();
        return mikomai_core::network::worker_policy::join_command_outputs(&refs);
    }
    payload["output"].as_str().unwrap_or("").to_owned()
}

/// Resolve the serial device path for a Console/Serial connection.
/// An empty host inherits the global `consolePort` from settings.
pub(super) fn resolve_serial_host(
    service: &crate::MikomaiService,
    host: &str,
) -> AppResult<String> {
    let trimmed = host.trim();
    if !trimmed.is_empty() {
        return Ok(trimmed.to_string());
    }
    let global = service
        .load_document("settings")
        .ok()
        .flatten()
        .and_then(|v| {
            v.get("consolePort")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    global.ok_or_else(|| {
        AppError::invalid_input(
            "グローバル設定のシリアル設定が未設定です。設定画面でシリアルポートを指定するか、この機器のシリアルデバイスを選択してください。",
        )
    })
}

/// Shared stored-state entry point with explicit service ownership.
pub fn execute_stored_state_for(
    service: &crate::MikomaiService,
    tool: &str,
    args: &Value,
) -> crate::error::AppResult<Value> {
    let graph = crate::runtime_support::portable_graph_for(service)?;
    service
        .run(graph.execute_state(tool, args))
        .map_err(crate::error::AppError::internal)?
}
