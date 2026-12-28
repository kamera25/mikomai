//! TCP connectivity checks and credential-redacted device reports.
use crate::error::{AppError, AppResult};
pub fn test_tcp_connection_core(host: &str, port: u16, timeout_ms: u32) -> AppResult<String> {
    use std::net::{TcpStream, ToSocketAddrs};
    use std::time::{Duration, Instant};

    if port == 0 {
        return Err(AppError::internal("port must be between 1 and 65535"));
    }
    let trimmed = host.trim();
    if trimmed.is_empty() {
        return Err(AppError::internal(
            "ホスト名またはIPアドレスが指定されていません。",
        ));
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

    let addrs = addr_str.to_socket_addrs().map_err(|e| {
        AppError::internal(format!(
            "ホスト '{}' の名前解決に失敗しました: {e}",
            trimmed
        ))
    })?;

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
    Err(AppError::internal(format!(
        "接続失敗 (ポート {port}): {}",
        last_err.unwrap_or_else(|| "アドレスが見つかりませんでした".into())
    )))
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
