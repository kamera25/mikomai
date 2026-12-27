//! SQLite-backed MIB module and object storage.

use crate::SqliteStore;
use rusqlite::{params, OptionalExtension};

#[derive(Debug, Clone)]
pub struct StoredMibModule {
    pub name: String,
    pub vendor: String,
    pub source: String,
    pub license: String,
    pub object_count: usize,
}

#[derive(Debug, Clone)]
pub struct StoredMibObject {
    pub module: String,
    pub symbol: String,
    pub oid: String,
    pub syntax: String,
    pub access: String,
    pub description: String,
    pub vendor: String,
}

impl SqliteStore {
    pub fn has_mib_module(&self, name: &str) -> Result<bool, String> {
        self.with_conn(|conn| {
            let exists: Option<i64> = conn
                .query_row(
                    "SELECT 1 FROM mib_modules WHERE name = ?1 LIMIT 1",
                    params![name],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            Ok(exists.is_some())
        })
    }

    pub fn install_mib_module(
        &self,
        module: &StoredMibModule,
        objects: &[StoredMibObject],
    ) -> Result<(), String> {
        self.with_transaction(|conn| {
            conn.execute(
                "INSERT INTO mib_modules (name, vendor, source, license, object_count)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(name) DO UPDATE SET
                     vendor = excluded.vendor,
                     source = excluded.source,
                     license = excluded.license,
                     object_count = excluded.object_count",
                params![
                    module.name,
                    module.vendor,
                    module.source,
                    module.license,
                    objects.len() as i64,
                ],
            )
            .map_err(|e| format!("Failed to save MIB module: {e}"))?;
            conn.execute(
                "DELETE FROM mib_objects WHERE module = ?1",
                params![module.name],
            )
            .map_err(|e| format!("Failed to clear old MIB objects: {e}"))?;
            let mut stmt = conn
                .prepare(
                    "INSERT INTO mib_objects (module, symbol, oid, syntax, access, description, vendor)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                )
                .map_err(|e| e.to_string())?;
            for obj in objects {
                stmt.execute(params![
                    obj.module,
                    obj.symbol,
                    obj.oid,
                    obj.syntax,
                    obj.access,
                    obj.description,
                    obj.vendor,
                ])
                .map_err(|e| format!("Failed to insert MIB object: {e}"))?;
            }
            Ok(())
        })
    }

    pub fn delete_mib_module(&self, module_name: &str) -> Result<(), String> {
        self.with_transaction(|conn| {
            let source: Option<String> = conn
                .query_row(
                    "SELECT source FROM mib_modules WHERE name = ?1",
                    params![module_name],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            if source.as_deref() == Some("built-in") {
                return Err("Built-in の標準 MIB モジュールは削除できません。".into());
            }
            conn.execute(
                "DELETE FROM mib_objects WHERE module = ?1",
                params![module_name],
            )
            .map_err(|e| format!("Failed to delete MIB objects: {e}"))?;
            conn.execute(
                "DELETE FROM mib_modules WHERE name = ?1",
                params![module_name],
            )
            .map_err(|e| format!("Failed to delete MIB module: {e}"))?;
            Ok(())
        })
    }

    pub fn list_mib_modules(&self) -> Result<Vec<StoredMibModule>, String> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT name, vendor, source, license, object_count
                     FROM mib_modules
                     ORDER BY source ASC, name ASC",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| {
                    Ok(StoredMibModule {
                        name: r.get(0)?,
                        vendor: r.get(1)?,
                        source: r.get(2)?,
                        license: r.get(3)?,
                        object_count: r.get::<_, i64>(4)? as usize,
                    })
                })
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())
        })
    }

    pub fn load_all_mib_objects(&self) -> Result<Vec<StoredMibObject>, String> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT module, symbol, oid, syntax, access, description, vendor
                     FROM mib_objects",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| {
                    Ok(StoredMibObject {
                        module: r.get(0)?,
                        symbol: r.get(1)?,
                        oid: r.get(2)?,
                        syntax: r.get(3)?,
                        access: r.get(4)?,
                        description: r.get(5)?,
                        vendor: r.get(6)?,
                    })
                })
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())
        })
    }
}
