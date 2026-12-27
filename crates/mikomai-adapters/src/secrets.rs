//! OS credential ownership. Secrets are not exposed through queries or events.
#[cfg(any(
    target_os = "macos",
    target_os = "windows",
    feature = "test-memory-secrets"
))]
use serde_json::json;
use serde_json::Value;
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};
#[cfg(any(target_os = "macos", target_os = "windows"))]
const SERVICE: &str = "com.mikomai.native.v1";
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn update_entries(id: &str, entries: &[(&str, Option<&str>)]) -> Result<(), String> {
    let id = uuid::Uuid::parse_str(id)
        .map_err(|_| "invalid credential reference")?
        .to_string();
    for (kind, value) in entries {
        if let Some(value) = value {
            let entry = keyring::Entry::new(SERVICE, &format!("{id}:{kind}"))
                .map_err(|_| "credential store unavailable")?;
            if value.is_empty() {
                match entry.delete_credential() {
                    Ok(()) | Err(keyring::Error::NoEntry) => {}
                    Err(_) => return Err("credential deletion failed".into()),
                }
            } else {
                entry
                    .set_password(value)
                    .map_err(|_| "credential save failed")?;
            }
        }
    }
    Ok(())
}
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn read_entry(id: &str, kind: &str) -> Result<String, String> {
    match keyring::Entry::new(SERVICE, &format!("{id}:{kind}"))
        .map_err(|_| "credential store unavailable")?
        .get_password()
    {
        Ok(value) => Ok(value),
        Err(keyring::Error::NoEntry) => Ok(String::new()),
        Err(_) => Err("credential read failed".into()),
    }
}
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn update(id: &str, password: Option<&str>, enable: Option<&str>) -> Result<(), String> {
    update_entries(id, &[("password", password), ("enable", enable)])
}
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn load(id: &str) -> Result<Value, String> {
    let id = uuid::Uuid::parse_str(id)
        .map_err(|_| "invalid credential reference")?
        .to_string();
    Ok(json!({
        "password": read_entry(&id, "password")?,
        "enablePassword": read_entry(&id, "enable")?
    }))
}
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn update_snmp(
    id: &str,
    community: Option<&str>,
    auth_passphrase: Option<&str>,
    priv_passphrase: Option<&str>,
) -> Result<(), String> {
    update_entries(
        id,
        &[
            ("snmp_community", community),
            ("snmp_auth_pass", auth_passphrase),
            ("snmp_priv_pass", priv_passphrase),
        ],
    )
}
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn load_snmp(id: &str) -> Result<Value, String> {
    let id = uuid::Uuid::parse_str(id)
        .map_err(|_| "invalid credential reference")?
        .to_string();
    Ok(json!({
        "community": read_entry(&id, "snmp_community")?,
        "authPassphrase": read_entry(&id, "snmp_auth_pass")?,
        "privPassphrase": read_entry(&id, "snmp_priv_pass")?
    }))
}
pub fn fingerprint(id: &str) -> Result<String, String> {
    let mut secrets = load(id)?;
    let mut snmp = load_snmp(id)?;
    let material = Zeroizing::new(format!(
        "{}\0{}\0{}\0{}\0{}",
        secrets["password"].as_str().unwrap_or(""),
        secrets["enablePassword"].as_str().unwrap_or(""),
        snmp["community"].as_str().unwrap_or(""),
        snmp["authPassphrase"].as_str().unwrap_or(""),
        snmp["privPassphrase"].as_str().unwrap_or("")
    ));
    let fingerprint: String = Sha256::digest(material.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    wipe(&mut secrets);
    wipe(&mut snmp);
    Ok(fingerprint)
}

#[cfg(all(
    feature = "test-memory-secrets",
    not(any(target_os = "macos", target_os = "windows"))
))]
fn memory_store(
) -> &'static std::sync::Mutex<std::collections::HashMap<String, [String; 5]>> {
    static STORE: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<String, [String; 5]>>,
    > = std::sync::OnceLock::new();
    STORE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

#[cfg(all(
    feature = "test-memory-secrets",
    not(any(target_os = "macos", target_os = "windows"))
))]
pub fn update(id: &str, password: Option<&str>, enable: Option<&str>) -> Result<(), String> {
    let id = uuid::Uuid::parse_str(id)
        .map_err(|_| "invalid credential reference")?
        .to_string();
    let mut store = memory_store()
        .lock()
        .map_err(|_| "credential store unavailable")?;
    let entry = store.entry(id).or_default();
    if let Some(value) = password {
        entry[0] = value.to_owned();
    }
    if let Some(value) = enable {
        entry[1] = value.to_owned();
    }
    Ok(())
}

#[cfg(all(
    feature = "test-memory-secrets",
    not(any(target_os = "macos", target_os = "windows"))
))]
pub fn load(id: &str) -> Result<Value, String> {
    let id = uuid::Uuid::parse_str(id)
        .map_err(|_| "invalid credential reference")?
        .to_string();
    let store = memory_store()
        .lock()
        .map_err(|_| "credential store unavailable")?;
    let entry = store.get(&id).cloned().unwrap_or_default();
    Ok(json!({"password": entry[0], "enablePassword": entry[1]}))
}

#[cfg(all(
    feature = "test-memory-secrets",
    not(any(target_os = "macos", target_os = "windows"))
))]
pub fn update_snmp(
    id: &str,
    community: Option<&str>,
    auth_passphrase: Option<&str>,
    priv_passphrase: Option<&str>,
) -> Result<(), String> {
    let id = uuid::Uuid::parse_str(id)
        .map_err(|_| "invalid credential reference")?
        .to_string();
    let mut store = memory_store()
        .lock()
        .map_err(|_| "credential store unavailable")?;
    let entry = store.entry(id).or_default();
    if let Some(value) = community {
        entry[2] = value.to_owned();
    }
    if let Some(value) = auth_passphrase {
        entry[3] = value.to_owned();
    }
    if let Some(value) = priv_passphrase {
        entry[4] = value.to_owned();
    }
    Ok(())
}

#[cfg(all(
    feature = "test-memory-secrets",
    not(any(target_os = "macos", target_os = "windows"))
))]
pub fn load_snmp(id: &str) -> Result<Value, String> {
    let id = uuid::Uuid::parse_str(id)
        .map_err(|_| "invalid credential reference")?
        .to_string();
    let store = memory_store()
        .lock()
        .map_err(|_| "credential store unavailable")?;
    let entry = store.get(&id).cloned().unwrap_or_default();
    Ok(json!({
        "community": entry[2],
        "authPassphrase": entry[3],
        "privPassphrase": entry[4]
    }))
}

#[cfg(not(any(
    target_os = "macos",
    target_os = "windows",
    feature = "test-memory-secrets"
)))]
pub fn update(_: &str, _: Option<&str>, _: Option<&str>) -> Result<(), String> {
    Err("OS credential provider is not implemented on this platform".into())
}
#[cfg(not(any(
    target_os = "macos",
    target_os = "windows",
    feature = "test-memory-secrets"
)))]
pub fn load(_: &str) -> Result<Value, String> {
    Err("OS credential provider is not implemented on this platform".into())
}
#[cfg(not(any(
    target_os = "macos",
    target_os = "windows",
    feature = "test-memory-secrets"
)))]
pub fn update_snmp(
    _: &str,
    _: Option<&str>,
    _: Option<&str>,
    _: Option<&str>,
) -> Result<(), String> {
    Err("OS credential provider is not implemented on this platform".into())
}
#[cfg(not(any(
    target_os = "macos",
    target_os = "windows",
    feature = "test-memory-secrets"
)))]
pub fn load_snmp(_: &str) -> Result<Value, String> {
    Err("OS credential provider is not implemented on this platform".into())
}

/// Best-effort erasure of transient secret-bearing JSON buffers.
pub fn wipe(value: &mut Value) {
    match value {
        Value::String(text) => text.zeroize(),
        Value::Object(values) => values.values_mut().for_each(wipe),
        Value::Array(values) => values.iter_mut().for_each(wipe),
        _ => {}
    }
}
