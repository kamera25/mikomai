//! Rust-owned OS and device execution, including immutable approval and credentials.
mod approved;
mod commands;
mod host;
#[cfg(test)]
mod tests;

pub use approved::execute_approved_with_cancel;
pub use commands::execute_tool;
pub(crate) use commands::{arp_command, cpu_command, cpu_usage, show_config};

use commands::validate_show;
use mikomai_adapters::device_worker::{WorkerPool, WorkerResult};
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
pub fn connection(target: &str) -> Result<Value, String> {
    connection_for(&crate::shared_service(), target).map_err(String::from)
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
pub fn snapshot(connection: &Value) -> Result<Value, String> {
    snapshot_for(&crate::shared_service(), connection).map_err(String::from)
}
fn pool_for(
    service: &crate::MikomaiService,
) -> crate::error::AppResult<std::sync::Arc<WorkerPool>> {
    service
        .device_workers
        .get_or_init(|| {
            mikomai_adapters::device_worker::bundled_path()
                .map(|p| std::sync::Arc::new(WorkerPool::new(&p)))
        })
        .as_ref()
        .cloned()
        .map_err(crate::error::AppError::internal)
}
fn pool() -> Result<std::sync::Arc<WorkerPool>, String> {
    pool_for(&crate::shared_service()).map_err(String::from)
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

    let mut loaded = mikomai_adapters::secrets::load(&connection.id)?;
    if let Some(override_password) = request.password.as_deref() {
        loaded.password = override_password.to_owned();
    }
    if let Some(override_enable) = request.enable_password.as_deref() {
        loaded.enable_password = override_enable.to_owned();
    }
    let secrets = zeroize::Zeroizing::new(loaded.secret_values());
    let credentials = loaded.to_worker_json();
    let port = connection
        .port
        .parse::<u16>()
        .ok()
        .filter(|p| *p > 0)
        .unwrap_or(if transport == "telnet" { 23 } else { 22 });
    let mut worker_request = json!({
        "op": "test_connection",
        "transport": transport,
        "device_type": crate::native_features::canonical_device_id(&connection.device_type),
        "host": connection.host,
        "username": connection.username,
        "port": port,
        "credentials": credentials,
        "timeout": request.timeout_seconds as f64
    });
    drop(loaded);
    let result = pool()?
        .next()
        .execute(worker_request.clone(), &secrets, cancel.clone())
        .await?;
    mikomai_adapters::secrets::wipe(&mut worker_request);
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
pub(super) async fn device_locked(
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
    let loaded = mikomai_adapters::secrets::load(id)?;
    let secrets = zeroize::Zeroizing::new(loaded.secret_values());
    let mut credentials = loaded.to_worker_json();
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
    drop(loaded);
    pool()?.next().execute(request, &secrets, cancel).await
}

/// Shared stored-state entry point used by CLI and native callers.
pub fn execute_stored_state(tool: &str, args: &Value) -> Result<Value, String> {
    let graph = crate::runtime_support::portable_graph()?;
    crate::shared_service().run(mikomai_adapters::state::execute(&graph, tool, args))?
}
