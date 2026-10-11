//! Device metadata import and TCP connectivity checks.
use crate::bridge::{error_result, result, MikomaiResult};
use mikomai_adapters::device::JsonDeviceRegistry;
use std::ffi::{c_char, CStr};
use std::path::PathBuf;

pub unsafe fn mikomai_device_registry_read(path: *const c_char) -> MikomaiResult {
    if path.is_null() {
        return error_result("device registry path must not be null".into());
    }
    let caught = std::panic::catch_unwind(|| {
        let path = PathBuf::from(CStr::from_ptr(path).to_str().map_err(|e| e.to_string())?);
        let metadata = std::fs::metadata(&path)
            .map_err(|e| format!("failed to read device registry metadata: {e}"))?;
        if metadata.len() > 2 * 1024 * 1024 {
            return Err("機器情報ファイルは2 MiB以下にしてください。".to_string());
        }
        let devices = JsonDeviceRegistry::at(path).list()?;
        serde_json::to_string(&devices)
            .map_err(|e| format!("failed to encode device metadata: {e}"))
    });
    match caught {
        Ok(Ok(value)) => result(0, value),
        Ok(Err(error)) => error_result(error),
        Err(_) => error_result("device registry import failed unexpectedly".into()),
    }
}

/// Tests TCP connectivity to a host and port with timeout in milliseconds.
pub unsafe fn mikomai_test_tcp_connection(
    host: *const c_char,
    port: u16,
    timeout_ms: u32,
) -> MikomaiResult {
    if host.is_null() {
        return error_result("host must not be null".into());
    }
    let caught = std::panic::catch_unwind(|| {
        let host_str = CStr::from_ptr(host).to_str().map_err(|e| e.to_string())?;
        test_tcp_connection_core(host_str, port, timeout_ms)
    });
    match caught {
        Ok(Ok(report)) => result(0, report),
        Ok(Err(error)) => error_result(error),
        Err(_) => error_result("connection test failed unexpectedly".into()),
    }
}

pub fn test_tcp_connection_core(host: &str, port: u16, timeout_ms: u32) -> Result<String, String> {
    use std::net::{TcpStream, ToSocketAddrs};
    use std::time::{Duration, Instant};

    if port == 0 {
        return Err("port must be between 1 and 65535".into());
    }
    let trimmed = host.trim();
    if trimmed.is_empty() {
        return Err("ホスト名またはIPアドレスが指定されていません。".into());
    }
    let addr_str = if trimmed.contains(':') && !trimmed.starts_with('[') {
        format!("[{}]:{}", trimmed, port)
    } else {
        format!("{}:{}", trimmed, port)
    };
    let timeout = Duration::from_millis(if timeout_ms == 0 {
        2000
    } else {
        timeout_ms as u64
    });
    let start = Instant::now();

    let addrs = addr_str
        .to_socket_addrs()
        .map_err(|e| format!("ホスト '{}' の名前解決に失敗しました: {e}", trimmed))?;

    let mut last_err = None;
    for addr in addrs {
        match TcpStream::connect_timeout(&addr, timeout) {
            Ok(_stream) => {
                let latency = start.elapsed().as_millis();
                return Ok(format!(
                    "接続成功: {} (ポート {}, {} ms)",
                    addr, port, latency
                ));
            }
            Err(e) => {
                last_err = Some(format!("{addr}: {e}"));
            }
        }
    }
    Err(format!(
        "接続失敗 (ポート {port}): {}",
        last_err.unwrap_or_else(|| "アドレスが見つかりませんでした".into())
    ))
}

pub(super) fn strip_model_credentials(value: &mut serde_json::Value) {
    const SECRET_KEYS: &[&str] = &[
        "password",
        "pass",
        "secret",
        "privatekey",
        "credentials",
        "username",
        "user",
        "passphrase",
        "enablepassword",
        "token",
        "community",
        "authkey",
        "sharedsecret",
    ];
    match value {
        serde_json::Value::Object(object) => {
            object.retain(|key, _| {
                let normalized = key.to_ascii_lowercase().replace(['_', '-', ' '], "");
                !SECRET_KEYS.contains(&normalized.as_str())
            });
            for child in object.values_mut() {
                strip_model_credentials(child);
            }
        }
        serde_json::Value::Array(values) => values.iter_mut().for_each(strip_model_credentials),
        _ => {}
    }
}
