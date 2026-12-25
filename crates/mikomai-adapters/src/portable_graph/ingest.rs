use super::{rag::stable_rag_id, types::*, PortableGraph};
use crate::router_schema::{self, ROUTER_RESOURCES};
use chrono::{DateTime, Duration, Utc};
use mikomai_core::graph_identity::record_key;
use serde_json::{json, Value};

pub(super) fn json_array<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

impl PortableGraph {
    /// Persist a collected observation while preserving raw data, provenance,
    /// canonical output, and a device record compatible with the old graph.
    pub async fn ingest(&self, input: GraphIngestInput) -> Result<(), String> {
        #[cfg(unix)]
        if let Some(socket) = &self.remote {
            return socket.call("ingest", json!({"input":input})).await;
        }

        if input.device_name.trim().is_empty() || input.source_id.trim().is_empty() {
            return Err("Graph ingestion requires a device name and source ID".into());
        }
        if let Some(value) = &input.normalized {
            router_schema::validate_normalized(value)?;
        }
        // A retry/canonicalization update for the same source and collection
        // time replaces its raw observation instead of creating an ambiguous tie.
        let observation_id = stable_rag_id(&format!(
            "{}:{}:{}:{}",
            input.device_name,
            input.kind.as_str(),
            input.source_id,
            input.collected_at.to_rfc3339()
        ));
        self.upsert("observation", &observation_id, json!({
            "id":observation_id, "source_id":input.source_id, "device_name":input.device_name,
            "kind":input.kind.as_str(), "collected_at":input.collected_at.to_rfc3339(), "raw":input.raw,
            "normalized":input.normalized, "canonical":input.canonical, "evidence":input.evidence,
            "normalizer_version":input.normalizer_version
        })).await?;
        if let Some(normalized) = input.normalized.as_ref() {
            self.store_normalized(
                &input.device_name,
                normalized,
                &observation_id,
                input.collected_at,
            )
            .await?;
        }
        let key = record_key(&input.device_name);
        self.upsert(
            "device",
            &key,
            json!({"key":key,"name":input.device_name,
            "observation_id":observation_id,"observed_at":input.collected_at.to_rfc3339()}),
        )
        .await?;
        Ok(())
    }

    /// Resolve an observation ID without TTL refresh, collection or inference.
    pub async fn state_snapshot(
        &self,
        id: &str,
        device: &str,
        resource: &str,
        scope: &str,
    ) -> Result<Option<mikomai_core::network::state::StateSnapshot>, String> {
        #[cfg(unix)]
        if let Some(socket) = &self.remote {
            return socket
                .call(
                    "state_snapshot",
                    json!({"id":id,"device":device,"resource":resource,"scope":scope}),
                )
                .await;
        }
        crate::state::resource_shape(resource)?;
        if resource != "interfaces" && scope != "all" {
            return Err("Only interfaces support acquisition scopes".into());
        }
        let source = if resource == "interfaces" {
            format!("get_state.interfaces:{scope}")
        } else {
            String::new()
        };
        let response=self.db.query("SELECT record::id(id) AS snapshot_id, device_name, kind, source_id, collected_at, normalizer_version, canonical FROM observation WHERE device_name = $device AND kind = $resource AND ($source = '' OR source_id = $source) AND ($snapshot = 'latest' OR record::id(id) = $snapshot) ORDER BY collected_at DESC, snapshot_id ASC LIMIT 1;")
            .bind(("device",device.to_owned())).bind(("resource",resource.to_owned())).bind(("source",source)).bind(("snapshot",id.to_owned())).await.map_err(|e|e.to_string())?;
        let mut response = response.check().map_err(|e| e.to_string())?;
        let rows: Vec<Value> = response.take(0).map_err(|e| e.to_string())?;
        let Some(row) = rows.first() else {
            return Ok(None);
        };
        let text = |key: &str| {
            row[key]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("Invalid stored snapshot metadata: {key}"))
        };
        let canonical = row.get("canonical").filter(|v| !v.is_null()).cloned();
        let collected_at = text("collected_at")?;
        let timestamp = DateTime::parse_from_rfc3339(&collected_at)
            .map_err(|e| e.to_string())?
            .with_timezone(&Utc);
        // Existing collectors publish canonical data only after completeness validation.
        let known_normalizer = match resource {
            "interfaces" => text("normalizer_version")? == "interface-constrained-index-v1",
            "arp" => text("normalizer_version")? == "arp-constrained-index-v2",
            _ => text("normalizer_version")? == crate::router_canonicalization::VERSION,
        };
        let complete = known_normalizer
            && canonical.as_ref().is_some_and(|value| match resource {
                "interfaces" => {
                    mikomai_core::network::interface::validate_canonical_table(value, device)
                        .is_ok()
                }
                "arp" => {
                    mikomai_core::network::arp::validate_canonical_table(value, device).is_ok()
                }
                _ => crate::router_canonicalization::validate_canonical(
                    value, resource, device, timestamp,
                )
                .is_ok(),
            });
        Ok(Some(mikomai_core::network::state::StateSnapshot {
            snapshot_id: text("snapshot_id")?,
            device: device.into(),
            resource: resource.into(),
            scope: scope.into(),
            collected_at,
            source_id: text("source_id")?,
            normalizer_version: text("normalizer_version")?,
            complete,
            canonical,
        }))
    }

    /// Only the latest observation of this device/resource is authoritative.
    /// Never resurrect an older canonical table after a newer failed refresh.
    pub async fn fresh_arp_observation(
        &self,
        device: &str,
    ) -> Result<Option<mikomai_core::network::arp_state::ArpObservation>, String> {
        #[cfg(unix)]
        if let Some(socket) = &self.remote {
            return socket
                .call("fresh_arp_observation", json!({"device":device}))
                .await;
        }

        let mut response = self.db.query("SELECT raw, canonical, collected_at FROM observation WHERE device_name = $device AND kind = 'arp' ORDER BY collected_at DESC LIMIT 10;")
            .bind(("device", device.to_owned())).await.map_err(|e| e.to_string())?;
        let records: Vec<Value> = response.take(0).map_err(|e| e.to_string())?;
        let Some(row) = records.first() else {
            return Ok(None);
        };
        let Some(timestamp) = row["collected_at"].as_str() else {
            return Ok(None);
        };
        let row = records
            .iter()
            .find(|candidate| {
                candidate["collected_at"].as_str() == Some(timestamp)
                    && !candidate["canonical"].is_null()
            })
            .unwrap_or(row);
        let collected_at = DateTime::parse_from_rfc3339(timestamp)
            .map_err(|e| e.to_string())?
            .with_timezone(&Utc);
        let age = Utc::now() - collected_at;
        if age < Duration::zero() || age > Duration::minutes(GRAPH_TTL_MINUTES) {
            return Ok(None);
        }
        Ok(Some(mikomai_core::network::arp_state::ArpObservation {
            raw: row["raw"].as_str().unwrap_or_default().to_owned(),
            canonical: row
                .get("canonical")
                .filter(|value| !value.is_null())
                .cloned(),
            collected_at,
        }))
    }

    /// Latest observation for this explicit scope. Raw-only failed
    /// canonicalization must never resurrect an older successful state.
    pub async fn latest_interface_observation(
        &self,
        device: &str,
        scope: &str,
    ) -> Result<Option<mikomai_core::network::interface_state::InterfaceObservation>, String> {
        #[cfg(unix)]
        if let Some(socket) = &self.remote {
            return socket
                .call(
                    "latest_interface_observation",
                    json!({"device":device,"scope":scope}),
                )
                .await;
        }

        let response = self.db.query("SELECT raw, canonical, collected_at FROM observation WHERE device_name = $device AND kind = 'interfaces' AND source_id = $source ORDER BY collected_at DESC LIMIT 1;")
            .bind(("device",device.to_owned())).bind(("source",format!("get_state.interfaces:{scope}"))).await.map_err(|e|e.to_string())?;
        let mut response = response.check().map_err(|e| e.to_string())?;
        let records: Vec<Value> = response.take(0).map_err(|e| e.to_string())?;
        let Some(row) = records.first() else {
            return Ok(None);
        };
        let collected_at = DateTime::parse_from_rfc3339(
            row["collected_at"].as_str().ok_or("観測時刻がありません")?,
        )
        .map_err(|e| e.to_string())?
        .with_timezone(&Utc);
        Ok(Some(
            mikomai_core::network::interface_state::InterfaceObservation {
                raw: row["raw"].as_str().unwrap_or_default().into(),
                canonical: row.get("canonical").filter(|v| !v.is_null()).cloned(),
                collected_at,
            },
        ))
    }

    /// Latest resource observation, including raw-only or failed refreshes.
    pub async fn latest_router_observation(
        &self,
        device: &str,
        table: &str,
    ) -> Result<Option<crate::router_state::RouterObservation>, String> {
        #[cfg(unix)]
        if let Some(socket) = &self.remote {
            return socket
                .call(
                    "latest_router_observation",
                    json!({"device":device,"table":table}),
                )
                .await;
        }

        router_schema::resource_schema(table)?;
        let response = self.db.query("SELECT raw, canonical, collected_at, source_id FROM observation WHERE device_name = $device AND kind = $kind ORDER BY collected_at DESC LIMIT 1;")
            .bind(("device", device.to_owned())).bind(("kind", table.to_owned())).await.map_err(|e| e.to_string())?;
        let mut response = response.check().map_err(|e| e.to_string())?;
        let records: Vec<Value> = response.take(0).map_err(|e| e.to_string())?;
        let Some(row) = records.first() else {
            return Ok(None);
        };
        Ok(Some(crate::router_state::RouterObservation {
            raw: row["raw"].as_str().unwrap_or_default().into(),
            canonical: row.get("canonical").filter(|v| !v.is_null()).cloned(),
            collected_at: DateTime::parse_from_rfc3339(
                row["collected_at"]
                    .as_str()
                    .ok_or("Missing observation timestamp")?,
            )
            .map_err(|e| e.to_string())?
            .with_timezone(&Utc),
            source_id: row["source_id"]
                .as_str()
                .ok_or("Missing observation source")?
                .into(),
        }))
    }

    async fn store_normalized(
        &self,
        device: &str,
        value: &Value,
        observation_id: &str,
        observed_at: DateTime<Utc>,
    ) -> Result<(), String> {
        let device_key = record_key(device);
        for interface in json_array(value, "interfaces") {
            let name = interface
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("unknown");
            let key = format!("{device}:{name}");
            let id = record_key(&key);
            self.upsert("interface", &id, json!({"key":key,"device_name":device,"name":name,"data":interface,"observation_id":observation_id,"observed_at":observed_at.to_rfc3339()})).await?;
            self.edge("has_interface", &device_key, &id, observation_id)
                .await?;
        }
        for ip in json_array(value, "ip_addresses") {
            let address = ip
                .get("address")
                .and_then(Value::as_str)
                .or_else(|| ip.as_str())
                .unwrap_or("");
            if address.is_empty() {
                continue;
            }
            let id = record_key(address);
            self.upsert("ip_address", &id, json!({"key":address,"address":address,"data":ip,"observation_id":observation_id,"observed_at":observed_at.to_rfc3339()})).await?;
            self.edge("device_has_ip", &device_key, &id, observation_id)
                .await?;
            if let Some(subnet) = ip.get("subnet").and_then(Value::as_str) {
                let subnet_id = record_key(subnet);
                self.upsert("subnet", &subnet_id, json!({"key":subnet,"cidr":subnet,"observation_id":observation_id,"observed_at":observed_at.to_rfc3339()})).await?;
                self.edge("ip_in_subnet", &id, &subnet_id, observation_id)
                    .await?;
            }
        }
        for vlan in json_array(value, "vlans") {
            let number = vlan
                .get("id")
                .and_then(Value::as_u64)
                .or_else(|| vlan.as_u64())
                .map(|v| v.to_string());
            let Some(number) = number else {
                continue;
            };
            let id = record_key(&number);
            self.upsert("vlan", &id, json!({"key":number,"data":vlan,"observation_id":observation_id,"observed_at":observed_at.to_rfc3339()})).await?;
            self.edge("device_has_vlan", &device_key, &id, observation_id)
                .await?;
        }
        for route in json_array(value, "routes") {
            let destination = route
                .get("destination")
                .and_then(Value::as_str)
                .unwrap_or("unknown");
            let gateway = route.get("gateway").and_then(Value::as_str).unwrap_or("");
            let key = format!("{device}:{destination}:{gateway}");
            let id = record_key(&key);
            self.upsert("route", &id, json!({"key":key,"device_name":device,"destination":destination,"gateway":gateway,"data":route,"observation_id":observation_id,"observed_at":observed_at.to_rfc3339()})).await?;
            self.edge("device_has_route", &device_key, &id, observation_id)
                .await?;
        }
        for resource in ROUTER_RESOURCES.iter() {
            for row in json_array(value, &resource.table) {
                let mut identity = vec![json!(resource.table), json!(device)];
                identity.extend(resource.identity.iter().map(|name| row[name].clone()));
                let key = Value::Array(identity).to_string();
                let id = record_key(&key);
                let mut record = row.clone();
                record["schema_version"] = json!(1);
                record["key"] = json!(key);
                record["device_name"] = json!(device);
                record["observation_id"] = json!(observation_id);
                record["observed_at"] = json!(observed_at.to_rfc3339());
                let kind = format!("device_has_{}", resource.table);
                let edge_key = format!("{kind}:{device_key}:{id}");
                let edge = json!({"schema_version":1,"key":edge_key,"kind":kind,"from":device_key,"to":id,
                    "observation_id":observation_id,"updated_at":observed_at.to_rfc3339()});
                // Delayed observations cannot replace newer feature state.
                self.db
                    .query(
                        "BEGIN TRANSACTION;
                    LET $previous = (SELECT VALUE observed_at FROM type::record($table, $id))[0];
                    IF $previous = NONE OR $previous <= $record.observed_at {
                        UPSERT type::record($table, $id) CONTENT $record;
                        UPSERT type::record('graph_edge', $edge_id) CONTENT $edge;
                    };
                    COMMIT TRANSACTION;",
                    )
                    .bind(("table", resource.table.clone()))
                    .bind(("id", id))
                    .bind(("record", record))
                    .bind(("edge_id", record_key(&edge_key)))
                    .bind(("edge", edge))
                    .await
                    .map_err(|e| format!("Failed to store {}: {e}", resource.table))?
                    .check()
                    .map_err(|e| format!("Failed to store {}: {e}", resource.table))?;
            }
        }
        Ok(())
    }

    /// Native feature facts with observation provenance. Callers must check
    /// observed_at; persisted facts do not imply current live device state.
    pub async fn router_facts(&self, table: &str, device: &str) -> Result<Vec<Value>, String> {
        #[cfg(unix)]
        if let Some(socket) = &self.remote {
            return socket
                .call("router_facts", json!({"table":table,"device":device}))
                .await;
        }

        let resource = router_schema::resource_schema(table)?;
        self.select(
            &format!(
                "SELECT * FROM {} WHERE device_name = $value ORDER BY key;",
                resource.table
            ),
            device,
        )
        .await
    }
}
