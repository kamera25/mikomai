//! Operation proposals use the registered connection and canonical plan store.
use mikomai_core::port::{OperationProposalPort, PortFuture};
use mikomai_core::OperationPlan;
use serde_json::Value;
use std::sync::Arc;

pub(crate) struct NativeOperationProposal {
    pub(crate) service: Arc<crate::MikomaiService>,
}
impl OperationProposalPort for NativeOperationProposal {
    fn propose<'a>(
        &'a self,
        target: &'a str,
        tool: &'a str,
        args: &'a Value,
        rationale: &'a str,
    ) -> PortFuture<'a, OperationPlan> {
        Box::pin(async move {
            let connection = crate::native_execution::connection_for(&self.service, target)
                .map_err(crate::error::AppError::into_core)?;
            crate::operations::create_generic_plan(
                &self.service,
                target,
                tool,
                crate::native_execution::snapshot_for(&self.service, &connection)
                    .map_err(crate::error::AppError::into_core)?,
                args.clone(),
                rationale,
            )
            .map_err(crate::error::AppError::into_core)
        })
    }
}

pub(crate) struct OperationProposals(pub(crate) Option<Arc<dyn OperationProposalPort>>);
impl OperationProposalPort for OperationProposals {
    fn propose<'a>(
        &'a self,
        target: &'a str,
        tool: &'a str,
        args: &'a Value,
        rationale: &'a str,
    ) -> PortFuture<'a, OperationPlan> {
        Box::pin(async move {
            self.0
                .as_ref()
                .ok_or_else(|| {
                    mikomai_core::error::CoreError::unsupported(
                        "operation proposal service is unavailable",
                    )
                })?
                .propose(target, tool, args, rationale)
                .await
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn typed_agent_upload_uses_native_proposal_and_retains_pending_plan() {
        use crate::api::{Command, TaskEventKind, TaskState};
        use crate::event_payload::TaskEventPayload;
        let engine = crate::api::test_engine();
        struct UploadDirectory(std::path::PathBuf);
        impl Drop for UploadDirectory {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let _uploads = UploadDirectory(engine.service.data_dir().unwrap().to_path_buf());
        let connection_id = uuid::Uuid::new_v4().to_string();
        engine.service.save_document("connections", &serde_json::json!([{
            "id":connection_id, "name":"upload-server", "host":"192.0.2.10",
            "username":"admin", "deviceType":"furukawa_fitelnet", "connectionType":"SSH", "port":"22"
        }])).unwrap();
        let bytes = include_bytes!("../tests/fixtures/red-square.png").to_vec();
        let mut request =
            crate::tests::assistant_request("添付を192.0.2.10へTFTPへアップロード", "", "", "");
        request.agent = true;
        request
            .attachments
            .push(crate::chat_input::ChatAttachment::Image {
                name: "転送画像.png".into(),
                mime_type: "image/png".into(),
                data: bytes.clone(),
            });
        let task_id = engine.submit(Command::Chat { request }).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let snapshot = loop {
            let snapshot = engine.query(&task_id).unwrap();
            if snapshot.state == TaskState::AwaitingApproval {
                break snapshot;
            }
            assert!(!snapshot.state.is_terminal(), "{}", snapshot.result);
            assert!(std::time::Instant::now() < deadline, "proposal timed out");
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert!(snapshot.result.contains("承認待ち"));
        let approval = snapshot
            .events
            .iter()
            .find_map(|event| {
                if event.kind != TaskEventKind::OperationPlan {
                    return None;
                }
                if let TaskEventPayload::Approval { request } = &event.payload {
                    Some(request)
                } else {
                    None
                }
            })
            .expect("typed operation proposal event");
        engine.with_scope(|| {
            let plan = crate::operations::stored_plan(&engine.service, &approval.id).unwrap();
            assert_eq!(plan.plan_hash, approval.plan_hash);
            assert_eq!(plan.status, mikomai_core::OperationStatus::Pending);
            assert_eq!(plan.tool_id, "network_tftp_upload");
            assert_eq!(plan.args["deviceSnapshot"]["id"], connection_id);
            assert_eq!(plan.args["remote_path"], "転送画像.png");
            assert_eq!(plan.args["port"], 69);
            assert_eq!(
                crate::attachment_upload::read_verified(
                    plan.args["local_path"].as_str().unwrap(),
                    plan.args["attachment_sha256"].as_str().unwrap(),
                )
                .unwrap(),
                bytes
            );
            let (_cancel_owner, cancel) = tokio::sync::watch::channel(false);
            assert!(crate::native_execution::execute_approved_with_cancel(
                engine.service.clone(),
                &plan.id.to_string(),
                &plan.plan_hash,
                cancel,
            )
            .is_err());
        });
        drop(engine);
    }
}
