//! SQLite WAL-backed canonical local store for Mikomai.
//!
//! Replaces the previous SurrealDB/RocksDB embedded database and its Unix-only
//! socket broker. SQLite WAL mode with `busy_timeout` natively supports safe
//! concurrent multi-process access from GUI, CLI, and background tasks on
//! macOS, Windows, and Linux.

pub mod graph;
pub mod mib;
pub mod rag;

pub use rusqlite::Connection;

use chrono::Utc;
use rusqlite::{params, OptionalExtension};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

const INITIAL_SCHEMA_SQL: &str = include_str!("../migrations/0001_initial.sql");
const NORMALIZED_APP_SQL: &str = include_str!("../migrations/0002_normalized_app.sql");
const MIGRATIONS: &[(i64, &str)] = &[(1, INITIAL_SCHEMA_SQL), (2, NORMALIZED_APP_SQL)];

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
    pub fn open(path: &Path) -> Result<Self, String> {
        let db_file = resolve_db_file(path)?;
        if let Some(parent) = db_file.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create SQLite directory: {e}"))?;
        }
        let conn = Connection::open(&db_file)
            .map_err(|e| format!("Failed to open SQLite database {}: {e}", db_file.display()))?;
        configure_connection(&conn, true)?;
        migrate(&conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            path: Some(db_file),
        })
    }

    /// Open an isolated in-memory SQLite database (for fast unit/integration tests).
    pub fn in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory()
            .map_err(|e| format!("Failed to open in-memory SQLite database: {e}"))?;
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

    pub fn lock(&self) -> Result<MutexGuard<'_, Connection>, String> {
        self.conn
            .lock()
            .map_err(|_| "SQLite store connection lock is poisoned".to_string())
    }

    /// Run a read or write closure directly against the connection.
    pub fn with_conn<T>(
        &self,
        f: impl FnOnce(&Connection) -> Result<T, String>,
    ) -> Result<T, String> {
        let guard = self.lock()?;
        f(&guard)
    }

    /// Run a closure inside an `IMMEDIATE` transaction for safe cross-process
    /// read-modify-write atomic updates.
    pub fn with_transaction<T>(
        &self,
        f: impl FnOnce(&Connection) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut guard = self.lock()?;
        let tx = guard
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| format!("Failed to begin SQLite transaction: {e}"))?;
        let outcome = f(&tx)?;
        tx.commit()
            .map_err(|e| format!("Failed to commit SQLite transaction: {e}"))?;
        Ok(outcome)
    }

    /// Load a JSON application document by collection name.
    pub fn load_document(&self, collection: &str) -> Result<Option<Value>, String> {
        self.with_conn(|conn| load_document_on(conn, collection))
    }

    /// Atomically upsert a JSON application document by collection name.
    pub fn save_document(&self, collection: &str, value: &Value) -> Result<(), String> {
        let payload = serde_json::to_string(value).map_err(|e| e.to_string())?;
        let now = Utc::now().to_rfc3339();
        self.with_transaction(|conn| {
            // Preserve newer schema safety check.
            let _ = load_document_on(conn, collection)?;
            conn.execute(
                "INSERT INTO app_documents (collection, schema_version, payload, updated_at)
                 VALUES (?1, 1, ?2, ?3)
                 ON CONFLICT(collection) DO UPDATE SET
                     schema_version = 1,
                     payload = excluded.payload,
                     updated_at = excluded.updated_at",
                params![collection, payload, now],
            )
            .map_err(|e| format!("Failed to save document '{collection}': {e}"))?;
            Ok(())
        })
    }

    /// Atomically persist `operations` and derived `approvals` in one transaction.
    pub fn commit_operation_state(&self, plans: &Value, approvals: &Value) -> Result<(), String> {
        let plans_json = serde_json::to_string(plans).map_err(|e| e.to_string())?;
        let approvals_json = serde_json::to_string(approvals).map_err(|e| e.to_string())?;
        let now = Utc::now().to_rfc3339();
        self.with_transaction(|conn| {
            let _ = load_document_on(conn, "approvals")?;
            conn.execute(
                "INSERT INTO app_documents (collection, schema_version, payload, updated_at)
                 VALUES ('operations', 1, ?1, ?2)
                 ON CONFLICT(collection) DO UPDATE SET
                     schema_version = 1,
                     payload = excluded.payload,
                     updated_at = excluded.updated_at",
                params![plans_json, now],
            )
            .map_err(|e| format!("Failed to save operations state: {e}"))?;
            conn.execute(
                "INSERT INTO app_documents (collection, schema_version, payload, updated_at)
                 VALUES ('approvals', 1, ?1, ?2)
                 ON CONFLICT(collection) DO UPDATE SET
                     schema_version = 1,
                     payload = excluded.payload,
                     updated_at = excluded.updated_at",
                params![approvals_json, now],
            )
            .map_err(|e| format!("Failed to save approvals state: {e}"))?;
            Ok(())
        })
    }

    /// Returns all user table names (useful for diagnostics & schema tests).
    pub fn table_names(&self) -> Result<Vec<String>, String> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())
        })
    }
}

pub fn save_document_on(conn: &Connection, collection: &str, value: &Value) -> Result<(), String> {
    let payload = serde_json::to_string(value).map_err(|e| e.to_string())?;
    let now = Utc::now().to_rfc3339();
    let _ = load_document_on(conn, collection)?;
    conn.execute(
        "INSERT INTO app_documents (collection, schema_version, payload, updated_at)
         VALUES (?1, 1, ?2, ?3)
         ON CONFLICT(collection) DO UPDATE SET
             schema_version = 1,
             payload = excluded.payload,
             updated_at = excluded.updated_at",
        params![collection, payload, now],
    )
    .map_err(|e| format!("Failed to save document '{collection}': {e}"))?;
    Ok(())
}

pub fn commit_operation_state_on(
    conn: &Connection,
    plans: &Value,
    approvals: &Value,
) -> Result<(), String> {
    let _ = load_document_on(conn, "approvals")?;
    let plans_json = serde_json::to_string(plans).map_err(|e| e.to_string())?;
    let approvals_json = serde_json::to_string(approvals).map_err(|e| e.to_string())?;
    let now = Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO app_documents (collection, schema_version, payload, updated_at)
         VALUES ('operations', 1, ?1, ?2)
         ON CONFLICT(collection) DO UPDATE SET
             schema_version = 1,
             payload = excluded.payload,
             updated_at = excluded.updated_at",
        params![plans_json, now],
    )
    .map_err(|e| format!("Failed to save operations state: {e}"))?;
    conn.execute(
        "INSERT INTO app_documents (collection, schema_version, payload, updated_at)
         VALUES ('approvals', 1, ?1, ?2)
         ON CONFLICT(collection) DO UPDATE SET
             schema_version = 1,
             payload = excluded.payload,
             updated_at = excluded.updated_at",
        params![approvals_json, now],
    )
    .map_err(|e| format!("Failed to save approvals state: {e}"))?;
    Ok(())
}

pub fn load_document_on(conn: &Connection, collection: &str) -> Result<Option<Value>, String> {
    let row: Option<(i64, String)> = conn
        .query_row(
            "SELECT schema_version, payload FROM app_documents WHERE collection = ?1",
            params![collection],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|e| format!("Failed to load document '{collection}': {e}"))?;
    match row {
        None => Ok(None),
        Some((version, payload)) => {
            if version != 1 {
                return Err(format!("unsupported {collection} schema version {version}"));
            }
            serde_json::from_str(&payload)
                .map(Some)
                .map_err(|e| format!("Failed to decode document '{collection}': {e}"))
        }
    }
}

fn resolve_db_file(path: &Path) -> Result<PathBuf, String> {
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
            .map_err(|e| format!("Failed to create SQLite directory: {e}"))?;
        Ok(path.join("mikomai.sqlite3"))
    }
}

fn configure_connection(conn: &Connection, persistent: bool) -> Result<(), String> {
    conn.busy_timeout(Duration::from_secs(10))
        .map_err(|e| format!("Failed to set SQLite busy_timeout: {e}"))?;
    conn.pragma_update(None, "foreign_keys", "ON")
        .map_err(|e| format!("Failed to enable SQLite foreign_keys: {e}"))?;
    if persistent {
        conn.pragma_update(None, "journal_mode", "WAL")
            .map_err(|e| format!("Failed to enable SQLite WAL mode: {e}"))?;
        conn.pragma_update(None, "synchronous", "NORMAL")
            .map_err(|e| format!("Failed to set SQLite synchronous mode: {e}"))?;
    }
    Ok(())
}

fn migrate(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL);",
    )
    .map_err(|e| format!("Failed to initialize schema_migrations: {e}"))?;
    for &(version, sql) in MIGRATIONS {
        let existing: Option<i64> = conn
            .query_row(
                "SELECT version FROM schema_migrations WHERE version = ?1",
                params![version],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| format!("Failed to read schema_migrations: {e}"))?;
        if existing.is_none() {
            conn.execute_batch(sql)
                .map_err(|e| format!("Failed to apply SQLite migration v{version}: {e}"))?;
            let now = Utc::now().to_rfc3339();
            conn.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
                params![version, now],
            )
            .map_err(|e| format!("Failed to record schema migration v{version}: {e}"))?;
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
        assert!(tables.iter().any(|t| t == "app_documents"));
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
}
