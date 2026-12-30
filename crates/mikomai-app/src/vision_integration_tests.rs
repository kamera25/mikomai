use crate::*;
#[test]
#[ignore = "requires MIKOMAI_TEST_VISION_MODEL and MIKOMAI_TEST_VISION_PROJECTOR"]
fn real_image_reaches_core_through_native_chat() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let model = std::env::var("MIKOMAI_TEST_VISION_MODEL").expect("vision model path");
        let projector = std::env::var("MIKOMAI_TEST_VISION_PROJECTOR").expect("projector path");
        load_local_model(&test_engine.service, &model).unwrap();
        test_engine
            .service
            .llama
            .configure_vision(true, Some(std::path::Path::new(&projector)))
            .unwrap();
        test_engine
            .service
            .llama
            .set_params(0.0, 1.1, 8192, 128)
            .unwrap();
        for (image, expected) in [
            (
                include_bytes!("../tests/fixtures/red-square.png").as_slice(),
                "赤",
            ),
            (
                include_bytes!("../tests/fixtures/blue-square.png").as_slice(),
                "青",
            ),
        ] {
            let mut request = crate::tests::assistant_request(
                "この画像に描かれた四角の色を日本語で答えてください。",
                "",
                "",
                "",
            );
            request
                .attachments
                .push(crate::chat_input::ChatAttachment::Image {
                    name: "sample.png".into(),
                    mime_type: "image/png".into(),
                    data: image.to_vec(),
                });
            let answer = crate::chat::assistant_chat(&test_engine.service, &request, None).unwrap();
            assert!(
                answer.contains(expected),
                "expected {expected}, got {answer}"
            );
            println!("Vision answer (expected {expected}): {answer}");
        }
    })
}
#[test]
#[ignore = "requires MIKOMAI_TEST_VISION_MODEL and MIKOMAI_TEST_VISION_PROJECTOR"]
fn real_large_image_with_tftp_prompt_does_not_abort_native_decode() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        load_local_model(
            &test_engine.service,
            &std::env::var("MIKOMAI_TEST_VISION_MODEL").expect("vision model path"),
        )
        .unwrap();
        let projector = std::env::var("MIKOMAI_TEST_VISION_PROJECTOR").expect("projector path");
        test_engine
            .service
            .llama
            .configure_vision(true, Some(std::path::Path::new(&projector)))
            .unwrap();
        test_engine
            .service
            .llama
            .set_params(0.0, 1.1, 8192, 128)
            .unwrap();
        // This image produces batches larger than the text-only n_ubatch=256.
        // An assertion in native non-causal attention used to abort the process.
        let mut request =
            crate::tests::assistant_request("添付を192.168.50.200へTFTPへアップロード", "", "", "");
        request
            .attachments
            .push(crate::chat_input::ChatAttachment::Image {
                name: "red-rectangle-large.png".into(),
                mime_type: "image/png".into(),
                data: include_bytes!("../tests/fixtures/red-rectangle-large.png").to_vec(),
            });
        let answer = crate::chat::assistant_chat(&test_engine.service, &request, None).unwrap();
        assert!(!answer.trim().is_empty());
        println!("Large-image TFTP prompt answer: {answer}");
    })
}

#[test]
#[ignore = "requires MIKOMAI_TEST_VISION_MODEL and MIKOMAI_TEST_VISION_PROJECTOR"]
fn real_image_reaches_core_through_typed_chat_request() {
    let engine = crate::api::test_engine();
    let configuration_id = engine
        .submit(crate::api::Command::ConfigureModel {
            configuration: crate::model::ModelConfiguration {
                backend: crate::settings::RuntimeLlmBackend::Llamacpp,
                model_path: Some(std::env::var("MIKOMAI_TEST_VISION_MODEL").unwrap()),
                temperature: 0.0,
                repetition_penalty: 1.1,
                context_tokens: 8192,
                max_output_tokens: 128,
                vision_enabled: true,
                projector_path: Some(std::env::var("MIKOMAI_TEST_VISION_PROJECTOR").unwrap()),
                mtp_enabled: false,
                mtp_model_path: None,
            },
        })
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    loop {
        let snapshot = engine.query(&configuration_id).unwrap();
        if snapshot.state.is_terminal() {
            assert_eq!(
                snapshot.state,
                crate::api::TaskState::Completed,
                "{}",
                snapshot.result
            );
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "typed model configuration timed out"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let id = engine
        .submit(crate::api::Command::Chat {
            request: crate::chat_input::ChatRequest {
                version: 1,
                message: "この画像に描かれた四角の色を日本語で答えてください。".into(),
                history: vec![],
                documents_dir: String::new(),
                knowledge_dir: String::new(),
                attachments: vec![crate::chat_input::ChatAttachment::Image {
                    name: "red.png".into(),
                    mime_type: "image/png".into(),
                    data: include_bytes!("../tests/fixtures/red-square.png").to_vec(),
                }],
                devices: vec![],
                agent: false,
            },
        })
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
    loop {
        let snapshot = engine.query(&id).unwrap();
        if snapshot.state.is_terminal() {
            assert_eq!(
                snapshot.state,
                crate::api::TaskState::Completed,
                "{}",
                snapshot.result
            );
            assert!(snapshot.result.contains("赤"), "{}", snapshot.result);
            assert!(snapshot
                .events
                .iter()
                .any(|e| e.kind == crate::api::TaskEventKind::Stream));
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "typed vision chat timed out"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}
