//! SQLite-backed MIB-DB (stores both built-in standard IETF/IANA MIBs and user-dropped vendor MIBs).

use super::PortableGraph;
use crate::error::AdapterResult;
use mikomai_core::mib::{builtin_mib_modules, MibModuleRecord, MibObjectRecord};
use mikomai_store::mib::{StoredMibModule, StoredMibObject};

impl PortableGraph {
    /// Idempotently seed license-safe built-in standard MIBs into SQLite.
    pub async fn seed_builtin_mibs(&self) -> AdapterResult<usize> {
        let mut seeded = 0usize;
        for (module, objects) in builtin_mib_modules() {
            if !self.store.has_mib_module(&module.name)? {
                self.install_mib_module(&module, &objects).await?;
                seeded += 1;
            }
        }
        Ok(seeded)
    }

    /// Upsert a MIB module and all its parsed OID object definitions into SQLite.
    pub async fn install_mib_module(
        &self,
        module: &MibModuleRecord,
        objects: &[MibObjectRecord],
    ) -> AdapterResult<()> {
        let stored_mod = StoredMibModule {
            name: module.name.clone(),
            vendor: module.vendor.clone(),
            source: module.source.clone(),
            license: module.license.clone(),
            object_count: objects.len(),
        };
        let stored_objs: Vec<StoredMibObject> = objects
            .iter()
            .map(|o| StoredMibObject {
                module: o.module.clone(),
                symbol: o.symbol.clone(),
                oid: o.oid.clone(),
                syntax: o.syntax.clone(),
                access: o.access.clone(),
                description: o.description.clone(),
                vendor: o.vendor.clone(),
            })
            .collect();
        self.store
            .install_mib_module(&stored_mod, &stored_objs)
            .map_err(Into::into)
    }

    /// Delete a user-installed MIB module and its objects. Built-in modules cannot be deleted.
    pub async fn delete_mib_module(&self, module_name: &str) -> AdapterResult<()> {
        self.store
            .delete_mib_module(module_name)
            .map_err(Into::into)
    }

    /// List all installed MIB modules (built-in and user-dropped).
    pub async fn list_mib_modules(&self) -> AdapterResult<Vec<MibModuleRecord>> {
        Ok(self
            .store
            .list_mib_modules()?
            .into_iter()
            .map(|m| MibModuleRecord {
                name: m.name,
                vendor: m.vendor,
                source: m.source,
                license: m.license,
                object_count: m.object_count,
            })
            .collect())
    }

    /// Load all MIB objects from SQLite for symbol resolution and OID translation.
    pub async fn load_all_mib_objects(&self) -> AdapterResult<Vec<MibObjectRecord>> {
        Ok(self
            .store
            .load_all_mib_objects()?
            .into_iter()
            .map(|o| MibObjectRecord {
                module: o.module,
                symbol: o.symbol,
                oid: o.oid,
                syntax: o.syntax,
                access: o.access,
                description: o.description,
                vendor: o.vendor,
            })
            .collect())
    }

    /// Search MIB objects by OID prefix or symbol/description substring.
    pub async fn search_mib_objects(
        &self,
        query: &str,
        limit: usize,
    ) -> AdapterResult<Vec<MibObjectRecord>> {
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
