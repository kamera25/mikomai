//! Opt-in real model smoke test for GGUF EmbeddingGemma 2 via `llama.cpp`.
//! Downloads/loads `ggml-org/embeddinggemma-2-GGUF` (default Q8_0, ~310 MB)
//! into the OS cache dir (or uses `MIKOMAI_EMBEDDING_GGUF_PATH`).

use mikomai_llm::TextEmbedder;
use mikomai_llm_llamacpp::embedding::{EmbeddingGemma2Gguf, EMBEDDING_DIMENSION};

#[test]
#[ignore = "downloads/loads the real EmbeddingGemma 2 GGUF model (~310 MB)"]
fn embedding_gemma2_gguf_embeds_multilingual_text() {
    let embedder = EmbeddingGemma2Gguf::new();
    let vectors = embedder
        .embed(&[
            "task: search result | query: F220 access VLAN 設定".to_owned(),
            "title: none | text: FITELnet F220 でアクセスポートに VLAN を設定する手順".to_owned(),
        ])
        .expect("EmbeddingGemma 2 GGUF should initialize and embed");
    assert_eq!(vectors.len(), 2);
    for vec in &vectors {
        assert_eq!(vec.len(), EMBEDDING_DIMENSION);
        assert!(vec.iter().all(|v| v.is_finite()));
        assert!(vec.iter().any(|v| v.abs() > 1e-8));
    }
    let dot: f32 = vectors[0]
        .iter()
        .zip(&vectors[1])
        .map(|(a, b)| a * b)
        .sum();
    assert!(dot > 0.3, "expected positive cosine similarity, got {dot}");
    println!(
        "EmbeddingGemma 2 GGUF verified: {} dims, cosine={dot:.4}",
        vectors[0].len()
    );
}
