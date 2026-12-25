use std::path::{Path, PathBuf};

pub(super) fn gpu_layers(explicit: Option<&str>, supported: bool) -> Result<u32, String> {
    match explicit {
        Some(value) => value
            .parse()
            .map_err(|_| "MIKOMAI_N_GPU_LAYERS must be a non-negative integer".into()),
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
