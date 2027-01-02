//! SQLite WAL-backed canonical local store for Mikomai.
//!
//! Cross-platform embedded SQLite (WAL + FTS5) persistence store for Mikomai.
//! SQLite WAL mode with `busy_timeout` natively supports safe
//! concurrent multi-process access from GUI, CLI, and background tasks on
//! macOS, Windows, and Linux.

pub mod app;
pub mod error;
pub mod fact_intent;
pub mod graph;
pub mod mib;
pub mod observation_analytics;
pub mod rag;

pub use rusqlite::{params, Connection};

use crate::error::{StoreError, StoreResult};
use chrono::Utc;
use rusqlite::OptionalExtension;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

const INITIAL_SCHEMA_SQL: &str = include_str!("../migrations/0001_initial.sql");
const NORMALIZED_APP_SQL: &str = include_str!("../migrations/0002_normalized_app.sql");
const COMPLETE_NORMALIZED_SQL: &str = include_str!("../migrations/0003_complete_normalized.sql");
const CONNECTION_LAST_CONNECTED_SQL: &str =
    include_str!("../migrations/0004_connection_last_connected.sql");
const GRAPH_EDGE_METADATA_SQL: &str = include_str!("../migrations/0005_graph_edge_metadata.sql");
const FACT_INTENT_STORE_SQL: &str = include_str!("../migrations/0006_fact_intent_store.sql");
const STRIP_LEGACY_SETTINGS_SQL: &str =
    include_str!("../migrations/0007_strip_legacy_settings_keys.sql");
const DROP_LEGACY_GRAPH_TABLES_SQL: &str =
    include_str!("../migrations/0008_drop_legacy_graph_tables.sql");
const SETTINGS_WATCHES_TABLES_SQL: &str =
    include_str!("../migrations/0009_settings_watches_tables.sql");
const MIGRATIONS: &[(i64, &str)] = &[
    (1, INITIAL_SCHEMA_SQL),
    (2, NORMALIZED_APP_SQL),
    (3, COMPLETE_NORMALIZED_SQL),
    (4, CONNECTION_LAST_CONNECTED_SQL),
    (5, GRAPH_EDGE_METADATA_SQL),
    (6, FACT_INTENT_STORE_SQL),
    (7, STRIP_LEGACY_SETTINGS_SQL),
    (8, DROP_LEGACY_GRAPH_TABLES_SQL),
    (9, SETTINGS_WATCHES_TABLES_SQL),
];

/// Thread-safe handle to a SQLite database opened in WAL mode.
///
/// Cloning shares the underlying connection mutex inside a single process;
/// separate processes open the same file and coordinate through SQLite WAL +
/// `busy_timeout` with zero custom IPC broker.
#[derive(Clone)]
pub struct SqliteStore {
    conn: Arc<Mutex<Connection>>,
    path: Option<PathBuf>,
}

impl SqliteStore {
    /// Open (or create) a persistent SQLite database at `path`.
    ///
    /// If `path` is an existing directory, the database file is placed at
    /// `path/mikomai.sqlite3` so callers that pass a store directory keep
    /// working cleanly. If `path` ends in `.sqlite3` or `.db` (or does not yet
    /// exist as a directory and has an extension), its parent directory is
    /// created and `path` itself is opened as the file.
    pub fn open(path: &Path) -> StoreResult<Self> {
        let db_file = resolve_db_file(path)?;
        if let Some(parent) = db_file.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| StoreError::io(format!("Failed to create SQLite directory: {e}")))?;
        }
        let conn = Connection::open(&db_file).map_err(|e| {
            StoreError::sqlite(format!(
                "Failed to open SQLite database {}: {e}",
                db_file.display()
            ))
        })?;
        configure_connection(&conn, true)?;
        migrate(&conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            path: Some(db_file),
        })
    }

    /// Open an isolated in-memory SQLite database (for fast unit/integration tests).
    pub fn in_memory() -> StoreResult<Self> {
        let conn = Connection::open_in_memory().map_err(|e| {
            StoreError::sqlite(format!("Failed to open in-memory SQLite database: {e}"))
        })?;
        configure_connection(&conn, false)?;
        migrate(&conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            path: None,
        })
    }

    pub fn db_path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn lock(&self) -> StoreResult<MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| StoreError::lock_poisoned("SQLite store connection lock is poisoned"))
    }

    /// Run a read or write closure directly against the connection.
    pub fn with_conn<T>(&self, f: impl FnOnce(&Connection) -> StoreResult<T>) -> StoreResult<T> {
        let guard = self.lock()?;
        f(&guard)
    }

    /// Run a closure inside an `IMMEDIATE` transaction for safe cross-process
    /// read-modify-write atomic updates, retrying boundedly on transient SQLite lock contention.
    pub fn with_transaction<T>(
        &self,
        f: impl FnOnce(&Connection) -> StoreResult<T>,
    ) -> StoreResult<T> {
        let mut guard = self.lock()?;
        const RETRY_DELAYS_MS: &[u64] = &[25, 50, 100, 200, 400, 800];
        let mut attempt = 0usize;
        let tx = loop {
            match guard.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate) {
                Ok(tx) => break tx,
                Err(e) if is_sqlite_busy(&e) && attempt < RETRY_DELAYS_MS.len() => {
                    std::thread::sleep(Duration::from_millis(RETRY_DELAYS_MS[attempt]));
                    attempt += 1;
                }
                Err(e) => {
                    return Err(StoreError::sqlite(format!(
                        "Failed to begin SQLite transaction: {e}"
                    )))
                }
            }
        };
        let outcome = f(&tx)?;
        tx.commit()
            .map_err(|e| StoreError::sqlite(format!("Failed to commit SQLite transaction: {e}")))?;
        Ok(outcome)
    }

    /// Load a JSON application document by collection name.
    pub fn load_document(&self, collection: &str) -> StoreResult<Option<Value>> {
        self.with_conn(|conn| load_document_on(conn, collection))
    }

    /// Atomically upsert a JSON application document by collection name.
    pub fn save_document(&self, collection: &str, value: &Value) -> StoreResult<()> {
        self.with_transaction(|conn| save_document_on(conn, collection, value))
    }

    /// Atomically persist `operations` and derived `approvals` in one transaction.
    pub fn commit_operation_state(&self, plans: &Value, approvals: &Value) -> StoreResult<()> {
        self.with_transaction(|conn| commit_operation_state_on(conn, plans, approvals))
    }

    /// Update `last_connected_at` for a saved connection without replacing the table.
    pub fn touch_connection_last_connected(&self, id: &str, timestamp: &str) -> StoreResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE connections SET last_connected_at = ?2 WHERE id = ?1",
                params![id, timestamp],
            )
            .map_err(|e| {
                StoreError::sqlite(format!(
                    "Failed to update last_connected_at for connection '{id}': {e}"
                ))
            })?;
            Ok(())
        })
    }

    /// Returns all user table names (useful for diagnostics & schema tests).
    pub fn table_names(&self) -> StoreResult<Vec<String>> {
        self.with_conn(|conn| {
            let mut stmt =
                conn.prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")?;
            let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }
}

fn singleton_table_for(collection: &str) -> StoreResult<&'static str> {
    match collection {
        "settings" => Ok("settings"),
        "scheduled_tasks" => Ok("scheduled_tasks"),
        "claims" => Ok("operation_claims"),
        _ => Err(StoreError::invalid_input(format!(
            "unsupported application collection: {collection}"
        ))),
    }
}

pub fn save_document_on(conn: &Connection, collection: &str, value: &Value) -> StoreResult<()> {
    if app::is_normalized_only_collection(collection) {
        return app::sync_collection_on(conn, collection, value);
    }
    let table = singleton_table_for(collection)?;
    let payload = serde_json::to_string(value)?;
    let now = Utc::now().to_rfc3339();
    let _ = load_document_on(conn, collection)?;
    conn.execute(
        &format!(
            "INSERT INTO {table} (id, schema_version, payload, updated_at)
             VALUES (1, 1, ?1, ?2)
             ON CONFLICT(id) DO UPDATE SET
                 schema_version = 1,
                 payload = excluded.payload,
                 updated_at = excluded.updated_at"
        ),
        params![payload, now],
    )
    .map_err(|e| StoreError::sqlite(format!("Failed to save document '{collection}': {e}")))?;
    app::sync_collection_on(conn, collection, value)?;
    Ok(())
}

pub fn commit_operation_state_on(
    conn: &Connection,
    plans: &Value,
    approvals: &Value,
) -> StoreResult<()> {
    app::sync_operations_on(conn, plans, approvals)
}

pub fn load_document_on(conn: &Connection, collection: &str) -> StoreResult<Option<Value>> {
    if app::is_normalized_only_collection(collection) {
        return app::load_normalized_collection_on(conn, collection);
    }
    let table = singleton_table_for(collection)?;
    let row: Option<(i64, String)> = conn
        .query_row(
            &format!("SELECT schema_version, payload FROM {table} WHERE id = 1"),
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|e| StoreError::sqlite(format!("Failed to load document '{collection}': {e}")))?;
    match row {
        None => Ok(None),
        Some((version, payload)) => {
            if version != 1 {
                return Err(StoreError::corrupt(format!(
                    "unsupported {collection} schema version {version}"
                )));
            }
            serde_json::from_str(&payload).map(Some).map_err(|e| {
                StoreError::sqlite(format!("Failed to decode document '{collection}': {e}"))
            })
        }
    }
}

fn resolve_db_file(path: &Path) -> StoreResult<PathBuf> {
    if path.exists() && path.is_file() {
        // Explicit check: if caller passes a plain file that is NOT sqlite when
        // tests intentionally test "not a directory" failure, let SQLite reject it.
        return Ok(path.to_path_buf());
    }
    let has_sqlite_ext = matches!(
        path.extension().and_then(|e| e.to_str()),
        Some("sqlite" | "sqlite3" | "db")
    );
    if has_sqlite_ext {
        Ok(path.to_path_buf())
    } else {
        std::fs::create_dir_all(path)
            .map_err(|e| StoreError::io(format!("Failed to create SQLite directory: {e}")))?;
        Ok(path.join("mikomai.sqlite3"))
    }
}

fn is_sqlite_busy(err: &rusqlite::Error) -> bool {
    matches!(
        err,
        rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error {
                code: rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked,
                ..
            },
            _,
        )
    )
}

fn configure_connection(conn: &Connection, persistent: bool) -> StoreResult<()> {
    conn.busy_timeout(Duration::from_secs(30))
        .map_err(|e| StoreError::sqlite(format!("Failed to set SQLite busy_timeout: {e}")))?;
    conn.pragma_update(None, "foreign_keys", "ON")
        .map_err(|e| StoreError::sqlite(format!("Failed to enable SQLite foreign_keys: {e}")))?;
    if persistent {
        let current_mode: String = conn
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap_or_default();
        if !current_mode.eq_ignore_ascii_case("wal") {
            conn.pragma_update(None, "journal_mode", "WAL")
                .map_err(|e| {
                    StoreError::sqlite(format!("Failed to enable SQLite WAL mode: {e}"))
                })?;
        }
        conn.pragma_update(None, "synchronous", "NORMAL")
            .map_err(|e| {
                StoreError::sqlite(format!("Failed to set SQLite synchronous mode: {e}"))
            })?;
    }
    Ok(())
}

fn migrate(conn: &Connection) -> StoreResult<()> {
    let has_migrations_table: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'schema_migrations')",
            [],
            |r| r.get(0),
        )
        .map_err(|e| StoreError::sqlite(format!("Failed to inspect sqlite_master: {e}")))?;
    if !has_migrations_table {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL) STRICT;",
        )
        .map_err(|e| StoreError::sqlite(format!("Failed to initialize schema_migrations: {e}")))?;
    }
    for &(version, sql) in MIGRATIONS {
        let existing: Option<i64> = conn
            .query_row(
                "SELECT version FROM schema_migrations WHERE version = ?1",
                params![version],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| StoreError::sqlite(format!("Failed to read schema_migrations: {e}")))?;
        if existing.is_none() {
            conn.execute_batch(sql).map_err(|e| {
                StoreError::sqlite(format!("Failed to apply SQLite migration v{version}: {e}"))
            })?;
            let now = Utc::now().to_rfc3339();
            conn.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
                params![version, now],
            )
            .map_err(|e| {
                StoreError::sqlite(format!("Failed to record schema migration v{version}: {e}"))
            })?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn in_memory_store_roundtrips_documents_and_fts5() {
        let store = SqliteStore::in_memory().unwrap();
        let tables = store.table_names().unwrap();
        assert!(tables.iter().any(|t| t == "settings"));
        assert!(tables.iter().any(|t| t == "scheduled_tasks"));
        assert!(tables.iter().any(|t| t == "operation_claims"));
        assert!(!tables.iter().any(|t| t == "app_documents"));
        assert!(tables.iter().any(|t| t == "rag_chunks_fts"));

        store
            .save_document("settings", &json!({"temperature": 0.0}))
            .unwrap();
        assert_eq!(
            store.load_document("settings").unwrap(),
            Some(json!({"temperature": 0.0}))
        );
    }

    #[test]
    fn wal_store_supports_concurrent_multi_handle_access() {
        let dir = std::env::temp_dir().join(format!("mikomai-sqlite-wal-{}", uuid::Uuid::new_v4()));
        let a = SqliteStore::open(&dir).unwrap();
        let b = SqliteStore::open(&dir).unwrap();

        a.save_document("settings", &json!({"owner": "desktop"}))
            .unwrap();
        assert_eq!(
            b.load_document("settings").unwrap().unwrap()["owner"],
            "desktop"
        );
        b.save_document("settings", &json!({"owner": "cli"}))
            .unwrap();
        assert_eq!(
            a.load_document("settings").unwrap().unwrap()["owner"],
            "cli"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn non_directory_corrupt_file_is_rejected() {
        let path =
            std::env::temp_dir().join(format!("mikomai-sqlite-bad-{}", uuid::Uuid::new_v4()));
        std::fs::write(&path, "not a sqlite database").unwrap();
        let res = SqliteStore::open(&path);
        assert!(res.is_err());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn wal_reopen_and_transaction_tolerate_brief_concurrent_write_lock() {
        let dir =
            std::env::temp_dir().join(format!("mikomai-sqlite-busy-{}", uuid::Uuid::new_v4()));
        let holder = SqliteStore::open(&dir).unwrap();
        let dir_clone = dir.clone();

        let guard = holder.lock().unwrap();
        guard.execute_batch("BEGIN IMMEDIATE;").unwrap();

        let waiter = std::thread::spawn(move || {
            let other = SqliteStore::open(&dir_clone).unwrap();
            other
                .save_document("settings", &json!({"concurrent": true}))
                .unwrap();
            other
        });

        std::thread::sleep(Duration::from_millis(120));
        guard.execute_batch("COMMIT;").unwrap();
        drop(guard);

        let other = waiter.join().unwrap();
        assert_eq!(
            other.load_document("settings").unwrap().unwrap()["concurrent"],
            true
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
