//! Knowledge chat, assistant streaming and attachment preparation.
use crate::bridge::{consume_result, error_result, result, MikomaiResult, MikomaiStreamCallback};
use crate::model::mikomai_model_load;
use crate::runtime_support::{expand_tilde, portable_graph, portable_runtime, rag_ingested_paths};
use crate::{debug_trace, llm_runtime};
use mikomai_adapters::headless::{EchoToolExecutor, JsonTaskRepository, StdoutReporter};
use mikomai_adapters::knowledge::{KnowledgePlanner, KnowledgeStore};
use mikomai_core::application::{ChatService, TaskManager};
use std::ffi::{c_char, CStr, CString};
use std::path::PathBuf;
use std::sync::Arc;

pub unsafe fn mikomai_assistant_chat(
    message: *const c_char,
    history: *const c_char,
    documents_dir: *const c_char,
    knowledge_dir: *const c_char,
) -> MikomaiResult {
    mikomai_assistant_chat_with_attachments(
        message,
        history,
        documents_dir,
        knowledge_dir,
        std::ptr::null(),
    )
}

/// Runs chat with legacy UTF-8 text or versioned PNG/JPEG image attachments.
/// Core validates images and routes analysis through the Vision adapter.
pub unsafe fn mikomai_assistant_chat_with_attachments(
    message: *const c_char,
    history: *const c_char,
    documents_dir: *const c_char,
    knowledge_dir: *const c_char,
    attachments: *const c_char,
) -> MikomaiResult {
    mikomai_assistant_chat_streaming(
        message,
        history,
        documents_dir,
        knowledge_dir,
        attachments,
        None,
        std::ptr::null_mut(),
    )
}

pub unsafe fn mikomai_assistant_chat_streaming(
    message: *const c_char,
    history: *const c_char,
    documents_dir: *const c_char,
    knowledge_dir: *const c_char,
    attachments: *const c_char,
    callback: Option<MikomaiStreamCallback>,
    context: *mut std::ffi::c_void,
) -> MikomaiResult {
    if message.is_null() || history.is_null() || documents_dir.is_null() || knowledge_dir.is_null()
    {
        return error_result("message, history and directories must not be null".into());
    }
    let _debug_scope = debug_trace::Scope::enter(callback, context);
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let question = CStr::from_ptr(message)
            .to_str()
            .map_err(|e| e.to_string())?;
        let history = CStr::from_ptr(history)
            .to_str()
            .map_err(|e| e.to_string())?;
        let docs = expand_tilde(&PathBuf::from(
            CStr::from_ptr(documents_dir)
                .to_str()
                .map_err(|e| e.to_string())?,
        ));
        let index = expand_tilde(&PathBuf::from(
            CStr::from_ptr(knowledge_dir)
                .to_str()
                .map_err(|e| e.to_string())?,
        ));
        let attachments = if attachments.is_null() {
            ""
        } else {
            CStr::from_ptr(attachments)
                .to_str()
                .map_err(|e| format!("attachment text is not valid UTF-8: {e}"))?
        };
        let attachments = prepare_attachments(question, attachments)?;
        if attachments.is_empty() {
            if let Some(reply) =
                mikomai_core::dispatch::legacy_shortcut(question).and_then(|s| s.reply)
            {
                if let Some(cb) = callback {
                    let text = CString::new(reply.clone()).map_err(|e| e.to_string())?;
                    cb(text.as_ptr(), 0, context);
                    let done = CString::new("").unwrap();
                    cb(done.as_ptr(), 1, context);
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
            history,
            references: &evidence,
            attachments: &attachments,
        };
        llm_runtime::answer_streaming(&response, &mut |chunk, is_done| {
            if let Some(cb) = callback {
                if let Ok(c_chunk) = CString::new(chunk.replace('\0', "")) {
                    cb(c_chunk.as_ptr(), if is_done { 1 } else { 0 }, context);
                }
            }
        })
    }));
    match caught {
        Ok(Ok(answer)) => result(0, answer),
        Ok(Err(error)) => error_result(error),
        Err(_) => error_result("assistant chat streaming failed unexpectedly".into()),
    }
}

/// Runs the same local knowledge chat flow as `mikomai-cli chat`.
/// `message` must point to a valid, NUL-terminated UTF-8 string.
pub unsafe fn mikomai_chat(message: *const c_char) -> MikomaiResult {
    if message.is_null() {
        return error_result("chat message must not be null".into());
    }

    let caught = std::panic::catch_unwind(|| {
        let goal = CStr::from_ptr(message)
            .to_str()
            .map_err(|error| error.to_string())?;
        chat(goal)
    });

    match caught {
        Ok(Ok(answer)) => result(0, answer),
        Ok(Err(error)) => error_result(error),
        Err(_) => error_result("mikomai chat failed unexpectedly".into()),
    }
}

/// Runs local knowledge chat using explicitly selected document and index directories.
/// The two directory arguments must be valid, NUL-terminated UTF-8 strings.
pub unsafe fn mikomai_chat_with_paths(
    message: *const c_char,
    documents_dir: *const c_char,
    knowledge_dir: *const c_char,
) -> MikomaiResult {
    if message.is_null() || documents_dir.is_null() || knowledge_dir.is_null() {
        return error_result("chat message and directories must not be null".into());
    }

    let caught = std::panic::catch_unwind(|| {
        let goal = CStr::from_ptr(message)
            .to_str()
            .map_err(|error| error.to_string())?;
        let documents = CStr::from_ptr(documents_dir)
            .to_str()
            .map_err(|error| error.to_string())?;
        let knowledge = CStr::from_ptr(knowledge_dir)
            .to_str()
            .map_err(|error| error.to_string())?;
        chat_with_paths(goal, PathBuf::from(documents), PathBuf::from(knowledge))
    });

    match caught {
        Ok(Ok(answer)) => result(0, answer),
        Ok(Err(error)) => error_result(error),
        Err(_) => error_result("mikomai chat failed unexpectedly".into()),
    }
}

/// Rust-facing entry points used by the standalone CLI. They intentionally use
/// the same process-local model and chat implementation as the Swift C ABI.
pub fn load_local_model(path: &str) -> Result<(), String> {
    let path = CString::new(path).map_err(|error| error.to_string())?;
    let response = unsafe { mikomai_model_load(path.as_ptr()) };
    consume_result(response).map(|_| ())
}

pub fn local_model_chat(
    message: &str,
    history: &str,
    documents_dir: &str,
    knowledge_dir: &str,
) -> Result<String, String> {
    local_model_chat_impl(
        message,
        history,
        documents_dir,
        knowledge_dir,
        None,
        std::ptr::null_mut(),
    )
}

/// Streams answer chunks and the same `__MIKOMAI_DEBUG__` records used by Swift.
/// The callback runs synchronously on the calling thread and must not panic.
pub fn local_model_chat_with_callback<F: FnMut(&str, bool)>(
    message: &str,
    history: &str,
    documents_dir: &str,
    knowledge_dir: &str,
    mut callback: F,
) -> Result<String, String> {
    unsafe extern "C" fn bridge<F: FnMut(&str, bool)>(
        text: *const c_char,
        done: i32,
        context: *mut std::ffi::c_void,
    ) {
        if !text.is_null() {
            let callback = &mut *(context as *mut F);
            callback(&CStr::from_ptr(text).to_string_lossy(), done != 0);
        }
    }
    local_model_chat_impl(
        message,
        history,
        documents_dir,
        knowledge_dir,
        Some(bridge::<F>),
        &mut callback as *mut F as *mut std::ffi::c_void,
    )
}

fn local_model_chat_impl(
    message: &str,
    history: &str,
    documents_dir: &str,
    knowledge_dir: &str,
    callback: Option<MikomaiStreamCallback>,
    context: *mut std::ffi::c_void,
) -> Result<String, String> {
    let message = CString::new(message).map_err(|error| error.to_string())?;
    let history = CString::new(history).map_err(|error| error.to_string())?;
    let documents = CString::new(documents_dir).map_err(|error| error.to_string())?;
    let knowledge = CString::new(knowledge_dir).map_err(|error| error.to_string())?;
    let empty_attachments = CString::new("").unwrap();
    let response = unsafe {
        mikomai_assistant_chat_streaming(
            message.as_ptr(),
            history.as_ptr(),
            documents.as_ptr(),
            knowledge.as_ptr(),
            empty_attachments.as_ptr(),
            callback,
            context,
        )
    };
    consume_result(response)
}

pub(super) fn chat(goal: &str) -> Result<String, String> {
    let knowledge_root = std::env::var_os("MIKOMAI_KNOWLEDGE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("mikomai-knowledge"));
    let documents = std::env::var_os("MIKOMAI_DOCS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("nw-docs"));
    chat_with_paths(goal, documents, knowledge_root)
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
    let store = KnowledgeStore::at(knowledge_root.clone());
    store.ingest(documents.clone())?;

    let graph = portable_graph()?;
    let rag = mikomai_adapters::portable_rag::PortableRag::new(
        graph,
        Arc::new(mikomai_adapters::e5_embedder::FastEmbedE5::new()),
    );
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
        let result = rag.search(goal, infer_rag_brand(goal)).await?;
        let paths = result
            .citations
            .iter()
            .take(3)
            .map(|citation| citation.source_path.clone())
            .collect::<Vec<_>>();
        if paths.is_empty() {
            Ok(None)
        } else {
            rag.expand_selected_documents(&paths).await.map(Some)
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
    if ["f220", "fx201", "fx310", "fitelnet", "furukawa"]
        .iter()
        .any(|model| normalized.contains(model))
    {
        Some("furukawa_fitelnet")
    } else if normalized.contains("cisco") || normalized.contains("ios") {
        Some("cisco_ios")
    } else if normalized.contains("juniper") || normalized.contains("junos") {
        Some("juniper_junos")
    } else if normalized.contains("yamaha") || normalized.contains("rtx") {
        Some("yamaha")
    } else {
        None
    }
}

pub(super) fn prepare_attachments(question: &str, payload: &str) -> Result<String, String> {
    let (text, images) = mikomai_adapters::attachments::decode(payload)?;
    if llm_runtime::apple_selected() && !images.is_empty() {
        return Err("AFM 3 Core は現在、画像添付に対応していません。Gemma の Vision モデルを選択してください。".into());
    }
    futures_lite::future::block_on(mikomai_core::vision::analyze_attachments(
        question,
        &text,
        images,
        &mikomai_adapters::local_llama::LocalVision,
    ))
}
