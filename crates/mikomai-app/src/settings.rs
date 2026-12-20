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

pub(crate) fn legacy_locations() -> Vec<String> {
    #[cfg(target_os = "macos")]
    let paths: Vec<std::path::PathBuf> = crate::runtime_support::home_dir()
        .into_iter()
        .flat_map(|home| {
            [
                home.join("Library/Application Support/com.mikomai.agent"),
                home.join("Library/Application Support/mikomai"),
                home.join(".config/mikomai"),
            ]
        })
        .collect();
    #[cfg(target_os = "windows")]
    let paths: Vec<std::path::PathBuf> = std::env::var_os("APPDATA")
        .map(std::path::PathBuf::from)
        .into_iter()
        .flat_map(|appdata| [appdata.join("com.mikomai.agent"), appdata.join("mikomai-legacy")])
        .collect();
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let paths: Vec<std::path::PathBuf> = crate::runtime_support::home_dir()
        .into_iter()
        .map(|home| home.join(".config/mikomai"))
        .collect();
    paths
        .into_iter()
        .filter(|p| p.is_dir())
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
}
#[cfg(test)]
mod tests {
    use super::*;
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
        let mut settings = SettingsRecord::default();
        settings.temperature = f64::INFINITY;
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
