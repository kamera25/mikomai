//! Standalone CLI for parsing PDF/HTML/MD/TXT documents into OpenConfig-indexed
//! IR Markdown, ingesting into Mikomai's SurrealDB RAG store, validating vendor
//! configurations against IR constraints, and linting copyright-safety.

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

fn run(args: &[String]) -> Result<(), String> {
    let Some(cmd) = args.first().map(String::as_str) else {
        return Err(usage());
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
        other => Err(format!("unknown subcommand '{other}'\n{}", usage())),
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
    let value_flags = ["--out", "--db", "--vendor", "--domain", "--mode", "--model", "--ir-dir", "--config", "--file", "--source", "--query"];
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

fn cmd_parse(args: &[String], allow_db: bool) -> Result<(), String> {
    let pos = positional_args(args);
    let input = pos
        .first()
        .map(PathBuf::from)
        .ok_or_else(|| format!("input file or directory required\n{}", usage()))?;
    let out_dir = flag_value(args, "--out")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("nw-docs"));
    let vendor = match flag_value(args, "--vendor") {
        Some(v) => Some(Vendor::parse(&v).ok_or_else(|| format!("unknown vendor: {v}"))?),
        None => None,
    };
    let domain = flag_value(args, "--domain");
    let mode = if has_flag(args, "--copyright-safe") {
        IngestMode::Repo
    } else if let Some(m) = flag_value(args, "--mode") {
        IngestMode::parse(&m).ok_or_else(|| format!("unknown mode: {m}"))?
    } else {
        IngestMode::Repo
    };
    let json = has_flag(args, "--json");
    let skip_db = has_flag(args, "--skip-db") || !allow_db;

    let mut files = Vec::new();
    collect_supported_files(&input, &mut files)?;
    files.sort();
    if files.is_empty() {
        return Err(format!("No supported documents found at {}", input.display()));
    }

    let mut summaries = Vec::new();
    for file in &files {
        let summary = ingest_file_to_dir(
            file,
            &out_dir,
            vendor,
            domain.as_deref(),
            mode,
            None,
        )?;
        summaries.push(summary);
    }

    let mut db_chunks: Option<usize> = None;
    if !skip_db {
        db_chunks = Some(ingest_into_surreal(&out_dir, flag_value(args, "--db").map(PathBuf::from))?);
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
            println!("Ingested {chunks} chunks into SurrealDB RAG store.");
        }
    }
    Ok(())
}

#[cfg(feature = "store")]
fn ingest_into_surreal(docs_dir: &Path, explicit_db: Option<PathBuf>) -> Result<usize, String> {
    let db_path = explicit_db
        .or_else(|| std::env::var_os("MIKOMAI_GRAPH_DB_PATH").map(PathBuf::from))
        .unwrap_or_else(default_graph_path);
    let rt = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    rt.block_on(async move {
        let graph = mikomai_adapters::portable_graph::PortableGraph::initialize_at(&db_path).await?;
        let rag = mikomai_adapters::portable_rag::PortableRag::new(
            graph,
            std::sync::Arc::new(mikomai_adapters::embedding_gemma2::EmbeddingGemma2::new()),
        );
        rag.ingest_path(docs_dir).await
    })
}

#[cfg(not(feature = "store"))]
fn ingest_into_surreal(_docs_dir: &Path, _explicit_db: Option<PathBuf>) -> Result<usize, String> {
    Err("This binary was built without the 'store' feature; use --skip-db or rebuild with default features.".into())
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
        root.join("Mikomai/surrealdb")
    } else {
        let canonical = root.join("Library/Application Support/Mikomai/surrealdb");
        let legacy = root.join("Library/Application Support/MikomaiDesktopMac/surrealdb");
        if !canonical.exists() && legacy.exists() {
            legacy
        } else {
            canonical
        }
    }
}

fn cmd_validate(args: &[String]) -> Result<(), String> {
    let vendor_str = flag_value(args, "--vendor").ok_or("--vendor is required")?;
    let vendor = Vendor::parse(&vendor_str).ok_or_else(|| format!("unknown vendor: {vendor_str}"))?;
    let model = flag_value(args, "--model");
    let config = if let Some(text) = flag_value(args, "--config") {
        text
    } else if let Some(file) = flag_value(args, "--file") {
        std::fs::read_to_string(&file).map_err(|e| format!("Failed to read {file}: {e}"))?
    } else {
        return Err("either --config <text> or --file <path> is required".into());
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
        println!("{}", serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?);
    } else {
        println!("{}", report.format_markdown());
    }
    if !report.valid {
        std::process::exit(2);
    }
    Ok(())
}

fn cmd_lint(args: &[String]) -> Result<(), String> {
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
        println!("{}", serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?);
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

fn cmd_tree(args: &[String]) -> Result<(), String> {
    let pos = positional_args(args);
    let root = pos
        .first()
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from("nw-docs/openconfig")));
    let domain = flag_value(args, "--domain");
    let vendor = match flag_value(args, "--vendor") {
        Some(v) => Some(Vendor::parse(&v).ok_or_else(|| format!("unknown vendor: {v}"))?),
        None => None,
    };
    let query = flag_value(args, "--query");
    let nodes = inspect_tree(
        root.as_deref(),
        domain.as_deref(),
        vendor,
        query.as_deref(),
    );
    if has_flag(args, "--json") {
        println!("{}", serde_json::to_string_pretty(&nodes).map_err(|e| e.to_string())?);
    } else {
        print!("{}", format_tree_text(&nodes));
    }
    Ok(())
}

fn collect_supported_files(path: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    if path.is_file() {
        out.push(path.to_path_buf());
        return Ok(());
    }
    for entry in
        std::fs::read_dir(path).map_err(|e| format!("Failed to read {}: {e}", path.display()))?
    {
        let p = entry.map_err(|e| e.to_string())?.path();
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
