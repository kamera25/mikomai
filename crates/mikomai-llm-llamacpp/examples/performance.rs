//! Real-model acceptance and timing check. Run with a GGUF path and optional
//! `cpu` argument. It compares fresh contexts against prefix reuse in one process.
use mikomai_llm_llamacpp::LocalInference;
use std::path::Path;

fn run(backend: &LocalInference, label: &str, prompt: &str, cached: bool) -> String {
    if cached {
        std::env::remove_var("MIKOMAI_DISABLE_KV_CACHE");
    } else {
        std::env::set_var("MIKOMAI_DISABLE_KV_CACHE", "1");
    }
    let output = backend.infer(prompt).expect("inference must succeed");
    let s = backend.inference_stats();
    println!("{label}: context_reused={} prompt={} reused={} evaluated={} first_token_ms={:.2} total_ms={:.2}",
        s.context_reused, s.prompt_tokens, s.reused_tokens, s.evaluated_tokens, s.first_token_ms, s.total_ms);
    assert!(!output.trim().is_empty());
    if !cached {
        assert!(!s.context_reused);
        assert_eq!(s.reused_tokens, 0);
    }
    output
}

fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    let path = args.get(1).expect("performance <GGUF path> [cpu]");
    if args.get(2).is_some_and(|s| s == "cpu") {
        std::env::set_var("MIKOMAI_N_GPU_LAYERS", "0");
    } else {
        std::env::remove_var("MIKOMAI_N_GPU_LAYERS");
    }
    mikomai_llm_llamacpp::logging::configure(true);
    let backend = LocalInference::default();
    backend.load(Path::new(path)).unwrap();
    backend.set_params(0.0, 1.1, 2048, 32).unwrap();
    let prompt = "VLANとは何ですか。日本語で簡潔に説明してください。";
    let fresh = run(&backend, "fresh_1", prompt, false);
    let reference = run(&backend, "fresh_2", prompt, false);
    assert_eq!(fresh, reference, "fresh inference must be deterministic");
    assert_eq!(run(&backend, "cache_warmup", prompt, true), reference);
    for label in ["cached_1", "cached_2", "cached_3"] {
        let output = run(&backend, label, prompt, true);
        assert_eq!(
            reference, output,
            "cached inference must match fresh output"
        );
        let s = backend.inference_stats();
        assert!(s.context_reused);
        assert_eq!(s.evaluated_tokens, 1);
    }
    if args.get(2).is_some_and(|s| s == "cpu") {
        println!("PASS: CPU override and cached/fresh answers");
        return;
    }
    // Changing a suffix must invalidate the old suffix and all generated tokens.
    let changed = "VLANとは何ですか。英語で簡潔に説明してください。";
    let cached_changed = run(&backend, "changed_cached", changed, true);
    assert!(backend.inference_stats().reused_tokens > 0);
    let fresh_changed = run(&backend, "changed_fresh", changed, false);
    assert_eq!(cached_changed, fresh_changed);
    std::thread::scope(|scope| {
        let first = scope.spawn(|| backend.infer(prompt).unwrap());
        let second = scope.spawn(|| backend.infer(changed).unwrap());
        assert_eq!(first.join().unwrap(), reference);
        assert_eq!(second.join().unwrap(), fresh_changed);
    });
    // Separate grammar state must never bleed into normal text inference.
    std::env::remove_var("MIKOMAI_DISABLE_KV_CACHE");
    let grammar = "root ::= \"{\\\"ok\\\":true}\"";
    for _ in 0..2 {
        assert_eq!(
            backend
                .infer_constrained("Return the required JSON.", grammar)
                .unwrap(),
            "{\"ok\":true}"
        );
    }
    assert!(backend.inference_stats().context_reused);
    assert_eq!(
        run(&backend, "answer_after_grammar", prompt, true),
        reference
    );
    assert!(backend
        .infer_constrained("Return JSON.", "invalid grammar")
        .is_err());
    assert_eq!(
        backend
            .infer_constrained("Return the required JSON.", grammar)
            .unwrap(),
        "{\"ok\":true}"
    );
    assert!(
        !backend.inference_stats().context_reused,
        "errors must invalidate the affected slot"
    );
    let caller = std::thread::current().id();
    let mut streamed = String::new();
    let output = backend
        .infer_streaming(prompt, |text, _| {
            assert_eq!(std::thread::current().id(), caller);
            streamed.push_str(text);
        })
        .unwrap();
    assert_eq!(streamed.trim(), output);
    assert_eq!(output, reference);
    backend.cancel();
    assert_eq!(backend.infer(prompt).unwrap(), "生成を停止しました。");
    backend.reset_cancellation();
    assert_eq!(run(&backend, "after_cancel", prompt, true), reference);
    assert!(!backend.inference_stats().context_reused);
    backend.set_params(0.0, 1.1, 1024, 32).unwrap();
    run(&backend, "context_changed", prompt, true);
    assert!(!backend.inference_stats().context_reused);
    let backend = LocalInference::default();
    backend.load(Path::new(path)).unwrap();
    run(&backend, "model_reloaded", prompt, true);
    assert!(!backend.inference_stats().context_reused);
    println!("PASS: cached/fresh answers, changed suffix, grammar isolation, context change, model reload");
}
