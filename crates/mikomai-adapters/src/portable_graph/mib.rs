//! SurrealDB-backed MIB-DB (stores both built-in standard IETF/IANA MIBs and user-dropped vendor MIBs).

use super::PortableGraph;
use mikomai_core::graph_identity::record_key;
use mikomai_core::mib::{builtin_mib_modules, MibModuleRecord, MibObjectRecord};
use serde_json::{json, Value};

impl PortableGraph {
    /// Idempotently seed license-safe built-in standard MIBs into SurrealDB.
    pub async fn seed_builtin_mibs(&self) -> Result<usize, String> {
        let mut seeded = 0usize;
        for (module, objects) in builtin_mib_modules() {
            let key = record_key(&format!("mib_module:{}", module.name));
            let existing: Vec<Value> = self
                .db
                .query("SELECT name FROM type::record('mib_module', $id);")
                .bind(("id", key))
                .await
                .map_err(|e| e.to_string())?
                .take(0)
                .map_err(|e| e.to_string())?;
            if existing.is_empty() {
                self.install_mib_module(&module, &objects).await?;
                seeded += 1;
            }
        }
        Ok(seeded)
    }

    /// Upsert a MIB module and all its parsed OID object definitions into SurrealDB.
    pub async fn install_mib_module(
        &self,
        module: &MibModuleRecord,
        objects: &[MibObjectRecord],
    ) -> Result<(), String> {
        let mod_key = record_key(&format!("mib_module:{}", module.name));
        self.upsert(
            "mib_module",
            &mod_key,
            json!({
                "name": module.name,
                "vendor": module.vendor,
                "source": module.source,
                "license": module.license,
                "object_count": objects.len(),
            }),
        )
        .await?;

        // Replace prior objects for this module so re-installing updates cleanly.
        self.db
            .query("DELETE mib_object WHERE module = $module;")
            .bind(("module", module.name.clone()))
            .await
            .map_err(|e| format!("Failed to clear old MIB objects: {e}"))?
            .check()
            .map_err(|e| format!("Failed to clear old MIB objects: {e}"))?;

        for obj in objects {
            let obj_key = record_key(&format!("mib_object:{}:{}", obj.module, obj.symbol));
            self.upsert(
                "mib_object",
                &obj_key,
                json!({
                    "module": obj.module,
                    "symbol": obj.symbol,
                    "oid": obj.oid,
                    "syntax": obj.syntax,
                    "access": obj.access,
                    "description": obj.description,
                    "vendor": obj.vendor,
                }),
            )
            .await?;
        }
        Ok(())
    }

    /// Delete a user-installed MIB module and its objects. Built-in modules cannot be deleted.
    pub async fn delete_mib_module(&self, module_name: &str) -> Result<(), String> {
        let mod_key = record_key(&format!("mib_module:{module_name}"));
        let rows: Vec<Value> = self
            .db
            .query("SELECT source FROM type::record('mib_module', $id);")
            .bind(("id", mod_key.clone()))
            .await
            .map_err(|e| e.to_string())?
            .take(0)
            .map_err(|e| e.to_string())?;
        if let Some(first) = rows.first() {
            if first["source"].as_str() == Some("built-in") {
                return Err("Built-in の標準 MIB モジュールは削除できません。".into());
            }
        }
        self.db
            .query("DELETE mib_object WHERE module = $module; DELETE type::record('mib_module', $id);")
            .bind(("module", module_name.to_owned()))
            .bind(("id", mod_key))
            .await
            .map_err(|e| format!("Failed to delete MIB module: {e}"))?
            .check()
            .map_err(|e| format!("Failed to delete MIB module: {e}"))?;
        Ok(())
    }

    /// List all installed MIB modules (built-in and user-dropped).
    pub async fn list_mib_modules(&self) -> Result<Vec<MibModuleRecord>, String> {
        let rows: Vec<Value> = self
            .db
            .query("SELECT name, vendor, source, license, object_count FROM mib_module ORDER BY source ASC, name ASC;")
            .await
            .map_err(|e| e.to_string())?
            .take(0)
            .map_err(|e| e.to_string())?;
        Ok(rows
            .into_iter()
            .filter_map(|v| {
                Some(MibModuleRecord {
                    name: v["name"].as_str()?.to_string(),
                    vendor: v["vendor"].as_str().unwrap_or("unknown").to_string(),
                    source: v["source"].as_str().unwrap_or("user").to_string(),
                    license: v["license"].as_str().unwrap_or("user-provided").to_string(),
                    object_count: v["object_count"].as_u64().unwrap_or(0) as usize,
                })
            })
            .collect())
    }

    /// Load all MIB objects from SurrealDB for symbol resolution and OID translation.
    pub async fn load_all_mib_objects(&self) -> Result<Vec<MibObjectRecord>, String> {
        let rows: Vec<Value> = self
            .db
            .query("SELECT module, symbol, oid, syntax, access, description, vendor FROM mib_object;")
            .await
            .map_err(|e| e.to_string())?
            .take(0)
            .map_err(|e| e.to_string())?;
        Ok(rows.into_iter().filter_map(value_to_mib_object).collect())
    }

    /// Search MIB objects by OID prefix or symbol/description substring.
    pub async fn search_mib_objects(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<MibObjectRecord>, String> {
        let q = query.trim().to_ascii_lowercase();
        let all = self.load_all_mib_objects().await?;
        let mut matches: Vec<MibObjectRecord> = if q.is_empty() {
            all
        } else {
            all.into_iter()
                .filter(|o| {
                    o.oid.contains(&q)
                        || o.symbol.to_ascii_lowercase().contains(&q)
                        || o.module.to_ascii_lowercase().contains(&q)
                        || o.description.to_ascii_lowercase().contains(&q)
                })
                .collect()
        };
        matches.truncate(limit.max(1));
        Ok(matches)
    }
}

fn value_to_mib_object(v: Value) -> Option<MibObjectRecord> {
    Some(MibObjectRecord {
        module: v["module"].as_str()?.to_string(),
        symbol: v["symbol"].as_str()?.to_string(),
        oid: v["oid"].as_str()?.to_string(),
        syntax: v["syntax"].as_str().unwrap_or("").to_string(),
        access: v["access"].as_str().unwrap_or("read-only").to_string(),
        description: v["description"].as_str().unwrap_or("").to_string(),
        vendor: v["vendor"].as_str().unwrap_or("standard").to_string(),
    })
}
