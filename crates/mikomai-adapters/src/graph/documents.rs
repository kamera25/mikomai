use super::PortableGraph;
use crate::error::{AdapterError, AdapterResult};
use mikomai_store::error::{StoreError, StoreResult};
use serde_json::{json, Value};

pub(super) fn validate_app_table(table: &str) -> AdapterResult<()> {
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
        Err(AdapterError::invalid_input(
            "unsupported application collection",
        ))
    }
}

/// Applies a conflict-checked update to a collection inside an SQLite IMMEDIATE
/// transaction without generic recursive 3-way JSON merging.
fn apply_collection_delta(
    table: &str,
    current: &Value,
    previous: &Value,
    changed: &Value,
) -> AdapterResult<Value> {
    if previous == changed {
        return Ok(current.clone());
    }
    if current == previous {
        return Ok(changed.clone());
    }
    match table {
        "audit" => {
            if let (Some(curr), Some(prev), Some(next)) =
                (current.as_array(), previous.as_array(), changed.as_array())
            {
                if curr.starts_with(prev) && next.starts_with(prev) {
                    let mut out = curr.clone();
                    out.extend_from_slice(&next[prev.len()..]);
                    return Ok(Value::Array(out));
                }
            }
            if (current.is_null() || current == &json!({})) && changed.is_array() {
                return Ok(changed.clone());
            }
            Err(AdapterError::invalid_input(
                "canonical audit log changed; reload before appending",
            ))
        }
        "tasks" => {
            let empty = serde_json::Map::new();
            let prev_obj = if previous.is_null() {
                Some(&empty)
            } else {
                previous.as_object()
            };
            if let (Some(curr), Some(prev), Some(next)) =
                (current.as_object(), prev_obj, changed.as_object())
            {
                let mut merged = curr.clone();
                // Tasks store disjoint buckets (`agent`, `scheduled`) keyed by task ID.
                for bucket in prev.keys().chain(next.keys()) {
                    let p_bucket = prev.get(bucket).unwrap_or(&Value::Null);
                    let n_bucket = next.get(bucket).unwrap_or(&Value::Null);
                    if p_bucket == n_bucket {
                        continue;
                    }
                    let c_bucket = curr.get(bucket).unwrap_or(&Value::Null);
                    let c_map = c_bucket.as_object();
                    let p_map = if p_bucket.is_null() {
                        Some(&empty)
                    } else {
                        p_bucket.as_object()
                    };
                    let n_map = n_bucket.as_object();
                    match (c_map, p_map, n_map) {
                        (Some(cm), Some(pm), Some(nm)) => {
                            let mut next_bucket = cm.clone();
                            apply_map_delta(&mut next_bucket, pm, nm)?;
                            merged.insert(bucket.clone(), Value::Object(next_bucket));
                        }
                        (None, Some(pm), Some(nm)) if c_bucket.is_null() => {
                            let mut next_bucket = serde_json::Map::new();
                            apply_map_delta(&mut next_bucket, pm, nm)?;
                            merged.insert(bucket.clone(), Value::Object(next_bucket));
                        }
                        _ => {
                            if c_bucket == p_bucket {
                                if let Some(v) = next.get(bucket) {
                                    merged.insert(bucket.clone(), v.clone());
                                } else {
                                    merged.remove(bucket);
                                }
                            } else {
                                return Err(AdapterError::invalid_state(
                                    "canonical document changed; reload before editing",
                                ));
                            }
                        }
                    }
                }
                return Ok(Value::Object(merged));
            }
            Err(AdapterError::invalid_input(
                "canonical document changed; reload before editing",
            ))
        }
        _ => {
            let empty = serde_json::Map::new();
            let prev_obj = if previous.is_null() {
                Some(&empty)
            } else {
                previous.as_object()
            };
            if let (Some(curr), Some(prev), Some(next)) =
                (current.as_object(), prev_obj, changed.as_object())
            {
                let mut merged = curr.clone();
                apply_map_delta(&mut merged, prev, next)?;
                return Ok(Value::Object(merged));
            }
            Err(AdapterError::invalid_input(
                "canonical document changed; reload before editing",
            ))
        }
    }
}

fn apply_map_delta(
    merged: &mut serde_json::Map<String, Value>,
    previous: &serde_json::Map<String, Value>,
    changed: &serde_json::Map<String, Value>,
) -> AdapterResult<()> {
    for (key, next_val) in changed {
        if previous.get(key) == Some(next_val) {
            continue;
        }
        let curr_val = merged.get(key).unwrap_or(&Value::Null);
        let prev_val = previous.get(key).unwrap_or(&Value::Null);
        if curr_val != prev_val {
            return Err(AdapterError::internal(
                "canonical document changed; reload before editing",
            ));
        }
        merged.insert(key.clone(), next_val.clone());
    }
    for key in previous.keys() {
        if !changed.contains_key(key) {
            if merged.get(key) != previous.get(key) {
                return Err(AdapterError::internal(
                    "canonical document changed; reload before editing",
                ));
            }
            merged.remove(key);
        }
    }
    Ok(())
}

impl PortableGraph {
    /// Canonical application documents share the SQLite WAL database connection.
    pub async fn load_app_document(&self, table: &str) -> AdapterResult<Option<Value>> {
        validate_app_table(table)?;
        self.store.load_document(table).map_err(Into::into)
    }

    /// One SQLite transaction is atomic. Failure leaves the previous document intact.
    pub async fn save_app_document(&self, table: &str, value: &Value) -> AdapterResult<()> {
        let _guard = self.documents_lock.lock().await;
        validate_app_table(table)?;
        self.store.save_document(table, value).map_err(Into::into)
    }

    /// Record the latest successful connection timestamp for a saved device.
    pub async fn touch_connection_last_connected(
        &self,
        id: &str,
        timestamp: &str,
    ) -> AdapterResult<()> {
        self.store
            .touch_connection_last_connected(id, timestamp)
            .map_err(Into::into)
    }

    /// Merge disjoint process updates inside an IMMEDIATE transaction; reject conflicts.
    pub async fn merge_app_document(
        &self,
        table: &str,
        previous: &Value,
        changed: &Value,
    ) -> AdapterResult<()> {
        let _guard = self.documents_lock.lock().await;
        validate_app_table(table)?;
        self.store
            .with_transaction(|conn| {
                let current = mikomai_store::load_document_on(conn, table)?.unwrap_or(json!({}));
                let merged = apply_collection_delta(table, &current, previous, changed)
                    .map_err(StoreError::corrupt)?;
                mikomai_store::save_document_on(conn, table, &merged)
            })
            .map_err(Into::into)
    }

    /// A plan and its hash-bound approval move together in one SQLite transaction.
    pub async fn save_operation_state(&self, plans: &Value) -> AdapterResult<()> {
        let _guard = self.operations_lock.lock().await;
        let mut merged = self
            .load_app_document("operations")
            .await?
            .unwrap_or(json!({}));
        if !merged.is_object() {
            return Err(AdapterError::internal("invalid stored operation state"));
        }
        for (id, plan) in plans
            .as_object()
            .ok_or_else(|| AdapterError::invalid_input("invalid operation state"))?
        {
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
                        return Err(AdapterError::internal("immutable operation plan changed"));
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
    pub async fn approve_operation(&self, id: &str, hash: &str) -> AdapterResult<Value> {
        let _guard = self.operations_lock.lock().await;
        self.store
            .with_transaction(|conn| {
                let mut plans =
                    mikomai_store::load_document_on(conn, "operations")?.unwrap_or(json!({}));
                let value = plans
                    .get_mut(id)
                    .ok_or_else(|| StoreError::not_found("operation plan not found"))?;
                let mut plan: mikomai_core::OperationPlan =
                    serde_json::from_value(value.clone())
                        .map_err(|e| StoreError::corrupt(format!("invalid operation plan: {e}")))?;
                mikomai_core::OperationGate::approve(&mut plan, hash)
                    .map_err(|e| StoreError::invalid_input(e.to_string()))?;
                *value = serde_json::to_value(plan)?;
                let approved = value.clone();
                commit_operation_state_on(conn, &plans)?;
                Ok(approved)
            })
            .map_err(Into::into)
    }

    /// Reject the current pending stored plan under the same lock used for approvals and claims.
    pub async fn reject_operation(&self, id: &str, hash: &str) -> AdapterResult<Value> {
        let _guard = self.operations_lock.lock().await;
        self.store
            .with_transaction(|conn| {
                let mut plans =
                    mikomai_store::load_document_on(conn, "operations")?.unwrap_or(json!({}));
                let value = plans
                    .get_mut(id)
                    .ok_or_else(|| StoreError::not_found("operation plan not found"))?;
                let mut plan: mikomai_core::OperationPlan =
                    serde_json::from_value(value.clone())
                        .map_err(|e| StoreError::corrupt(format!("invalid operation plan: {e}")))?;
                mikomai_core::OperationGate::reject(&mut plan, hash)
                    .map_err(|e| StoreError::invalid_input(e.to_string()))?;
                *value = serde_json::to_value(plan)?;
                let rejected = value.clone();
                commit_operation_state_on(conn, &plans)?;
                Ok(rejected)
            })
            .map_err(Into::into)
    }

    pub async fn claim_operation(&self, id: &str, hash: &str) -> AdapterResult<Value> {
        let _guard = self.operations_lock.lock().await;
        self.store
            .with_transaction(|conn| {
                let mut plans = mikomai_store::load_document_on(conn, "operations")?
                    .ok_or_else(|| StoreError::not_found("operation plan not found"))?;
                let plan = plans
                    .get_mut(id)
                    .ok_or_else(|| StoreError::not_found("operation plan not found"))?;
                if plan["status"] != "approved" || plan["planHash"] != hash {
                    return Err(StoreError::invalid_input(
                        "operation requires an unclaimed matching approval",
                    ));
                }
                plan["status"] = json!("executing");
                let claimed = plan.clone();
                commit_operation_state_on(conn, &plans)?;
                Ok(claimed)
            })
            .map_err(Into::into)
    }

    pub(super) async fn commit_operation_state(&self, plans: &Value) -> AdapterResult<()> {
        let approvals = derive_approvals(plans)?;
        self.store
            .commit_operation_state(plans, &Value::Object(approvals))
            .map_err(Into::into)
    }
}

fn derive_approvals(plans: &Value) -> StoreResult<serde_json::Map<String, Value>> {
    Ok(plans
        .as_object()
        .ok_or_else(|| StoreError::corrupt("invalid operation state"))?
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
        .collect())
}

fn commit_operation_state_on(conn: &mikomai_store::Connection, plans: &Value) -> StoreResult<()> {
    let approvals = Value::Object(derive_approvals(plans)?);
    mikomai_store::commit_operation_state_on(conn, plans, &approvals)
}
