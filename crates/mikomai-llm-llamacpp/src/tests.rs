use super::*;
use llama_cpp_2::token::LlamaToken;
use mikomai_llm::{InferencePort, ModelAvailability};

#[test]
fn instances_isolate_parameters_vision_cancellation_and_statistics() {
    let first = LocalInference::default();
    let second = LocalInference::default();
    first.set_params(0.7, 1.2, 1024, 64).unwrap();
    first.cancel();
    first.state.last_stats.lock().unwrap().evaluated_tokens = 99;
    *first.state.vision.lock().unwrap() = Some(PathBuf::from("first-projector.gguf"));
    first.configure_mtp(false, None).unwrap();
    assert_eq!(
        second.capabilities().token_limits.context_window,
        Some(8192)
    );
    assert!(!second.cancellation_flag().load(Ordering::Relaxed));
    assert_eq!(second.inference_stats().evaluated_tokens, 0);
    assert!(second.state.vision.lock().unwrap().is_none());
    assert!(second.state.mtp_enabled.load(Ordering::Relaxed));
    let clone = first.clone();
    assert_eq!(clone.capabilities().token_limits.context_window, Some(1024));
    assert!(!clone.state.mtp_enabled.load(Ordering::Relaxed));
    clone.reset_cancellation();
    assert!(!first.cancellation_flag().load(Ordering::Relaxed));
    second.unload().unwrap();
    assert_eq!(first.capabilities().token_limits.context_window, Some(1024));
}

#[test]
fn unloaded_workers_are_joined_and_do_not_keep_instances_alive() {
    let backend = LocalInference::default();
    assert!(backend.infer("hello").is_err());
    let worker = Arc::downgrade(backend.worker().unwrap());
    drop(backend);
    assert!(worker.upgrade().is_none());
}

#[test]
fn gpu_policy_respects_cpu_override_and_validates_values() {
    assert_eq!(gpu_layers(Some("0"), true).unwrap(), 0);
    assert_eq!(gpu_layers(Some("99"), true).unwrap(), 99);
    assert_eq!(gpu_layers(None, false).unwrap(), 0);
    let automatic = gpu_layers(None, true).unwrap();
    assert_eq!(
        automatic,
        if cfg!(all(target_os = "macos", target_arch = "aarch64")) || cfg!(feature = "vulkan") {
            u32::MAX
        } else {
            0
        }
    );
    assert!(gpu_layers(Some("-1"), true).is_err());
    assert!(gpu_layers(Some("invalid"), true).is_err());
}

#[test]
fn flash_attn_policy_parses_overrides() {
    assert_eq!(flash_attn_policy(None), FlashAttnPolicy::Auto);
    assert_eq!(flash_attn_policy(Some("1")), FlashAttnPolicy::On);
    assert_eq!(flash_attn_policy(Some("on")), FlashAttnPolicy::On);
    assert_eq!(flash_attn_policy(Some("0")), FlashAttnPolicy::Off);
    assert_eq!(flash_attn_policy(Some("OFF")), FlashAttnPolicy::Off);
}

#[test]
fn mtp_auto_detection_prefers_matching_size_tag_and_mtp_subdir() {
    let root = std::env::temp_dir().join(format!(
        "mikomai-mtp-detect-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(root.join("MTP")).unwrap();
    let model = root.join("gemma-4-E4B-it-qat-UD-Q4_K_XL.gguf");
    let other_mtp = root.join("mtp-gemma-4-12B-it.gguf");
    let matching_mtp = root.join("mtp-gemma-4-E4B-it.gguf");
    let sub_mtp = root.join("MTP/mtp-gemma-4-E4B-it-Q4_0.gguf");
    std::fs::write(&model, b"").unwrap();
    std::fs::write(&other_mtp, b"").unwrap();
    std::fs::write(&sub_mtp, b"").unwrap();
    assert_eq!(
        resolve_mtp_draft_path(&model, None),
        Some(other_mtp.clone())
    );
    std::fs::write(&matching_mtp, b"").unwrap();
    assert_eq!(
        resolve_mtp_draft_path(&model, None),
        Some(matching_mtp.clone())
    );
    assert_eq!(
        resolve_mtp_draft_path(&model, Some(&sub_mtp)),
        Some(sub_mtp.clone())
    );
    assert_eq!(
        resolve_mtp_draft_path(&model, Some(&root.join("missing.gguf"))),
        None
    );
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn prefix_reuse_stops_at_edits_and_always_refreshes_logits() {
    let t = |v: &[i32]| v.iter().copied().map(LlamaToken::new).collect::<Vec<_>>();
    assert_eq!(reusable_prefix(&t(&[]), &t(&[1, 2])), 0);
    assert_eq!(reusable_prefix(&t(&[1, 2, 3]), &t(&[1, 2, 4])), 2);
    assert_eq!(reusable_prefix(&t(&[1, 2, 3]), &t(&[1, 2, 3])), 2);
    assert_eq!(reusable_prefix(&t(&[1, 2, 3]), &t(&[1, 2])), 1);
    assert_eq!(reusable_prefix(&t(&[1, 2]), &t(&[1, 2, 3, 4])), 2);
    assert_eq!(reusable_prefix(&t(&[1, 2]), &t(&[4, 2])), 0);
}

#[test]
fn unloaded_model_is_unavailable_and_does_not_infer() {
    let local = LocalInference::default();
    let backend: &dyn InferencePort = &local;
    assert!(matches!(
        backend.availability(),
        ModelAvailability::Unavailable { .. }
    ));
    assert!(local
        .infer("hello")
        .unwrap_err()
        .message
        .contains("未ロード"));
    assert!(local
        .load(Path::new("/nonexistent/mikomai-model.gguf"))
        .is_err());
    assert!(matches!(
        backend.availability(),
        ModelAvailability::Unavailable { .. }
    ));
    assert_eq!(
        backend.capabilities().token_limits.context_window,
        Some(8192)
    );
    assert_eq!(
        backend.capabilities().token_limits.max_output_tokens,
        Some(2048)
    );
}

#[test]
fn gemma_vision_prompt_format_is_preserved() {
    assert_eq!(
        format_vision_chat("<|turn>", "system", "image").unwrap(),
        "<|turn>system\nsystem<turn|>\n<|turn>user\nimage<turn|>\n<|turn>model\n"
    );
    assert!(format_vision_chat("unsupported", "system", "image").is_err());
}

#[test]
fn recoverable_gpu_decode_error_classifier_matches_decode_and_context_failures() {
    use policy::is_recoverable_gpu_decode_error;
    assert!(is_recoverable_gpu_decode_error(&CoreError::internal(
        "token generation failed: Decode Error -3: unknown"
    )));
    assert!(is_recoverable_gpu_decode_error(&CoreError::internal(
        "prompt evaluation failed: Decode Error 1: NoKvCacheSlot"
    )));
    assert!(is_recoverable_gpu_decode_error(&CoreError::internal(
        "inference context creation failed: failed to allocate buffer"
    )));
    assert!(is_recoverable_gpu_decode_error(&CoreError::internal(
        "Vision evaluation failed: Decode Error -3: unknown"
    )));
    assert!(!is_recoverable_gpu_decode_error(&CoreError::internal(
        "model returned an empty response"
    )));
    assert!(!is_recoverable_gpu_decode_error(&CoreError::internal(
        "ARP canonicalization cancelled"
    )));
    assert!(!is_recoverable_gpu_decode_error(&CoreError::invalid_input(
        "Canonicalization input exceeds model context; source evidence must not be truncated"
    )));
}
