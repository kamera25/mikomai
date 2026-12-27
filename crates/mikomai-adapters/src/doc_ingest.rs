//! Adapter facade over `mikomai-rag-ingest` so `mikomai-app` stays decoupled
//! from the concrete ingestion/OpenConfig crate.

use crate::error::{AdapterError, AdapterResult};
use mikomai_rag_ingest::pipeline::ingest_bytes_to_dir;
use mikomai_rag_ingest::types::{IngestMode, SourceFormat, Vendor};
use std::path::Path;

pub struct LocalIngestSummary {
    pub source_name: String,
    pub format: String,
    pub vendor: String,
    pub domain: String,
    pub command_count: usize,
    pub constraint_count: usize,
    pub openconfig_paths: Vec<String>,
    pub written_files: Vec<String>,
}

pub struct IrValidationOutcome {
    pub valid: bool,
    pub warnings: usize,
    pub markdown: String,
}

/// Parse a user-supplied document in `IngestMode::Local` and write IR Markdown
/// and OpenConfig index files into `target_dir`.
pub fn ingest_local_document(
    name: &str,
    mime: &str,
    bytes: &[u8],
    target_dir: &Path,
) -> AdapterResult<LocalIngestSummary> {
    let ext = Path::new(name)
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("");
    let format = SourceFormat::from_extension(ext)
        .or_else(|| {
            if mime.eq_ignore_ascii_case("application/pdf") {
                Some(SourceFormat::Pdf)
            } else if mime.eq_ignore_ascii_case("text/html") {
                Some(SourceFormat::Html)
            } else {
                None
            }
        })
        .ok_or_else(|| {
            AdapterError::invalid_input(format!("未対応のドキュメント形式です: {name}"))
        })?;

    let summary = ingest_bytes_to_dir(
        name,
        bytes,
        format,
        target_dir,
        None,
        None,
        IngestMode::Local,
        None,
    )
    .map_err(AdapterError::storage)?;

    Ok(LocalIngestSummary {
        source_name: summary.source_name,
        format: summary.format.as_str().to_owned(),
        vendor: summary.vendor,
        domain: summary.domain,
        command_count: summary.command_count,
        constraint_count: summary.constraint_count,
        openconfig_paths: summary.openconfig_paths,
        written_files: summary.written_files,
    })
}

/// Inspect the OpenConfig directory tree and serialize matching nodes as JSON.
pub fn inspect_openconfig_tree_json(
    root: Option<&Path>,
    domain: Option<&str>,
    vendor_hint: Option<&str>,
    query: Option<&str>,
) -> AdapterResult<String> {
    let vendor = vendor_hint.and_then(Vendor::parse);
    let nodes = mikomai_rag_ingest::openconfig::inspect_tree(root, domain, vendor, query);
    serde_json::to_string(&nodes).map_err(|e| AdapterError::serialization(e.to_string()))
}

/// Validate candidate CLI config lines against OpenConfig IR directories.
pub fn validate_commands_against_openconfig_dirs(
    config_text: &str,
    device_type: &str,
    model: Option<&str>,
    dirs: &[&Path],
) -> Option<IrValidationOutcome> {
    let vendor = Vendor::parse(device_type)?;
    let report = mikomai_rag_ingest::validate::validate_config_against_dirs(
        config_text,
        vendor,
        model,
        dirs,
    );
    Some(IrValidationOutcome {
        valid: report.valid,
        warnings: report.warnings,
        markdown: report.format_markdown(),
    })
}
