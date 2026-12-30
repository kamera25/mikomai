use super::*;
use std::ffi::CString;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn typed_dispatch_matches_shared_agent_policy_and_device_context() {
    use crate::queries::{DispatchMode, Query, QueryResponse};
    let engine = crate::api::test_engine();
    for (message, expected) in [
        ("F220のVLAN設定方法を教えて", DispatchMode::Worker),
        ("R1の状態を確認して", DispatchMode::Agent),
        ("router-aの現在状態", DispatchMode::Agent),
        ("traceroute 8.8.8.8", DispatchMode::FastRouter),
        ("trace 8.8.8.8", DispatchMode::FastRouter),
        (
            "router-aの状態を確認して、必要なら設定して",
            DispatchMode::Agent,
        ),
    ] {
        let QueryResponse::Dispatch { mode } = engine
            .query_request(Query::Dispatch {
                message: message.into(),
                device_names: vec!["router-a".into(), "192.0.2.1".into()],
            })
            .unwrap()
        else {
            panic!("wrong dispatch response")
        };
        assert_eq!(mode, expected);
    }
}

#[test]
fn assistant_chat_rejects_oversized_attachment_before_inference() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let mut request = assistant_request("質問", "", "", "");
        request
            .attachments
            .push(crate::chat_input::ChatAttachment::Text {
                name: "note.md".into(),
                text: "x".repeat(1024 * 1024 + 1),
            });
        let error = crate::chat::assistant_chat(&test_engine.service, &request, None).unwrap_err();
        assert!(error.user_message.contains("128 KiB"));
    });
}

#[test]
fn assistant_chat_rejects_image_pdf_and_non_text_attachment_markers() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        for (name, expected) in [
            ("diagram.png", "画像添付は未対応"),
            ("notes.pdf", "PDFからテキストを抽出"),
            ("firmware.bin", "UTF-8テキスト形式のみ"),
        ] {
            let mut request = assistant_request("添付を確認してください", "", "", "");
            request
                .attachments
                .push(crate::chat_input::ChatAttachment::Text {
                    name: name.into(),
                    text: "raw bytes".into(),
                });
            let error =
                crate::chat::assistant_chat(&test_engine.service, &request, None).unwrap_err();
            assert!(
                error.user_message.contains(expected),
                "expected {expected:?}, got {error:?}"
            );
        }
    });
}

#[test]
fn assistant_chat_keeps_supported_text_attachment_on_text_only_boundary() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        for text in [
            "router config".to_owned(),
            "x".repeat(128 * 1024),
            "説明文に data:image/png と data:application/pdf を含みます。".to_owned(),
        ] {
            let mut request = assistant_request("添付を確認してください", "", "", "");
            request
                .attachments
                .push(crate::chat_input::ChatAttachment::Text {
                    name: "notes.md".into(),
                    text,
                });
            let error =
                crate::chat::assistant_chat(&test_engine.service, &request, None).unwrap_err();
            assert!(
                error.user_message.contains("モデルが未ロードです"),
                "{error}"
            );
        }
        let mut request = assistant_request("添付を確認してください", "", "", "");
        request
            .attachments
            .push(crate::chat_input::ChatAttachment::Text {
                name: "notes.md".into(),
                text: "x".repeat(128 * 1024 + 1),
            });
        assert!(
            crate::chat::assistant_chat(&test_engine.service, &request, None)
                .unwrap_err()
                .user_message
                .contains("128 KiB")
        );
    });
}

#[test]
fn rust_chat_callback_streams_answer_and_does_not_outlive_request() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let events = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let captured = events.clone();
        let listener: std::sync::Arc<dyn crate::chat::ChatListener> =
            std::sync::Arc::new(move |text: &str, done| {
                captured.lock().unwrap().push((text.to_owned(), done))
            });
        let request = assistant_request(
            "こんにちは",
            "",
            "/nonexistent-mikomai-docs",
            "/nonexistent-mikomai-index",
        );
        let answer =
            crate::chat::assistant_chat(&test_engine.service, &request, Some(listener)).unwrap();
        let streamed: String = events
            .lock()
            .unwrap()
            .iter()
            .filter(|(text, _)| !text.starts_with("__MIKOMAI_DEBUG__"))
            .map(|(text, _)| text.as_str())
            .collect();
        assert_eq!(streamed, answer);
        assert!(events.lock().unwrap().last().unwrap().1);
        let before = events.lock().unwrap().len();
        crate::debug_trace::emit("after_request", serde_json::json!({}));
        assert_eq!(events.lock().unwrap().len(), before);
        assert_eq!(
            crate::chat::assistant_chat(&test_engine.service, &request, None).unwrap(),
            answer
        );
    });
}

#[test]
fn worker_greeting_uses_the_same_legacy_reply_without_model_or_rag() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        for greeting in ["こんにちは", "こんにちは！", "やっほー", "やっほー！"]
        {
            let request = assistant_request(greeting, "", "nw-docs", "");
            let events = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            let captured = events.clone();
            let listener: std::sync::Arc<dyn crate::chat::ChatListener> =
                std::sync::Arc::new(move |text: &str, done| {
                    captured.lock().unwrap().push((text.to_owned(), done))
                });
            let answer =
                crate::chat::assistant_chat(&test_engine.service, &request, Some(listener))
                    .unwrap();
            let expected = mikomai_core::dispatch::legacy_shortcut(greeting)
                .unwrap()
                .reply
                .unwrap();
            assert_eq!(answer, expected);
            assert_eq!(
                *events.lock().unwrap(),
                vec![(expected, false), (String::new(), true)]
            );
        }
    });
}

#[test]
fn assistant_chat_proceeds_to_model_when_docs_missing() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let request = assistant_request(
            "F220のVLAN設定方法を教えて",
            "",
            "/nonexistent/documents/dir",
            "/nonexistent/knowledge/dir",
        );
        let error = crate::chat::assistant_chat(&test_engine.service, &request, None).unwrap_err();
        assert!(
            error.user_message.contains("モデルが未ロードです"),
            "{error}"
        );
    });
}

#[test]
fn knowledge_chat_reports_errors_and_uses_selected_documents() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {

    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock should be after the Unix epoch")
        .as_nanos();
    let root = std::env::temp_dir().join(format!("mikomai-ffi-test-{unique}"));
    let docs = root.join("docs");
    let index = root.join("index");
    fs::create_dir_all(docs.join("fitelnet")).expect("create temporary docs directory");
    fs::write(
        docs.join("fitelnet/acceptance.md"),
        "---\nbrand: furukawa_fitelnet\ntarget_model: F220\n---\n# F220 VLAN acceptance\n\nF220 VLAN configuration reference. Unique answer marker: NATIVE-FFI-ANSWER-7319.",
    )
    .expect("write temporary knowledge document");

    let query = "F220 VLAN";
    assert!(crate::chat::chat_with_paths(&test_engine.service, "", docs.clone(), index.clone())
        .unwrap_err().user_message.contains("chat message is required"));
    let answer = crate::chat::chat_with_paths(&test_engine.service, query, docs.clone(), index.clone()).unwrap();
    assert!(answer.contains("NATIVE-FFI-ANSWER-7319"));
    let missing = crate::chat::chat_with_paths(&test_engine.service, query, root.join("missing-docs"), index)
        .unwrap_err();
    assert!(missing.user_message.contains("documents directory is missing"));
    fs::remove_dir_all(root).expect("remove temporary FFI test data");

        })
}

#[test]
fn real_model_smoke_when_local_gguf_is_configured() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {

    let Ok(model_path) = std::env::var("MIKOMAI_TEST_GGUF") else {
        return;
    };
    let model_path = CString::new(model_path).unwrap();
    let docs = CString::new(std::env::var("MIKOMAI_TEST_DOCS_DIR").expect(
        "set MIKOMAI_TEST_DOCS_DIR to the source corpus when running a local model smoke test",
    ))
    .unwrap();
    let index = CString::new(std::env::var("MIKOMAI_TEST_INDEX_DIR").unwrap_or_else(|_| {
        std::env::temp_dir()
            .join("mikomai-ffi-real-model-smoke")
            .to_string_lossy()
            .into_owned()
    }))
    .unwrap();
    let prior_turn = "以前の確認では、F220のネットワーク設定を資料に沿って確認しました。ポート番号、VLAN ID、サブインターフェース番号は別の値として扱い、未指定値を実機の事実として補ってはいけません。必要な設定値が不足しているときは、具体的な値をユーザーへ確認します。\n";
    let history = CString::new(
        std::env::var("MIKOMAI_TEST_HISTORY").unwrap_or_else(|_| prior_turn.repeat(12)),
    )
    .unwrap();
    let question = CString::new("F220のVLAN設定方法を教えて").unwrap();
    crate::model::load(&test_engine.service, model_path.to_str().unwrap()).unwrap();
    let request = assistant_request(question.to_str().unwrap(), history.to_str().unwrap(), docs.to_str().unwrap(), index.to_str().unwrap());
    let text = crate::chat::assistant_chat(&test_engine.service, &request, None).unwrap();
    assert!(!text.trim().is_empty());
    println!("Real model F220 answer:\n{text}");

        })
}

#[test]
fn test_tcp_connection_reports_success_and_failure() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let report = test_tcp_connection_core("127.0.0.1", port, 200).unwrap();
    assert!(report.contains("接続成功"));
    drop(listener);
    assert!(test_tcp_connection_core("127.0.0.1", port, 200)
        .unwrap_err()
        .user_message
        .contains("接続失敗"));
    assert!(test_tcp_connection_core("", port, 200).is_err());
    assert!(test_tcp_connection_core("127.0.0.1", 0, 200).is_err());
}

#[test]
fn test_set_inference_params() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        test_engine
            .service
            .llama
            .set_params(0.7, 1.2, 4096, 1024)
            .unwrap();
    })
}

// Prepare the low-level transfer fixture through the canonical claim used by
// native execution, without maintaining a second public begin/finish API.
