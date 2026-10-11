//! Shared runtime, storage paths and RAG ingestion state.
use crate::service::shared_service;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub(super) fn portable_app_data_dir() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("MIKOMAI_DATA_DIR") {
        return Ok(PathBuf::from(path));
    }
    if let Some(path) = std::env::var_os("MIKOMAI_OPERATION_PLANS_PATH") {
        return PathBuf::from(path)
            .parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| "operation plan path has no parent directory".to_string());
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "home directory is unavailable".to_string())?;
    Ok(home.join("Library/Application Support/MikomaiDesktopMac"))
}

pub(super) fn portable_runtime() -> Result<tokio::runtime::Handle, String> {
    Ok(shared_service().runtime()?.handle().clone())
}

pub(super) fn portable_graph() -> Result<mikomai_adapters::portable_graph::PortableGraph, String> {
    shared_service().graph()
}

pub(super) fn resolve_portable_graph_path() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("MIKOMAI_GRAPH_DB_PATH") {
        return Ok(PathBuf::from(path));
    }
    #[cfg(test)]
    {
        return Ok(std::env::temp_dir().join(format!("mikomai-graph-test-{}", std::process::id())));
    }
    #[cfg(not(test))]
    {
        let home = std::env::var_os("HOME").map(PathBuf::from).ok_or_else(|| {
            "graph database path is unavailable; set MIKOMAI_GRAPH_DB_PATH".to_string()
        })?;
        Ok(home.join("Library/Application Support/MikomaiDesktopMac/surrealdb"))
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
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(stripped);
        }
    }
    path.to_path_buf()
}
