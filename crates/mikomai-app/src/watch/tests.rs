use super::*;
use std::sync::Arc;
    use crate::api::{Command, Engine, TaskState};
    use crate::event_payload::TaskEventPayload;
    use crate::queries::{Query, QueryResponse};
    use domain::*;

    fn request() -> CreateWatchRequest {
        CreateWatchRequest {
            name: "定期タスク契約".into(),
            ir: ExecutionIr {
                version: 1,
                schedule: TaskSchedule::Interval { every_seconds: 60 },
                steps: vec![TaskStep {
                    id: "s1".into(),
                    tool: TaskTool::NetworkShow,
                    device: Some("router-a".into()),
                    command: Some("show interfaces".into()),
                    resource: None,
                    interface: None,
                    host: None,
                    destination: None,
                    scope: None,
                    count: None,
                    size: None,
                    df: None,
                    port: None,
                    params: None,
                }],
                success_rules: vec![SuccessRule::Contains {
                    step_id: Some("s1".into()),
                    pattern: "up".into(),
                    case_sensitive: false,
                }],
                semantic_criterion: None,
                notification: NotificationPolicy {
                    enabled: true,
                    on_failure: true,
                    on_condition_match: false,
                    message: "異常検知".into(),
                },
            },
        }
    }

    fn wait(engine: &Arc<Engine>, id: &str) -> crate::api::Snapshot {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let snapshot = engine.query(id).unwrap();
            if snapshot.state.is_terminal() {
                return snapshot;
            }
            assert!(std::time::Instant::now() < deadline, "task timed out");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    fn change(engine: &Arc<Engine>, mutation: WatchMutation) -> (String, WatchChangeRecord) {
        let id = engine.submit(Command::MutateWatch { mutation }).unwrap();
        let snapshot = wait(engine, &id);
        assert_eq!(snapshot.state, TaskState::Completed, "{}", snapshot.result);
        assert!(snapshot.result.is_empty());
        let record = snapshot
            .events
            .into_iter()
            .find_map(|e| match e.payload {
                TaskEventPayload::WatchChange { change } => Some(change),
                _ => None,
            })
            .unwrap();
        (id, record)
    }

    fn list(engine: &Arc<Engine>) -> Vec<WatchDefinition> {
        match engine.query_request(Query::LoadWatches).unwrap() {
            QueryResponse::Watches { definitions } => definitions,
            _ => panic!("wrong query response"),
        }
    }

    #[test]
    fn typed_task_mutations_validate_persist_and_reload() {
        let path =
            std::env::temp_dir().join(format!("mikomai-test-task-typed-{}", uuid::Uuid::new_v4()));
        let owner = Arc::new(crate::MikomaiService::at(&path));
        let engine = Arc::new(Engine::new(owner.clone()));
        let reader = Arc::new(Engine::new(Arc::new(crate::MikomaiService::at(&path))));
        assert!(list(&engine).is_empty());
        assert_eq!(
            wait(&engine, &engine.submit(Command::StartWatch).unwrap()).state,
            TaskState::Completed
        );
        let (_, created) = change(&engine, WatchMutation::Create { request: request() });
        let definition = created.definition.unwrap();
        assert_eq!(definition.ir, request().ir);
        assert_eq!(list(&reader), vec![definition.clone()]);
        let id = definition.id.to_string();

        let (_, paused) = change(
            &engine,
            WatchMutation::SetEnabled {
                id: id.clone(),
                enabled: false,
            },
        );
        assert_eq!(paused.definition.unwrap().status, WatchStatus::Paused);

        let (_, resumed) = change(
            &engine,
            WatchMutation::SetEnabled {
                id: id.clone(),
                enabled: true,
            },
        );
        assert_eq!(resumed.definition.unwrap().status, WatchStatus::Enabled);

        let (_, deleted) = change(&engine, WatchMutation::Delete { id });
        assert!(deleted.definition.is_none());
        assert!(list(&reader).is_empty());
        assert_eq!(
            wait(&engine, &engine.submit(Command::StopWatch).unwrap()).state,
            TaskState::Completed
        );
    }

    #[test]
    fn chat_proposal_matches_explicit_task_creation_and_ignores_vlan_questions() {
        let path =
            std::env::temp_dir().join(format!("mikomai-test-task-prop-{}", uuid::Uuid::new_v4()));
        let service = crate::MikomaiService::at(&path);
        let devices = vec![crate::chat_input::RegisteredDevice {
            id: "d1".into(),
            hostname: "router-a".into(),
            ip: "192.0.2.1".into(),
            device_type: "cisco_ios".into(),
        }];
        assert!(maybe_propose_from_chat(&service, "F220のVLAN設定方法を教えて", &devices).is_none());
        let prop = maybe_propose_from_chat(
            &service,
            "毎日 09:30 に router-a で show interfaces を定期実行するタスクを作成して通知して",
            &devices,
        )
        .expect("should propose create task");
        assert_eq!(prop.action, TaskProposalAction::Create);
        let ir = prop.ir.unwrap();
        assert_eq!(
            ir.schedule,
            TaskSchedule::Daily {
                hour: 9,
                minute: 30
            }
        );
        assert!(ir.notification.enabled);
        assert_eq!(ir.steps[0].tool, TaskTool::NetworkShow);
    }
