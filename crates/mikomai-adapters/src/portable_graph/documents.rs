use super::PortableGraph;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use surrealdb::types::SurrealValue;

#[derive(Debug, Serialize, Deserialize, SurrealValue)]
struct AppDocument {
    schema_version: u32,
    payload: String,
}

pub(super) fn validate_app_table(table: &str) -> Result<(), String> {
    if [
        "settings",
        "sessions",
        "connections",
        "tasks",
        "operations",
        "approvals",
        "scheduled_tasks",
        "audit",
        "claims",
    ]
    .contains(&table)
    {
        Ok(())
    } else {
        Err("unsupported application collection".into())
    }
}

pub(super) fn merge_document(
    current: &Value,
    previous: &Value,
    changed: &Value,
) -> Result<Value, String> {
    if previous == changed {
        return Ok(current.clone());
    }
    if current == previous {
        return Ok(changed.clone());
    }
    let empty = serde_json::Map::new();
    let previous_object = if previous.is_null() {
        Some(&empty)
    } else {
        previous.as_object()
    };
    if let (Some(current), Some(previous), Some(changed)) =
        (current.as_object(), previous_object, changed.as_object())
    {
        let mut merged = current.clone();
        let keys = previous
            .keys()
            .chain(changed.keys())
            .collect::<BTreeSet<_>>();
        for key in keys {
            if previous.get(key) == changed.get(key) {
                continue;
            }
            if let Some(value) = changed.get(key) {
                merged.insert(
                    key.clone(),
                    merge_document(
                        current.get(key).unwrap_or(&Value::Null),
                        previous.get(key).unwrap_or(&Value::Null),
                        value,
                    )?,
                );
            } else {
                if current.get(key) != previous.get(key) {
                    return Err("canonical document changed; reload before editing".into());
                }
                merged.remove(key);
            }
        }
        return Ok(Value::Object(merged));
    }
    if let (Some(current), Some(previous), Some(changed)) =
        (current.as_array(), previous.as_array(), changed.as_array())
    {
        if current.starts_with(previous) && changed.starts_with(previous) {
            let mut merged = current.clone();
            merged.extend_from_slice(&changed[previous.len()..]);
            return Ok(Value::Array(merged));
        }
    }
    Err("canonical document changed; reload before editing".into())
}

impl PortableGraph {
    /// Canonical application documents share the graph/RAG database connection.
    pub async fn load_app_document(&self, table: &str) -> Result<Option<Value>, String> {
        #[cfg(unix)]
        if let Some(socket) = &self.remote {
            return socket
                .call("load_app_document", json!({"table":table}))
                .await;
        }

        validate_app_table(table)?;
        let mut response = self
            .db
            .query("SELECT schema_version, payload FROM type::record($table, 'current');")
            .bind(("table", table.to_owned()))
            .await
            .map_err(|e| e.to_string())?
            .check()
            .map_err(|e| e.to_string())?;
        let rows: Vec<AppDocument> = response.take(0).map_err(|e| e.to_string())?;
        rows.into_iter()
            .next()
            .map(|record| {
                if record.schema_version != 1 {
                    return Err(format!(
                        "unsupported {table} schema version {}",
                        record.schema_version
                    ));
                }
                serde_json::from_str(&record.payload).map_err(|e| e.to_string())
            })
            .transpose()
    }

    /// One UPSERT is atomic. Failure leaves the previous document intact.
    pub async fn save_app_document(&self, table: &str, value: &Value) -> Result<(), String> {
        #[cfg(unix)]
        if let Some(socket) = &self.remote {
            return socket
                .call("save_app_document", json!({"table":table,"value":value}))
                .await;
        }

        let _guard = self.documents_lock.lock().await;
        validate_app_table(table)?;
        // Do not replace data written by a newer application schema.
        self.load_app_document(table).await?;
        let payload = serde_json::to_string(value).map_err(|e| e.to_string())?;
        self.db.query("UPSERT type::record($table, 'current') CONTENT {schema_version: 1, payload: $payload};")
            .bind(("table", table.to_owned())).bind(("payload", payload)).await.map_err(|e| e.to_string())?
            .check().map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Merge disjoint process updates; reject conflicting edits rather than losing them.
    pub async fn merge_app_document(
        &self,
        table: &str,
        previous: &Value,
        changed: &Value,
    ) -> Result<(), String> {
        #[cfg(unix)]
        if let Some(socket) = &self.remote {
            return socket
                .call(
                    "merge_app_document",
                    json!({"table":table,"previous":previous,"changed":changed}),
                )
                .await;
        }
        let _guard = self.documents_lock.lock().await;
        let current = self.load_app_document(table).await?.unwrap_or(json!({}));
        let merged = merge_document(&current, previous, changed)?;
        let payload = serde_json::to_string(&merged).map_err(|e| e.to_string())?;
        self.db.query("UPSERT type::record($table,'current') CONTENT {schema_version:1,payload:$payload};")
            .bind(("table",table.to_owned())).bind(("payload",payload)).await.map_err(|e|e.to_string())?.check().map_err(|e|e.to_string())?;
        Ok(())
    }

    /// A plan and its hash-bound approval move together in one transaction.
    pub async fn save_operation_state(&self, plans: &Value) -> Result<(), String> {
        #[cfg(unix)]
        if let Some(socket) = &self.remote {
            return socket
                .call("save_operation_state", json!({"plans":plans}))
                .await;
        }

        let _guard = self.operations_lock.lock().await;
        let mut merged = self
            .load_app_document("operations")
            .await?
            .unwrap_or(json!({}));
        if !merged.is_object() {
            return Err("invalid stored operation state".into());
        }
        for (id, plan) in plans.as_object().ok_or("invalid operation state")? {
            if let Some(previous) = merged.get(id) {
                for key in [
                    "id",
                    "toolId",
                    "target",
                    "args",
                    "rationale",
                    "planHash",
                    "operationClass",
                ] {
                    if previous[key] != plan[key] {
                        return Err("immutable operation plan changed".into());
                    }
                }
                let before = previous["status"].as_str().unwrap_or("");
                let after = plan["status"].as_str().unwrap_or("");
                if before == after
                    || matches!(
                        (before, after),
                        ("pending", "approved" | "rejected")
                            | ("approved", "executing")
                            | ("executing", "executed" | "failed" | "unknown")
                    )
                {
                    merged[id] = plan.clone();
                }
            } else {
                merged[id] = plan.clone();
            }
        }
        self.commit_operation_state(&merged).await
    }
    /// Approve the current stored plan under the same lock used for execution claims.
    pub async fn approve_operation(&self, id: &str, hash: &str) -> Result<Value, String> {
        #[cfg(unix)]
        if let Some(socket) = &self.remote {
            return socket
                .call("approve_operation", json!({"id":id,"hash":hash}))
                .await;
        }
        let _guard = self.operations_lock.lock().await;
        let mut plans = self
            .load_app_document("operations")
            .await?
            .unwrap_or(json!({}));
        let value = plans.get_mut(id).ok_or("operation plan not found")?;
        let mut plan: mikomai_core::OperationPlan = serde_json::from_value(value.clone())
            .map_err(|e| format!("invalid operation plan: {e}"))?;
        mikomai_core::OperationGate::approve(&mut plan, hash)?;
        *value = serde_json::to_value(plan).map_err(|e| e.to_string())?;
        let approved = value.clone();
        self.commit_operation_state(&plans).await?;
        Ok(approved)
    }
    /// Reject the current pending stored plan under the same lock used for approvals and claims.
    pub async fn reject_operation(&self, id: &str, hash: &str) -> Result<Value, String> {
        #[cfg(unix)]
        if let Some(socket) = &self.remote {
            return socket
                .call("reject_operation", json!({"id":id,"hash":hash}))
                .await;
        }
        let _guard = self.operations_lock.lock().await;
        let mut plans = self
            .load_app_document("operations")
            .await?
            .unwrap_or(json!({}));
        let value = plans.get_mut(id).ok_or("operation plan not found")?;
        let mut plan: mikomai_core::OperationPlan = serde_json::from_value(value.clone())
            .map_err(|e| format!("invalid operation plan: {e}"))?;
        mikomai_core::OperationGate::reject(&mut plan, hash)?;
        *value = serde_json::to_value(plan).map_err(|e| e.to_string())?;
        let rejected = value.clone();
        self.commit_operation_state(&plans).await?;
        Ok(rejected)
    }
    pub async fn claim_operation(&self, id: &str, hash: &str) -> Result<Value, String> {
        #[cfg(unix)]
        if let Some(socket) = &self.remote {
            return socket
                .call("claim_operation", json!({"id":id,"hash":hash}))
                .await;
        }
        let _guard = self.operations_lock.lock().await;
        let mut plans = self
            .load_app_document("operations")
            .await?
            .ok_or("operation plan not found")?;
        let plan = plans.get_mut(id).ok_or("operation plan not found")?;
        if plan["status"] != "approved" || plan["planHash"] != hash {
            return Err("operation requires an unclaimed matching approval".into());
        }
        plan["status"] = json!("executing");
        let claimed = plan.clone();
        self.commit_operation_state(&plans).await?;
        Ok(claimed)
    }
    pub(super) async fn commit_operation_state(&self, plans: &Value) -> Result<(), String> {
        self.load_app_document("approvals").await?;
        let approvals: serde_json::Map<String, Value> = plans
            .as_object()
            .ok_or("invalid operation state")?
            .iter()
            .filter(|(_, plan)| {
                matches!(
                    plan["status"].as_str(),
                    Some("approved" | "executing" | "executed" | "failed" | "unknown" | "rejected")
                )
            })
            .map(|(id, plan)| {
                (
                    id.clone(),
                    serde_json::json!({"plan_hash":plan["planHash"],"status":plan["status"]}),
                )
            })
            .collect();
        self.db.query("BEGIN TRANSACTION; UPSERT operations:current CONTENT {schema_version:1,payload:$operations}; UPSERT approvals:current CONTENT {schema_version:1,payload:$approvals}; COMMIT TRANSACTION;")
            .bind(("operations",serde_json::to_string(plans).map_err(|e|e.to_string())?))
            .bind(("approvals",serde_json::to_string(&approvals).map_err(|e|e.to_string())?)).await.map_err(|e|e.to_string())?.check().map_err(|e|e.to_string())?;
        Ok(())
    }
}
