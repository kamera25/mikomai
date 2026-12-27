//! OS credential ownership. Secrets are not exposed through queries or events.
use crate::error::{AdapterError, AdapterResult};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};

/// Zeroized-on-drop device login credentials loaded from the OS credential store.
#[derive(Clone, Default)]
pub struct DeviceSecrets {
    pub password: String,
    pub enable_password: String,
}

impl DeviceSecrets {
    pub fn secret_values(&self) -> Vec<String> {
        let mut values = Vec::new();
        if !self.password.is_empty() {
            values.push(self.password.clone());
        }
        if !self.enable_password.is_empty() {
            values.push(self.enable_password.clone());
        }
        values
    }

    pub fn to_worker_json(&self) -> Value {
        json!({
            "password": self.password,
            "enablePassword": self.enable_password,
        })
    }

    pub fn to_zeroized_json_string(&self) -> Zeroizing<String> {
        let mut value = self.to_worker_json();
        let text = Zeroizing::new(value.to_string());
        wipe(&mut value);
        text
    }
}

impl Drop for DeviceSecrets {
    fn drop(&mut self) {
        self.password.zeroize();
        self.enable_password.zeroize();
    }
}

/// Zeroized-on-drop SNMP credentials loaded from the OS credential store.
#[derive(Clone, Default)]
pub struct SnmpSecrets {
    pub community: String,
    pub auth_passphrase: String,
    pub priv_passphrase: String,
}

impl Drop for SnmpSecrets {
    fn drop(&mut self) {
        self.community.zeroize();
        self.auth_passphrase.zeroize();
        self.priv_passphrase.zeroize();
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
const SERVICE: &str = "com.mikomai.native.v1";

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn parse_id(id: &str) -> AdapterResult<String> {
    uuid::Uuid::parse_str(id)
        .map(|u| u.to_string())
        .map_err(|_| AdapterError::invalid_input("invalid credential reference"))
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn update_entries(id: &str, entries: &[(&str, Option<&str>)]) -> AdapterResult<()> {
    let id = parse_id(id)?;
    for (kind, value) in entries {
        if let Some(value) = value {
            let entry = keyring::Entry::new(SERVICE, &format!("{id}:{kind}"))
                .map_err(|_| AdapterError::secret("credential store unavailable"))?;
            if value.is_empty() {
                match entry.delete_credential() {
                    Ok(()) | Err(keyring::Error::NoEntry) => {}
                    Err(_) => return Err(AdapterError::secret("credential deletion failed")),
                }
            } else {
                entry
                    .set_password(value)
                    .map_err(|_| AdapterError::secret("credential save failed"))?;
            }
        }
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn read_entry(id: &str, kind: &str) -> AdapterResult<String> {
    match keyring::Entry::new(SERVICE, &format!("{id}:{kind}"))
        .map_err(|_| AdapterError::secret("credential store unavailable"))?
        .get_password()
    {
        Ok(value) => Ok(value),
        Err(keyring::Error::NoEntry) => Ok(String::new()),
        Err(_) => Err(AdapterError::secret("credential read failed")),
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn update(id: &str, password: Option<&str>, enable: Option<&str>) -> AdapterResult<()> {
    update_entries(id, &[("password", password), ("enable", enable)])
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn load(id: &str) -> AdapterResult<DeviceSecrets> {
    let id = parse_id(id)?;
    Ok(DeviceSecrets {
        password: read_entry(&id, "password")?,
        enable_password: read_entry(&id, "enable")?,
    })
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn update_snmp(
    id: &str,
    community: Option<&str>,
    auth_passphrase: Option<&str>,
    priv_passphrase: Option<&str>,
) -> AdapterResult<()> {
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
pub fn load_snmp(id: &str) -> AdapterResult<SnmpSecrets> {
    let id = parse_id(id)?;
    Ok(SnmpSecrets {
        community: read_entry(&id, "snmp_community")?,
        auth_passphrase: read_entry(&id, "snmp_auth_pass")?,
        priv_passphrase: read_entry(&id, "snmp_priv_pass")?,
    })
}

pub fn fingerprint(id: &str) -> AdapterResult<String> {
    let secrets = load(id)?;
    let snmp = load_snmp(id)?;
    let material = Zeroizing::new(format!(
        "{}\0{}\0{}\0{}\0{}",
        secrets.password,
        secrets.enable_password,
        snmp.community,
        snmp.auth_passphrase,
        snmp.priv_passphrase
    ));
    let fingerprint: String = Sha256::digest(material.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok(fingerprint)
}

#[cfg(all(
    feature = "test-memory-secrets",
    not(any(target_os = "macos", target_os = "windows"))
))]
fn memory_store() -> &'static std::sync::Mutex<std::collections::HashMap<String, [String; 5]>> {
    static STORE: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<String, [String; 5]>>,
    > = std::sync::OnceLock::new();
    STORE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

#[cfg(all(
    feature = "test-memory-secrets",
    not(any(target_os = "macos", target_os = "windows"))
))]
pub fn update(id: &str, password: Option<&str>, enable: Option<&str>) -> AdapterResult<()> {
    let id = uuid::Uuid::parse_str(id)
        .map_err(|_| AdapterError::invalid_input("invalid credential reference"))?
        .to_string();
    let mut store = memory_store()
        .lock()
        .map_err(|_| AdapterError::lock_poisoned("credential store unavailable"))?;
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
pub fn load(id: &str) -> AdapterResult<DeviceSecrets> {
    let id = uuid::Uuid::parse_str(id)
        .map_err(|_| AdapterError::invalid_input("invalid credential reference"))?
        .to_string();
    let store = memory_store()
        .lock()
        .map_err(|_| AdapterError::lock_poisoned("credential store unavailable"))?;
    let entry = store.get(&id).cloned().unwrap_or_default();
    Ok(DeviceSecrets {
        password: entry[0].clone(),
        enable_password: entry[1].clone(),
    })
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
) -> AdapterResult<()> {
    let id = uuid::Uuid::parse_str(id)
        .map_err(|_| AdapterError::invalid_input("invalid credential reference"))?
        .to_string();
    let mut store = memory_store()
        .lock()
        .map_err(|_| AdapterError::lock_poisoned("credential store unavailable"))?;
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
pub fn load_snmp(id: &str) -> AdapterResult<SnmpSecrets> {
    let id = uuid::Uuid::parse_str(id)
        .map_err(|_| AdapterError::invalid_input("invalid credential reference"))?
        .to_string();
    let store = memory_store()
        .lock()
        .map_err(|_| AdapterError::lock_poisoned("credential store unavailable"))?;
    let entry = store.get(&id).cloned().unwrap_or_default();
    Ok(SnmpSecrets {
        community: entry[2].clone(),
        auth_passphrase: entry[3].clone(),
        priv_passphrase: entry[4].clone(),
    })
}

#[cfg(not(any(
    target_os = "macos",
    target_os = "windows",
    feature = "test-memory-secrets"
)))]
pub fn update(_: &str, _: Option<&str>, _: Option<&str>) -> AdapterResult<()> {
    Err(AdapterError::unavailable(
        "OS credential provider is not implemented on this platform",
    ))
}

#[cfg(not(any(
    target_os = "macos",
    target_os = "windows",
    feature = "test-memory-secrets"
)))]
pub fn load(_: &str) -> AdapterResult<DeviceSecrets> {
    Err(AdapterError::unavailable(
        "OS credential provider is not implemented on this platform",
    ))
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
) -> AdapterResult<()> {
    Err(AdapterError::unavailable(
        "OS credential provider is not implemented on this platform",
    ))
}

#[cfg(not(any(
    target_os = "macos",
    target_os = "windows",
    feature = "test-memory-secrets"
)))]
pub fn load_snmp(_: &str) -> AdapterResult<SnmpSecrets> {
    Err(AdapterError::unavailable(
        "OS credential provider is not implemented on this platform",
    ))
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
