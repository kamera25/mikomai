//! Chat-driven document ingestion (PDF/HTML/MD/TXT) into `knowledge_dir`
//! and SQLite RAG using `IngestMode::Local` (no copyright stripping for
//! user-supplied local documents).

use crate::chat_input::{ChatAttachment, ChatRequest};
use crate::debug_trace;
use crate::runtime_support::{
    expand_tilde, portable_app_data_dir, portable_embedder, portable_graph, portable_runtime,
    rag_ingested_paths,
};
use mikomai_rag_ingest::pipeline::ingest_bytes_to_dir;
use mikomai_rag_ingest::types::{IngestMode, SourceFormat};
use std::path::{Path, PathBuf};

pub(crate) struct ChatIngestOutcome {
    pub(crate) summary_markdown: String,
    pub(crate) ingest_only: bool,
}

/// Returns true when the user prompt only requests file ingestion or uses the
/// default attachment placeholder prompt, so we can reply immediately with the
/// ingestion summary without invoking the LLM.
pub(crate) fn is_ingest_only_prompt(prompt: &str) -> bool {
    let trimmed = prompt.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    matches!(
        trimmed,
        "添付ファイルを確認してください。"
            | "RAGに登録して"
            | "RAGに追加して"
            | "取り込んで"
            | "インジェストして"
    ) || (lower.contains("rag")
        && ["登録", "追加", "投入", "取り込", "インジェスト", "ingest"]
            .iter()
            .any(|kw| lower.contains(kw))
        && ![
            "教えて",
            "説明",
            "確認",
            "どう",
            "何",
            "?",
            "？",
            "設定方法",
        ]
        .iter()
        .any(|kw| lower.contains(kw)))
}

fn resolve_ingest_root(request: &ChatRequest) -> Result<PathBuf, String> {
    if !request.knowledge_dir.trim().is_empty() {
        Ok(expand_tilde(Path::new(&request.knowledge_dir)).join("ingested"))
    } else {
        Ok(portable_app_data_dir()?.join("knowledge/ingested"))
    }
}

/// Parse all `ChatAttachment::File` items in `IngestMode::Local`, write their
/// OpenConfig-indexed IR Markdown files to `knowledge_dir/ingested`, and
/// immediately index them in SQLite `rag_chunks` / FTS5.
pub(crate) fn ingest_attached_documents(
    request: &ChatRequest,
) -> Result<Option<ChatIngestOutcome>, String> {
    let files: Vec<(&str, &str, &[u8])> = request
        .attachments
        .iter()
        .filter_map(|a| match a {
            ChatAttachment::File {
                name,
                mime_type,
                data,
            } => Some((name.as_str(), mime_type.as_str(), data.as_slice())),
            _ => None,
        })
        .collect();
    if files.is_empty() {
        return Ok(None);
    }

    let target_dir = resolve_ingest_root(request)?;
    std::fs::create_dir_all(&target_dir)
        .map_err(|e| format!("RAG取り込み先の作成に失敗しました: {e}"))?;

    let mut summaries = Vec::new();
    let mut mib_summaries = Vec::new();
    for (name, mime, bytes) in files {
        if crate::snmp_service::is_mib_filename(name) {
            let module = crate::snmp_service::install_mib_bytes(name, bytes, "custom")?;
            mib_summaries.push(format!(
                "- **{}**（{} 件の OID 定義を SQLite MIB-DB にインストール）",
                module.name, module.object_count
            ));
            continue;
        }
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
            .ok_or_else(|| format!("未対応のドキュメント形式です: {name}"))?;

        let summary = ingest_bytes_to_dir(
            name,
            bytes,
            format,
            &target_dir,
            None,
            None,
            IngestMode::Local,
            None,
        )?;
        summaries.push(summary);
    }

    if summaries.is_empty() && !mib_summaries.is_empty() {
        return Ok(Some(ChatIngestOutcome {
            summary_markdown: format!(
                "拡張 MIB を MIB-DB（SQLite）にインストールしました：\n{}",
                mib_summaries.join("\n")
            ),
            ingest_only: is_ingest_only_prompt(&request.message),
        }));
    }

    // Index newly generated IR + OpenConfig index files into SQLite RAG.
    let mut db_chunks = 0usize;
    let mut db_warning = None;
    let index_attempt = (|| -> Result<usize, String> {
        let graph = portable_graph()?;
        let rag = mikomai_adapters::portable_rag::PortableRag::new(graph, portable_embedder());
        let written: Vec<PathBuf> = summaries
            .iter()
            .flat_map(|s| s.written_files.iter().map(PathBuf::from))
            .collect();
        let mut total = 0usize;
        portable_runtime()?.block_on(async {
            for path in &written {
                if path.is_file() {
                    total += rag.ingest_path(path).await?;
                }
            }
            Ok::<_, String>(total)
        })
    })();

    match index_attempt {
        Ok(chunks) => {
            db_chunks = chunks;
            if let Ok(mut paths) = rag_ingested_paths().lock() {
                paths.insert(target_dir.clone());
            }
        }
        Err(err) => {
            db_warning = Some(format!(
                "IRファイルは保存済みですが、ベクトルDBへの即時投入をスキップしました: {err}"
            ));
        }
    }

    let mut md = String::from("### RAGドキュメント取り込み完了（ローカルモード）\n");
    for s in &summaries {
        md.push_str(&format!(
            "- **{}** (`{}` / vendor: `{}` / OpenConfig domain: `{}` / コマンドテンプレート: {} / 制約ルール: {})\n",
            s.source_name,
            s.format.as_str(),
            s.vendor,
            s.domain,
            s.command_count,
            s.constraint_count,
        ));
        if !s.openconfig_paths.is_empty() {
            md.push_str(&format!(
                "  - OpenConfig: `{}`\n",
                s.openconfig_paths.join("`, `")
            ));
        }
    }
    md.push_str(&format!(
        "- 保存先: `{}`\n- SQLite RAG 投入チャンク数: {}\n",
        target_dir.display(),
        db_chunks
    ));
    if let Some(warn) = &db_warning {
        md.push_str(&format!("- 注意: {warn}\n"));
    }

    debug_trace::emit(
        "reference_context",
        serde_json::json!({
            "event": "rag_chat_ingest",
            "mode": "local",
            "files": summaries.len(),
            "db_chunks": db_chunks,
            "target_dir": target_dir,
            "warning": db_warning,
        }),
    );

    Ok(Some(ChatIngestOutcome {
        summary_markdown: md,
        ingest_only: is_ingest_only_prompt(&request.message),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_ingest_only_prompts() {
        assert!(is_ingest_only_prompt(""));
        assert!(is_ingest_only_prompt("添付ファイルを確認してください。"));
        assert!(is_ingest_only_prompt("RAGに登録して"));
        assert!(!is_ingest_only_prompt(
            "RAGに登録してVLANの設定方法を教えて"
        ));
    }

    #[test]
    fn ingest_attached_html_writes_local_mode_ir_and_index() {
        let root =
            std::env::temp_dir().join(format!("mikomai-chat-ingest-{}", uuid::Uuid::new_v4()));
        let req = ChatRequest {
            version: 1,
            message: "RAGに登録して".into(),
            history: vec![],
            documents_dir: String::new(),
            knowledge_dir: root.to_string_lossy().into_owned(),
            attachments: vec![ChatAttachment::File {
                name: "cisco_vlan_note.html".into(),
                mime_type: "text/html".into(),
                data: b"<h1>Cisco VLAN Memo</h1><p>Detailed local note.</p><pre>switchport mode trunk\nswitchport trunk allowed vlan 100</pre>".to_vec(),
            }],
            devices: vec![],
            agent: false,
        };
        req.validate().unwrap();
        let engine = crate::api::test_engine();
        let outcome = engine
            .with_scope(|| ingest_attached_documents(&req))
            .unwrap()
            .expect("expected outcome");
        assert!(outcome.ingest_only);
        assert!(outcome.summary_markdown.contains("cisco_vlan_note.html"));
        let vendor_ir = std::fs::read_to_string(
            root.join("ingested/openconfig/vlan/vendor/cisco_ios_cisco_vlan_note.md"),
        )
        .unwrap();
        assert!(vendor_ir.contains("Detailed local note."));
        assert!(vendor_ir.contains("copyright_safe: false"));
        assert!(root.join("ingested/openconfig/vlan/INDEX.md").is_file());
        let _ = std::fs::remove_dir_all(root);
    }
}
