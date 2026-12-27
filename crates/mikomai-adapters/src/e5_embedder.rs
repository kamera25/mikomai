//! Lazy portable multilingual E5-Large embedding adapter used by vector RAG.

use fastembed::{AutoDevicePolicy, EmbeddingModel, TextEmbedding, TextInitOptions};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Mutex;

const EMBED_CACHE_CAPACITY: usize = 64;

#[derive(Default)]
struct EmbedderState {
    model: Option<TextEmbedding>,
    cache: HashMap<String, Vec<f32>>,
    cache_order: VecDeque<String>,
}

pub struct FastEmbedE5 {
    state: Mutex<EmbedderState>,
}

impl Default for FastEmbedE5 {
    fn default() -> Self {
        Self {
            state: Mutex::new(EmbedderState::default()),
        }
    }
}

impl FastEmbedE5 {
    pub fn new() -> Self {
        Self::default()
    }

    fn cache_path() -> PathBuf {
        if let Some(path) = std::env::var_os("MIKOMAI_E5_CACHE_DIR") {
            return PathBuf::from(path);
        }
        #[cfg(target_os = "macos")]
        {
            let home = std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir);
            let canonical = home.join("Library/Application Support/Mikomai/models/fastembed");
            let legacy =
                home.join("Library/Application Support/MikomaiDesktopMac/models/fastembed");
            if !canonical.exists() && legacy.exists() {
                legacy
            } else {
                canonical
            }
        }
        #[cfg(target_os = "windows")]
        {
            let base = std::env::var_os("LOCALAPPDATA")
                .or_else(|| std::env::var_os("APPDATA"))
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir);
            base.join("Mikomai/models/fastembed")
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            std::env::var_os("XDG_CACHE_HOME")
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))
                .unwrap_or_else(std::env::temp_dir)
                .join("mikomai/fastembed")
        }
    }
}

fn e5_auto_device_policy() -> AutoDevicePolicy {
    match std::env::var("MIKOMAI_E5_DEVICE")
        .ok()
        .map(|v| v.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("auto" | "coreml" | "gpu" | "max_efficiency") => AutoDevicePolicy::MaxEfficiency,
        Some("cpu" | "prefer_cpu") => AutoDevicePolicy::PreferCPU,
        _ => {
            // CoreML compiles a separate MLModel graph per padded sequence length, causing
            // multi-minute stalls and multi-GB memory growth on variable-length RAG batches.
            #[cfg(target_os = "macos")]
            {
                AutoDevicePolicy::PreferCPU
            }
            #[cfg(not(target_os = "macos"))]
            {
                AutoDevicePolicy::MaxEfficiency
            }
        }
    }
}

fn e5_intra_threads() -> usize {
    if let Some(n) = std::env::var("MIKOMAI_E5_THREADS")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|n| *n > 0 && *n <= 64)
    {
        return n;
    }
    #[cfg(target_os = "macos")]
    {
        extern "C" {
            fn sysctlbyname(
                name: *const std::ffi::c_char,
                oldp: *mut std::ffi::c_void,
                oldlenp: *mut usize,
                newp: *const std::ffi::c_void,
                newlen: usize,
            ) -> std::ffi::c_int;
        }
        let mut count: i32 = 0;
        let mut size = std::mem::size_of::<i32>();
        let rc = unsafe {
            sysctlbyname(
                c"hw.perflevel0.physicalcpu".as_ptr(),
                (&raw mut count).cast::<std::ffi::c_void>(),
                &raw mut size,
                std::ptr::null(),
                0,
            )
        };
        if rc == 0 && count > 0 {
            return count as usize;
        }
    }
    std::thread::available_parallelism()
        .map(|n| n.get().clamp(1, 8))
        .unwrap_or(4)
}

impl crate::portable_rag::RagEmbedder for FastEmbedE5 {
    fn embed(&self, inputs: &[String]) -> Result<Vec<Vec<f32>>, String> {
        if inputs.is_empty() {
            return Ok(Vec::new());
        }
        let mut state = self
            .state
            .lock()
            .map_err(|_| "E5 model lock is poisoned".to_string())?;
        if inputs.len() == 1 {
            if let Some(cached) = state.cache.get(&inputs[0]) {
                return Ok(vec![cached.clone()]);
            }
        }
        if state.model.is_none() {
            let cache = Self::cache_path();
            std::fs::create_dir_all(&cache)
                .map_err(|e| format!("could not create E5 cache {}: {e}", cache.display()))?;
            let options = TextInitOptions::new(EmbeddingModel::MultilingualE5Large)
                .with_cache_dir(cache)
                .with_auto_device(e5_auto_device_policy())
                .with_intra_threads(e5_intra_threads())
                .with_show_download_progress(true);
            state.model = Some(
                TextEmbedding::try_new(options)
                    .map_err(|e| format!("could not load multilingual E5-Large: {e}"))?,
            );
        }

        let mut missing_indices = Vec::new();
        let mut missing_texts = Vec::new();
        let mut results: Vec<Option<Vec<f32>>> = vec![None; inputs.len()];
        for (idx, text) in inputs.iter().enumerate() {
            if let Some(cached) = state.cache.get(text) {
                results[idx] = Some(cached.clone());
            } else {
                missing_indices.push(idx);
                missing_texts.push(text.as_str());
            }
        }

        if !missing_texts.is_empty() {
            let batch_size = missing_texts.len().clamp(1, 32);
            let computed = state
                .model
                .as_mut()
                .expect("model initialized")
                .embed(missing_texts, Some(batch_size))
                .map_err(|e| format!("multilingual E5 embedding failed: {e}"))?;
            for (idx, vec) in missing_indices.into_iter().zip(computed) {
                if inputs.len() <= 4 {
                    let key = inputs[idx].clone();
                    if !state.cache.contains_key(&key) {
                        if state.cache_order.len() >= EMBED_CACHE_CAPACITY {
                            if let Some(evicted) = state.cache_order.pop_front() {
                                state.cache.remove(&evicted);
                            }
                        }
                        state.cache_order.push_back(key.clone());
                        state.cache.insert(key, vec.clone());
                    }
                }
                results[idx] = Some(vec);
            }
        }

        Ok(results
            .into_iter()
            .map(|entry| entry.expect("all embeddings populated"))
            .collect())
    }
}
