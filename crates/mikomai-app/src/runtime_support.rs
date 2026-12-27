//! Shared runtime, storage paths and RAG ingestion state.
use crate::service::shared_service;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[cfg(any(target_os = "macos", test))]
pub(super) const MACOS_APP_DATA_MARKERS: &[&str] = &[
    "surrealdb",
    "settings.json",
    "watches.json",
    "artifacts",
    "knowledge",
    "models",
    "agent-events",
];

#[cfg(any(target_os = "macos", test))]
pub(super) fn macos_dir_has_canonical_data(dir: &Path) -> bool {
    MACOS_APP_DATA_MARKERS
        .iter()
        .any(|marker| dir.join(marker).exists())
}

#[cfg(any(target_os = "macos", test))]
pub(super) fn resolve_macos_app_data_dir(home: &Path) -> PathBuf {
    let support = home.join("Library/Application Support");
    let canonical = support.join("Mikomai");
    let legacy = support.join("MikomaiDesktopMac");
    let canonical_has_data = macos_dir_has_canonical_data(&canonical);
    if !canonical_has_data && legacy.exists() {
        return legacy;
    }
    canonical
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

pub(super) fn portable_app_data_dir() -> Result<PathBuf, String> {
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
            .ok_or_else(|| "operation plan path has no parent directory".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        let base = std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("LOCALAPPDATA"))
            .map(PathBuf::from)
            .or_else(home_dir)
            .ok_or_else(|| "app data directory is unavailable".to_string())?;
        return Ok(base.join("Mikomai"));
    }
    #[cfg(target_os = "macos")]
    {
        let home = home_dir().ok_or_else(|| "home directory is unavailable".to_string())?;
        return Ok(resolve_macos_app_data_dir(&home));
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| home_dir().map(|home| home.join(".local/share")))
            .ok_or_else(|| "data directory is unavailable".to_string())?;
        Ok(base.join("mikomai"))
    }
}

pub(super) fn portable_runtime() -> Result<tokio::runtime::Handle, String> {
    Ok(shared_service().runtime()?.handle().clone())
}

pub(super) fn portable_graph() -> Result<mikomai_adapters::portable_graph::PortableGraph, String> {
    shared_service().graph()
}

pub(super) fn portable_embedder(
) -> std::sync::Arc<mikomai_adapters::embedding_gemma2::EmbeddingGemma2> {
    shared_service()
        .embedding_gemma2
        .get_or_init(|| {
            std::sync::Arc::new(mikomai_adapters::embedding_gemma2::EmbeddingGemma2::new())
        })
        .clone()
}

pub(super) fn resolve_portable_graph_path() -> Result<PathBuf, String> {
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
            "graph database path is unavailable; set MIKOMAI_GRAPH_DB_PATH".to_string()
        })?;
        Ok(base.join("surrealdb"))
    }
}

pub(super) fn rag_ingested_paths() -> std::sync::Arc<Mutex<std::collections::HashSet<PathBuf>>> {
    shared_service()
        .rag_ingested_paths
        .get_or_init(|| std::sync::Arc::new(Mutex::new(std::collections::HashSet::new())))
        .clone()
}

pub(super) fn expand_tilde(path: &Path) -> PathBuf {
    if let Ok(stripped) = path.strip_prefix("~") {
        if let Some(home) = home_dir() {
            return home.join(stripped);
        }
    }
    path.to_path_buf()
}
