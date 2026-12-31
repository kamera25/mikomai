//! Knowledge chat, assistant streaming and attachment preparation.
use crate::chat_input::ChatRequest;
use crate::error::{AppError, AppResult};
use crate::runtime_support::{expand_tilde, portable_runtime_for, rag_ingested_paths_for};
use crate::{debug_trace, llm_runtime};
use std::path::PathBuf;
use std::sync::Arc;

/// Owned, synchronous Rust notification boundary for chat and diagnostics.
pub trait ChatListener: Send + Sync {
    fn stream(&self, text: &str, done: bool);
    /// Emit a typed event directly without legacy `__MIKOMAI_*__` string framing.
    /// Implementations that only handle raw text (e.g. closure test listeners) fall
    /// back to `stream()`.
    fn emit_typed(
        &self,
        _kind: crate::event_kind::TaskEventKind,
        _payload: crate::event_payload::TaskEventPayload,
    ) -> bool {
        false
    }
}
impl<F: Fn(&str, bool) + Send + Sync> ChatListener for F {
    fn stream(&self, text: &str, done: bool) {
        self(text, done)
    }
}

pub(crate) fn assistant_chat(
    service: &Arc<crate::MikomaiService>,
    request: &ChatRequest,
    listener: Option<Arc<dyn ChatListener>>,
) -> AppResult<String> {
    request.validate()?;
    debug_trace::with_listener(listener.clone(), || {
        let question = &request.message;
        let needs_history = !request.history.is_empty()
            && ((!request.mentions_registered_device(question)
                && mikomai_core::nev::is_elliptical_followup(question))
                || llm_runtime::nev_needs_anaphora_context_for(service, question));
        let history = if needs_history {
            request.last_turn_anaphora_hint().unwrap_or_default()
        } else {
            String::new()
        };
        let docs = expand_tilde(&PathBuf::from(&request.documents_dir));
        let index = expand_tilde(&PathBuf::from(&request.knowledge_dir));
        let ingest_outcome = crate::chat_ingest::ingest_attached_documents(service, request)?;
        if let Some(outcome) = &ingest_outcome {
            if outcome.ingest_only {
                if let Some(listener) = &listener {
                    listener.stream(&outcome.summary_markdown, false);
                    listener.stream("", true);
                }
                return Ok(outcome.summary_markdown.clone());
            }
        }
        let attachments = prepare_typed_attachments(service, request)?;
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
        let rag_query = if !history.trim().is_empty() {
            if let Some(last_user) = request
                .last_user_text()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                format!("{last_user} {question}")
            } else {
                question.to_string()
            }
        } else {
            question.to_string()
        };
        let fetch_references =
            mikomai_core::reference_context::needs_selected_references(&rag_query);
        let reference_start = std::time::Instant::now();
        let evidence = if fetch_references && docs.is_dir() {
            chat_with_paths(service, &rag_query, docs, index).unwrap_or_else(|err| {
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
        let answer = llm_runtime::answer_streaming(service, &response, &mut |chunk, done| {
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

pub(crate) fn prepare_typed_attachments(
    service: &crate::MikomaiService,
    request: &ChatRequest,
) -> AppResult<String> {
    prepare_typed_attachments_for(service, &request.message, request)
}

pub(crate) fn prepare_typed_attachments_for(
    service: &crate::MikomaiService,
    question: &str,
    request: &ChatRequest,
) -> AppResult<String> {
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
    if llm_runtime::apple_selected_for(service) && !images.is_empty() {
        return Err(AppError::internal("AFM 3 Core は現在、画像添付に対応していません。Gemma の Vision モデルを選択してください。"));
    }
    mikomai_core::block_on(mikomai_core::vision::analyze_attachments(
        question,
        &text,
        images,
        service.llama.as_ref(),
    ))
    .map_err(AppError::from)
}

/// The CLI model commands still use the service-scoped model adapter.
pub fn load_local_model(service: &crate::MikomaiService, path: &str) -> AppResult<()> {
    crate::model::load(service, path).map(|_| ())
}

pub(super) fn chat_with_paths(
    service: &crate::MikomaiService,
    goal: &str,
    documents: PathBuf,
    knowledge_root: PathBuf,
) -> AppResult<String> {
    if goal.trim().is_empty() {
        return Err(AppError::internal("chat message is required"));
    }

    if !documents.is_dir() {
        return Err(AppError::internal(format!(
            "documents directory is missing or is not a directory: {}",
            documents.display()
        )));
    }

    let rag = service.rag()?;
    let retrieval = portable_runtime_for(service)?.block_on(async {
        for source in [&documents, &knowledge_root] {
            if !source.is_dir() {
                continue;
            }
            let should_ingest = rag_ingested_paths_for(service)
                .lock()
                .map_err(|_| {
                    mikomai_core::error::CoreError::internal("RAG index state is unavailable")
                })?
                .insert(source.clone());
            if should_ingest {
                if let Err(error) = rag.ingest_path(source).await {
                    rag_ingested_paths_for(service)
                        .lock()
                        .ok()
                        .map(|mut paths| paths.remove(source));
                    return Err(error);
                }
            }
        }
        let brand = infer_rag_brand(goal);
        let result = if service.embedder.is_available() {
            match rag.search(goal, brand).await {
                Ok(res) => res,
                Err(error) => {
                    debug_trace::emit(
                        "embedding_fallback",
                        serde_json::json!({ "reason": error.to_string() }),
                    );
                    rag.search_hybrid_lexical(goal, brand).await?
                }
            }
        } else {
            rag.search_hybrid_lexical(goal, brand).await?
        };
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
    match retrieval? {
        Some(retrieved) => {
            let compact =
                mikomai_core::reference_context::deduplicate_selected_references(&retrieved);
            debug_trace::emit(
                "reference_context_compaction",
                serde_json::json!({
                    "before_characters":retrieved.chars().count(), "after_characters":compact.chars().count(),
                }),
            );
            Ok(compact)
        }
        None => Ok(String::new()),
    }
}

pub(super) fn infer_rag_brand(query: &str) -> Option<&'static str> {
    mikomai_vendors::infer_rag_brand(query)
}
