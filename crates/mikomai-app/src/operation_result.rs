//! Typed device-change results shared by task events and native clients.
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationOutcome {
    Completed,
    Failed,
    Cancelled,
    Unknown,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationVerification {
    NotRequired,
    ConfigurationReadBack,
    Incomplete,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OperationExecutionRecord {
    pub plan_id: String,
    pub outcome: OperationOutcome,
    pub output: String,
    pub message: String,
    pub before_config: Option<String>,
    pub after_config: Option<String>,
    pub diff: Vec<String>,
    pub verification: OperationVerification,
}
impl OperationExecutionRecord {
    pub(crate) fn terminal_kind(&self) -> crate::event_kind::TaskEventKind {
        use crate::event_kind::TaskEventKind as K;
        match self.outcome {
            OperationOutcome::Completed => K::Completed,
            OperationOutcome::Failed => K::Failed,
            OperationOutcome::Cancelled => K::Cancelled,
            OperationOutcome::Unknown => K::Unknown,
        }
    }
    pub(crate) fn display_text(&self) -> String {
        match (self.message.is_empty(), self.output.is_empty()) {
            (true, _) => self.output.clone(),
            (false, true) => self.message.clone(),
            (false, false) => format!("{}\n{}", self.message, self.output),
        }
    }
}

#[cfg(all(test, unix))]
mod execution_contract_tests {
    use super::*;
    use crate::{
        api::{Command, Engine, TaskState},
        queries::{Query, QueryResponse},
    };
    use std::{os::unix::fs::PermissionsExt, sync::Arc};
    fn wait(engine: &Engine, task: &str) -> crate::api::Snapshot {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        loop {
            let snapshot = engine.query(task).unwrap();
            if snapshot.state.is_terminal() {
                return snapshot;
            }
            assert!(std::time::Instant::now() < deadline, "execution timeout");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    #[test]
    fn approved_execution_journals_typed_readback_and_uncertain_results_without_replay() {
        for mode in [
            "verified",
            "send_failed",
            "readback_failed",
            "cli_error_after_send",
            "config_rejected",
            "cancelled",
            "storage_failed",
        ] {
            let root =
                std::env::temp_dir().join(format!("mikomai-test-result-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&root).unwrap();
            let worker = root.join("worker.py");
            let script = r#"#!/usr/bin/env python3
import sys,json,pathlib
root=pathlib.Path(__ROOT__)
mode=__MODE__
for line in sys.stdin:
    request=json.loads(line)
    op=request['op']
    with (root/'calls').open('a') as log: log.write(op+'\n')
    result={'version':1,'id':request['id'],'status':'completed','payload':{}}
    if op=='config' and mode in ('config_rejected','cancelled'):
        result.update(status='cancelled' if mode=='cancelled' else 'failed',payload={'error':'変更前に処理を中止しました'})
    elif op=='config':
        print(json.dumps({'version':1,'id':request['id'],'phase':'sending'}),flush=True)
        (root/'changed').write_text('yes')
        if mode=='storage_failed':
            import time
            while not (root/'continue').exists(): time.sleep(0.005)
        result['payload']={'outputs':['% Unknown command\n' if mode=='cli_error_after_send' else '設定を投入しました']}
        if mode=='send_failed': result.update(status='failed',payload={'error':'送信後の接続が失われました'})
    elif op=='show':
        changed=(root/'changed').exists()
        result['payload']={'outputs':['hostname fixture\n' if changed else 'hostname old\n']}
        if changed and mode=='readback_failed': result.update(status='failed',payload={'error':'読戻し失敗'})
    print(json.dumps(result,ensure_ascii=False),flush=True)
"#.replace("__ROOT__", &serde_json::to_string(&root.to_string_lossy()).unwrap()).replace("__MODE__", &serde_json::to_string(mode).unwrap());
            std::fs::write(&worker, script).unwrap();
            std::fs::set_permissions(&worker, std::fs::Permissions::from_mode(0o700)).unwrap();
            struct TestWorker(std::sync::Arc<mikomai_adapters::device_worker::DeviceWorker>);
            impl crate::worker_port::DeviceWorkerPort for TestWorker {
                fn execute<'a>(
                    &'a self,
                    request: serde_json::Value,
                    secrets: &'a [String],
                    cancel: tokio::sync::watch::Receiver<bool>,
                ) -> crate::worker_port::WorkerFuture<
                    'a,
                    crate::error::AppResult<crate::worker_port::WorkerResult>,
                > {
                    Box::pin(async move {
                        let res = self.0.execute(request, secrets, cancel).await?;
                        Ok(crate::worker_port::WorkerResult {
                            status: res.status,
                            payload: res.payload,
                        })
                    })
                }
            }
            struct TestPool(mikomai_adapters::device_worker::WorkerPool);
            impl crate::worker_port::DeviceWorkerPoolPort for TestPool {
                fn next(&self) -> std::sync::Arc<dyn crate::worker_port::DeviceWorkerPort> {
                    std::sync::Arc::new(TestWorker(self.0.next()))
                }
            }
            let service = Arc::new(crate::MikomaiService::at(root.join("db")));
            assert!(service
                .device_workers
                .set(Ok(Arc::new(TestPool(
                    mikomai_adapters::device_worker::WorkerPool::new(&worker)
                ))))
                .is_ok());
            let engine = Arc::new(Engine::new(service));
            let connection = uuid::Uuid::new_v4().to_string();
            engine.service.save_document("connections", &serde_json::json!([{"id":connection,"name":"fixture","host":"192.0.2.10","username":"admin","deviceType":"furukawa_fitelnet","connectionType":"SSH","port":"22"}])).unwrap();
            let create = engine
                .submit(Command::CreateOperationPlan {
                    connection_id: connection,
                    proposal: "hostname fixture".into(),
                    rationale: "execution contract".into(),
                })
                .unwrap();
            let created = wait(&engine, &create);
            let (id, hash) = created
                .events
                .iter()
                .find_map(|event| match &event.payload {
                    crate::event_payload::TaskEventPayload::Approval { request } => {
                        Some((request.id.clone(), request.plan_hash.clone()))
                    }
                    _ => None,
                })
                .unwrap();
            let approval = engine
                .submit(Command::ApproveOperation {
                    plan_id: id.clone(),
                    plan_hash: hash.clone(),
                })
                .unwrap();
            assert_eq!(wait(&engine, &approval).state, TaskState::Completed);
            let execute = engine
                .submit(Command::ExecuteApproved {
                    plan_id: id.clone(),
                    plan_hash: hash.clone(),
                })
                .unwrap();
            if mode == "storage_failed" {
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
                while !root.join("changed").exists() {
                    assert!(std::time::Instant::now() < deadline);
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                let raw_graph = engine
                    .service
                    .run(mikomai_adapters::graph::PortableGraph::initialize_at(
                        &root.join("db"),
                    ))
                    .unwrap()
                    .unwrap();
                raw_graph
                    .store()
                    .with_conn(|conn| {
                        conn.execute(
                            "UPDATE operations SET plan_json = '[]' WHERE id = ?1",
                            [&id],
                        )
                        .map(|_| ())
                        .map_err(Into::into)
                    })
                    .unwrap();
                std::fs::write(root.join("continue"), "yes").unwrap();
            }
            let snapshot = wait(&engine, &execute);
            let result = snapshot
                .events
                .iter()
                .find_map(|event| match &event.payload {
                    crate::event_payload::TaskEventPayload::OperationExecution { result } => {
                        Some(result)
                    }
                    _ => None,
                })
                .expect("typed execution event");
            assert_eq!(result.plan_id, id);
            assert_eq!(result.before_config.as_deref(), Some("hostname old"));
            let expected_status = if mode == "verified" {
                assert_eq!(snapshot.state, TaskState::Completed);
                assert_eq!(result.outcome, OperationOutcome::Completed);
                assert_eq!(
                    result.verification,
                    OperationVerification::ConfigurationReadBack
                );
                assert_eq!(result.after_config.as_deref(), Some("hostname fixture"));
                assert_eq!(result.diff, vec!["- hostname old", "+ hostname fixture"]);
                assert_eq!(snapshot.result, "設定を投入しました");
                mikomai_core::OperationStatus::Executed
            } else if mode == "storage_failed" {
                assert_eq!(snapshot.state, TaskState::Unknown);
                assert_eq!(result.outcome, OperationOutcome::Unknown);
                assert_eq!(
                    result.verification,
                    OperationVerification::ConfigurationReadBack
                );
                assert_eq!(result.after_config.as_deref(), Some("hostname fixture"));
                assert!(result.message.contains("could not be saved"));
                mikomai_core::OperationStatus::Unknown
            } else if mode == "config_rejected" || mode == "cancelled" {
                assert_eq!(
                    snapshot.state,
                    if mode == "cancelled" {
                        TaskState::Cancelled
                    } else {
                        TaskState::Failed
                    }
                );
                assert_eq!(
                    result.outcome,
                    if mode == "cancelled" {
                        OperationOutcome::Cancelled
                    } else {
                        OperationOutcome::Failed
                    }
                );
                assert_eq!(snapshot.result, "変更前に処理を中止しました");
                assert!(!root.join("changed").exists());
                assert!(result.after_config.is_none() && result.diff.is_empty());
                mikomai_core::OperationStatus::Failed
            } else {
                assert_eq!(snapshot.state, TaskState::Unknown);
                assert_eq!(result.outcome, OperationOutcome::Unknown);
                assert_eq!(result.verification, OperationVerification::Incomplete);
                assert!(result.after_config.is_none() && result.diff.is_empty());
                assert!(!result.message.is_empty());
                mikomai_core::OperationStatus::Unknown
            };
            if mode == "storage_failed" {
                assert_eq!(
                    engine
                        .query_request(Query::OperationPlan {
                            plan_id: id.clone()
                        })
                        .err()
                        .unwrap()
                        .code,
                    crate::error::ErrorCode::Storage
                );
            } else {
                assert!(
                    matches!(engine.query_request(Query::OperationPlan {plan_id:id.clone()}).unwrap(),QueryResponse::OperationPlan {record} if record.status==expected_status)
                );
            }
            let retry = engine
                .submit(Command::ExecuteApproved {
                    plan_id: id,
                    plan_hash: hash,
                })
                .unwrap();
            assert_eq!(wait(&engine, &retry).state, TaskState::Failed);
            assert_eq!(
                std::fs::read_to_string(root.join("calls"))
                    .unwrap()
                    .lines()
                    .filter(|line| *line == "config")
                    .count(),
                1
            );
            let reader = Arc::new(Engine::new(Arc::new(crate::MikomaiService::at(
                root.join("db"),
            ))));
            let persisted = reader.query(&execute).unwrap();
            assert_eq!(persisted.state, snapshot.state);
            assert!(persisted.events.iter().any(|event| matches!(&event.payload, crate::event_payload::TaskEventPayload::OperationExecution {result:stored} if stored==result)));
        }
    }
}
