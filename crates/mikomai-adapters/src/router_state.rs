//! ARP-style graph read-through for all catalogued native router resources.
use crate::error::{AdapterError, AdapterResult};
use crate::{
    graph::{GraphDataKind, GraphIngestInput, PortableGraph, GRAPH_TTL_MINUTES},
    router_canonicalization as canonical, router_schema,
};
use chrono::{DateTime, Duration, Utc};
use serde_json::Value;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RouterObservation {
    pub raw: String,
    pub canonical: Option<Value>,
    pub collected_at: DateTime<Utc>,
    pub source_id: String,
}

pub struct GraphRouterState<'a> {
    pub graph: &'a PortableGraph,
    pub collect: &'a (dyn Fn(&str, &str) -> AdapterResult<String> + Send + Sync),
    pub infer: &'a (dyn Fn(&str, &str) -> AdapterResult<String> + Send + Sync),
    pub os_type: &'a str,
}

impl GraphRouterState<'_> {
    async fn store(
        &self,
        device: &str,
        table: &str,
        observation: &RouterObservation,
        normalized: Option<Value>,
        evidence: Option<Value>,
    ) -> AdapterResult<()> {
        self.graph
            .ingest(GraphIngestInput {
                source_id: observation.source_id.clone(),
                collected_at: observation.collected_at,
                device_name: device.into(),
                kind: serde_json::from_value::<GraphDataKind>(Value::String(table.into()))
                    .map_err(|e| AdapterError::internal(e.to_string()))?,
                raw: observation.raw.clone(),
                normalized,
                canonical: observation.canonical.clone(),
                evidence,
                normalizer_version: canonical::VERSION.into(),
            })
            .await
    }

    pub async fn get_state(
        &self,
        device: &str,
        table: &str,
        refresh: bool,
    ) -> AdapterResult<Value> {
        router_schema::resource_schema(table)?;
        if device.trim().is_empty() {
            return Err(AdapterError::internal(
                "Router observation requires a device",
            ));
        }
        let latest = if refresh {
            None
        } else {
            self.graph.latest_router_observation(device, table).await?
        };
        let latest = latest.filter(|o| {
            let age = Utc::now() - o.collected_at;
            let fresh = age >= Duration::zero() && age <= Duration::minutes(GRAPH_TTL_MINUTES);
            let poisoned_cli_error = canonical::is_cli_error(&o.raw);
            let poisoned_empty = o.raw.trim().is_empty() && o.canonical.is_none();
            fresh && !poisoned_cli_error && !poisoned_empty
        });
        let mut observation = match latest {
            Some(observation) => observation,
            None => {
                // Persist failed/empty refreshes too, so older successes cannot revive.
                let result = (self.collect)(device, table);
                let observation = RouterObservation {
                    raw: result.as_ref().cloned().unwrap_or_default(),
                    canonical: None,
                    collected_at: Utc::now(),
                    source_id: format!("get_state.{table}"),
                };
                self.store(device, table, &observation, None, None).await?;
                let raw = result?;
                if raw.trim().is_empty() {
                    return Err(AdapterError::internal(format!(
                        "{table} collection is empty; state is unknown"
                    )));
                }
                observation
            }
        };
        if let Some(value) = &observation.canonical {
            if canonical::validate_canonical(value, table, device, observation.collected_at).is_ok()
            {
                return Ok(value.clone());
            }
        }
        let result = canonical::canonicalize(
            &observation.raw,
            table,
            device,
            self.os_type,
            observation.collected_at,
            self.infer,
        )?;
        observation.canonical = Some(result.canonical.clone());
        self.store(
            device,
            table,
            &observation,
            Some(result.normalized),
            Some(result.evidence),
        )
        .await?;
        Ok(result.canonical)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn infer(prompt: &str, _: &str) -> AdapterResult<String> {
        let raw = prompt
            .split("\nRaw:\n")
            .nth(1)
            .unwrap()
            .split("\nPrevious selection")
            .next()
            .unwrap();
        let candidates = canonical::extract(raw)?;
        let index = candidates
            .iter()
            .position(|c| c.value == json!("192.0.2.53"))
            .unwrap();
        Ok(json!({"complete":true,"empty_line":null,"entries":[{"start_line":1,"end_line":1,"address":index,"port":null,"source_address":null,"vrf":null}]}).to_string())
    }
    fn no_inference(_: &str, _: &str) -> AdapterResult<String> {
        panic!("cache hit must not infer")
    }

    #[tokio::test]
    async fn raw_retry_cache_refresh_and_failure_preserve_timestamp_and_facts() {
        let path =
            std::env::temp_dir().join(format!("mikomai-router-state-{}", uuid::Uuid::new_v4()));
        let graph = PortableGraph::initialize_at(&path).await.unwrap();
        let calls = AtomicUsize::new(0);
        let collector = |_: &str, table: &str| {
            assert_eq!(table, "dns_server");
            calls.fetch_add(1, Ordering::Relaxed);
            Ok("DNS server 192.0.2.53".into())
        };
        let state = GraphRouterState {
            graph: &graph,
            collect: &collector,
            infer: &|_, _| Err(AdapterError::internal("model unavailable")),
            os_type: "unknown",
        };
        assert!(state.get_state("r", "dns_server", false).await.is_err());
        let observation = graph
            .latest_router_observation("r", "dns_server")
            .await
            .unwrap()
            .unwrap();
        assert!(observation.canonical.is_none());
        let state = GraphRouterState {
            infer: &infer,
            ..state
        };
        let canonical = state.get_state("r", "dns_server", false).await.unwrap();
        assert_eq!(calls.load(Ordering::Relaxed), 1);
        assert_eq!(
            graph
                .latest_router_observation("r", "dns_server")
                .await
                .unwrap()
                .unwrap()
                .collected_at,
            observation.collected_at
        );
        assert_eq!(
            graph.router_facts("dns_server", "r").await.unwrap()[0]["address"],
            "192.0.2.53"
        );
        let cached = GraphRouterState {
            infer: &no_inference,
            ..state
        };
        assert_eq!(
            cached.get_state("r", "dns_server", false).await.unwrap(),
            canonical
        );
        let failure = |_: &str, _: &str| Err(AdapterError::internal("collection failed"));
        let failed = GraphRouterState {
            collect: &failure,
            ..state
        };
        assert!(failed.get_state("r", "dns_server", true).await.is_err());
        assert!(failed.get_state("r", "dns_server", false).await.is_err());
        assert!(graph
            .latest_router_observation("r", "dns_server")
            .await
            .unwrap()
            .unwrap()
            .canonical
            .is_none());
        assert_eq!(calls.load(Ordering::Relaxed), 1);
        state.get_state("r", "dns_server", true).await.unwrap();
        assert_eq!(calls.load(Ordering::Relaxed), 2);
        let mut old = graph
            .latest_router_observation("r", "dns_server")
            .await
            .unwrap()
            .unwrap();
        old.collected_at = Utc::now() - Duration::minutes(21);
        state
            .store("old-router", "dns_server", &old, None, None)
            .await
            .unwrap();
        state
            .get_state("old-router", "dns_server", false)
            .await
            .unwrap();
        assert_eq!(calls.load(Ordering::Relaxed), 3);

        // A side-effect `swift-agent:*` row holding a CLI error must not poison `get_state`.
        let poisoned = RouterObservation {
            raw: "エラー: コマンド名を確認してください".into(),
            canonical: Some(json!({"hostname": null, "model": null})),
            collected_at: Utc::now(),
            source_id: "swift-agent:test".into(),
        };
        state
            .store("r", "dns_server", &poisoned, None, None)
            .await
            .unwrap();
        let refreshed = state.get_state("r", "dns_server", false).await.unwrap();
        assert_eq!(refreshed["dns_server"][0]["address"], "192.0.2.53");
        assert_eq!(calls.load(Ordering::Relaxed), 4);

        // A failed `get_state.*` row holding a CLI error must also not poison `get_state`.
        let poisoned_get_state = RouterObservation {
            raw: "エラー: コマンド名を確認してください".into(),
            canonical: None,
            collected_at: Utc::now(),
            source_id: "get_state.dns_server".into(),
        };
        state
            .store("r", "dns_server", &poisoned_get_state, None, None)
            .await
            .unwrap();
        let recovered = state.get_state("r", "dns_server", false).await.unwrap();
        assert_eq!(recovered["dns_server"][0]["address"], "192.0.2.53");
        assert_eq!(calls.load(Ordering::Relaxed), 5);

        // An empty failed `get_state.*` row (e.g. from a transient error) must not poison cache.
        let poisoned_empty = RouterObservation {
            raw: String::new(),
            canonical: None,
            collected_at: Utc::now(),
            source_id: "get_state.dns_server".into(),
        };
        state
            .store("r", "dns_server", &poisoned_empty, None, None)
            .await
            .unwrap();
        let recovered_empty = state.get_state("r", "dns_server", false).await.unwrap();
        assert_eq!(recovered_empty["dns_server"][0]["address"], "192.0.2.53");
        assert_eq!(calls.load(Ordering::Relaxed), 6);

        drop(graph);
        let _ = std::fs::remove_dir_all(path);
    }
}
