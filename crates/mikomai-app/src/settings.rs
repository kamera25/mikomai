//! Application settings with canonical defaults and a typed public boundary.
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuntimeLlmBackend {
    Llamacpp,
    Apple,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct SettingsRecord {
    pub history_limit: i64,
    pub temperature: f64,
    pub repetition_penalty: f64,
    pub documents_directory: Option<String>,
    pub knowledge_directory: Option<String>,
    pub model_path: Option<String>,
    pub llm_backend: RuntimeLlmBackend,
    pub recent_ips: Vec<String>,
    pub mcp_timeout: Option<i64>,
    pub ip_version: Option<String>,
    pub console_port: Option<String>,
    pub console_baud_rate: Option<i64>,
    pub preload_knowledge: bool,
    pub preload_analysis: bool,
    pub preload_rag: bool,
    pub preload_plotter: bool,
    pub preload_builder: bool,
    pub preload_summarization: bool,
    pub cache_expiry_minutes: Option<i64>,
    pub n_ctx: i64,
    pub max_gen: i64,
    pub prompt_keep_tokens: i64,
    pub vision_enabled: bool,
    pub auto_dry_run: bool,
    pub mmproj_path: Option<String>,
    pub mtp_enabled: bool,
    pub mtp_model_path: Option<String>,
}
impl Default for SettingsRecord {
    fn default() -> Self {
        Self {
            history_limit: 5,
            temperature: 0.0,
            repetition_penalty: 1.1,
            documents_directory: None,
            knowledge_directory: None,
            model_path: None,
            llm_backend: RuntimeLlmBackend::Llamacpp,
            recent_ips: vec![],
            mcp_timeout: Some(30),
            ip_version: Some("auto".into()),
            console_port: None,
            console_baud_rate: Some(9600),
            preload_knowledge: false,
            preload_analysis: false,
            preload_rag: false,
            preload_plotter: false,
            preload_builder: false,
            preload_summarization: false,
            cache_expiry_minutes: Some(10),
            n_ctx: 8192,
            max_gen: 2048,
            prompt_keep_tokens: 500,
            vision_enabled: false,
            auto_dry_run: false,
            mmproj_path: None,
            mtp_enabled: true,
            mtp_model_path: None,
        }
    }
}
impl SettingsRecord {
    pub fn validate(&self) -> Result<(), crate::error::AppError> {
        if !self.temperature.is_finite() || !self.repetition_penalty.is_finite() {
            return Err(crate::error::AppError::new(
                crate::error::ErrorCode::InvalidInput,
                false,
                "settings must contain finite numbers",
            ));
        }
        Ok(())
    }
}

#[cfg(any(target_os = "macos", test))]
fn is_same_dir(a: &std::path::Path, b: &std::path::Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(ma), Ok(mb)) = (std::fs::metadata(a), std::fs::metadata(b)) {
            return ma.dev() == mb.dev() && ma.ino() == mb.ino();
        }
    }
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => a == b,
    }
}

#[cfg(any(target_os = "macos", test))]
fn macos_legacy_locations(
    home: &std::path::Path,
    active_data_dir: Option<&std::path::Path>,
) -> Vec<String> {
    let support = home.join("Library/Application Support");
    let canonical = support.join("Mikomai");
    let lowercase_legacy = support.join("mikomai");
    let candidates = [
        support.join("com.mikomai.agent"),
        lowercase_legacy.clone(),
        home.join(".config/mikomai"),
    ];
    candidates
        .into_iter()
        .filter(|candidate| {
            if !candidate.is_dir() {
                return false;
            }
            if active_data_dir.is_some_and(|active| is_same_dir(candidate, active)) {
                return false;
            }
            if *candidate == lowercase_legacy
                && is_same_dir(candidate, &canonical)
                && crate::runtime_support::macos_dir_has_canonical_data(candidate)
            {
                return false;
            }
            true
        })
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

pub(crate) fn legacy_locations() -> Vec<String> {
    #[cfg(target_os = "macos")]
    {
        let active_data_dir = crate::runtime_support::portable_app_data_dir().ok();
        crate::runtime_support::home_dir()
            .map(|home| macos_legacy_locations(&home, active_data_dir.as_deref()))
            .unwrap_or_default()
    }
    #[cfg(target_os = "windows")]
    let paths: Vec<std::path::PathBuf> = std::env::var_os("APPDATA")
        .map(std::path::PathBuf::from)
        .into_iter()
        .flat_map(|appdata| {
            [
                appdata.join("com.mikomai.agent"),
                appdata.join("mikomai-legacy"),
            ]
        })
        .collect();
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let paths: Vec<std::path::PathBuf> = crate::runtime_support::home_dir()
        .into_iter()
        .map(|home| home.join(".config/mikomai"))
        .collect();
    #[cfg(not(target_os = "macos"))]
    paths
        .into_iter()
        .filter(|p| p.is_dir())
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    struct TempHome(PathBuf);
    impl TempHome {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "mikomai-legacy-locations-{name}-{}",
                uuid::Uuid::new_v4()
            ));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for TempHome {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn macos_legacy_locations_excludes_active_or_canonical_mikomai_dir() {
        let home = TempHome::new("active-and-canonical");
        let support = home.0.join("Library/Application Support");
        let legacy_tauri = support.join("com.mikomai.agent");
        let lowercase_dir = support.join("mikomai");
        let canonical_dir = support.join("Mikomai");
        std::fs::create_dir_all(&legacy_tauri).unwrap();
        std::fs::create_dir_all(lowercase_dir.join("storage")).unwrap();

        // Active dir is MikomaiDesktopMac, lowercase mikomai has only old storage/.
        let desktop_mac = support.join("MikomaiDesktopMac");
        std::fs::create_dir_all(&desktop_mac).unwrap();
        let found = macos_legacy_locations(&home.0, Some(&desktop_mac));
        assert!(found.contains(&legacy_tauri.to_string_lossy().into_owned()));
        assert!(found.contains(&lowercase_dir.to_string_lossy().into_owned()));

        // Once canonical Mikomai holds active data markers, case-insensitive aliasing
        // must never report Library/Application Support/mikomai as legacy data.
        std::fs::create_dir_all(&canonical_dir).unwrap();
        std::fs::write(canonical_dir.join("mikomai.sqlite3"), b"").unwrap();
        let found_with_canonical_data = macos_legacy_locations(&home.0, Some(&desktop_mac));
        assert!(found_with_canonical_data.contains(&legacy_tauri.to_string_lossy().into_owned()));
        if is_same_dir(&lowercase_dir, &canonical_dir) {
            assert!(
                !found_with_canonical_data.contains(&lowercase_dir.to_string_lossy().into_owned())
            );
        } else {
            assert!(
                found_with_canonical_data.contains(&lowercase_dir.to_string_lossy().into_owned())
            );
        }

        // If active dir resolves to canonical Mikomai, it must never be reported as legacy.
        let found_with_active_canonical = macos_legacy_locations(&home.0, Some(&canonical_dir));
        if is_same_dir(&lowercase_dir, &canonical_dir) {
            assert!(!found_with_active_canonical
                .contains(&lowercase_dir.to_string_lossy().into_owned()));
        } else {
            assert!(
                found_with_active_canonical.contains(&lowercase_dir.to_string_lossy().into_owned())
            );
        }
    }

    #[test]
    fn macos_legacy_locations_excludes_lowercase_dir_when_it_is_active_fallback() {
        let home = TempHome::new("fallback");
        let support = home.0.join("Library/Application Support");
        let lowercase_dir = support.join("mikomai");
        std::fs::create_dir_all(lowercase_dir.join("storage")).unwrap();

        let active = crate::runtime_support::resolve_macos_app_data_dir(&home.0);
        let found = macos_legacy_locations(&home.0, Some(&active));
        if is_same_dir(&lowercase_dir, &support.join("Mikomai")) {
            assert!(!found.contains(&lowercase_dir.to_string_lossy().into_owned()));
        } else {
            assert!(found.contains(&lowercase_dir.to_string_lossy().into_owned()));
        }
    }

    #[test]
    fn defaults_and_partial_settings_preserve_canonical_semantics() {
        let value:SettingsRecord=serde_json::from_value(serde_json::json!({"temperature":0.5,"consolePort":"/dev/tty.usbserial","llmBackend":"apple"})).unwrap();
        assert_eq!(value.n_ctx, 8192);
        assert_eq!(value.mcp_timeout, Some(30));
        assert_eq!(value.llm_backend, RuntimeLlmBackend::Apple);
        assert_eq!(value.temperature, 0.5);
        assert_eq!(
            serde_json::from_value::<SettingsRecord>(serde_json::to_value(&value).unwrap())
                .unwrap(),
            value
        );
        assert!(serde_json::from_value::<SettingsRecord>(
            serde_json::json!({"password":"forbidden"})
        )
        .is_err());
    }
    #[test]
    fn invalid_settings_cannot_start_store_command() {
        let settings = SettingsRecord {
            temperature: f64::INFINITY,
            ..Default::default()
        };
        let engine = crate::api::test_engine();
        assert_eq!(
            engine
                .submit(crate::api::Command::SaveSettings { settings })
                .unwrap_err()
                .code,
            crate::error::ErrorCode::InvalidInput
        );
    }
}
