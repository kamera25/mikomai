//! Real-model acceptance for independent services and explicit model unloading.
use mikomai_core::port::InferencePort;
use mikomai_llm_llamacpp::LocalInference;
use std::path::Path;

fn main() {
    let path = std::env::args().nth(1).expect("instances <model.gguf>");
    let first = LocalInference::default();
    let second = LocalInference::default();
    first.set_params(0.0, 1.1, 1024, 32).unwrap();
    second.set_params(0.0, 1.1, 2048, 16).unwrap();
    first.load(Path::new(&path)).unwrap();
    assert_eq!(first.status().unwrap(), path);
    assert!(second.status().unwrap().is_empty());
    assert!(second
        .infer("hello")
        .unwrap_err()
        .message
        .contains("未ロード"));
    let answer = first
        .infer_streaming(
            "VLANとは何ですか。日本語で短く答えてください。",
            |_, _| second.cancel(),
        )
        .unwrap();
    assert!(!answer.trim().is_empty());
    assert_ne!(answer, "生成を停止しました。");
    assert!(second
        .cancellation_flag()
        .load(std::sync::atomic::Ordering::Relaxed));
    assert!(!first
        .cancellation_flag()
        .load(std::sync::atomic::Ordering::Relaxed));
    assert_eq!(second.inference_stats().prompt_tokens, 0);
    assert_eq!(first.capabilities().token_limits.context_window, Some(1024));
    assert_eq!(
        second.capabilities().token_limits.context_window,
        Some(2048)
    );
    first.unload().unwrap();
    assert!(first.status().unwrap().is_empty());
    assert!(first
        .infer("hello")
        .unwrap_err()
        .message
        .contains("未ロード"));
    second.load(Path::new(&path)).unwrap();
    assert_eq!(second.status().unwrap(), path);
    assert!(first.status().unwrap().is_empty());
    assert!(!second
        .infer("VLANとは何ですか。短く答えてください。")
        .unwrap()
        .trim()
        .is_empty());
    second.unload().unwrap();
    assert!(second.status().unwrap().is_empty());
    println!(
        "PASS independent model state, parameters, cancellation, statistics, unload and reload"
    );
}
