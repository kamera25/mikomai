use super::*;
use crate::error::{AppError, AppResult};
use std::ffi::CString;
use std::fs;
use std::sync::Arc;

#[test]
fn approved_write_claim_survives_runtime_reinitialization() {
    let root = std::env::temp_dir().join(format!("mikomai-claims-{}", uuid::Uuid::new_v4()));
    let claim = uuid::Uuid::new_v4().to_string();
    let first = crate::MikomaiService::at(&root);
    first
        .save_internal("claims", &serde_json::json!([claim]))
        .unwrap();
    drop(first);
    let next = std::sync::Arc::new(crate::api::Engine::new(std::sync::Arc::new(
        crate::MikomaiService::at(&root),
    )));
    next.with_scope(|| {
        assert!(
            crate::operations::generic_execution_claims_for(&next.service)
                .unwrap()
                .lock()
                .unwrap()
                .contains(&claim)
        );
    });
}

fn claim_operation_fixture(service: &crate::MikomaiService, id: &str, hash: &str) -> AppResult<()> {
    let graph = service.graph()?;
    let claimed = service.run(graph.claim_operation(id, hash))??;
    let plan = serde_json::from_value(claimed).map_err(|e| AppError::internal(e.to_string()))?;
    crate::operations::operation_plans_for(service)?
        .lock()
        .map_err(|_| AppError::internal("fixture operation state unavailable"))?
        .insert(id.to_owned(), plan);
    Ok(())
}

#[test]
fn operation_plan_binds_hash_approval_and_single_execution_claim() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let snapshot = serde_json::json!({"id":"device-1","host":"192.0.2.10"});
        let plan = crate::operations::create_config_plan(&test_engine.service, "edge-01", snapshot.clone(), vec!["hostname edge-01".into()], "Approved maintenance window").unwrap();
        let id = plan.id.to_string();
        let hash = &plan.plan_hash;
        assert!(claim_operation_fixture(&test_engine.service, &id, hash).is_err());
        assert!(crate::operations::approve_plan_for(&test_engine.service, &id, "wrong-hash").is_err());
        let fetched = test_engine.query_request(crate::queries::Query::OperationPlan { plan_id: id.clone() }).unwrap();
        assert!(matches!(fetched, crate::queries::QueryResponse::OperationPlan { record } if record.status == mikomai_core::OperationStatus::Pending));
        crate::operations::approve_plan_for(&test_engine.service, &id, hash).unwrap();
        claim_operation_fixture(&test_engine.service, &id, hash).unwrap();
        assert!(claim_operation_fixture(&test_engine.service, &id, hash).is_err());
        let generic_plan = crate::operations::create_generic_plan(&test_engine.service, "edge-01", "network_config", snapshot, serde_json::json!({"commands":["hostname edge-01"]}), "Approved maintenance window").unwrap();
        assert_eq!(generic_plan.tool_id, "network_config");
        assert!(crate::operations::validate_native_config_command("hostname edge-01").is_ok());
        assert!(crate::operations::validate_native_config_command("hostname edge-01; reload").is_err());
    })
}

#[test]
fn async_approved_operation_transfers_on_worker_without_blocking_and_rejects_replays() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        async_upload_worker(&test_engine.service, false);
    })
}

#[test]
fn async_approved_ftp_operation_transfers_on_worker_without_blocking_and_rejects_replays() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        async_upload_worker(&test_engine.service, true);
    })
}

fn async_upload_worker(service: &std::sync::Arc<crate::MikomaiService>, ftp: bool) {
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc, Arc,
    };
    use std::time::{Duration, Instant};
    let root =
        std::env::temp_dir().join(format!("mikomai-transfer-worker-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();

    struct Completion {
        tx: mpsc::Sender<(i32, String, String)>,
        calls: AtomicUsize,
    }
    let submit = |id: &CString, hash: &CString| {
        let (tx, rx) = mpsc::channel();
        let state = Arc::new(Completion {
            tx,
            calls: AtomicUsize::new(0),
        });
        let context = crate::api::TaskContext::current().unwrap();
        let runtime = service.runtime().unwrap();
        let job = runtime.spawn(context.clone().scope(
            crate::operations::execute_approved_operation(
                service.clone(),
                id.to_str().unwrap().to_owned(),
                hash.to_str().unwrap().to_owned(),
                r#"{"password":"worker-secret"}"#.to_owned(),
            ),
        ));
        let completion = state.clone();
        runtime.spawn(context.scope(async move {
            let output = job.await.expect("approved operation task panicked");
            let (status, text) = match output {
                Ok(text) => (0, text),
                Err(error) => (1, error.user_message),
            };
            completion.calls.fetch_add(1, Ordering::SeqCst);
            completion
                .tx
                .send((
                    status,
                    text,
                    std::thread::current().name().unwrap_or("").to_owned(),
                ))
                .unwrap();
        }));
        (state, rx)
    };
    const UPLOAD: &[u8] = b"\x89PNG\r\n\x1a\n\x00\xffbinary-image";
    let source = root.join("image.upload");
    fs::write(&source, UPLOAD).unwrap();
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let (port, server) = if ftp {
        use std::io::{BufRead, BufReader, Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut control = BufReader::new(stream);
            control.get_mut().write_all(b"220 local FTP\r\n").unwrap();
            let mut passive = None;
            loop {
                let mut line = String::new();
                assert!(control.read_line(&mut line).unwrap() > 0);
                let reply = match line.trim_end() {
                    "USER worker-user" => "331 password required\r\n".to_string(),
                    "PASS worker-secret" => "230 logged in\r\n".to_string(),
                    "TYPE I" => "200 binary\r\n".to_string(),
                    "EPSV" => {
                        let data = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
                        let port = data.local_addr().unwrap().port();
                        passive = Some(data);
                        format!("229 Extended Passive Mode (|||{port}|)\r\n")
                    }
                    "STOR config.txt" => {
                        started_tx.send(()).unwrap();
                        release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
                        control
                            .get_mut()
                            .write_all(b"150 opening data\r\n")
                            .unwrap();
                        let (mut data, _) = passive.take().unwrap().accept().unwrap();
                        data.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                        let mut uploaded = Vec::new();
                        data.read_to_end(&mut uploaded).unwrap();
                        assert_eq!(uploaded, UPLOAD);
                        control
                            .get_mut()
                            .write_all(b"226 transfer complete\r\n")
                            .unwrap();
                        break;
                    }
                    _ => panic!("unexpected FTP command"),
                };
                control.get_mut().write_all(reply.as_bytes()).unwrap();
            }
        });
        (port, server)
    } else {
        let socket = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(60)))
            .unwrap();
        let port = socket.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let mut bytes = [0u8; 1024];
            let (n, peer) = socket.recv_from(&mut bytes).unwrap();
            assert_eq!(&bytes[..n], b"\x00\x02config.txt\x00octet\x00");
            started_tx.send(()).unwrap();
            release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            socket.send_to(&[0, 4, 0, 0], peer).unwrap();
            let (n, peer) = socket.recv_from(&mut bytes).unwrap();
            assert_eq!(&bytes[..4], &[0, 3, 0, 1]);
            assert_eq!(&bytes[4..n], UPLOAD);
            socket.send_to(&[0, 4, 0, 1], peer).unwrap();
        });
        (port, server)
    };
    let target = CString::new("loopback-transfer").unwrap();
    let tool = CString::new(if ftp {
        "network_ftp_upload"
    } else {
        "network_tftp_upload"
    })
    .unwrap();
    let snapshot =
        CString::new(r#"{"id":"loopback","host":"127.0.0.1","username":"worker-user"}"#).unwrap();
    let expected_hash: String = <sha2::Sha256 as sha2::Digest>::digest(UPLOAD)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let args = CString::new(serde_json::json!({"port":port, "remote_path":"config.txt", "local_path":source, "attachment_sha256": expected_hash}).to_string()).unwrap();
    let reason = CString::new("worker acceptance check").unwrap();
    let created = crate::operations::create_generic_plan(
        service,
        target.to_str().unwrap(),
        tool.to_str().unwrap(),
        serde_json::from_str(snapshot.to_str().unwrap()).unwrap(),
        serde_json::from_str(args.to_str().unwrap()).unwrap(),
        reason.to_str().unwrap(),
    )
    .unwrap();
    let plan = serde_json::to_value(created).unwrap();
    let id = CString::new(plan["id"].as_str().unwrap()).unwrap();
    let hash = CString::new(plan["planHash"].as_str().unwrap()).unwrap();
    let (unapproved, rx) = submit(&id, &hash);
    let (status, text, _) = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(status, 1);
    assert!(text.contains("not been claimed"));
    assert_eq!(unapproved.calls.load(Ordering::SeqCst), 1);
    crate::operations::approve_plan_for(service, id.to_str().unwrap(), hash.to_str().unwrap())
        .unwrap();
    claim_operation_fixture(service, id.to_str().unwrap(), hash.to_str().unwrap()).unwrap();
    let (wrong_hash, rx) = submit(&id, &CString::new("wrong").unwrap());
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap().0, 1);
    assert_eq!(wrong_hash.calls.load(Ordering::SeqCst), 1);

    let start = Instant::now();
    let (success, success_rx) = submit(&id, &hash);
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "submission waited for transfer"
    );
    started_rx
        .recv_timeout(Duration::from_secs(10))
        .unwrap_or_else(|error| {
            panic!(
                "transfer did not start: {error}; completion: {:?}",
                success_rx.try_recv()
            )
        });
    assert!(matches!(
        success_rx.try_recv(),
        Err(mpsc::TryRecvError::Empty)
    ));
    // A pending transfer must yield the worker to another async job.
    let (replay, rx) = submit(&id, &hash);
    let (status, text, _) = rx.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(status, 1);
    assert!(text.contains("already been executed"));
    assert_eq!(replay.calls.load(Ordering::SeqCst), 1);
    release_tx.send(()).unwrap();
    let (status, text, thread) = success_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(status, 0, "{text}");
    assert_eq!(thread, "mikomai-app-worker");
    assert!(!text.contains("worker-secret"));
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&text).unwrap()["bytes_transferred"],
        UPLOAD.len()
    );
    assert_eq!(success.calls.load(Ordering::SeqCst), 1);
    server.join().unwrap();
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn opaque_tftp_attachment_bypasses_vision_and_preserves_original_bytes() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        opaque_attachment_upload(&test_engine.service, "TFTP", "network_tftp_upload", 69);
    })
}

#[test]
fn opaque_ftp_attachment_bypasses_vision_and_preserves_original_bytes() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        opaque_attachment_upload(&test_engine.service, "FTP", "network_ftp_upload", 21);
    })
}

fn opaque_attachment_upload(
    service: &Arc<crate::MikomaiService>,
    protocol: &str,
    expected_tool: &'static str,
    port: u16,
) {
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Mutex,
    };
    struct State {
        service: Arc<crate::MikomaiService>,
        expected_tool: &'static str,
        args: Mutex<Option<serde_json::Value>>,
        records: Mutex<Vec<String>>,
        tools: AtomicUsize,
        plans: AtomicUsize,
    }
    let state = std::sync::Arc::new(State {
        service: service.clone(),
        expected_tool,
        args: Mutex::new(None),
        records: Mutex::new(vec![]),
        tools: AtomicUsize::new(0),
        plans: AtomicUsize::new(0),
    });
    let stream_state = state.clone();
    let listener: Arc<dyn crate::chat::ChatListener> = Arc::new(move |chunk: &str, _done: bool| {
        stream_state.records.lock().unwrap().push(chunk.to_owned());
    });
    let tool_state = state.clone();
    let transport: Arc<dyn CredentialedReadOnlyTransport> =
        Arc::new(FnTransport::new(move |_, _, _| {
            tool_state.tools.fetch_add(1, Ordering::SeqCst);
            Err(AppError::internal("unexpected tool execution"))
        }));
    impl mikomai_core::port::OperationProposalPort for State {
        fn propose<'a>(
            &'a self,
            target: &'a str,
            tool: &'a str,
            args: &'a serde_json::Value,
            reason: &'a str,
        ) -> mikomai_core::port::PortFuture<'a, mikomai_core::OperationPlan> {
            Box::pin(async move {
                self.plans.fetch_add(1, Ordering::SeqCst);
                assert_eq!(target, "192.168.50.200");
                assert_eq!(tool, self.expected_tool);
                *self.args.lock().unwrap() = Some(args.clone());
                crate::operations::create_generic_plan(
                    &self.service,
                    target,
                    tool,
                    serde_json::json!({"id":"test-server","host":"192.168.50.200"}),
                    args.clone(),
                    reason,
                )
                .map_err(crate::error::AppError::into_core)
            })
        }
    }
    let png = std::env::var_os("MIKOMAI_TEST_TRANSFER_IMAGE")
        .map(|p| fs::read(p).unwrap())
        .unwrap_or_else(|| include_bytes!("../../tests/fixtures/red-rectangle-large.png").to_vec());
    let name = "スクリーンショット 2026-10-03 23.29.37.png";
    let question = format!("添付を192.168.50.200へ{protocol}へアップロード");
    let mut request = agent_request(&question, vec![]);
    request
        .attachments
        .push(crate::chat_input::ChatAttachment::Image {
            name: name.into(),
            mime_type: "image/png".into(),
            data: png.clone(),
        });
    let answer = crate::agent_chat::run_agent_chat(
        service.clone(),
        &request,
        Some(listener.clone()),
        transport.clone(),
        Some(state.clone()),
    )
    .unwrap();
    assert!(answer.starts_with("### ✅ 承認待ち"));
    assert!(answer.contains(name));
    assert_eq!(state.tools.load(Ordering::SeqCst), 0);
    assert_eq!(state.plans.load(Ordering::SeqCst), 1);
    let records = state.records.lock().unwrap();
    assert!(records
        .iter()
        .any(|record| record.contains("attachment_route")));
    assert!(!records.iter().any(|record| record.contains("llm_request")
        || record.contains("reference_context")
        || record.contains("画像解析:")));
    drop(records);
    let args = state.args.lock().unwrap();
    let args = args.as_ref().unwrap();
    assert_eq!(args["remote_path"], name);
    assert_eq!(args["port"], port);
    assert!(answer.contains(&format!("192.168.50.200:{port}")));
    let path = args["local_path"].as_str().unwrap();
    let digest = args["attachment_sha256"].as_str().unwrap();
    assert_eq!(attachment_upload::read_verified(path, digest).unwrap(), png);
    fs::write(path, b"modified after planning").unwrap();
    assert!(attachment_upload::read_verified(path, digest).is_err());
    // Missing attachment asks for a file without touching Vision or the model.
    let missing_request = agent_request(&question, vec![]);
    let response = crate::agent_chat::run_agent_chat(
        service.clone(),
        &missing_request,
        Some(listener),
        transport,
        Some(state.clone()),
    )
    .unwrap();
    assert!(response.starts_with("### ❓ 確認要求"));
    assert_eq!(state.plans.load(Ordering::SeqCst), 1);
}
