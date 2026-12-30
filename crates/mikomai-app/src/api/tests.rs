use super::context::TaskContext;
use super::engine::Task;
use super::*;
use crate::error::AppError;
use serde_json::json;
use std::sync::{Arc, Mutex};
use tokio::sync::watch;
#[test]
fn engines_isolate_journals_listeners_and_legacy_model_state() {
    struct Listener(Mutex<Vec<TaskEvent>>);
    impl EventListener for Listener {
        fn on_event(&self, event: TaskEvent) {
            self.0.lock().unwrap().push(event);
        }
    }
    let root =
        std::env::temp_dir().join(format!("mikomai-engine-isolation-{}", uuid::Uuid::new_v4()));
    let first = Arc::new(Engine::new(Arc::new(crate::MikomaiService::at(
        root.join("first"),
    ))));
    let second = Arc::new(Engine::new(Arc::new(crate::MikomaiService::at(
        root.join("second"),
    ))));
    let listener = Arc::new(Listener(Mutex::new(vec![])));
    first.subscribe(listener.clone());
    first
        .trace_event(
            "one",
            TaskEventKind::CoreResponse,
            crate::event_payload::TaskEventPayload::Response {
                status: 0,
                text: "first".into(),
            },
        )
        .unwrap();
    second
        .trace_event(
            "two",
            TaskEventKind::CoreResponse,
            crate::event_payload::TaskEventPayload::Response {
                status: 0,
                text: "second".into(),
            },
        )
        .unwrap();
    let recovered = Engine::new(first.service.clone());
    let persisted = recovered.query("one").unwrap();
    assert_eq!(persisted.result, "first");
    assert_eq!(persisted.events[0].kind, TaskEventKind::CoreResponse);
    let mut document = first.service.load_document("tasks").unwrap().unwrap();
    document["scheduled"]["one"]["events"][0]["kind"] = json!("future_event");
    first.service.save_internal("tasks", &document).unwrap();
    assert_eq!(
        recovered.query("one").unwrap_err().code,
        crate::error::ErrorCode::Storage
    );
    document["scheduled"]["one"]["events"][0]["kind"] = json!("core_response");
    document["scheduled"]["one"]["events"][0]["version"] = json!(3);
    first.service.save_internal("tasks", &document).unwrap();
    assert_eq!(
        recovered.query("one").unwrap_err().code,
        crate::error::ErrorCode::Storage
    );
    document["scheduled"]["one"]["events"][0]["version"] = json!(1);
    first.service.save_internal("tasks", &document).unwrap();
    assert_eq!(
        recovered.query("one").unwrap_err().code,
        crate::error::ErrorCode::Storage
    );
    document["scheduled"]["one"]["events"][0]["version"] = json!(2);
    let original_body = document["scheduled"]["one"]["events"][0]["payload"].clone();
    document["scheduled"]["one"]["events"][0]["payload"] =
        serde_json::to_value(TaskEventPayload::Stream {
            text: "wrong body".into(),
            done: false,
        })
        .unwrap();
    first.service.save_internal("tasks", &document).unwrap();
    assert_eq!(
        recovered.query("one").unwrap_err().code,
        crate::error::ErrorCode::Storage
    );
    document["scheduled"]["one"]["events"][0]["payload"] = original_body;
    first.service.save_internal("tasks", &document).unwrap();
    assert_eq!(first.query("one").unwrap().result, "first");
    assert_eq!(
        second.query("one").unwrap_err().code,
        crate::error::ErrorCode::NotFound
    );
    assert_eq!(
        first.query("two").unwrap_err().code,
        crate::error::ErrorCode::NotFound
    );
    assert_eq!(listener.0.lock().unwrap().len(), 1);
    first.with_scope(|| {
        first.service.llama.set_params(0.3, 1.1, 1024, 32).unwrap();
        crate::llm_runtime::cancel_for(&first.service);
        assert!(first
            .service
            .llama
            .cancellation_flag()
            .load(std::sync::atomic::Ordering::Relaxed));
    });
    second.with_scope(|| {
        assert!(!second
            .service
            .llama
            .cancellation_flag()
            .load(std::sync::atomic::Ordering::Relaxed));
        assert_eq!(
            second
                .service
                .llama
                .capabilities()
                .token_limits
                .context_window,
            Some(8192)
        );
    });
}
#[tokio::test]
async fn legacy_context_retains_cancellation_channel_for_spawned_jobs() {
    let engine = Arc::new(Engine::default());
    let job = engine.with_scope(|| {
        let context = TaskContext::current().unwrap();
        tokio::spawn(context.scope(async {
            let mut cancel = crate::scheduling::current_cancellation().unwrap();
            assert!(
                tokio::time::timeout(std::time::Duration::from_millis(20), cancel.changed())
                    .await
                    .is_err()
            );
            assert!(!*cancel.borrow());
        }))
    });
    job.await.unwrap();
}
#[tokio::test]
async fn final_service_owner_can_drop_on_an_async_thread() {
    let owned = Arc::new(Engine::default());
    let weak = Arc::downgrade(&owned.service);
    owned.with_scope(|| {
        owned.service.runtime().unwrap();
    });
    drop(owned);
    assert!(weak.upgrade().is_none());
}
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn context_survives_async_blocking_round_trips_without_cross_task_leaks() {
    let mut jobs = vec![];
    for n in 0..20 {
        let engine = Arc::new(Engine::default());
        let (sender, mut cancel) = watch::channel(false);
        let permit = engine.scheduler.acquire(&mut cancel).await.unwrap();
        let slot = Arc::new(Mutex::new(Some(permit)));
        let context = TaskContext {
            id: format!("task-{n}"),
            cancel: cancel.clone(),
            engine: engine.clone(),
            slot: Some(slot.clone()),
            _cancel_owner: None,
        };
        jobs.push(tokio::spawn(context.clone().scope(async move {
            for _ in 0..10 {
                tokio::task::yield_now().await;
                assert_eq!(
                    current_task_id().as_deref(),
                    Some(format!("task-{n}").as_str())
                );
            }
            if n % 2 == 0 {
                sender.send(true).unwrap();
            }
            let id = context.id.clone();
            tokio::task::spawn_blocking(move || {
                assert!(TaskContext::current().is_none());
                context.scope_sync(|| {
                    engine
                        .service
                        .run(async {
                            tokio::task::yield_now().await;
                            assert_eq!(current_task_id().as_deref(), Some(id.as_str()));
                            assert_eq!(
                                *crate::scheduling::current_cancellation().unwrap().borrow(),
                                n % 2 == 0
                            );
                            assert!(Arc::ptr_eq(
                                &TaskContext::current().unwrap().engine,
                                &engine
                            ));
                            release_task_slot();
                            assert_eq!(engine.scheduler.0.available_permits(), 5);
                            if n % 2 != 0 {
                                reclaim_task_slot(current_task_slot(), &mut cancel)
                                    .await
                                    .unwrap();
                                assert_eq!(engine.scheduler.0.available_permits(), 4);
                                release_task_slot();
                            }
                        })
                        .unwrap();
                });
                assert!(TaskContext::current().is_none());
            })
            .await
            .unwrap();
        })));
    }
    for job in jobs {
        job.await.unwrap();
    }
    assert!(TaskContext::current().is_none());
}
#[test]
fn public_failures_expose_codes_without_classifying_messages() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        use crate::error::ErrorCode;
        let engine = Engine::default();
        let missing = engine.cancel("missing").unwrap_err();
        assert_eq!(missing.code, ErrorCode::NotFound);
        assert!(!missing.retryable);
        assert_eq!(
            engine.resume("missing").unwrap_err().code,
            ErrorCode::NotFound
        );
        let (cancel, _receiver) = watch::channel(false);
        let (resume, _) = watch::channel(0);
        engine.tasks.lock().unwrap().insert(
            "finished".into(),
            Task {
                snapshot: Snapshot {
                    task_id: "finished".into(),
                    state: TaskState::Unknown,
                    seq: 0,
                    result: "sent but unconfirmed".into(),
                    events: vec![],
                },
                cancel,
                resume,
            },
        );
        assert_eq!(
            engine.cancel("finished").unwrap_err().code,
            ErrorCode::InvalidState
        );
        assert_eq!(
            engine.resume("finished").unwrap_err().code,
            ErrorCode::InvalidState
        );
        let changed_message = AppError::not_found("タスクが見つかりません");
        assert_eq!(changed_message.code, missing.code);
        assert_eq!(
            serde_json::from_str::<AppError>(&serde_json::to_string(&changed_message).unwrap())
                .unwrap(),
            changed_message
        );
    })
}
#[test]
fn stored_event_rejects_unknown_kind_and_version() {
    let mut value = json!({"task_id":"test","seq":1,"version":2,"kind":"running","payload":{"type":"lifecycle","text":""}});
    assert!(serde_json::from_value::<TaskEvent>(value.clone()).is_ok());
    value["kind"] = json!("compeleted");
    assert!(serde_json::from_value::<TaskEvent>(value.clone()).is_err());
    value["kind"] = json!("running");
    value["version"] = json!(3);
    assert!(serde_json::from_value::<TaskEvent>(value).is_err());
}
#[test]
fn journal_states_round_trip_and_reject_unknown_values() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        for state in [
            TaskState::Queued,
            TaskState::Running,
            TaskState::WaitingDevice,
            TaskState::AwaitingUser,
            TaskState::AwaitingApproval,
            TaskState::Completed,
            TaskState::Failed,
            TaskState::Cancelled,
            TaskState::Unknown,
        ] {
            let wire = serde_json::to_string(&state).unwrap();
            assert_eq!(wire, format!("\"{}\"", state.as_str()));
            assert_eq!(serde_json::from_str::<TaskState>(&wire).unwrap(), state);
            assert_eq!(
                TaskState::from_event(TaskEventKind::from_wire(state.as_str()).unwrap()),
                Some(state)
            );
        }
        assert!(serde_json::from_str::<TaskState>("\"compeleted\"").is_err());
        assert_eq!(TaskState::from_event(TaskEventKind::Stream), None);
        assert!(!TaskState::AwaitingApproval.is_terminal());
        assert!(TaskState::Unknown.is_terminal());
    })
}
#[tokio::test(flavor = "multi_thread")]
async fn lock_timeout_releases_all_slots_and_requires_explicit_resume_or_cancel() {
    let test_engine = crate::api::test_engine();
    test_engine
        .with_async_scope(async {
            let service = test_engine.service.clone();
            let previous = service.load_document("settings").unwrap();
            service
                .save_document("settings", &json!({"deviceReadLockWaitSeconds":1}))
                .unwrap();
            let engine = Arc::new(Engine::new(service.clone()));
            let id = uuid::Uuid::new_v4().to_string();
            let (sender, mut cancel) = watch::channel(false);
            let (resume, _) = watch::channel(0);
            engine.tasks.lock().unwrap().insert(
                id.clone(),
                Task {
                    snapshot: Snapshot {
                        task_id: id.clone(),
                        state: TaskState::Queued,
                        seq: 0,
                        result: String::new(),
                        events: vec![],
                    },
                    cancel: sender,
                    resume,
                },
            );
            let locks = service.device_locks.get_or_init(Default::default);
            let root = crate::runtime_support::portable_app_data_dir()
                .unwrap()
                .join("locks");
            let key = format!("device:{id}");
            let held = locks
                .acquire(&key, true, false, false, root, &mut cancel)
                .await
                .unwrap();
            let task = {
                let engine = engine.clone();
                let id = id.clone();
                let key = key.clone();
                tokio::spawn(async move {
                    engine
                        .wait_device(&id, &key, false, false, &mut cancel)
                        .await
                })
            };
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while engine.query(&id).unwrap().state != TaskState::AwaitingUser {
                assert!(std::time::Instant::now() < deadline);
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            assert_eq!(engine.scheduler.0.available_permits(), 5);
            drop(held);
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            assert!(
                !task.is_finished(),
                "must not automatically resume after timeout"
            );
            engine.resume(&id).unwrap();
            assert!(task.await.unwrap().is_ok());
            let snapshot = engine.query(&id).unwrap();
            assert!(snapshot
                .events
                .iter()
                .any(|e| e.kind == TaskEventKind::AwaitingUser));
            assert!(snapshot.events.windows(2).all(|e| e[1].seq == e[0].seq + 1));
            service
                .save_document("settings", &previous.unwrap_or(json!({})))
                .unwrap();
        })
        .await
}
#[test]
fn choice_event_for_awaiting_user_populates_snapshot_result() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let engine = Arc::new(Engine::new(test_engine.service.clone()));
        let id = uuid::Uuid::new_v4().to_string();
        let (sender, _) = watch::channel(false);
        let (resume, _) = watch::channel(0);
        engine.tasks.lock().unwrap().insert(
            id.clone(),
            Task {
                snapshot: Snapshot {
                    task_id: id.clone(),
                    state: TaskState::Running,
                    seq: 0,
                    result: String::new(),
                    events: vec![],
                },
                cancel: sender,
                resume,
            },
        );
        engine
            .event_payload(
                &id,
                TaskEventKind::AwaitingUser,
                TaskEventPayload::Choice {
                    prompt: crate::event_payload::ChoicePrompt {
                        task_id: id.clone(),
                        text: "### ❓ 確認要求\n対象を指定してください。".into(),
                        options: vec!["NakaokuGW".into()],
                    },
                },
            )
            .unwrap();
        let snapshot = engine.query(&id).unwrap();
        assert_eq!(snapshot.state, TaskState::AwaitingUser);
        assert_eq!(snapshot.result, "### ❓ 確認要求\n対象を指定してください。");
    });
}
