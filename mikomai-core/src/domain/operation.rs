use crate::error::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationClass {
    ReadOnly,
    Change,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationStatus {
    Unknown,
    Pending,
    Approved,
    Executing,
    Executed,
    Failed,
    Rejected,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OperationPlan {
    pub id: Uuid,
    pub tool_id: String,
    pub target: Option<String>,
    pub args: serde_json::Value,
    pub rationale: String,
    pub plan_hash: String,
    pub operation_class: OperationClass,
    pub status: OperationStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_snapshot_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rollback_hint: Option<Vec<String>>,
}
impl OperationPlan {
    pub fn new(
        tool_id: impl Into<String>,
        target: Option<String>,
        args: serde_json::Value,
        rationale: impl Into<String>,
    ) -> CoreResult<Self> {
        let tool_id = tool_id.into();
        let rationale = rationale.into();
        if tool_id.trim().is_empty() || rationale.trim().is_empty() {
            return Err(CoreError::invalid_input("tool and rationale are required"));
        }
        if classify_tool(&tool_id) != OperationClass::Change {
            return Err(CoreError::invalid_input(
                "read-only tools do not require a change plan",
            ));
        }
        let id = Uuid::new_v4();
        let plan_hash = hash_plan(&id, &tool_id, &target, &args, &rationale);
        Ok(Self {
            id,
            tool_id,
            target,
            args,
            rationale,
            plan_hash,
            operation_class: OperationClass::Change,
            status: OperationStatus::Pending,
            expires_at: None,
            pre_snapshot_id: None,
            rollback_hint: None,
        })
    }

    pub fn is_expired(&self) -> bool {
        let Some(raw) = self.expires_at.as_deref() else {
            return false;
        };
        chrono::DateTime::parse_from_rfc3339(raw)
            .map(|ts| ts.with_timezone(&chrono::Utc) <= chrono::Utc::now())
            .unwrap_or(true)
    }
}
pub struct ChangePlanner;
impl ChangePlanner {
    pub fn create(
        tool_id: String,
        target: Option<String>,
        args: serde_json::Value,
        rationale: String,
    ) -> CoreResult<OperationPlan> {
        OperationPlan::new(tool_id, target, args, rationale)
    }
}
pub struct OperationGate;
impl OperationGate {
    pub fn authorize(plan: &OperationPlan, approved_hash: Option<&str>) -> CoreResult<()> {
        if plan.operation_class != OperationClass::Change || plan.tool_id.trim().is_empty() {
            return Err(CoreError::validation("operation plan is incomplete"));
        }
        if !matches!(
            plan.status,
            OperationStatus::Approved | OperationStatus::Executing
        ) {
            return Err(CoreError::validation("operation plan is not approved"));
        }
        if plan.status == OperationStatus::Approved && plan.is_expired() {
            return Err(CoreError::validation("operation plan approval has expired"));
        }
        if approved_hash == Some(plan.plan_hash.as_str()) {
            Ok(())
        } else {
            Err(CoreError::validation("operation plan is not approved"))
        }
    }
    pub fn approve(plan: &mut OperationPlan, hash: &str) -> CoreResult<()> {
        if plan.is_expired() {
            return Err(CoreError::validation("operation plan has expired"));
        }
        if plan.status != OperationStatus::Pending || plan.plan_hash != hash {
            return Err(CoreError::validation("invalid operation approval"));
        }
        plan.status = OperationStatus::Approved;
        Ok(())
    }

    pub fn reject(plan: &mut OperationPlan, hash: &str) -> CoreResult<()> {
        if plan.status != OperationStatus::Pending || plan.plan_hash != hash {
            return Err(CoreError::validation("invalid operation rejection"));
        }
        plan.status = OperationStatus::Rejected;
        Ok(())
    }

    /// Atomically claims an approved plan for one execution attempt.
    pub fn begin_execution(plan: &mut OperationPlan, approved_hash: &str) -> CoreResult<()> {
        if plan.is_expired() {
            return Err(CoreError::validation("operation plan approval has expired"));
        }
        if plan.status != OperationStatus::Approved
            || approved_hash != plan.plan_hash
            || plan.operation_class != OperationClass::Change
            || plan.tool_id.trim().is_empty()
        {
            return Err(CoreError::validation("operation plan is not approved"));
        }
        plan.status = OperationStatus::Executing;
        Ok(())
    }

    /// Records a terminal outcome only after an execution claim.
    pub fn finish_execution(plan: &mut OperationPlan, succeeded: bool) -> CoreResult<()> {
        if plan.status != OperationStatus::Executing {
            return Err(CoreError::validation("operation plan is not executing"));
        }
        plan.status = if succeeded {
            OperationStatus::Executed
        } else {
            OperationStatus::Failed
        };
        Ok(())
    }
}
pub fn classify_tool(tool: &str) -> OperationClass {
    if [
        "network_config",
        "network_send_console_message",
        "network_ftp_download",
        "network_ftp_upload",
        "network_tftp_download",
        "network_tftp_upload",
        "configure",
        "write_config",
        "reload",
    ]
    .iter()
    .any(|name| tool.eq_ignore_ascii_case(name))
    {
        OperationClass::Change
    } else {
        OperationClass::ReadOnly
    }
}
fn hash_plan(
    id: &Uuid,
    tool: &str,
    target: &Option<String>,
    args: &serde_json::Value,
    rationale: &str,
) -> String {
    let bytes = serde_json::to_vec(&serde_json::json!({"id": id, "toolId": tool, "target": target, "args": args, "rationale": rationale})).unwrap_or_default();
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn operation_gate_claims_once_and_requires_execution_before_completion() {
        let mut plan = ChangePlanner::create(
            "network_config".into(),
            Some("edge-01".into()),
            serde_json::json!({"commands": ["hostname edge-01"]}),
            "Approved maintenance window".into(),
        )
        .unwrap();
        let hash = plan.plan_hash.clone();

        assert!(OperationGate::begin_execution(&mut plan, &hash).is_err());
        assert!(OperationGate::finish_execution(&mut plan, true).is_err());
        assert!(OperationGate::approve(&mut plan, "incorrect").is_err());
        OperationGate::approve(&mut plan, &hash).unwrap();
        assert!(OperationGate::begin_execution(&mut plan, "incorrect").is_err());
        OperationGate::begin_execution(&mut plan, &hash).unwrap();
        assert_eq!(plan.status, OperationStatus::Executing);
        assert!(OperationGate::begin_execution(&mut plan, &hash).is_err());
        OperationGate::finish_execution(&mut plan, true).unwrap();
        assert_eq!(plan.status, OperationStatus::Executed);
        assert!(OperationGate::finish_execution(&mut plan, false).is_err());

        let mut failed_plan = ChangePlanner::create(
            "network_config".into(),
            None,
            serde_json::json!({"commands": ["invalid command"]}),
            "Validate failure transition".into(),
        )
        .unwrap();
        let failed_hash = failed_plan.plan_hash.clone();
        OperationGate::approve(&mut failed_plan, &failed_hash).unwrap();
        OperationGate::begin_execution(&mut failed_plan, &failed_hash).unwrap();
        OperationGate::finish_execution(&mut failed_plan, false).unwrap();
        assert_eq!(failed_plan.status, OperationStatus::Failed);

        let mut rejected_plan = ChangePlanner::create(
            "network_config".into(),
            Some("edge-01".into()),
            serde_json::json!({"commands": ["hostname reject-me"]}),
            "Validate rejection transition".into(),
        )
        .unwrap();
        let rejected_hash = rejected_plan.plan_hash.clone();
        assert!(OperationGate::reject(&mut rejected_plan, "incorrect").is_err());
        OperationGate::reject(&mut rejected_plan, &rejected_hash).unwrap();
        assert_eq!(rejected_plan.status, OperationStatus::Rejected);
        assert!(OperationGate::approve(&mut rejected_plan, &rejected_hash).is_err());
        assert!(OperationGate::reject(&mut rejected_plan, &rejected_hash).is_err());
    }

    #[test]
    fn operation_gate_rejects_expired_plans() {
        let mut plan = ChangePlanner::create(
            "network_config".into(),
            Some("edge-01".into()),
            serde_json::json!({"commands": ["hostname edge-01"]}),
            "Expiring plan".into(),
        )
        .unwrap();
        let hash = plan.plan_hash.clone();
        plan.expires_at = Some("2020-01-01T00:00:00Z".into());
        assert!(plan.is_expired());
        assert!(OperationGate::approve(&mut plan, &hash).is_err());
    }
}
