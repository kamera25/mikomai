//! End-to-end document ingestion pipeline: extract -> IR (+ optional LLM enrich)
//! -> write vendor IR Markdown -> create/update OpenConfig domain INDEX.md links.

use crate::extract::{extract_bytes, extract_file};
use crate::ir::{build_ir_documents, parse_ir_markdown, render_ir_markdown};
use crate::openconfig;
use crate::types::{
    IngestMode, IngestSummary, IrDocType, IrDocument, IrEnricher, IrFrontmatter, SourceFormat,
    Vendor, IR_SCHEMA_VERSION,
};
use mikomai_core::error::{CoreError, CoreResult};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[allow(clippy::too_many_arguments)]
pub fn ingest_file_to_dir(
    input: &Path,
    out_root: &Path,
    vendor_override: Option<Vendor>,
    domain_override: Option<&str>,
    mode: IngestMode,
    enricher: Option<&dyn IrEnricher>,
) -> CoreResult<IngestSummary> {
    let extracted = extract_file(input)?;
    ingest_extracted_to_dir(
        &extracted,
        out_root,
        vendor_override,
        domain_override,
        mode,
        enricher,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn ingest_bytes_to_dir(
    source_name: &str,
    bytes: &[u8],
    format: SourceFormat,
    out_root: &Path,
    vendor_override: Option<Vendor>,
    domain_override: Option<&str>,
    mode: IngestMode,
    enricher: Option<&dyn IrEnricher>,
) -> CoreResult<IngestSummary> {
    let extracted = extract_bytes(source_name, bytes, format)?;
    ingest_extracted_to_dir(
        &extracted,
        out_root,
        vendor_override,
        domain_override,
        mode,
        enricher,
    )
}

pub fn ingest_extracted_to_dir(
    extracted: &crate::types::ExtractedDocument,
    out_root: &Path,
    vendor_override: Option<Vendor>,
    domain_override: Option<&str>,
    mode: IngestMode,
    enricher: Option<&dyn IrEnricher>,
) -> CoreResult<IngestSummary> {
    let mut docs = build_ir_documents(extracted, vendor_override, domain_override, mode);
    if let Some(enricher) = enricher {
        // Stage-2 LLM enrichment is best-effort; Stage-1 deterministic output stays valid.
        let excerpt: String = extracted.text.chars().take(4000).collect();
        for doc in &mut docs {
            let _ = enricher.enrich(doc, &excerpt);
        }
    }

    let mut written_files = Vec::new();
    let mut domains = Vec::new();
    let mut openconfig_paths = Vec::new();
    let mut total_commands = 0usize;
    let mut total_constraints = 0usize;
    let mut first_index = None;
    let mut vendor = String::new();

    for doc in &docs {
        if vendor.is_empty() {
            vendor = doc.frontmatter.brand.clone();
        }
        let doc_path = out_root.join(&doc.relative_path);
        if let Some(parent) = doc_path.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                CoreError::internal(format!("Failed to create {}: {e}", parent.display()))
            })?;
        }
        let markdown = render_ir_markdown(doc)?;
        fs::write(&doc_path, &markdown).map_err(|e| {
            CoreError::internal(format!("Failed to write {}: {e}", doc_path.display()))
        })?;

        // Compute link relative to `openconfig/<domain>/INDEX.md`.
        let rel_from_domain = doc
            .relative_path
            .strip_prefix(&format!("openconfig/{}/", doc.frontmatter.domain))
            .unwrap_or(&doc.relative_path)
            .to_owned();
        let index_path = update_domain_index(
            out_root,
            &doc.frontmatter.domain,
            &doc.frontmatter.brand,
            &rel_from_domain,
            mode,
        )?;

        written_files.push(doc_path.to_string_lossy().into_owned());
        if let Some(idx) = &index_path {
            if !written_files.contains(idx) {
                written_files.push(idx.clone());
            }
            if first_index.is_none() {
                first_index = Some(idx.clone());
            }
        }
        if !domains.contains(&doc.frontmatter.domain) {
            domains.push(doc.frontmatter.domain.clone());
        }
        for p in &doc.frontmatter.openconfig_paths {
            if !openconfig_paths.contains(p) {
                openconfig_paths.push(p.clone());
            }
        }
        total_commands += doc.commands.len();
        total_constraints += doc.frontmatter.constraints.len();
    }

    let primary_domain = domains
        .first()
        .cloned()
        .unwrap_or_else(|| "system".to_owned());

    Ok(IngestSummary {
        source_name: extracted.source_name.clone(),
        format: extracted.format,
        mode,
        vendor,
        domain: primary_domain,
        domains,
        openconfig_paths,
        command_count: total_commands,
        constraint_count: total_constraints,
        written_files,
        index_updated: first_index,
    })
}

/// Ensure `out_root/openconfig/<domain>/INDEX.md` exists and contains a tree
/// link from `(brand -> rel_from_domain)`.
pub fn update_domain_index(
    out_root: &Path,
    domain: &str,
    brand: &str,
    rel_from_domain: &str,
    mode: IngestMode,
) -> CoreResult<Option<String>> {
    let index_file = out_root.join(format!("openconfig/{domain}/INDEX.md"));
    if let Some(parent) = index_file.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            CoreError::internal(format!("Failed to create {}: {e}", parent.display()))
        })?;
    }
    let mut index_doc = if index_file.exists() {
        let raw = fs::read_to_string(&index_file).map_err(|e| {
            CoreError::internal(format!("Failed to read {}: {e}", index_file.display()))
        })?;
        parse_ir_markdown(&raw, &format!("openconfig/{domain}/INDEX.md"))
            .unwrap_or_else(|_| new_domain_index_doc(domain, mode))
    } else {
        new_domain_index_doc(domain, mode)
    };

    let entry = index_doc
        .frontmatter
        .children
        .entry(brand.to_owned())
        .or_default();
    if !entry.iter().any(|existing| existing == rel_from_domain) {
        entry.push(rel_from_domain.to_owned());
        entry.sort();
    }

    // Reconstruct concise concept lines for OpenConfig index.
    if let Some(cat) = openconfig::find_domain(domain) {
        index_doc.title = format!("OpenConfig Index: {} ({})", cat.title, cat.id);
        index_doc.concepts = vec![
            format!("領域概要: {}", cat.summary_ja),
            format!("ルートYANGパス: `{}`", cat.root_path),
            format!("関連YANGモジュール数: {}", cat.modules.len()),
        ];
    }

    let rendered = render_ir_markdown(&index_doc)?;
    fs::write(&index_file, rendered).map_err(|e| {
        CoreError::internal(format!("Failed to write {}: {e}", index_file.display()))
    })?;
    Ok(Some(index_file.to_string_lossy().into_owned()))
}

fn new_domain_index_doc(domain: &str, mode: IngestMode) -> IrDocument {
    let cat = openconfig::find_domain(domain);
    let (title, summary, root_path, keywords, modules) = match cat {
        Some(c) => (
            format!("OpenConfig Index: {} ({})", c.title, c.id),
            c.summary_ja.clone(),
            c.root_path.clone(),
            c.keywords.clone(),
            c.modules.iter().map(|m| m.yang_file.clone()).collect(),
        ),
        None => (
            format!("OpenConfig Index: {domain}"),
            format!("{domain} ドメイン索引"),
            format!("/{domain}"),
            vec![domain.to_owned()],
            Vec::new(),
        ),
    };
    IrDocument {
        frontmatter: IrFrontmatter {
            schema: IR_SCHEMA_VERSION.to_owned(),
            doc_type: IrDocType::OpenconfigIndex,
            id: format!("openconfig-index-{domain}"),
            brand: String::new(),
            os_version: String::new(),
            target_model: String::new(),
            domain: domain.to_owned(),
            category: "openconfig_index".to_owned(),
            command_type: "index".to_owned(),
            openconfig_paths: vec![root_path.clone()],
            yang_modules: modules,
            parent_index: Some("openconfig/INDEX.md".to_owned()),
            children: BTreeMap::new(),
            ingest_mode: mode,
            copyright_safe: mode.copyright_safe(),
            source_sha256: String::new(),
            keywords,
            parameters: Vec::new(),
            constraints: Vec::new(),
        },
        title,
        concepts: vec![
            format!("領域概要: {summary}"),
            format!("ルートYANGパス: `{root_path}`"),
        ],
        commands: Vec::new(),
        detailed_body: String::new(),
        relative_path: format!("openconfig/{domain}/INDEX.md"),
    }
}
