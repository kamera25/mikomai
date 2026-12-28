//! Shared runtime, storage paths and RAG ingestion state.
use crate::error::{AppError, AppResult};
use crate::service::shared_service;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[cfg(any(target_os = "macos", test))]
pub(super) fn resolve_macos_app_data_dir(home: &Path) -> PathBuf {
    let support = home.join("Library/Application Support");
    support.join("Mikomai")
}

pub(super) fn home_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from)
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::env::var_os("HOME").map(PathBuf::from)
    }
}

pub(super) fn portable_app_data_dir() -> AppResult<PathBuf> {
    if let Some(dir) = crate::api::TaskContext::current()
        .and_then(|context| context.engine.service.data_dir().map(Path::to_path_buf))
    {
        return Ok(dir);
    }
    if let Some(path) = std::env::var_os("MIKOMAI_DATA_DIR") {
        return Ok(PathBuf::from(path));
    }
    if let Some(path) = std::env::var_os("MIKOMAI_OPERATION_PLANS_PATH") {
        return PathBuf::from(path)
            .parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| AppError::invalid_input("operation plan path has no parent directory"));
    }
    #[cfg(target_os = "windows")]
    {
        let base = std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("LOCALAPPDATA"))
            .map(PathBuf::from)
            .or_else(home_dir)
            .ok_or_else(|| AppError::invalid_input("app data directory is unavailable"))?;
        return Ok(base.join("Mikomai"));
    }
    #[cfg(target_os = "macos")]
    {
        let home =
            home_dir().ok_or_else(|| AppError::invalid_input("home directory is unavailable"))?;
        Ok(resolve_macos_app_data_dir(&home))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| home_dir().map(|home| home.join(".local/share")))
            .ok_or_else(|| AppError::invalid_input("data directory is unavailable"))?;
        Ok(base.join("mikomai"))
    }
}

pub(super) fn portable_runtime_for(
    service: &crate::MikomaiService,
) -> crate::error::AppResult<tokio::runtime::Handle> {
    service
        .runtime()
        .map(|rt| rt.handle().clone())
        .map_err(crate::error::AppError::internal)
}

pub(super) fn portable_runtime() -> AppResult<tokio::runtime::Handle> {
    portable_runtime_for(&shared_service())
}

pub(super) fn portable_graph_for(
    service: &crate::MikomaiService,
) -> crate::error::AppResult<mikomai_adapters::portable_graph::PortableGraph> {
    service.graph().map_err(crate::error::AppError::storage)
}

pub(super) fn portable_graph() -> AppResult<mikomai_adapters::portable_graph::PortableGraph> {
    portable_graph_for(&shared_service())
}

struct TextEmbedderAdapter(std::sync::Arc<dyn mikomai_llm::TextEmbedder>);

impl mikomai_adapters::portable_rag::RagEmbedder for TextEmbedderAdapter {
    fn is_available(&self) -> bool {
        self.0.is_available()
    }
    fn embed(&self, inputs: &[String]) -> Result<Vec<Vec<f32>>, String> {
        self.0.embed(inputs).map_err(String::from)
    }
}

pub(super) fn portable_embedder_for(
    service: &crate::MikomaiService,
) -> std::sync::Arc<dyn mikomai_adapters::portable_rag::RagEmbedder> {
    std::sync::Arc::new(TextEmbedderAdapter(service.embedder.clone()))
}

pub(super) fn portable_embedder() -> std::sync::Arc<dyn mikomai_adapters::portable_rag::RagEmbedder>
{
    portable_embedder_for(&shared_service())
}

pub(super) fn resolve_portable_graph_path() -> AppResult<PathBuf> {
    if let Some(path) = std::env::var_os("MIKOMAI_GRAPH_DB_PATH") {
        return Ok(PathBuf::from(path));
    }
    #[cfg(test)]
    {
        Ok(std::env::temp_dir().join(format!("mikomai-graph-test-{}", std::process::id())))
    }
    #[cfg(not(test))]
    {
        let base = portable_app_data_dir().map_err(|_| {
            AppError::internal("graph database path is unavailable; set MIKOMAI_GRAPH_DB_PATH")
        })?;
        Ok(base.join("mikomai.sqlite3"))
    }
}

pub(super) fn rag_ingested_paths_for(
    service: &crate::MikomaiService,
) -> std::sync::Arc<Mutex<std::collections::HashSet<PathBuf>>> {
    service
        .rag_ingested_paths
        .get_or_init(|| std::sync::Arc::new(Mutex::new(std::collections::HashSet::new())))
        .clone()
}

pub(super) fn rag_ingested_paths() -> std::sync::Arc<Mutex<std::collections::HashSet<PathBuf>>> {
    rag_ingested_paths_for(&shared_service())
}

pub(super) fn expand_tilde(path: &Path) -> PathBuf {
    if let Ok(stripped) = path.strip_prefix("~") {
        if let Some(home) = home_dir() {
            return home.join(stripped);
        }
    }
    path.to_path_buf()
}
