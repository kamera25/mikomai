//! OS credential ownership. Secrets are not exposed through queries or events.
use crate::error::{AdapterError, AdapterResult};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use zeroize::{Zeroize, Zeroizing};

/// Environment variable that disables OS keyring (Keychain / Credential Manager) access.
pub const DISABLE_KEYRING_ENV: &str = "MIKOMAI_DISABLE_KEYRING";

/// Optional explicit path to a `.env` file used when the OS keyring is disabled.
pub const ENV_FILE_VAR: &str = "MIKOMAI_ENV_FILE";

static KEYRING_DISABLED_BY_SETTING: AtomicBool = AtomicBool::new(false);

fn parse_env_truthy(raw: &str) -> bool {
    matches!(
        raw.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

/// Enable or disable OS keyring access via application settings.
pub fn set_keyring_disabled(disabled: bool) {
    KEYRING_DISABLED_BY_SETTING.store(disabled, Ordering::Relaxed);
}

/// Returns true when OS keyring access is disabled by `MIKOMAI_DISABLE_KEYRING`.
pub fn is_keyring_disabled_by_env() -> bool {
    std::env::var(DISABLE_KEYRING_ENV)
        .map(|raw| parse_env_truthy(&raw))
        .unwrap_or(false)
}

/// Returns true when OS keyring access is disabled by environment variable or settings.
pub fn is_keyring_disabled() -> bool {
    is_keyring_disabled_by_env() || KEYRING_DISABLED_BY_SETTING.load(Ordering::Relaxed)
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn keyring_disabled_error() -> AdapterError {
    AdapterError::unavailable(format!(
        "keyring is disabled by configuration or {DISABLE_KEYRING_ENV}"
    ))
}

fn normalized_cred_id(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect()
}

fn dotenv_candidate_paths() -> Vec<PathBuf> {
    if let Some(explicit) = std::env::var_os(ENV_FILE_VAR) {
        if !explicit.is_empty() {
            return vec![PathBuf::from(explicit)];
        }
    }
    let mut paths = vec![PathBuf::from(".env")];
    #[cfg(target_os = "macos")]
    if let Some(home) = std::env::var_os("HOME") {
        paths.push(PathBuf::from(home).join("Library/Application Support/Mikomai/.env"));
    }
    #[cfg(target_os = "windows")]
    if let Some(appdata) = std::env::var_os("APPDATA") {
        paths.push(PathBuf::from(appdata).join("Mikomai").join(".env"));
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    if let Some(home) = std::env::var_os("HOME") {
        paths.push(PathBuf::from(home).join(".config/mikomai/.env"));
    }
    paths
}

fn parse_dotenv(content: &str) -> HashMap<String, Zeroizing<String>> {
    let mut map = HashMap::new();
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line).trim();
        let Some((raw_key, raw_value)) = line.split_once('=') else {
            continue;
        };
        let key = raw_key.trim();
        if key.is_empty() {
            continue;
        }
        let value = raw_value.trim();
        let unquoted = if (value.starts_with('"') && value.ends_with('"') && value.len() >= 2)
            || (value.starts_with('\'') && value.ends_with('\'') && value.len() >= 2)
        {
            &value[1..value.len() - 1]
        } else {
            value
        };
        map.insert(key.to_owned(), Zeroizing::new(unquoted.to_owned()));
    }
    map
}

fn load_dotenv_map() -> HashMap<String, Zeroizing<String>> {
    for path in dotenv_candidate_paths() {
        if let Ok(content) = std::fs::read_to_string(&path) {
            let content = Zeroizing::new(content);
            return parse_dotenv(&content);
        }
    }
    HashMap::new()
}

fn lookup_secret_from_map(
    dotenv: &HashMap<String, Zeroizing<String>>,
    specific_key: &str,
    default_key: &str,
) -> String {
    for key in [specific_key, default_key] {
        if let Ok(value) = std::env::var(key) {
            if !value.is_empty() {
                return value;
            }
        }
        if let Some(value) = dotenv.get(key) {
            if !value.is_empty() {
                return value.as_str().to_owned();
            }
        }
    }
    String::new()
}

fn load_bundle_from_env_map(
    id: &str,
    dotenv: &HashMap<String, Zeroizing<String>>,
) -> CredentialBundle {
    let norm = normalized_cred_id(id);
    CredentialBundle {
        password: lookup_secret_from_map(
            dotenv,
            &format!("MIKOMAI_CRED_{norm}_PASSWORD"),
            "MIKOMAI_DEVICE_PASSWORD",
        ),
        enable: lookup_secret_from_map(
            dotenv,
            &format!("MIKOMAI_CRED_{norm}_ENABLE_PASSWORD"),
            "MIKOMAI_DEVICE_ENABLE_PASSWORD",
        ),
        snmp_community: lookup_secret_from_map(
            dotenv,
            &format!("MIKOMAI_CRED_{norm}_SNMP_COMMUNITY"),
            "MIKOMAI_SNMP_COMMUNITY",
        ),
        snmp_auth_pass: lookup_secret_from_map(
            dotenv,
            &format!("MIKOMAI_CRED_{norm}_SNMP_AUTH_PASSPHRASE"),
            "MIKOMAI_SNMP_AUTH_PASSPHRASE",
        ),
        snmp_priv_pass: lookup_secret_from_map(
            dotenv,
            &format!("MIKOMAI_CRED_{norm}_SNMP_PRIV_PASSPHRASE"),
            "MIKOMAI_SNMP_PRIV_PASSPHRASE",
        ),
    }
}

fn load_bundle_from_env(id: &str) -> CredentialBundle {
    let dotenv = load_dotenv_map();
    load_bundle_from_env_map(id, &dotenv)
}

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

/// All credentials for a single connection stored together in one OS keychain entry.
///
/// Storing every field inside a single entry avoids prompting the user multiple
/// times (e.g. once for `password` and once for `enable`) on macOS Keychain.
#[derive(Default, Serialize, Deserialize)]
struct CredentialBundle {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    password: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    enable: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    snmp_community: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    snmp_auth_pass: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    snmp_priv_pass: String,
}

impl CredentialBundle {
    fn is_empty(&self) -> bool {
        self.password.is_empty()
            && self.enable.is_empty()
            && self.snmp_community.is_empty()
            && self.snmp_auth_pass.is_empty()
            && self.snmp_priv_pass.is_empty()
    }

    fn apply_device(&mut self, password: Option<&str>, enable: Option<&str>) {
        if let Some(value) = password {
            self.password.zeroize();
            self.password = value.to_owned();
        }
        if let Some(value) = enable {
            self.enable.zeroize();
            self.enable = value.to_owned();
        }
    }

    fn apply_snmp(
        &mut self,
        community: Option<&str>,
        auth_passphrase: Option<&str>,
        priv_passphrase: Option<&str>,
    ) {
        if let Some(value) = community {
            self.snmp_community.zeroize();
            self.snmp_community = value.to_owned();
        }
        if let Some(value) = auth_passphrase {
            self.snmp_auth_pass.zeroize();
            self.snmp_auth_pass = value.to_owned();
        }
        if let Some(value) = priv_passphrase {
            self.snmp_priv_pass.zeroize();
            self.snmp_priv_pass = value.to_owned();
        }
    }

    fn into_device(mut self) -> DeviceSecrets {
        DeviceSecrets {
            password: std::mem::take(&mut self.password),
            enable_password: std::mem::take(&mut self.enable),
        }
    }

    fn into_snmp(mut self) -> SnmpSecrets {
        SnmpSecrets {
            community: std::mem::take(&mut self.snmp_community),
            auth_passphrase: std::mem::take(&mut self.snmp_auth_pass),
            priv_passphrase: std::mem::take(&mut self.snmp_priv_pass),
        }
    }

    fn fingerprint(&self) -> String {
        let material = Zeroizing::new(format!(
            "{}\0{}\0{}\0{}\0{}",
            self.password,
            self.enable,
            self.snmp_community,
            self.snmp_auth_pass,
            self.snmp_priv_pass
        ));
        Sha256::digest(material.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    fn from_json(raw: &str) -> AdapterResult<Self> {
        serde_json::from_str(raw).map_err(|_| AdapterError::secret("credential read failed"))
    }

    fn to_zeroized_json(&self) -> AdapterResult<Zeroizing<String>> {
        serde_json::to_string(self)
            .map(Zeroizing::new)
            .map_err(|_| AdapterError::secret("credential save failed"))
    }
}

impl Drop for CredentialBundle {
    fn drop(&mut self) {
        self.password.zeroize();
        self.enable.zeroize();
        self.snmp_community.zeroize();
        self.snmp_auth_pass.zeroize();
        self.snmp_priv_pass.zeroize();
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
const SERVICE: &str = "com.mikomai.native.v1";

#[cfg(any(target_os = "macos", target_os = "windows"))]
const BUNDLE_KIND: &str = "credentials";

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn parse_id(id: &str) -> AdapterResult<String> {
    uuid::Uuid::parse_str(id)
        .map(|u| u.to_string())
        .map_err(|_| AdapterError::invalid_input("invalid credential reference"))
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn entry_for(id: &str) -> AdapterResult<keyring::Entry> {
    keyring::Entry::new(SERVICE, &format!("{id}:{BUNDLE_KIND}"))
        .map_err(|_| AdapterError::secret("credential store unavailable"))
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn load_bundle_parsed(id: &str) -> AdapterResult<CredentialBundle> {
    match entry_for(id)?.get_password() {
        Ok(value) => {
            let raw = Zeroizing::new(value);
            CredentialBundle::from_json(&raw)
        }
        Err(keyring::Error::NoEntry) => Ok(CredentialBundle::default()),
        Err(_) => Err(AdapterError::secret("credential read failed")),
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn load_bundle(id: &str) -> AdapterResult<CredentialBundle> {
    load_bundle_parsed(&parse_id(id)?)
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn write_bundle(id: &str, bundle: &CredentialBundle) -> AdapterResult<()> {
    let entry = entry_for(id)?;
    if bundle.is_empty() {
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(AdapterError::secret("credential deletion failed")),
        }
    } else {
        let json = bundle.to_zeroized_json()?;
        entry
            .set_password(&json)
            .map_err(|_| AdapterError::secret("credential save failed"))
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn update(id: &str, password: Option<&str>, enable: Option<&str>) -> AdapterResult<()> {
    if is_keyring_disabled() {
        return Err(keyring_disabled_error());
    }
    let id = parse_id(id)?;
    let mut bundle = load_bundle_parsed(&id)?;
    bundle.apply_device(password, enable);
    write_bundle(&id, &bundle)
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn load(id: &str) -> AdapterResult<DeviceSecrets> {
    if is_keyring_disabled() {
        return Ok(load_bundle_from_env(id).into_device());
    }
    Ok(load_bundle(id)?.into_device())
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn update_snmp(
    id: &str,
    community: Option<&str>,
    auth_passphrase: Option<&str>,
    priv_passphrase: Option<&str>,
) -> AdapterResult<()> {
    if is_keyring_disabled() {
        return Err(keyring_disabled_error());
    }
    let id = parse_id(id)?;
    let mut bundle = load_bundle_parsed(&id)?;
    bundle.apply_snmp(community, auth_passphrase, priv_passphrase);
    write_bundle(&id, &bundle)
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn load_snmp(id: &str) -> AdapterResult<SnmpSecrets> {
    if is_keyring_disabled() {
        return Ok(load_bundle_from_env(id).into_snmp());
    }
    Ok(load_bundle(id)?.into_snmp())
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn fingerprint(id: &str) -> AdapterResult<String> {
    if is_keyring_disabled() {
        return Ok(load_bundle_from_env(id).fingerprint());
    }
    Ok(load_bundle(id)?.fingerprint())
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn fingerprint(id: &str) -> AdapterResult<String> {
    let secrets = load(id)?;
    let snmp = load_snmp(id)?;
    let bundle = CredentialBundle {
        password: secrets.password.clone(),
        enable: secrets.enable_password.clone(),
        snmp_community: snmp.community.clone(),
        snmp_auth_pass: snmp.auth_passphrase.clone(),
        snmp_priv_pass: snmp.priv_passphrase.clone(),
    };
    Ok(bundle.fingerprint())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundle_round_trips_preserves_omitted_and_clears_empty() {
        let mut bundle = CredentialBundle::default();
        assert!(bundle.is_empty());

        bundle.apply_device(Some("pw-日本語"), Some("en-secret"));
        bundle.apply_snmp(Some("public"), Some("auth-p"), None);
        assert!(!bundle.is_empty());

        let json = bundle.to_zeroized_json().unwrap();
        let mut restored = CredentialBundle::from_json(&json).unwrap();
        assert_eq!(restored.password, "pw-日本語");
        assert_eq!(restored.enable, "en-secret");
        assert_eq!(restored.snmp_community, "public");
        assert_eq!(restored.snmp_auth_pass, "auth-p");
        assert!(restored.snmp_priv_pass.is_empty());

        let expected_fp: String =
            Sha256::digest(b"pw-\xE6\x97\xA5\xE6\x9C\xAC\xE8\xAA\x9E\0en-secret\0public\0auth-p\0")
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
        assert_eq!(restored.fingerprint(), expected_fp);

        restored.apply_device(None, Some(""));
        assert_eq!(restored.password, "pw-日本語");
        assert!(restored.enable.is_empty());

        restored.apply_device(Some(""), None);
        restored.apply_snmp(Some(""), Some(""), Some(""));
        assert!(restored.is_empty());
    }

    #[test]
    fn bundle_rejects_invalid_json_without_leaking_input() {
        let err = CredentialBundle::from_json("super-secret-corrupt")
            .err()
            .unwrap();
        assert!(!err.message.contains("super-secret"));
    }

    #[test]
    fn parse_env_truthy_accepts_expected_values() {
        for raw in ["1", "true", "TRUE", " yes ", "On"] {
            assert!(parse_env_truthy(raw), "expected truthy for {raw:?}");
        }
        for raw in ["0", "false", "no", "off", "", "invalid"] {
            assert!(!parse_env_truthy(raw), "expected falsy for {raw:?}");
        }
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    #[test]
    fn disabled_keyring_skips_os_reads_and_rejects_writes() {
        set_keyring_disabled(true);
        let id = "00000000-0000-0000-0000-000000000001";
        let device = load(id).unwrap();
        let snmp = load_snmp(id).unwrap();
        let fp = fingerprint(id).unwrap();
        let write_err = update(id, Some("pw"), None).unwrap_err();
        let snmp_write_err = update_snmp(id, Some("public"), None, None).unwrap_err();
        set_keyring_disabled(false);

        assert!(device.password.is_empty() && device.enable_password.is_empty());
        assert!(
            snmp.community.is_empty()
                && snmp.auth_passphrase.is_empty()
                && snmp.priv_passphrase.is_empty()
        );
        assert_eq!(fp, CredentialBundle::default().fingerprint());
        assert!(write_err.message.contains(DISABLE_KEYRING_ENV));
        assert!(snmp_write_err.message.contains(DISABLE_KEYRING_ENV));
    }

    #[test]
    fn dotenv_parser_and_fallback_resolve_specific_before_default() {
        let content = r#"
# comment line
export MIKOMAI_DEVICE_PASSWORD="default-password"
MIKOMAI_CRED_00000000_0000_0000_0000_000000000001_PASSWORD='specific-password'
MIKOMAI_DEVICE_ENABLE_PASSWORD=default-enable
MIKOMAI_SNMP_COMMUNITY="public"
"#;
        let map = parse_dotenv(content);
        let specific = load_bundle_from_env_map("00000000-0000-0000-0000-000000000001", &map);
        assert_eq!(specific.password, "specific-password");
        assert_eq!(specific.enable, "default-enable");
        assert_eq!(specific.snmp_community, "public");

        let fallback = load_bundle_from_env_map("00000000-0000-0000-0000-000000000002", &map);
        assert_eq!(fallback.password, "default-password");
        assert_eq!(fallback.enable, "default-enable");
    }
}
