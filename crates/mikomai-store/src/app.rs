//! Normalized v2 SQLite table synchronization and query helpers.
//!
//! Keeps the relational v2 tables (`connections`, `sessions`, `messages`,
//! `tasks`, `task_events`, `operations`, `approvals`, `audit_logs`) in lockstep
//! with application state inside the same SQLite `IMMEDIATE` transaction.

use crate::error::{StoreError, StoreResult};
use chrono::Utc;
use rusqlite::{params, Connection};
use serde_json::{json, Value};

/// Sync a collection payload into its normalized v2 table(s) when the payload
/// matches the expected structured shape. Non-matching/malformed payloads are
/// ignored here so higher-level schema validation errors continue to surface.
pub fn sync_collection_on(conn: &Connection, collection: &str, value: &Value) -> StoreResult<()> {
    match collection {
        "connections" => sync_connections_on(conn, value),
        "sessions" => sync_sessions_on(conn, value),
        "tasks" => sync_tasks_on(conn, value),
        "audit" => sync_audit_on(conn, value),
        _ => Ok(()),
    }
}

pub fn sync_connections_on(conn: &Connection, value: &Value) -> StoreResult<()> {
    let items: Option<&Vec<Value>> = value
        .as_array()
        .or_else(|| value.get("connections").and_then(Value::as_array));
    let Some(items) = items else {
        return Ok(());
    };
    let now = Utc::now().to_rfc3339();
    let mut existing_last_connected: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    {
        let mut prev = conn
            .prepare(
                "SELECT id, last_connected_at FROM connections WHERE last_connected_at IS NOT NULL",
            )
            .map_err(|e| {
                StoreError::sqlite(format!(
                    "Failed to read existing connection timestamps: {e}"
                ))
            })?;
        let rows = prev
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(|e| {
                StoreError::sqlite(format!(
                    "Failed to query existing connection timestamps: {e}"
                ))
            })?;
        for row in rows {
            let (id, ts) = row.map_err(|e| {
                StoreError::sqlite(format!(
                    "Failed to decode existing connection timestamp: {e}"
                ))
            })?;
            existing_last_connected.insert(id, ts);
        }
    }
    conn.execute("DELETE FROM connections", [])
        .map_err(|e| StoreError::sqlite(format!("Failed to clear connections table: {e}")))?;
    let mut stmt = conn
        .prepare(
            "INSERT OR REPLACE INTO connections
             (id, source_id, name, host, port, connection_type, device_type, username,
              has_password, has_enable, snmp_json, snmp_prompted, last_connected_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        )
        .map_err(|e| StoreError::sqlite(format!("Failed to prepare connections insert: {e}")))?;
    for (idx, item) in items.iter().enumerate() {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let id = obj
            .get("id")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("conn-{idx}"));
        let source_id = obj
            .get("sourceID")
            .or_else(|| obj.get("source_id"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let name = obj
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(&id)
            .to_owned();
        let host = obj
            .get("host")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let port = obj
            .get("port")
            .map(|v| match v {
                Value::String(s) => s.clone(),
                Value::Number(n) => n.to_string(),
                _ => String::new(),
            })
            .unwrap_or_default();
        let connection_type = obj
            .get("connectionType")
            .or_else(|| obj.get("connection_type"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let device_type = obj
            .get("deviceType")
            .or_else(|| obj.get("device_type"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let username = obj
            .get("username")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let has_password = obj
            .get("hasPassword")
            .or_else(|| obj.get("has_password"))
            .and_then(Value::as_bool)
            .or_else(|| {
                obj.get("password")
                    .and_then(Value::as_str)
                    .map(|s| !s.is_empty())
            })
            .unwrap_or(false) as i64;
        let has_enable = obj
            .get("hasEnablePassword")
            .or_else(|| obj.get("hasEnable"))
            .or_else(|| obj.get("has_enable"))
            .and_then(Value::as_bool)
            .or_else(|| {
                obj.get("enablePassword")
                    .and_then(Value::as_str)
                    .map(|s| !s.is_empty())
            })
            .unwrap_or(false) as i64;
        let snmp_json = obj
            .get("snmp")
            .filter(|v| !v.is_null())
            .map(serde_json::to_string)
            .transpose()
            .map_err(|e| {
                StoreError::sqlite(format!("Failed to encode connection snmp metadata: {e}"))
            })?;
        let snmp_prompted = obj
            .get("snmpPrompted")
            .or_else(|| obj.get("snmp_prompted"))
            .and_then(Value::as_bool)
            .unwrap_or(false) as i64;
        let last_connected_at = obj
            .get("lastConnectedAt")
            .or_else(|| obj.get("last_connected_at"))
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| existing_last_connected.get(&id).cloned());
        stmt.execute(params![
            id,
            source_id,
            name,
            host,
            port,
            connection_type,
            device_type,
            username,
            has_password,
            has_enable,
            snmp_json,
            snmp_prompted,
            last_connected_at,
            now
        ])
        .map_err(|e| StoreError::sqlite(format!("Failed to upsert connection '{id}': {e}")))?;
    }
    Ok(())
}

pub fn sync_sessions_on(conn: &Connection, value: &Value) -> StoreResult<()> {
    let Some(sessions) = value.get("sessions").and_then(Value::as_array) else {
        return Ok(());
    };
    let active_id = value
        .get("activeSessionID")
        .or_else(|| value.get("activeSessionId"))
        .and_then(Value::as_str);
    let now = Utc::now().to_rfc3339();
    // ON DELETE CASCADE removes old messages when sessions are replaced.
    conn.execute("DELETE FROM sessions", [])
        .map_err(|e| StoreError::sqlite(format!("Failed to clear sessions table: {e}")))?;
    let mut sess_stmt = conn
        .prepare(
            "INSERT OR REPLACE INTO sessions (id, title, is_active, updated_at, updated_at_epoch)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )
        .map_err(|e| StoreError::sqlite(format!("Failed to prepare sessions insert: {e}")))?;
    let mut msg_stmt = conn
        .prepare(
            "INSERT OR REPLACE INTO messages
             (id, session_id, seq, role, text, metadata_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )
        .map_err(|e| StoreError::sqlite(format!("Failed to prepare messages insert: {e}")))?;
    for (s_idx, session) in sessions.iter().enumerate() {
        let Some(obj) = session.as_object() else {
            continue;
        };
        let id = obj
            .get("id")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("session-{s_idx}"));
        let title = obj
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let is_active = if active_id == Some(id.as_str()) { 1 } else { 0 };
        let updated_at_epoch = obj
            .get("updatedAt")
            .or_else(|| obj.get("updated_at"))
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        let updated_at = obj
            .get("updatedAt")
            .or_else(|| obj.get("updated_at"))
            .and_then(Value::as_str)
            .unwrap_or(&now);
        sess_stmt
            .execute(params![id, title, is_active, updated_at, updated_at_epoch])
            .map_err(|e| StoreError::sqlite(format!("Failed to upsert session '{id}': {e}")))?;
        if let Some(messages) = obj.get("messages").and_then(Value::as_array) {
            for (m_idx, msg) in messages.iter().enumerate() {
                let Some(m_obj) = msg.as_object() else {
                    continue;
                };
                let msg_id = m_obj
                    .get("id")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("{id}:msg:{m_idx}"));
                let role = m_obj.get("role").and_then(Value::as_str).unwrap_or("user");
                let text = m_obj
                    .get("text")
                    .or_else(|| m_obj.get("content"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let created_at = m_obj
                    .get("timestamp")
                    .or_else(|| m_obj.get("createdAt"))
                    .or_else(|| m_obj.get("created_at"))
                    .and_then(Value::as_str)
                    .unwrap_or(&now);
                let metadata_json = serde_json::to_string(msg).map_err(|e| {
                    StoreError::sqlite(format!("Failed to encode message metadata: {e}"))
                })?;
                msg_stmt
                    .execute(params![
                        msg_id,
                        id,
                        m_idx as i64,
                        role,
                        text,
                        metadata_json,
                        created_at
                    ])
                    .map_err(|e| {
                        StoreError::sqlite(format!("Failed to upsert message '{msg_id}': {e}"))
                    })?;
            }
        }
    }
    Ok(())
}

pub fn sync_tasks_on(conn: &Connection, value: &Value) -> StoreResult<()> {
    let Some(root) = value.as_object() else {
        return Ok(());
    };
    let now = Utc::now().to_rfc3339();
    conn.execute("DELETE FROM tasks", [])
        .map_err(|e| StoreError::sqlite(format!("Failed to clear tasks table: {e}")))?;
    let mut task_stmt = conn
        .prepare(
            "INSERT OR REPLACE INTO tasks (id, bucket, raw_id, state, kind, result, record_json, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )
        .map_err(|e| StoreError::sqlite(format!("Failed to prepare tasks insert: {e}")))?;
    let mut event_stmt = conn
        .prepare(
            "INSERT OR REPLACE INTO task_events (task_id, seq, kind, payload_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )
        .map_err(|e| StoreError::sqlite(format!("Failed to prepare task_events insert: {e}")))?;
    for (bucket, bucket_val) in root {
        let Some(entries) = bucket_val.as_object() else {
            continue;
        };
        for (task_id, entry) in entries {
            let state = entry
                .get("snapshot")
                .and_then(|s| s.get("state"))
                .or_else(|| entry.get("state"))
                .and_then(Value::as_str)
                .unwrap_or("unknown");
            let kind = entry
                .get("snapshot")
                .and_then(|s| s.get("kind"))
                .or_else(|| entry.get("kind"))
                .and_then(Value::as_str)
                .unwrap_or(bucket.as_str());
            let result = entry
                .get("snapshot")
                .and_then(|s| s.get("result"))
                .or_else(|| entry.get("result"))
                .map(|v| match v {
                    Value::String(s) => s.clone(),
                    other => serde_json::to_string(other).unwrap_or_default(),
                })
                .unwrap_or_default();
            let updated_at = entry
                .get("lastEventAt")
                .or_else(|| entry.get("updatedAt"))
                .and_then(Value::as_str)
                .unwrap_or(&now);
            let stored_id = format!("{bucket}:{task_id}");
            let record_json = serde_json::to_string(entry).map_err(|e| {
                StoreError::sqlite(format!("Failed to encode task record '{stored_id}': {e}"))
            })?;
            task_stmt
                .execute(params![
                    stored_id,
                    bucket,
                    task_id,
                    state,
                    kind,
                    result,
                    record_json,
                    updated_at
                ])
                .map_err(|e| {
                    StoreError::sqlite(format!("Failed to upsert task '{stored_id}': {e}"))
                })?;
            if let Some(events) = entry.get("events").and_then(Value::as_array) {
                for (seq, ev) in events.iter().enumerate() {
                    let ev_kind = ev
                        .get("kind")
                        .or_else(|| ev.get("type"))
                        .and_then(Value::as_str)
                        .unwrap_or("event");
                    let payload_json = serde_json::to_string(ev).map_err(|e| {
                        StoreError::sqlite(format!("Failed to encode task event: {e}"))
                    })?;
                    let ev_at = ev
                        .get("timestamp")
                        .or_else(|| ev.get("createdAt"))
                        .and_then(Value::as_str)
                        .unwrap_or(updated_at);
                    event_stmt
                        .execute(params![stored_id, seq as i64, ev_kind, payload_json, ev_at])
                        .map_err(|e| {
                            StoreError::sqlite(format!(
                                "Failed to upsert task event '{stored_id}:{seq}': {e}"
                            ))
                        })?;
                }
            } else {
                let payload_json = serde_json::to_string(entry).map_err(|e| {
                    StoreError::sqlite(format!("Failed to encode task snapshot: {e}"))
                })?;
                event_stmt
                    .execute(params![stored_id, 0_i64, bucket, payload_json, updated_at])
                    .map_err(|e| {
                        StoreError::sqlite(format!(
                            "Failed to upsert task snapshot '{stored_id}': {e}"
                        ))
                    })?;
            }
        }
    }
    Ok(())
}

pub fn sync_operations_on(conn: &Connection, plans: &Value, approvals: &Value) -> StoreResult<()> {
    let Some(plans_map) = plans.as_object() else {
        return Ok(());
    };
    let now = Utc::now().to_rfc3339();
    // ON DELETE CASCADE keeps approvals consistent with operations.
    conn.execute("DELETE FROM operations", [])
        .map_err(|e| StoreError::sqlite(format!("Failed to clear operations table: {e}")))?;
    let mut op_stmt = conn
        .prepare(
            "INSERT OR REPLACE INTO operations
             (id, tool_id, target, plan_hash, status, expires_at, pre_snapshot_id, plan_json, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )
        .map_err(|e| StoreError::sqlite(format!("Failed to prepare operations insert: {e}")))?;
    for (id, plan) in plans_map {
        let tool_id = plan.get("toolId").and_then(Value::as_str).unwrap_or("");
        let target = plan.get("target").and_then(Value::as_str);
        let plan_hash = plan.get("planHash").and_then(Value::as_str).unwrap_or("");
        let status = plan
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or("pending");
        let expires_at = plan.get("expiresAt").and_then(Value::as_str);
        let pre_snapshot_id = plan.get("preSnapshotId").and_then(Value::as_str);
        let plan_json = serde_json::to_string(plan).map_err(|e| {
            StoreError::sqlite(format!("Failed to encode operation plan '{id}': {e}"))
        })?;
        op_stmt
            .execute(params![
                id,
                tool_id,
                target,
                plan_hash,
                status,
                expires_at,
                pre_snapshot_id,
                plan_json,
                now
            ])
            .map_err(|e| StoreError::sqlite(format!("Failed to upsert operation '{id}': {e}")))?;
    }
    if let Some(approvals_map) = approvals.as_object() {
        let mut ap_stmt = conn
            .prepare(
                "INSERT OR REPLACE INTO approvals (operation_id, plan_hash, status, updated_at)
                 VALUES (?1, ?2, ?3, ?4)",
            )
            .map_err(|e| StoreError::sqlite(format!("Failed to prepare approvals insert: {e}")))?;
        for (op_id, ap) in approvals_map {
            if !plans_map.contains_key(op_id) {
                continue;
            }
            let plan_hash = ap
                .get("plan_hash")
                .or_else(|| ap.get("planHash"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let status = ap
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("unknown");
            ap_stmt
                .execute(params![op_id, plan_hash, status, now])
                .map_err(|e| {
                    StoreError::sqlite(format!("Failed to upsert approval '{op_id}': {e}"))
                })?;
        }
    }
    Ok(())
}

pub fn sync_audit_on(conn: &Connection, value: &Value) -> StoreResult<()> {
    let Some(records) = value.as_array() else {
        return Ok(());
    };
    let now = Utc::now().to_rfc3339();
    conn.execute("DELETE FROM audit_logs", [])
        .map_err(|e| StoreError::sqlite(format!("Failed to clear audit_logs table: {e}")))?;
    let mut stmt = conn
        .prepare(
            "INSERT OR REPLACE INTO audit_logs
             (id, task_id, event_type, integrity_hash, payload_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )
        .map_err(|e| StoreError::sqlite(format!("Failed to prepare audit_logs insert: {e}")))?;
    for (idx, record) in records.iter().enumerate() {
        let id = record
            .get("id")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("audit-{idx}"));
        let task_id = record
            .get("taskId")
            .or_else(|| record.get("task_id"))
            .and_then(Value::as_str);
        let event_type = record
            .get("eventType")
            .or_else(|| record.get("event_type"))
            .or_else(|| record.get("action"))
            .and_then(Value::as_str)
            .unwrap_or("audit");
        let integrity_hash = record
            .get("integrityHash")
            .or_else(|| record.get("integrity_hash"))
            .or_else(|| record.get("hash"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let created_at = record
            .get("timestamp")
            .or_else(|| record.get("createdAt"))
            .or_else(|| record.get("created_at"))
            .and_then(Value::as_str)
            .unwrap_or(&now);
        let payload_json = serde_json::to_string(record).map_err(|e| {
            StoreError::sqlite(format!("Failed to encode audit record '{id}': {e}"))
        })?;
        stmt.execute(params![
            id,
            task_id,
            event_type,
            integrity_hash,
            payload_json,
            created_at
        ])
        .map_err(|e| StoreError::sqlite(format!("Failed to upsert audit record '{id}': {e}")))?;
    }
    Ok(())
}

/// Returns true for collections whose canonical source of truth is a
/// normalized v2/v3 table (never written to `app_documents`).
pub fn is_normalized_only_collection(collection: &str) -> bool {
    matches!(
        collection,
        "connections" | "sessions" | "tasks" | "operations" | "approvals" | "audit"
    )
}

/// Load a normalized-only collection directly from its v2/v3 table(s).
pub fn load_normalized_collection_on(
    conn: &Connection,
    collection: &str,
) -> StoreResult<Option<Value>> {
    match collection {
        "connections" => load_connections_on(conn),
        "sessions" => load_sessions_on(conn),
        "tasks" => load_tasks_on(conn),
        "operations" => load_operations_on(conn),
        "approvals" => load_approvals_on(conn),
        "audit" => load_audit_on(conn),
        _ => Ok(None),
    }
}

pub fn load_connections_on(conn: &Connection) -> StoreResult<Option<Value>> {
    let mut stmt = conn
        .prepare(
            "SELECT c.id, c.source_id, c.name, c.host, c.port, c.connection_type, c.device_type,
                    c.username, c.has_password, c.has_enable, c.snmp_json, c.snmp_prompted,
                    COALESCE(
                        c.last_connected_at,
                        (SELECT MAX(o.collected_at) FROM observations o
                         WHERE (c.source_id IS NOT NULL AND o.source_id = c.source_id)
                            OR o.device_name = c.name)
                    ) AS last_connected_at
             FROM connections c ORDER BY c.rowid ASC",
        )
        .map_err(|e| StoreError::sqlite(format!("Failed to prepare connections query: {e}")))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, i64>(8)? != 0,
                r.get::<_, i64>(9)? != 0,
                r.get::<_, Option<String>>(10)?,
                r.get::<_, i64>(11)? != 0,
                r.get::<_, Option<String>>(12)?,
            ))
        })
        .map_err(|e| StoreError::sqlite(format!("Failed to query connections: {e}")))?;
    let mut out = Vec::new();
    for row in rows {
        let (
            id,
            source_id,
            name,
            host,
            port,
            connection_type,
            device_type,
            username,
            has_password,
            has_enable,
            snmp_json,
            snmp_prompted,
            last_connected_at,
        ) = row.map_err(|e| StoreError::sqlite(format!("Failed to read connection row: {e}")))?;
        let snmp: Option<Value> = snmp_json
            .map(|s| serde_json::from_str(&s))
            .transpose()
            .map_err(|e| {
                StoreError::sqlite(format!("Failed to decode connection snmp metadata: {e}"))
            })?;
        out.push(json!({
            "id": id,
            "sourceID": source_id,
            "name": name,
            "host": host,
            "port": port,
            "connectionType": connection_type,
            "deviceType": device_type,
            "username": username,
            "hasPassword": has_password,
            "hasEnablePassword": has_enable,
            "snmp": snmp,
            "snmpPrompted": snmp_prompted,
            "lastConnectedAt": last_connected_at,
        }));
    }
    if out.is_empty() {
        Ok(None)
    } else {
        Ok(Some(Value::Array(out)))
    }
}

pub fn load_sessions_on(conn: &Connection) -> StoreResult<Option<Value>> {
    let mut sess_stmt = conn
        .prepare("SELECT id, title, is_active, updated_at_epoch FROM sessions ORDER BY rowid ASC")
        .map_err(|e| StoreError::sqlite(format!("Failed to prepare sessions query: {e}")))?;
    let sess_rows = sess_stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)? != 0,
                r.get::<_, f64>(3)?,
            ))
        })
        .map_err(|e| StoreError::sqlite(format!("Failed to query sessions: {e}")))?;
    let mut msg_stmt = conn
        .prepare("SELECT metadata_json FROM messages WHERE session_id = ?1 ORDER BY seq ASC")
        .map_err(|e| StoreError::sqlite(format!("Failed to prepare messages query: {e}")))?;
    let mut sessions = Vec::new();
    let mut active_id: Option<String> = None;
    for row in sess_rows {
        let (id, title, is_active, updated_at_epoch) =
            row.map_err(|e| StoreError::sqlite(format!("Failed to read session row: {e}")))?;
        if is_active {
            active_id = Some(id.clone());
        }
        let msg_rows = msg_stmt
            .query_map(params![id], |r| r.get::<_, Option<String>>(0))
            .map_err(|e| {
                StoreError::sqlite(format!("Failed to query messages for session '{id}': {e}"))
            })?;
        let mut messages = Vec::new();
        for msg_row in msg_rows {
            if let Some(meta) = msg_row
                .map_err(|e| StoreError::sqlite(format!("Failed to read message row: {e}")))?
            {
                let decoded: Value = serde_json::from_str(&meta).map_err(|e| {
                    StoreError::sqlite(format!("Failed to decode message metadata: {e}"))
                })?;
                messages.push(decoded);
            }
        }
        sessions.push(json!({
            "id": id,
            "title": title,
            "messages": messages,
            "updatedAt": updated_at_epoch,
        }));
    }
    if sessions.is_empty() {
        Ok(None)
    } else {
        Ok(Some(json!({
            "sessions": sessions,
            "activeSessionID": active_id,
        })))
    }
}

pub fn load_tasks_on(conn: &Connection) -> StoreResult<Option<Value>> {
    let mut stmt = conn
        .prepare("SELECT bucket, raw_id, record_json FROM tasks ORDER BY rowid ASC")
        .map_err(|e| StoreError::sqlite(format!("Failed to prepare tasks query: {e}")))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
            ))
        })
        .map_err(|e| StoreError::sqlite(format!("Failed to query tasks: {e}")))?;
    let mut root = serde_json::Map::new();
    for row in rows {
        let (bucket, raw_id, record_json) =
            row.map_err(|e| StoreError::sqlite(format!("Failed to read task row: {e}")))?;
        let Some(record_json) = record_json else {
            continue;
        };
        let entry: Value = serde_json::from_str(&record_json).map_err(|e| {
            StoreError::sqlite(format!(
                "Failed to decode task record '{bucket}:{raw_id}': {e}"
            ))
        })?;
        let bucket_map = root
            .entry(bucket)
            .or_insert_with(|| Value::Object(serde_json::Map::new()));
        if let Some(map) = bucket_map.as_object_mut() {
            map.insert(raw_id, entry);
        }
    }
    if root.is_empty() {
        Ok(None)
    } else {
        Ok(Some(Value::Object(root)))
    }
}

pub fn load_operations_on(conn: &Connection) -> StoreResult<Option<Value>> {
    let mut stmt = conn
        .prepare("SELECT id, plan_json FROM operations ORDER BY updated_at ASC, id ASC")
        .map_err(|e| StoreError::sqlite(format!("Failed to prepare operations query: {e}")))?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(|e| StoreError::sqlite(format!("Failed to query operations: {e}")))?;
    let mut map = serde_json::Map::new();
    for row in rows {
        let (id, plan_json) =
            row.map_err(|e| StoreError::sqlite(format!("Failed to read operation row: {e}")))?;
        let plan: Value = serde_json::from_str(&plan_json).map_err(|e| {
            StoreError::sqlite(format!("Failed to decode operation plan '{id}': {e}"))
        })?;
        map.insert(id, plan);
    }
    if map.is_empty() {
        Ok(None)
    } else {
        Ok(Some(Value::Object(map)))
    }
}

pub fn load_approvals_on(conn: &Connection) -> StoreResult<Option<Value>> {
    let mut stmt = conn
        .prepare("SELECT operation_id, plan_hash, status FROM approvals ORDER BY operation_id ASC")
        .map_err(|e| StoreError::sqlite(format!("Failed to prepare approvals query: {e}")))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(|e| StoreError::sqlite(format!("Failed to query approvals: {e}")))?;
    let mut map = serde_json::Map::new();
    for row in rows {
        let (op_id, plan_hash, status) =
            row.map_err(|e| StoreError::sqlite(format!("Failed to read approval row: {e}")))?;
        map.insert(op_id, json!({ "plan_hash": plan_hash, "status": status }));
    }
    if map.is_empty() {
        Ok(None)
    } else {
        Ok(Some(Value::Object(map)))
    }
}

pub fn load_audit_on(conn: &Connection) -> StoreResult<Option<Value>> {
    let mut stmt = conn
        .prepare("SELECT payload_json FROM audit_logs ORDER BY rowid ASC")
        .map_err(|e| StoreError::sqlite(format!("Failed to prepare audit_logs query: {e}")))?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| StoreError::sqlite(format!("Failed to query audit_logs: {e}")))?;
    let mut records = Vec::new();
    for row in rows {
        let payload_json =
            row.map_err(|e| StoreError::sqlite(format!("Failed to read audit_logs row: {e}")))?;
        let record: Value = serde_json::from_str(&payload_json)
            .map_err(|e| StoreError::sqlite(format!("Failed to decode audit_logs payload: {e}")))?;
        records.push(record);
    }
    if records.is_empty() {
        Ok(None)
    } else {
        Ok(Some(Value::Array(records)))
    }
}

/// Returns row counts for all normalized v2 application tables (for tests/diagnostics).
pub fn normalized_table_counts(conn: &Connection) -> StoreResult<Value> {
    let tables = [
        "connections",
        "sessions",
        "messages",
        "tasks",
        "task_events",
        "operations",
        "approvals",
        "audit_logs",
    ];
    let mut map = serde_json::Map::new();
    for table in tables {
        let count: i64 = conn
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .map_err(|e| StoreError::sqlite(format!("Failed to count rows in {table}: {e}")))?;
        map.insert(table.into(), json!(count));
    }
    Ok(Value::Object(map))
}
