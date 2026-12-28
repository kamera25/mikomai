//! Standalone CLI for parsing PDF/HTML/MD/TXT documents into OpenConfig-indexed
//! IR Markdown, ingesting into Mikomai's SQLite RAG store, validating vendor
//! configurations against IR constraints, and linting copyright-safety.

use mikomai_core::error::{CoreError, CoreResult};
use mikomai_rag_ingest::lint::lint_directory;
use mikomai_rag_ingest::openconfig::{format_tree_text, inspect_tree};
use mikomai_rag_ingest::pipeline::ingest_file_to_dir;
use mikomai_rag_ingest::types::{IngestMode, Vendor};
use mikomai_rag_ingest::validate::validate_config_against_dirs;
use std::path::{Path, PathBuf};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(err) = run(&args) {
        eprintln!("mikomai-rag-ingest: {err}");
        std::process::exit(1);
    }
}

fn run(args: &[String]) -> CoreResult<()> {
    let Some(cmd) = args.first().map(String::as_str) else {
        return Err(CoreError::invalid_input(usage()));
    };
    let rest = &args[1..];
    match cmd {
        "parse" => cmd_parse(rest, false),
        "ingest" => cmd_parse(rest, true),
        "validate" => cmd_validate(rest),
        "lint" => cmd_lint(rest),
        "tree" => cmd_tree(rest),
        "-h" | "--help" | "help" => {
            println!("{}", usage());
            Ok(())
        }
        other => Err(CoreError::internal(format!(
            "unknown subcommand '{other}'\n{}",
            usage()
        ))),
    }
}

fn usage() -> String {
    "\
usage:
  mikomai-rag-ingest parse <input> --out <dir> [--vendor <cisco|fitelnet|yamaha|nec_ix>] [--domain <name>] [--mode <repo|local>] [--copyright-safe] [--json]
  mikomai-rag-ingest ingest <input> [--out <dir>] [--db <path>] [--vendor <cisco|fitelnet|yamaha|nec_ix>] [--domain <name>] [--mode <repo|local>] [--copyright-safe] [--skip-db] [--json]
  mikomai-rag-ingest validate --vendor <cisco|fitelnet|yamaha|nec_ix> [--model <model>] [--ir-dir <dir>] (--config <text> | --file <path>) [--json]
  mikomai-rag-ingest lint <dir> [--copyright-safe] [--source <raw_file>] [--json]
  mikomai-rag-ingest tree [<dir>] [--domain <name>] [--vendor <cisco|fitelnet|yamaha|nec_ix>] [--query <text>] [--json]"
        .to_owned()
}

fn flag_value(args: &[String], name: &str) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        if args[i] == name {
            return args.get(i + 1).cloned();
        }
        if let Some(v) = args[i].strip_prefix(&format!("{name}=")) {
            return Some(v.to_owned());
        }
        i += 1;
    }
    None
}

fn flag_values(args: &[String], name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == name {
            if let Some(v) = args.get(i + 1) {
                out.push(v.clone());
            }
            i += 2;
            continue;
        }
        if let Some(v) = args[i].strip_prefix(&format!("{name}=")) {
            out.push(v.to_owned());
        }
        i += 1;
    }
    out
}

fn has_flag(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

fn positional_args(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let value_flags = [
        "--out", "--db", "--vendor", "--domain", "--mode", "--model", "--ir-dir", "--config",
        "--file", "--source", "--query",
    ];
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if value_flags.contains(&a) {
            i += 2;
            continue;
        }
        if a.starts_with('-') {
            i += 1;
            continue;
        }
        out.push(args[i].clone());
        i += 1;
    }
    out
}

fn cmd_parse(args: &[String], allow_db: bool) -> CoreResult<()> {
    let pos = positional_args(args);
    let input = pos.first().map(PathBuf::from).ok_or_else(|| {
        CoreError::invalid_input(format!("input file or directory required\n{}", usage()))
    })?;
    let out_dir = flag_value(args, "--out")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("nw-docs"));
    let vendor = match flag_value(args, "--vendor") {
        Some(v) => Some(
            Vendor::parse(&v)
                .ok_or_else(|| CoreError::invalid_input(format!("unknown vendor: {v}")))?,
        ),
        None => None,
    };
    let domain = flag_value(args, "--domain");
    let mode = if has_flag(args, "--copyright-safe") {
        IngestMode::Repo
    } else if let Some(m) = flag_value(args, "--mode") {
        IngestMode::parse(&m)
            .ok_or_else(|| CoreError::invalid_input(format!("unknown mode: {m}")))?
    } else {
        IngestMode::Repo
    };
    let json = has_flag(args, "--json");
    let skip_db = has_flag(args, "--skip-db") || !allow_db;

    let mut files = Vec::new();
    collect_supported_files(&input, &mut files)?;
    files.sort();
    if files.is_empty() {
        return Err(CoreError::not_found(format!(
            "No supported documents found at {}",
            input.display()
        )));
    }

    let mut summaries = Vec::new();
    for file in &files {
        let summary = ingest_file_to_dir(file, &out_dir, vendor, domain.as_deref(), mode, None)?;
        summaries.push(summary);
    }

    let mut db_chunks: Option<usize> = None;
    if !skip_db {
        db_chunks = Some(ingest_into_sqlite(
            &out_dir,
            flag_value(args, "--db").map(PathBuf::from),
        )?);
    }

    if json {
        println!(
            "{}",
            serde_json::json!({
                "ok": true,
                "mode": mode.as_str(),
                "out_dir": out_dir,
                "files": summaries,
                "db_chunks": db_chunks,
            })
        );
    } else {
        for s in &summaries {
            println!(
                "Parsed {} ({}, mode={}, vendor={}, domain={}, commands={}, constraints={}) -> {}",
                s.source_name,
                s.format.as_str(),
                s.mode.as_str(),
                s.vendor,
                s.domain,
                s.command_count,
                s.constraint_count,
                s.written_files.join(", ")
            );
        }
        if let Some(chunks) = db_chunks {
            println!("Ingested {chunks} chunks into SQLite RAG store.");
        }
    }
    Ok(())
}

#[cfg(feature = "store")]
fn ingest_into_sqlite(docs_dir: &Path, explicit_db: Option<PathBuf>) -> CoreResult<usize> {
    use sha2::{Digest, Sha256};

    let db_path = explicit_db
        .or_else(|| std::env::var_os("MIKOMAI_GRAPH_DB_PATH").map(PathBuf::from))
        .unwrap_or_else(default_graph_path);
    let store = mikomai_store::SqliteStore::open(&db_path)
        .map_err(|e| CoreError::internal(e.to_string()))?;
    let mut md_files = Vec::new();
    collect_markdown_files(docs_dir, &mut md_files)
        .map_err(|e| CoreError::internal(e.to_string()))?;
    md_files.sort();
    let mut total_chunks = 0usize;
    for file in md_files {
        let Ok(raw) = std::fs::read_to_string(&file) else {
            continue;
        };
        if raw.trim().is_empty() {
            continue;
        }
        let path_str = file.to_string_lossy().into_owned();
        let meta = parse_frontmatter(&raw);
        let title_fallback = file
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("document")
            .to_owned();
        let title = meta
            .get("title")
            .cloned()
            .filter(|s| !s.is_empty())
            .unwrap_or(title_fallback);
        let chunks = split_markdown_chunks(&raw)
            .into_iter()
            .enumerate()
            .map(|(chunk_index, text)| {
                let mut hasher = Sha256::new();
                hasher.update(path_str.as_bytes());
                hasher.update(chunk_index.to_le_bytes());
                hasher.update(text.as_bytes());
                let digest = hasher.finalize();
                let mut content_hash = String::with_capacity(digest.len() * 2);
                for byte in digest {
                    content_hash.push_str(&format!("{byte:02x}"));
                }
                mikomai_store::rag::StoredRagChunk {
                    id: format!("{path_str}#{chunk_index}"),
                    path: path_str.clone(),
                    chunk_index,
                    brand: meta.get("brand").cloned().unwrap_or_default(),
                    title: title.clone(),
                    summary: meta.get("summary").cloned().unwrap_or_default(),
                    os_version: meta.get("os_version").cloned().unwrap_or_default(),
                    category: meta.get("category").cloned().unwrap_or_default(),
                    command_type: meta.get("command_type").cloned().unwrap_or_default(),
                    target_model: meta.get("target_model").cloned().unwrap_or_default(),
                    content_hash,
                    text,
                    embedding: Vec::new(),
                }
            })
            .collect::<Vec<_>>();
        total_chunks += chunks.len();
        store
            .replace_rag_document(&path_str, &chunks)
            .map_err(|e| CoreError::internal(e.to_string()))?;
    }
    Ok(total_chunks)
}

#[cfg(feature = "store")]
fn collect_markdown_files(path: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    if path.is_file() {
        let is_md = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("md"));
        let is_readme = path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|name| name.eq_ignore_ascii_case("README.md"));
        if is_md && !is_readme {
            out.push(path.to_path_buf());
        }
        return Ok(());
    }
    if !path.is_dir() {
        return Ok(());
    }
    for entry in std::fs::read_dir(path)? {
        let p = entry?.path();
        collect_markdown_files(&p, out)?;
    }
    Ok(())
}

#[cfg(feature = "store")]
fn parse_frontmatter(raw: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    let rest = raw
        .strip_prefix("---\n")
        .or_else(|| raw.strip_prefix("---\r\n"));
    let Some(rest) = rest else {
        return map;
    };
    let end = rest.find("\n---").unwrap_or(0);
    for line in rest[..end].lines() {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().trim_matches('"').trim_matches('\'').to_owned();
            if !key.is_empty() && !val.is_empty() {
                map.insert(key, val);
            }
        }
    }
    map
}

#[cfg(feature = "store")]
fn split_markdown_chunks(raw: &str) -> Vec<String> {
    const MAX_CHARS: usize = 1200;
    let mut chunks = Vec::new();
    for section in raw.split("\n## ") {
        let trimmed = section.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut buf = String::new();
        for line in trimmed.lines() {
            if !buf.is_empty() && buf.chars().count() + line.chars().count() + 1 > MAX_CHARS {
                chunks.push(std::mem::take(&mut buf));
            }
            if !buf.is_empty() {
                buf.push('\n');
            }
            buf.push_str(line);
        }
        if !buf.trim().is_empty() {
            chunks.push(buf);
        }
    }
    if chunks.is_empty() && !raw.trim().is_empty() {
        chunks.push(raw.trim().to_owned());
    }
    chunks
}

#[cfg(not(feature = "store"))]
fn ingest_into_sqlite(_docs_dir: &Path, _explicit_db: Option<PathBuf>) -> CoreResult<usize> {
    Err(CoreError::internal("This binary was built without the 'store' feature; use --skip-db or rebuild with default features."))
}

#[cfg(feature = "store")]
fn default_graph_path() -> PathBuf {
    let home = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("LOCALAPPDATA"))
            .or_else(|| std::env::var_os("USERPROFILE"))
    } else {
        std::env::var_os("HOME")
    };
    let root = home.map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    if cfg!(target_os = "windows") {
        root.join("Mikomai/mikomai.sqlite3")
    } else {
        root.join("Library/Application Support/Mikomai/mikomai.sqlite3")
    }
}

fn cmd_validate(args: &[String]) -> CoreResult<()> {
    let vendor_str = flag_value(args, "--vendor")
        .ok_or_else(|| CoreError::invalid_input("--vendor is required"))?;
    let vendor = Vendor::parse(&vendor_str)
        .ok_or_else(|| CoreError::invalid_input(format!("unknown vendor: {vendor_str}")))?;
    let model = flag_value(args, "--model");
    let config = if let Some(text) = flag_value(args, "--config") {
        text
    } else if let Some(file) = flag_value(args, "--file") {
        std::fs::read_to_string(&file)
            .map_err(|e| CoreError::internal(format!("Failed to read {file}: {e}")))?
    } else {
        return Err(CoreError::internal(
            "either --config <text> or --file <path> is required",
        ));
    };
    let ir_dirs: Vec<PathBuf> = {
        let explicit = flag_values(args, "--ir-dir");
        if explicit.is_empty() {
            vec![PathBuf::from("nw-docs/openconfig")]
        } else {
            explicit.into_iter().map(PathBuf::from).collect()
        }
    };
    let dir_refs: Vec<&Path> = ir_dirs.iter().map(PathBuf::as_path).collect();
    let report = validate_config_against_dirs(&config, vendor, model.as_deref(), &dir_refs);
    if has_flag(args, "--json") {
        println!(
            "{}",
            serde_json::to_string_pretty(&report)
                .map_err(|e| CoreError::internal(e.to_string()))?
        );
    } else {
        println!("{}", report.format_markdown());
    }
    if !report.valid {
        std::process::exit(2);
    }
    Ok(())
}

fn cmd_lint(args: &[String]) -> CoreResult<()> {
    let pos = positional_args(args);
    let dir = pos
        .first()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("nw-docs/openconfig"));
    let copyright_safe = has_flag(args, "--copyright-safe");
    let sources: Vec<PathBuf> = flag_values(args, "--source")
        .into_iter()
        .map(PathBuf::from)
        .collect();
    let source_refs: Vec<&Path> = sources.iter().map(PathBuf::as_path).collect();
    let report = lint_directory(&dir, copyright_safe, &source_refs)?;
    if has_flag(args, "--json") {
        println!(
            "{}",
            serde_json::to_string_pretty(&report)
                .map_err(|e| CoreError::internal(e.to_string()))?
        );
    } else {
        println!(
            "IR lint: ok={}, checked={}, errors={}, warnings={}",
            report.ok, report.files_checked, report.errors, report.warnings
        );
        for issue in &report.issues {
            println!(
                "  - [{:?}] {} ({}): {}",
                issue.severity, issue.path, issue.code, issue.message
            );
        }
    }
    if !report.ok {
        std::process::exit(2);
    }
    Ok(())
}

fn cmd_tree(args: &[String]) -> CoreResult<()> {
    let pos = positional_args(args);
    let root = pos
        .first()
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from("nw-docs/openconfig")));
    let domain = flag_value(args, "--domain");
    let vendor = match flag_value(args, "--vendor") {
        Some(v) => Some(
            Vendor::parse(&v)
                .ok_or_else(|| CoreError::invalid_input(format!("unknown vendor: {v}")))?,
        ),
        None => None,
    };
    let query = flag_value(args, "--query");
    let nodes = inspect_tree(root.as_deref(), domain.as_deref(), vendor, query.as_deref());
    if has_flag(args, "--json") {
        println!(
            "{}",
            serde_json::to_string_pretty(&nodes).map_err(|e| CoreError::internal(e.to_string()))?
        );
    } else {
        print!("{}", format_tree_text(&nodes));
    }
    Ok(())
}

fn collect_supported_files(path: &Path, out: &mut Vec<PathBuf>) -> CoreResult<()> {
    if path.is_file() {
        out.push(path.to_path_buf());
        return Ok(());
    }
    for entry in std::fs::read_dir(path)
        .map_err(|e| CoreError::internal(format!("Failed to read {}: {e}", path.display())))?
    {
        let p = entry
            .map_err(|e| CoreError::internal(e.to_string()))?
            .path();
        if p.is_dir() {
            collect_supported_files(&p, out)?;
        } else if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
            if mikomai_rag_ingest::SourceFormat::from_extension(ext).is_some() {
                out.push(p);
            }
        }
    }
    Ok(())
}
