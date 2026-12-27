use super::PortableGraph;
use serde_json::{json, Value};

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

/// Applies a conflict-checked update to a collection inside an SQLite IMMEDIATE
/// transaction without generic recursive 3-way JSON merging.
fn apply_collection_delta(
    table: &str,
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
            Err("canonical audit log changed; reload before appending".into())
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
                                return Err(
                                    "canonical document changed; reload before editing".into()
                                );
                            }
                        }
                    }
                }
                return Ok(Value::Object(merged));
            }
            Err("canonical document changed; reload before editing".into())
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
            Err("canonical document changed; reload before editing".into())
        }
    }
}

fn apply_map_delta(
    merged: &mut serde_json::Map<String, Value>,
    previous: &serde_json::Map<String, Value>,
    changed: &serde_json::Map<String, Value>,
) -> Result<(), String> {
    for (key, next_val) in changed {
        if previous.get(key) == Some(next_val) {
            continue;
        }
        let curr_val = merged.get(key).unwrap_or(&Value::Null);
        let prev_val = previous.get(key).unwrap_or(&Value::Null);
        if curr_val != prev_val {
            return Err("canonical document changed; reload before editing".into());
        }
        merged.insert(key.clone(), next_val.clone());
    }
    for key in previous.keys() {
        if !changed.contains_key(key) {
            if merged.get(key) != previous.get(key) {
                return Err("canonical document changed; reload before editing".into());
            }
            merged.remove(key);
        }
    }
    Ok(())
}

impl PortableGraph {
    /// Canonical application documents share the SQLite WAL database connection.
    pub async fn load_app_document(&self, table: &str) -> Result<Option<Value>, String> {
        validate_app_table(table)?;
        self.store.load_document(table)
    }

    /// One SQLite transaction is atomic. Failure leaves the previous document intact.
    pub async fn save_app_document(&self, table: &str, value: &Value) -> Result<(), String> {
        let _guard = self.documents_lock.lock().await;
        validate_app_table(table)?;
        self.store.save_document(table, value)
    }

    /// Merge disjoint process updates inside an IMMEDIATE transaction; reject conflicts.
    pub async fn merge_app_document(
        &self,
        table: &str,
        previous: &Value,
        changed: &Value,
    ) -> Result<(), String> {
        let _guard = self.documents_lock.lock().await;
        validate_app_table(table)?;
        self.store.with_transaction(|conn| {
            let current = mikomai_store::load_document_on(conn, table)?.unwrap_or(json!({}));
            let merged = apply_collection_delta(table, &current, previous, changed)?;
            mikomai_store::save_document_on(conn, table, &merged)
        })
    }

    /// A plan and its hash-bound approval move together in one SQLite transaction.
    pub async fn save_operation_state(&self, plans: &Value) -> Result<(), String> {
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
        let _guard = self.operations_lock.lock().await;
        self.store.with_transaction(|conn| {
            let mut plans =
                mikomai_store::load_document_on(conn, "operations")?.unwrap_or(json!({}));
            let value = plans.get_mut(id).ok_or("operation plan not found")?;
            let mut plan: mikomai_core::OperationPlan = serde_json::from_value(value.clone())
                .map_err(|e| format!("invalid operation plan: {e}"))?;
            mikomai_core::OperationGate::approve(&mut plan, hash)?;
            *value = serde_json::to_value(plan).map_err(|e| e.to_string())?;
            let approved = value.clone();
            commit_operation_state_on(conn, &plans)?;
            Ok(approved)
        })
    }

    /// Reject the current pending stored plan under the same lock used for approvals and claims.
    pub async fn reject_operation(&self, id: &str, hash: &str) -> Result<Value, String> {
        let _guard = self.operations_lock.lock().await;
        self.store.with_transaction(|conn| {
            let mut plans =
                mikomai_store::load_document_on(conn, "operations")?.unwrap_or(json!({}));
            let value = plans.get_mut(id).ok_or("operation plan not found")?;
            let mut plan: mikomai_core::OperationPlan = serde_json::from_value(value.clone())
                .map_err(|e| format!("invalid operation plan: {e}"))?;
            mikomai_core::OperationGate::reject(&mut plan, hash)?;
            *value = serde_json::to_value(plan).map_err(|e| e.to_string())?;
            let rejected = value.clone();
            commit_operation_state_on(conn, &plans)?;
            Ok(rejected)
        })
    }

    pub async fn claim_operation(&self, id: &str, hash: &str) -> Result<Value, String> {
        let _guard = self.operations_lock.lock().await;
        self.store.with_transaction(|conn| {
            let mut plans = mikomai_store::load_document_on(conn, "operations")?
                .ok_or("operation plan not found")?;
            let plan = plans.get_mut(id).ok_or("operation plan not found")?;
            if plan["status"] != "approved" || plan["planHash"] != hash {
                return Err("operation requires an unclaimed matching approval".into());
            }
            plan["status"] = json!("executing");
            let claimed = plan.clone();
            commit_operation_state_on(conn, &plans)?;
            Ok(claimed)
        })
    }

    pub(super) async fn commit_operation_state(&self, plans: &Value) -> Result<(), String> {
        let approvals = derive_approvals(plans)?;
        self.store
            .commit_operation_state(plans, &Value::Object(approvals))
    }
}

fn derive_approvals(plans: &Value) -> Result<serde_json::Map<String, Value>, String> {
    Ok(plans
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
        .collect())
}

fn commit_operation_state_on(
    conn: &mikomai_store::Connection,
    plans: &Value,
) -> Result<(), String> {
    let approvals = Value::Object(derive_approvals(plans)?);
    mikomai_store::commit_operation_state_on(conn, plans, &approvals)
}
