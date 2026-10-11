use crate::bridge::consume_result;
use crate::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::ffi::CString;
#[test]
#[ignore = "requires MIKOMAI_TEST_VISION_MODEL and MIKOMAI_TEST_VISION_PROJECTOR"]
fn real_image_reaches_core_through_native_chat_abi() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {

    let model = std::env::var("MIKOMAI_TEST_VISION_MODEL").expect("vision model path");
    let projector =
        CString::new(std::env::var("MIKOMAI_TEST_VISION_PROJECTOR").expect("projector path"))
            .unwrap();
    load_local_model(&model).unwrap();
    let config = unsafe { mikomai_configure_vision(1, projector.as_ptr()) };
    assert_eq!(config.status, 0);
    unsafe { mikomai_result_free(config) };
    let config = unsafe { mikomai_set_inference_params(0.0, 1.1, 8192, 128) };
    assert_eq!(config.status, 0);
    unsafe { mikomai_result_free(config) };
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
        let attachments = CString::new(format!("{}{}", mikomai_adapters::attachments::WIRE_PREFIX,
            serde_json::json!({"text":"", "images":[{"name":"sample.png","mimeType":"image/png","base64":STANDARD.encode(image)}]}))).unwrap();
        let question =
            CString::new("この画像に描かれた四角の色を日本語で答えてください。").unwrap();
        let empty = CString::new("").unwrap();
        let result = unsafe {
            mikomai_assistant_chat_with_attachments(
                question.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                attachments.as_ptr(),
            )
        };
        let answer = consume_result(result).unwrap();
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

    load_local_model(&std::env::var("MIKOMAI_TEST_VISION_MODEL").expect("vision model path"))
        .unwrap();
    let projector =
        CString::new(std::env::var("MIKOMAI_TEST_VISION_PROJECTOR").expect("projector path"))
            .unwrap();
    let result = unsafe { mikomai_configure_vision(1, projector.as_ptr()) };
    assert_eq!(result.status, 0);
    unsafe { mikomai_result_free(result) };
    let result = unsafe { mikomai_set_inference_params(0.0, 1.1, 8192, 128) };
    assert_eq!(result.status, 0);
    unsafe { mikomai_result_free(result) };
    // This image produces batches larger than the text-only n_ubatch=256.
    // An assertion in native non-causal attention used to abort the process.
    let attachments = CString::new(format!("{}{}", mikomai_adapters::attachments::WIRE_PREFIX,
            serde_json::json!({"text":"", "images":[{"name":"red-rectangle-large.png","mimeType":"image/png",
                "base64":STANDARD.encode(include_bytes!("../tests/fixtures/red-rectangle-large.png"))}]}))).unwrap();
    let question = CString::new("添付を192.168.50.200へTFTPへアップロード").unwrap();
    let empty = CString::new("").unwrap();
    let result = unsafe {
        mikomai_assistant_chat_with_attachments(
            question.as_ptr(),
            empty.as_ptr(),
            empty.as_ptr(),
            empty.as_ptr(),
            attachments.as_ptr(),
        )
    };
    let answer = consume_result(result).unwrap();
    assert!(!answer.trim().is_empty());
    println!("Large-image TFTP prompt answer: {answer}");

        })
}
