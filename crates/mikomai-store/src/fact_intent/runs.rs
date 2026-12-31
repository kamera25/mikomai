//! Persistence for mission `runs` rows.

use super::types::{RunRow, RunStatus};
use crate::error::{StoreError, StoreResult};
use crate::SqliteStore;
use rusqlite::{params, OptionalExtension};

impl SqliteStore {
    pub fn create_run(&self, row: &RunRow) -> StoreResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO runs (
                    run_id, session_id, user_prompt, status, step_count, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    row.run_id,
                    row.session_id,
                    row.user_prompt,
                    row.status.as_str(),
                    row.step_count,
                    row.created_at,
                    row.updated_at,
                ],
            )
            .map_err(|e| StoreError::sqlite(format!("Failed to create run: {e}")))?;
            Ok(())
        })
    }

    pub fn get_run(&self, run_id: &str) -> StoreResult<Option<RunRow>> {
        self.with_conn(|conn| {
            let row = conn
                .query_row(
                    "SELECT run_id, session_id, user_prompt, status, step_count, created_at, updated_at
                     FROM runs WHERE run_id = ?1",
                    params![run_id],
                    |r| Ok(decode_run_row(r)),
                )
                .optional()?;
            row.transpose()
        })
    }

    pub fn update_run_status(
        &self,
        run_id: &str,
        status: RunStatus,
        step_count: i64,
        updated_at: &str,
    ) -> StoreResult<()> {
        self.with_conn(|conn| {
            let changed = conn.execute(
                "UPDATE runs SET status = ?2, step_count = ?3, updated_at = ?4 WHERE run_id = ?1",
                params![run_id, status.as_str(), step_count, updated_at],
            )?;
            if changed == 0 {
                return Err(StoreError::not_found(format!("run '{run_id}' not found")));
            }
            Ok(())
        })
    }

    pub fn list_runs_for_session(
        &self,
        session_id: &str,
        limit: usize,
    ) -> StoreResult<Vec<RunRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT run_id, session_id, user_prompt, status, step_count, created_at, updated_at
                 FROM runs
                 WHERE session_id = ?1
                 ORDER BY created_at DESC, run_id DESC
                 LIMIT ?2",
            )?;
            let mut rows = stmt.query(params![session_id, limit as i64])?;
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                out.push(decode_run_row(row)?);
            }
            Ok(out)
        })
    }

    pub fn list_recent_runs(&self, limit: usize) -> StoreResult<Vec<RunRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT run_id, session_id, user_prompt, status, step_count, created_at, updated_at
                 FROM runs
                 ORDER BY created_at DESC, run_id DESC
                 LIMIT ?1",
            )?;
            let mut rows = stmt.query(params![limit as i64])?;
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                out.push(decode_run_row(row)?);
            }
            Ok(out)
        })
    }
}

fn decode_run_row(row: &rusqlite::Row<'_>) -> StoreResult<RunRow> {
    let status_raw: String = row.get(3)?;
    Ok(RunRow {
        run_id: row.get(0)?,
        session_id: row.get(1)?,
        user_prompt: row.get(2)?,
        status: RunStatus::from_db(&status_raw)?,
        step_count: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
    })
}
