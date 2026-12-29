use mikomai_core::error::{CoreError, CoreResult};
use std::path::{Path, PathBuf};

pub(super) fn gpu_layers(explicit: Option<&str>, supported: bool) -> CoreResult<u32> {
    match explicit {
        Some(value) => value.parse().map_err(|_| {
            CoreError::internal("MIKOMAI_N_GPU_LAYERS must be a non-negative integer")
        }),
        None if (cfg!(all(target_os = "macos", target_arch = "aarch64"))
            || cfg!(feature = "vulkan"))
            && supported =>
        {
            Ok(u32::MAX)
        }
        None => Ok(0),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FlashAttnPolicy {
    Auto,
    On,
    Off,
}

pub(super) fn flash_attn_policy(explicit: Option<&str>) -> FlashAttnPolicy {
    match explicit.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("1" | "on" | "true" | "enabled") => FlashAttnPolicy::On,
        Some("0" | "off" | "false" | "disabled") => FlashAttnPolicy::Off,
        _ => FlashAttnPolicy::Auto,
    }
}

pub(super) fn is_recoverable_gpu_decode_error(err: &CoreError) -> bool {
    let msg = err.message.as_str();
    msg.contains("Decode Error")
        || msg.contains("Encode Error")
        || msg.starts_with("inference context creation failed:")
        || msg.starts_with("Vision evaluation failed:")
}

fn model_size_tag(path: &Path) -> Option<String> {
    let lower = path
        .file_name()
        .and_then(|s| s.to_str())?
        .to_ascii_lowercase();
    for tag in ["e4b", "e2b", "12b", "26b", "31b", "27b", "9b", "4b", "2b"] {
        if lower.contains(tag) {
            return Some(tag.to_string());
        }
    }
    None
}

fn find_mtp_in_dir(dir: &Path, size_tag: Option<&str>) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut candidates = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if lower.starts_with("mtp-") && lower.ends_with(".gguf") {
            candidates.push((lower, path));
        }
    }
    candidates.sort_by(|a, b| a.0.cmp(&b.0));
    if let Some(tag) = size_tag {
        if let Some((_, path)) = candidates.iter().find(|(lower, _)| lower.contains(tag)) {
            return Some(path.clone());
        }
    }
    candidates.into_iter().next().map(|(_, path)| path)
}

pub(super) fn resolve_mtp_draft_path(
    model_path: &Path,
    explicit: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(path) = explicit {
        return path
            .is_file()
            .then(|| path.to_path_buf())
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("gguf"));
    }
    let dir = model_path.parent()?;
    let tag = model_size_tag(model_path);
    find_mtp_in_dir(dir, tag.as_deref())
        .or_else(|| find_mtp_in_dir(&dir.join("MTP"), tag.as_deref()))
}

pub(super) fn compiled_gpu_backend_label() -> &'static str {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "metal"
    } else if cfg!(feature = "vulkan") {
        "vulkan"
    } else {
        "cpu"
    }
}

/// Choose an optimal CPU thread count for ggml scheduling/fallback ops.
/// On Apple Silicon, restricting ggml threads to Performance cores avoids
/// barrier straggler stalls on Efficiency cores while Metal runs on GPU.
pub(super) fn optimal_cpu_threads() -> i32 {
    if let Ok(explicit) = std::env::var("MIKOMAI_N_THREADS") {
        if let Ok(n) = explicit.trim().parse::<i32>() {
            if (1..=256).contains(&n) {
                return n;
            }
        }
    }
    static DETECTED: std::sync::OnceLock<i32> = std::sync::OnceLock::new();
    *DETECTED.get_or_init(|| {
        #[cfg(target_os = "macos")]
        {
            if let Some(p_cores) = macos_perf_cores() {
                return p_cores.clamp(1, 32);
            }
        }
        std::thread::available_parallelism()
            .map(|n| (n.get() as i32).clamp(1, 8))
            .unwrap_or(4)
    })
}

#[cfg(target_os = "macos")]
fn macos_perf_cores() -> Option<i32> {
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
    // SAFETY: reading a fixed-size i32 sysctl with its exact buffer size.
    let rc = unsafe {
        sysctlbyname(
            c"hw.perflevel0.physicalcpu".as_ptr(),
            (&raw mut count).cast::<std::ffi::c_void>(),
            &raw mut size,
            std::ptr::null(),
            0,
        )
    };
    (rc == 0 && count > 0).then_some(count)
}
