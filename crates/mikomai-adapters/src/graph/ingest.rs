use super::{rag::stable_rag_id, types::*, PortableGraph};
use crate::error::{AdapterError, AdapterResult};
use crate::router_schema::{self, ROUTER_RESOURCES};
use chrono::{DateTime, Duration, Utc};
use mikomai_core::graph_identity::record_key;
use mikomai_store::graph::{EdgeRow, ObservationRow};
use serde_json::{json, Value};

pub(super) fn json_array<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn decode_interface_observation(
    row: Option<ObservationRow>,
) -> AdapterResult<Option<mikomai_core::network::interface_state::InterfaceObservation>> {
    let Some(row) = row else {
        return Ok(None);
    };
    let collected_at = DateTime::parse_from_rfc3339(&row.collected_at)
        .map_err(|e| AdapterError::internal(e.to_string()))?
        .with_timezone(&Utc);
    Ok(Some(
        mikomai_core::network::interface_state::InterfaceObservation {
            raw: row.raw,
            canonical: row.canonical.filter(|v| !v.is_null()),
            collected_at,
        },
    ))
}

impl PortableGraph {
    /// Persist a collected observation while preserving raw data, provenance,
    /// canonical output, and a device record.
    pub async fn ingest(&self, input: GraphIngestInput) -> AdapterResult<()> {
        if input.device_name.trim().is_empty() || input.source_id.trim().is_empty() {
            return Err(AdapterError::internal(
                "Graph ingestion requires a device name and source ID",
            ));
        }
        if let Some(value) = &input.normalized {
            router_schema::validate_normalized(value)?;
        }
        let collected_rfc3339 = input.collected_at.to_rfc3339();
        let observation_id = stable_rag_id(&format!(
            "{}:{}:{}:{}",
            input.device_name,
            input.kind.as_str(),
            input.source_id,
            collected_rfc3339
        ));
        let raw_clone = input.raw.clone();
        let source_id_clone = input.source_id.clone();
        let canonical_clone = input.canonical.clone();
        self.store.upsert_observation(&ObservationRow {
            id: observation_id.clone(),
            source_id: input.source_id,
            device_name: input.device_name.clone(),
            kind: input.kind.as_str().to_owned(),
            collected_at: collected_rfc3339.clone(),
            raw: input.raw,
            normalized: input.normalized.clone(),
            canonical: input.canonical,
            evidence: input.evidence,
            normalizer_version: input.normalizer_version,
        })?;
        // Keep L0 canonical_snapshots synchronized as the unified observation source of truth.
        {
            use mikomai_store::fact_intent::{CanonicalSnapshotRow, SnapshotStatus};
            use sha2::{Digest, Sha256};
            let payload_json = canonical_clone
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_else(|| raw_clone.clone());
            let status = if payload_json.trim().is_empty() {
                SnapshotStatus::ObservedEmpty
            } else {
                SnapshotStatus::ObservedData
            };
            let digest = Sha256::digest(payload_json.as_bytes());
            let mut content_hash = String::with_capacity(64);
            for byte in digest {
                use std::fmt::Write;
                let _ = write!(&mut content_hash, "{byte:02x}");
            }
            let _ = self
                .store
                .append_or_dedup_canonical_snapshot(&CanonicalSnapshotRow {
                    snapshot_id: format!("snap-obs-{observation_id}"),
                    device_id: Some(input.device_name.clone()),
                    source_kind: input.kind.as_str().to_owned(),
                    status,
                    content_hash,
                    payload_json,
                    raw_command: Some(source_id_clone),
                    observed_at: collected_rfc3339.clone(),
                    ttl_sec: 900,
                    valid: true,
                });
        }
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
        self.store.upsert_device(
            &key,
            &input.device_name,
            Some(&observation_id),
            Some(&collected_rfc3339),
            &json!({
                "key": key,
                "name": input.device_name,
                "observation_id": observation_id,
                "observed_at": collected_rfc3339,
                "schema_version": 1
            }),
        )?;
        self.resolve_device_edges(&input.device_name).await?;
        Ok(())
    }

    /// Resolve an observation ID without TTL refresh, collection or inference.
    pub async fn state_snapshot(
        &self,
        id: &str,
        device: &str,
        resource: &str,
        scope: &str,
    ) -> AdapterResult<Option<mikomai_core::network::state::StateSnapshot>> {
        crate::state::resource_shape(resource)?;
        if resource != "interfaces" && scope != "all" {
            return Err(AdapterError::internal(
                "Only interfaces support acquisition scopes",
            ));
        }
        let source_filter = if resource == "interfaces" {
            Some(format!("get_state.interfaces:{scope}"))
        } else {
            None
        };
        let snapshot_filter = if id == "latest" { None } else { Some(id) };
        let rows = self.store.latest_observations(
            device,
            resource,
            source_filter.as_deref(),
            snapshot_filter,
            1,
        )?;
        let Some(row) = rows.into_iter().next() else {
            return Ok(None);
        };
        let timestamp = DateTime::parse_from_rfc3339(&row.collected_at)
            .map_err(|e| AdapterError::internal(e.to_string()))?
            .with_timezone(&Utc);
        let known_normalizer = match resource {
            "interfaces" => row.normalizer_version == "interface-constrained-index-v1",
            "arp" => row.normalizer_version == "arp-constrained-index-v2",
            _ => row.normalizer_version == crate::router_canonicalization::VERSION,
        };
        let canonical = row.canonical.filter(|v| !v.is_null());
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
            snapshot_id: row.id,
            device: device.into(),
            resource: resource.into(),
            scope: scope.into(),
            collected_at: row.collected_at,
            source_id: row.source_id,
            normalizer_version: row.normalizer_version,
            complete,
            canonical,
        }))
    }

    /// Only the latest observation of this device/resource is authoritative.
    pub async fn fresh_arp_observation(
        &self,
        device: &str,
    ) -> AdapterResult<Option<mikomai_core::network::arp_state::ArpObservation>> {
        let records = self
            .store
            .latest_observations(device, "arp", None, None, 10)?;
        let Some(first) = records.first() else {
            return Ok(None);
        };
        let timestamp = &first.collected_at;
        let row = records
            .iter()
            .find(|c| {
                c.collected_at == *timestamp && c.canonical.as_ref().is_some_and(|v| !v.is_null())
            })
            .unwrap_or(first);
        let collected_at = DateTime::parse_from_rfc3339(&row.collected_at)
            .map_err(|e| AdapterError::internal(e.to_string()))?
            .with_timezone(&Utc);
        let age = Utc::now() - collected_at;
        if age < Duration::zero() || age > Duration::minutes(GRAPH_TTL_MINUTES) {
            return Ok(None);
        }
        Ok(Some(mikomai_core::network::arp_state::ArpObservation {
            raw: row.raw.clone(),
            canonical: row
                .canonical
                .clone()
                .filter(|v| !v.is_null() && row.normalizer_version != "arp-nev-v1"),
            collected_at,
        }))
    }

    /// Latest observation for this explicit scope.
    pub async fn latest_interface_observation(
        &self,
        device: &str,
        scope: &str,
    ) -> AdapterResult<Option<mikomai_core::network::interface_state::InterfaceObservation>> {
        let source = format!("get_state.interfaces:{scope}");
        let records =
            self.store
                .latest_observations(device, "interfaces", Some(&source), None, 1)?;
        decode_interface_observation(records.into_iter().next())
    }

    /// Observation saved for this explicit scope and collection timestamp.
    pub async fn interface_observation_at(
        &self,
        device: &str,
        scope: &str,
        collected_at: DateTime<Utc>,
    ) -> AdapterResult<Option<mikomai_core::network::interface_state::InterfaceObservation>> {
        let source = format!("get_state.interfaces:{scope}");
        let observation_id = stable_rag_id(&format!(
            "{}:{}:{}:{}",
            device,
            GraphDataKind::Interfaces.as_str(),
            source,
            collected_at.to_rfc3339()
        ));
        let records = self.store.latest_observations(
            device,
            "interfaces",
            Some(&source),
            Some(&observation_id),
            1,
        )?;
        decode_interface_observation(records.into_iter().next())
    }

    /// Latest resource observation, including raw-only or failed refreshes.
    pub async fn latest_router_observation(
        &self,
        device: &str,
        table: &str,
    ) -> AdapterResult<Option<crate::router_state::RouterObservation>> {
        router_schema::resource_schema(table)?;
        let records = self
            .store
            .latest_observations(device, table, None, None, 1)?;
        let Some(row) = records.into_iter().next() else {
            return Ok(None);
        };
        let collected_at = DateTime::parse_from_rfc3339(&row.collected_at)
            .map_err(|e| AdapterError::internal(e.to_string()))?
            .with_timezone(&Utc);
        Ok(Some(crate::router_state::RouterObservation {
            raw: row.raw,
            canonical: row.canonical.filter(|v| !v.is_null()),
            collected_at,
            source_id: row.source_id,
        }))
    }

    async fn store_normalized(
        &self,
        device: &str,
        value: &Value,
        observation_id: &str,
        observed_at: DateTime<Utc>,
    ) -> AdapterResult<()> {
        let device_key = record_key(device);
        let observed_rfc3339 = observed_at.to_rfc3339();
        let mut keep_interfaces = Vec::new();
        let interfaces = json_array(value, "interfaces");
        for interface in interfaces {
            let name = interface
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("unknown");
            let key = format!("{device}:{name}");
            let id = record_key(&key);
            let data = json!({
                "key": key, "device_name": device, "name": name, "data": interface,
                "observation_id": observation_id, "observed_at": observed_rfc3339, "schema_version": 1
            });
            self.store.upsert_entity(
                "interface",
                &id,
                &key,
                Some(device),
                None,
                Some(name),
                Some(observation_id),
                Some(&observed_rfc3339),
                &data,
            )?;
            let edge_key = self
                .edge("has_interface", &device_key, &id, observation_id)
                .await?;
            keep_interfaces.push(edge_key);
        }
        if value.get("interfaces").is_some() {
            self.store.invalidate_edges_not_in(
                "has_interface",
                &device_key,
                &keep_interfaces,
                &observed_rfc3339,
            )?;
        }
        let mut keep_ips = Vec::new();
        let ips = json_array(value, "ip_addresses");
        for ip in ips {
            let address = ip
                .get("address")
                .and_then(Value::as_str)
                .or_else(|| ip.as_str())
                .unwrap_or("");
            if address.is_empty() {
                continue;
            }
            let id = record_key(address);
            let data = json!({
                "key": address, "address": address, "data": ip,
                "observation_id": observation_id, "observed_at": observed_rfc3339, "schema_version": 1
            });
            self.store.upsert_entity(
                "ip_address",
                &id,
                address,
                None,
                Some(address),
                None,
                Some(observation_id),
                Some(&observed_rfc3339),
                &data,
            )?;
            let edge_key = self
                .edge("device_has_ip", &device_key, &id, observation_id)
                .await?;
            keep_ips.push(edge_key);
            if let Some(subnet) = ip.get("subnet").and_then(Value::as_str) {
                let subnet_id = record_key(subnet);
                let subnet_data = json!({
                    "key": subnet, "cidr": subnet,
                    "observation_id": observation_id, "observed_at": observed_rfc3339, "schema_version": 1
                });
                self.store.upsert_entity(
                    "subnet",
                    &subnet_id,
                    subnet,
                    None,
                    None,
                    None,
                    Some(observation_id),
                    Some(&observed_rfc3339),
                    &subnet_data,
                )?;
                self.edge("ip_in_subnet", &id, &subnet_id, observation_id)
                    .await?;
            }
        }
        if value.get("ip_addresses").is_some() {
            self.store.invalidate_edges_not_in(
                "device_has_ip",
                &device_key,
                &keep_ips,
                &observed_rfc3339,
            )?;
        }
        let mut keep_vlans = Vec::new();
        for vlan in json_array(value, "vlans") {
            let Some(number) = vlan
                .get("id")
                .and_then(Value::as_u64)
                .or_else(|| vlan.as_u64())
                .map(|v| v.to_string())
            else {
                continue;
            };
            let id = record_key(&number);
            let data = json!({
                "key": number, "data": vlan,
                "observation_id": observation_id, "observed_at": observed_rfc3339, "schema_version": 1
            });
            self.store.upsert_entity(
                "vlan",
                &id,
                &number,
                None,
                None,
                None,
                Some(observation_id),
                Some(&observed_rfc3339),
                &data,
            )?;
            let edge_key = self
                .edge("device_has_vlan", &device_key, &id, observation_id)
                .await?;
            keep_vlans.push(edge_key);
        }
        if value.get("vlans").is_some() {
            self.store.invalidate_edges_not_in(
                "device_has_vlan",
                &device_key,
                &keep_vlans,
                &observed_rfc3339,
            )?;
        }
        let mut keep_routes = Vec::new();
        for route in json_array(value, "routes") {
            let destination = route
                .get("destination")
                .and_then(Value::as_str)
                .unwrap_or("unknown");
            let gateway = route.get("gateway").and_then(Value::as_str).unwrap_or("");
            let key = format!("{device}:{destination}:{gateway}");
            let id = record_key(&key);
            let data = json!({
                "key": key, "device_name": device, "destination": destination, "gateway": gateway,
                "data": route, "observation_id": observation_id, "observed_at": observed_rfc3339, "schema_version": 1
            });
            self.store.upsert_entity(
                "route",
                &id,
                &key,
                Some(device),
                None,
                None,
                Some(observation_id),
                Some(&observed_rfc3339),
                &data,
            )?;
            let edge_key = self
                .edge("device_has_route", &device_key, &id, observation_id)
                .await?;
            keep_routes.push(edge_key);
        }
        if value.get("routes").is_some() {
            self.store.invalidate_edges_not_in(
                "device_has_route",
                &device_key,
                &keep_routes,
                &observed_rfc3339,
            )?;
        }
        for resource in ROUTER_RESOURCES.iter() {
            if value.get(&resource.table).is_none() {
                continue;
            }
            let kind = format!("device_has_{}", resource.table);
            let mut keep_resource_edges = Vec::new();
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
                record["observed_at"] = json!(observed_rfc3339);
                let edge_key = format!("{kind}:{device_key}:{id}");
                let edge = EdgeRow::new(
                    record_key(&edge_key),
                    edge_key.clone(),
                    kind.clone(),
                    device_key.clone(),
                    id.clone(),
                    Some(observation_id.to_owned()),
                    observed_rfc3339.clone(),
                );
                let updated = self.store.upsert_router_entity_if_newer(
                    &resource.table,
                    &id,
                    &key,
                    device,
                    observation_id,
                    &observed_rfc3339,
                    &record,
                    &edge,
                )?;
                if updated {
                    keep_resource_edges.push(edge_key);
                }
                // Link resource entity to its owning interface when present.
                let iface_field = match resource.table.as_str() {
                    "lldp" | "mac_entry" | "ospf_neighbor" | "bfd" | "vrrp" => {
                        row.get("interface").and_then(Value::as_str)
                    }
                    "lacp" => row.get("member_interface").and_then(Value::as_str),
                    _ => None,
                };
                if let Some(iface_name) = iface_field.filter(|s| !s.trim().is_empty()) {
                    let iface_id = record_key(&format!("{device}:{iface_name}"));
                    self.edge("on_interface", &id, &iface_id, observation_id)
                        .await?;
                }
                if resource.table == "lacp" {
                    if let (Some(agg), Some(member)) = (
                        row.get("aggregate_interface").and_then(Value::as_str),
                        row.get("member_interface").and_then(Value::as_str),
                    ) {
                        let agg_id = record_key(&format!("{device}:{agg}"));
                        let member_id = record_key(&format!("{device}:{member}"));
                        self.edge_with_data(
                            "lag_member",
                            &agg_id,
                            &member_id,
                            Some(observation_id),
                            json!({
                                "device_name": device,
                                "aggregate_interface": agg,
                                "member_interface": member,
                                "confidence": "observed",
                                "direction": "directed",
                            }),
                        )?;
                    }
                }
            }
            if !keep_resource_edges.is_empty() || json_array(value, &resource.table).is_empty() {
                self.store.invalidate_edges_not_in(
                    &kind,
                    &device_key,
                    &keep_resource_edges,
                    &observed_rfc3339,
                )?;
            }
        }
        Ok(())
    }

    /// Native feature facts with observation provenance.
    pub async fn router_facts(&self, table: &str, device: &str) -> AdapterResult<Vec<Value>> {
        let resource = router_schema::resource_schema(table)?;
        self.store
            .entities_by_device(&resource.table, device)
            .map_err(Into::into)
    }
}
