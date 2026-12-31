//! Lane-routed `intents` task queue persistence.

use super::types::{IntentLane, IntentRow, IntentStatus};
use crate::error::{StoreError, StoreResult};
use crate::SqliteStore;
use rusqlite::{params, Connection, OptionalExtension};

impl SqliteStore {
    pub fn enqueue_intent(&self, row: &IntentRow) -> StoreResult<()> {
        self.with_conn(|conn| insert_intent_on(conn, row))
    }

    pub fn enqueue_intents(&self, rows: &[IntentRow]) -> StoreResult<()> {
        self.with_transaction(|conn| {
            for row in rows {
                insert_intent_on(conn, row)?;
            }
            Ok(())
        })
    }

    pub fn get_intent(&self, intent_id: &str) -> StoreResult<Option<IntentRow>> {
        self.with_conn(|conn| {
            let row = conn
                .query_row(
                    "SELECT intent_id, run_id, lane, tool_kind, device_id, params_json,
                            status, result_fact_ids_json, error_summary, created_at, finished_at
                     FROM intents WHERE intent_id = ?1",
                    params![intent_id],
                    |r| Ok(decode_intent_row(r)),
                )
                .optional()?;
            row.transpose()
        })
    }

    pub fn list_intents_for_run(
        &self,
        run_id: &str,
        status: Option<IntentStatus>,
    ) -> StoreResult<Vec<IntentRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT intent_id, run_id, lane, tool_kind, device_id, params_json,
                        status, result_fact_ids_json, error_summary, created_at, finished_at
                 FROM intents
                 WHERE run_id = ?1
                   AND (?2 IS NULL OR status = ?2)
                 ORDER BY created_at ASC, intent_id ASC",
            )?;
            let status_str = status.map(|s| s.as_str());
            let mut rows = stmt.query(params![run_id, status_str])?;
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                out.push(decode_intent_row(row)?);
            }
            Ok(out)
        })
    }

    pub fn list_recent_intents(&self, limit: usize) -> StoreResult<Vec<IntentRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT intent_id, run_id, lane, tool_kind, device_id, params_json,
                        status, result_fact_ids_json, error_summary, created_at, finished_at
                 FROM intents
                 ORDER BY created_at DESC, intent_id DESC
                 LIMIT ?1",
            )?;
            let mut rows = stmt.query(params![limit as i64])?;
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                out.push(decode_intent_row(row)?);
            }
            Ok(out)
        })
    }

    pub fn update_intent_status(
        &self,
        intent_id: &str,
        status: IntentStatus,
        result_fact_ids: &[String],
        error_summary: Option<&str>,
        finished_at: Option<&str>,
    ) -> StoreResult<()> {
        let result_fact_ids_json = serde_json::to_string(result_fact_ids)?;
        self.with_conn(|conn| {
            let changed = conn.execute(
                "UPDATE intents
                 SET status = ?2, result_fact_ids_json = ?3, error_summary = ?4, finished_at = ?5
                 WHERE intent_id = ?1",
                params![
                    intent_id,
                    status.as_str(),
                    result_fact_ids_json,
                    error_summary,
                    finished_at
                ],
            )?;
            if changed == 0 {
                return Err(StoreError::not_found(format!(
                    "intent '{intent_id}' not found"
                )));
            }
            Ok(())
        })
    }
}

fn insert_intent_on(conn: &Connection, row: &IntentRow) -> StoreResult<()> {
    let result_fact_ids_json = serde_json::to_string(&row.result_fact_ids)?;
    conn.execute(
        "INSERT INTO intents (
            intent_id, run_id, lane, tool_kind, device_id, params_json,
            status, result_fact_ids_json, error_summary, created_at, finished_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            row.intent_id,
            row.run_id,
            row.lane.as_str(),
            row.tool_kind,
            row.device_id,
            row.params_json,
            row.status.as_str(),
            result_fact_ids_json,
            row.error_summary,
            row.created_at,
            row.finished_at,
        ],
    )
    .map_err(|e| StoreError::sqlite(format!("Failed to insert intent: {e}")))?;
    Ok(())
}

fn decode_intent_row(row: &rusqlite::Row<'_>) -> StoreResult<IntentRow> {
    let lane_raw: String = row.get(2)?;
    let status_raw: String = row.get(6)?;
    let result_ids_json: String = row.get(7)?;
    let result_fact_ids: Vec<String> = serde_json::from_str(&result_ids_json)?;
    Ok(IntentRow {
        intent_id: row.get(0)?,
        run_id: row.get(1)?,
        lane: IntentLane::from_db(&lane_raw)?,
        tool_kind: row.get(3)?,
        device_id: row.get(4)?,
        params_json: row.get(5)?,
        status: IntentStatus::from_db(&status_raw)?,
        result_fact_ids,
        error_summary: row.get(8)?,
        created_at: row.get(9)?,
        finished_at: row.get(10)?,
    })
}
