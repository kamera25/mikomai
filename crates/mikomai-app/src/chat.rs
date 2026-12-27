//! Knowledge chat, assistant streaming and attachment preparation.
use crate::chat_input::ChatRequest;
use crate::runtime_support::{
    expand_tilde, portable_embedder, portable_graph, portable_runtime, rag_ingested_paths,
};
use crate::{debug_trace, llm_runtime};
use mikomai_adapters::headless::{EchoToolExecutor, JsonTaskRepository, StdoutReporter};
use mikomai_adapters::knowledge::{KnowledgePlanner, KnowledgeStore};
use mikomai_core::application::{ChatService, TaskManager};
use std::path::PathBuf;
use std::sync::Arc;

/// Owned, synchronous Rust notification boundary for chat and diagnostics.
pub trait ChatListener: Send + Sync {
    fn stream(&self, text: &str, done: bool);
}
impl<F: Fn(&str, bool) + Send + Sync> ChatListener for F {
    fn stream(&self, text: &str, done: bool) {
        self(text, done)
    }
}

pub(crate) fn assistant_chat(
    request: &ChatRequest,
    listener: Option<Arc<dyn ChatListener>>,
) -> Result<String, String> {
    request.validate().map_err(|error| error.user_message)?;
    debug_trace::with_listener(listener.clone(), || {
        let question = &request.message;
        let history = request.history_text();
        let docs = expand_tilde(&PathBuf::from(&request.documents_dir));
        let index = expand_tilde(&PathBuf::from(&request.knowledge_dir));
        let ingest_outcome = crate::chat_ingest::ingest_attached_documents(request)?;
        if let Some(outcome) = &ingest_outcome {
            if outcome.ingest_only {
                if let Some(listener) = &listener {
                    listener.stream(&outcome.summary_markdown, false);
                    listener.stream("", true);
                }
                return Ok(outcome.summary_markdown.clone());
            }
        }
        let attachments = prepare_typed_attachments(request)?;
        if attachments.is_empty() {
            if let Some(reply) =
                mikomai_core::dispatch::legacy_shortcut(question).and_then(|s| s.reply)
            {
                if let Some(listener) = &listener {
                    listener.stream(&reply, false);
                    listener.stream("", true);
                }
                return Ok(reply);
            }
        }
        let fetch_references = mikomai_core::reference_context::needs_selected_references(question);
        let reference_start = std::time::Instant::now();
        let evidence = if fetch_references && docs.is_dir() {
            chat_with_paths(question, docs, index).unwrap_or_else(|err| {
                eprintln!("RAG lookup failed: {err}");
                String::new()
            })
        } else {
            String::new()
        };
        debug_trace::emit(
            "reference_context",
            serde_json::json!({
                "policy": if fetch_references { "deduplicate" } else { "without_references" },
                "prefetch": fetch_references, "characters": evidence.chars().count(),
                "elapsed_ms": reference_start.elapsed().as_millis(),
            }),
        );
        let response = mikomai_core::response::ResponseContext {
            question,
            history: &history,
            references: &evidence,
            attachments: &attachments,
        };
        let answer = llm_runtime::answer_streaming(&response, &mut |chunk, done| {
            if let Some(listener) = &listener {
                listener.stream(chunk, done);
            }
        })?;
        Ok(match ingest_outcome {
            Some(outcome) => format!("{}\n\n{answer}", outcome.summary_markdown.trim_end()),
            None => answer,
        })
    })
}

pub(crate) fn prepare_typed_attachments(request: &ChatRequest) -> Result<String, String> {
    prepare_typed_attachments_for(&request.message, request)
}

pub(crate) fn prepare_typed_attachments_for(
    question: &str,
    request: &ChatRequest,
) -> Result<String, String> {
    use crate::chat_input::ChatAttachment;
    let text = request.attachment_text();
    let images = request
        .attachments
        .iter()
        .filter_map(|attachment| match attachment {
            ChatAttachment::Image {
                name,
                mime_type,
                data,
            } => Some(mikomai_core::vision::ImageInput {
                name: name.clone(),
                mime_type: mime_type.clone(),
                data: data.clone(),
            }),
            ChatAttachment::Text { .. } | ChatAttachment::File { .. } => None,
        })
        .collect::<Vec<_>>();
    if llm_runtime::apple_selected() && !images.is_empty() {
        return Err("AFM 3 Core は現在、画像添付に対応していません。Gemma の Vision モデルを選択してください。".into());
    }
    futures_lite::future::block_on(mikomai_core::vision::analyze_attachments(
        question,
        &text,
        images,
        &crate::shared_service().llama,
    ))
}

/// The CLI model commands still use the service-scoped model adapter.
pub fn load_local_model(path: &str) -> Result<(), String> {
    crate::model::load(&crate::shared_service(), path).map(|_| ())
}

pub(super) fn chat_with_paths(
    goal: &str,
    documents: PathBuf,
    knowledge_root: PathBuf,
) -> Result<String, String> {
    if goal.trim().is_empty() {
        return Err("chat message is required".into());
    }

    if !documents.is_dir() {
        return Err(format!(
            "documents directory is missing or is not a directory: {}",
            documents.display()
        ));
    }

    let graph = portable_graph()?;
    let rag = mikomai_adapters::portable_rag::PortableRag::new(graph, portable_embedder());
    let retrieval = portable_runtime()?.block_on(async {
        for source in [&documents, &knowledge_root] {
            if !source.is_dir() {
                continue;
            }
            let should_ingest = rag_ingested_paths()
                .lock()
                .map_err(|_| "RAG index state is unavailable".to_string())?
                .insert(source.clone());
            if should_ingest {
                if let Err(error) = rag.ingest_path(source).await {
                    rag_ingested_paths()
                        .lock()
                        .ok()
                        .map(|mut paths| paths.remove(source));
                    return Err(error);
                }
            }
        }
        let brand = infer_rag_brand(goal);
        let result = rag.search(goal, brand).await?;
        let paths = result
            .citations
            .iter()
            .take(3)
            .map(|citation| citation.source_path.clone())
            .collect::<Vec<_>>();
        if paths.is_empty() {
            Ok(None)
        } else {
            rag.expand_selected_documents_for_brand(&paths, brand)
                .await
                .map(Some)
        }
    });
    match retrieval {
        Ok(Some(retrieved)) => {
            let compact =
                mikomai_core::reference_context::deduplicate_selected_references(&retrieved);
            debug_trace::emit(
                "reference_context_compaction",
                serde_json::json!({
                    "before_characters":retrieved.chars().count(), "after_characters":compact.chars().count(),
                }),
            );
            return Ok(compact);
        }
        Ok(None) => return Ok(String::new()),
        Err(error) => eprintln!("Semantic RAG unavailable; using lexical search: {error}"),
    }

    // Keep a local lexical fallback when the optional E5 model cannot be
    // downloaded or when no vector candidates meet the legacy evidence bar.
    let store = KnowledgeStore::at(knowledge_root);
    store.ingest(documents)?;
    let manager = TaskManager::new(JsonTaskRepository::default());
    let planner = KnowledgePlanner::new(&store);
    let executor = EchoToolExecutor;
    let reporter = StdoutReporter::default();
    // An empty search is absence of evidence, never a reference document.
    use mikomai_core::port::SearchPort;
    if portable_runtime()?
        .block_on(store.search(goal, 3))?
        .is_empty()
    {
        return Ok(String::new());
    }
    let task = manager.start(goal).map_err(|error| error.to_string())?;
    let service = ChatService::new(&planner, &executor, &reporter);
    portable_runtime()?.block_on(manager.run_chat(&service, task))
}

pub(super) fn infer_rag_brand(query: &str) -> Option<&'static str> {
    let normalized = query.to_ascii_lowercase();
    if ["f220", "f221", "fx201", "fx310", "fitelnet", "furukawa"]
        .iter()
        .any(|model| normalized.contains(model))
    {
        Some("furukawa_fitelnet")
    } else if normalized.contains("cisco") || normalized.contains("ios") {
        Some("cisco_ios")
    } else if normalized.contains("juniper") || normalized.contains("junos") {
        Some("juniper_junos")
    } else if [
        "nec_ix",
        "nec ix",
        "necルータ",
        "univerge ix",
        "ix2000",
        "ix3000",
        "ix2107",
        "ix2215",
        "ix2235",
        "ix2310",
        "ix3315",
        "ixルータ",
        "ixルーター",
    ]
    .iter()
    .any(|model| normalized.contains(model))
    {
        Some("nec_ix")
    } else if normalized.contains("yamaha") || normalized.contains("rtx") {
        Some("yamaha")
    } else {
        None
    }
}
