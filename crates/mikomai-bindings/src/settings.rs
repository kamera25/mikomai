// Runtime settings and local model configuration contracts.
#[derive(uniffi::Enum)]
pub enum RuntimeLlmBackend {
    Llamacpp,
    Apple,
}
impl From<RuntimeLlmBackend> for mikomai_app::settings::RuntimeLlmBackend {
    fn from(v: RuntimeLlmBackend) -> Self {
        match v {
            RuntimeLlmBackend::Llamacpp => Self::Llamacpp,
            RuntimeLlmBackend::Apple => Self::Apple,
        }
    }
}
impl From<mikomai_app::settings::RuntimeLlmBackend> for RuntimeLlmBackend {
    fn from(v: mikomai_app::settings::RuntimeLlmBackend) -> Self {
        match v {
            mikomai_app::settings::RuntimeLlmBackend::Llamacpp => Self::Llamacpp,
            mikomai_app::settings::RuntimeLlmBackend::Apple => Self::Apple,
        }
    }
}
#[derive(uniffi::Record)]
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
    pub disable_keyring: bool,
}
impl From<SettingsRecord> for mikomai_app::settings::SettingsRecord {
    fn from(v: SettingsRecord) -> Self {
        Self {
            history_limit: v.history_limit,
            temperature: v.temperature,
            repetition_penalty: v.repetition_penalty,
            documents_directory: v.documents_directory,
            knowledge_directory: v.knowledge_directory,
            model_path: v.model_path,
            llm_backend: v.llm_backend.into(),
            recent_ips: v.recent_ips,
            mcp_timeout: v.mcp_timeout,
            ip_version: v.ip_version,
            console_port: v.console_port,
            console_baud_rate: v.console_baud_rate,
            preload_knowledge: v.preload_knowledge,
            preload_analysis: v.preload_analysis,
            preload_rag: v.preload_rag,
            preload_plotter: v.preload_plotter,
            preload_builder: v.preload_builder,
            preload_summarization: v.preload_summarization,
            cache_expiry_minutes: v.cache_expiry_minutes,
            n_ctx: v.n_ctx,
            max_gen: v.max_gen,
            prompt_keep_tokens: v.prompt_keep_tokens,
            vision_enabled: v.vision_enabled,
            auto_dry_run: v.auto_dry_run,
            mmproj_path: v.mmproj_path,
            mtp_enabled: v.mtp_enabled,
            mtp_model_path: v.mtp_model_path,
            disable_keyring: v.disable_keyring,
        }
    }
}
impl From<mikomai_app::settings::SettingsRecord> for SettingsRecord {
    fn from(v: mikomai_app::settings::SettingsRecord) -> Self {
        Self {
            history_limit: v.history_limit,
            temperature: v.temperature,
            repetition_penalty: v.repetition_penalty,
            documents_directory: v.documents_directory,
            knowledge_directory: v.knowledge_directory,
            model_path: v.model_path,
            llm_backend: v.llm_backend.into(),
            recent_ips: v.recent_ips,
            mcp_timeout: v.mcp_timeout,
            ip_version: v.ip_version,
            console_port: v.console_port,
            console_baud_rate: v.console_baud_rate,
            preload_knowledge: v.preload_knowledge,
            preload_analysis: v.preload_analysis,
            preload_rag: v.preload_rag,
            preload_plotter: v.preload_plotter,
            preload_builder: v.preload_builder,
            preload_summarization: v.preload_summarization,
            cache_expiry_minutes: v.cache_expiry_minutes,
            n_ctx: v.n_ctx,
            max_gen: v.max_gen,
            prompt_keep_tokens: v.prompt_keep_tokens,
            vision_enabled: v.vision_enabled,
            auto_dry_run: v.auto_dry_run,
            mmproj_path: v.mmproj_path,
            mtp_enabled: v.mtp_enabled,
            mtp_model_path: v.mtp_model_path,
            disable_keyring: v.disable_keyring,
        }
    }
}
#[derive(uniffi::Record)]
pub struct ModelConfiguration {
    pub backend: RuntimeLlmBackend,
    pub model_path: Option<String>,
    pub temperature: f32,
    pub repetition_penalty: f32,
    pub context_tokens: u32,
    pub max_output_tokens: u32,
    pub vision_enabled: bool,
    pub projector_path: Option<String>,
    pub mtp_enabled: bool,
    pub mtp_model_path: Option<String>,
}
impl From<ModelConfiguration> for mikomai_app::model::ModelConfiguration {
    fn from(v: ModelConfiguration) -> Self {
        Self {
            backend: v.backend.into(),
            model_path: v.model_path,
            temperature: v.temperature,
            repetition_penalty: v.repetition_penalty,
            context_tokens: v.context_tokens,
            max_output_tokens: v.max_output_tokens,
            vision_enabled: v.vision_enabled,
            projector_path: v.projector_path,
            mtp_enabled: v.mtp_enabled,
            mtp_model_path: v.mtp_model_path,
        }
    }
}
#[derive(uniffi::Enum)]
pub enum ModelReadiness {
    Available,
    NotLoaded,
    Unavailable,
    Unknown,
}
#[derive(uniffi::Record)]
pub struct ModelStatusRecord {
    pub backend: RuntimeLlmBackend,
    pub readiness: ModelReadiness,
    pub model_path: Option<String>,
    pub reason: Option<String>,
}
impl From<mikomai_app::model::ModelStatusRecord> for ModelStatusRecord {
    fn from(v: mikomai_app::model::ModelStatusRecord) -> Self {
        use mikomai_app::model::ModelReadiness as R;
        Self {
            backend: v.backend.into(),
            readiness: match v.readiness {
                R::Available => ModelReadiness::Available,
                R::NotLoaded => ModelReadiness::NotLoaded,
                R::Unavailable => ModelReadiness::Unavailable,
                R::Unknown => ModelReadiness::Unknown,
            },
            model_path: v.model_path,
            reason: v.reason,
        }
    }
}
