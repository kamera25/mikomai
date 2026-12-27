use super::query::{mac_table_ports, normalize_mac};
use super::*;
use crate::router_schema::ROUTER_RESOURCES;
use chrono::{DateTime, Duration, Utc};
use serde_json::json;

#[tokio::test]
async fn native_router_tables_enforce_schema_and_preserve_scoped_facts() {
    let path = std::env::temp_dir().join(format!("mikomai-router-schema-{}", uuid::Uuid::new_v4()));
    let graph = PortableGraph::initialize_at(&path).await.unwrap();
    let now = Utc::now();
    let input = |device: &str, normalized: Value, time: DateTime<Utc>| GraphIngestInput {
        source_id: "test:native".into(),
        collected_at: time,
        device_name: device.into(),
        kind: GraphDataKind::Config,
        raw: "fixture".into(),
        normalized: Some(normalized),
        canonical: None,
        evidence: Some(json!({"transport":"fixture"})),
        normalizer_version: "test".into(),
    };
    let mut normalized = serde_json::Map::new();
    let planner_schema: Value = serde_json::from_str(
        &mikomai_core::planner::build_decision_schema(&["r1".into()], &["get_subgraph".into()]),
    )
    .unwrap();
    for resource in ROUTER_RESOURCES.iter() {
        let relation: SubgraphRelation = serde_json::from_value(json!(resource.table)).unwrap();
        assert_eq!(
            relation.kinds(),
            vec![format!("device_has_{}", resource.table)]
        );
        assert!(
            planner_schema["properties"]["parameters"]["properties"]["relations"]["items"]["enum"]
                .as_array()
                .unwrap()
                .contains(&json!(resource.table))
        );
        let kind: GraphDataKind = serde_json::from_value(json!(resource.table)).unwrap();
        assert_eq!(kind.as_str(), resource.table);
        let mut row = serde_json::Map::new();
        for field in &resource.fields {
            let value = match field.name.as_str() {
                "version" => json!(2),
                "direction" => json!("ingress"),
                "address_family" => json!("ipv6"),
                "port" => json!(514),
                "mtu" => json!(1500),
                "virtual_router_id" => json!(42),
                "initiator_spi" | "responder_spi" => json!("18446744073709551615"),
                _ => match field.field_type.as_str() {
                    "string" => json!("sample"),
                    "int" => json!(1),
                    "float" => json!(20.5),
                    "bool" => json!(true),
                    "object" => json!({"nested":{"packets":42}}),
                    "array<object>" => json!([{"nested":{"packets":42}}]),
                    "array<string>" => json!(["sample"]),
                    "array<int>" => json!([16]),
                    _ => unreachable!(),
                },
            };
            row.insert(field.name.clone(), value);
        }
        normalized.insert(resource.table.clone(), json!([row]));
    }
    graph
        .ingest(input("fixtures", Value::Object(normalized.clone()), now))
        .await
        .unwrap();
    for resource in ROUTER_RESOURCES.iter() {
        let rows = graph
            .router_facts(&resource.table, "fixtures")
            .await
            .unwrap();
        assert_eq!(rows.len(), 1, "{}", resource.table);
        for (name, expected) in normalized[&resource.table][0].as_object().unwrap() {
            assert_eq!(&rows[0][name], expected, "{}.{}", resource.table, name);
        }
        assert!(rows[0]["observation_id"].is_string());
    }
    let snapshot = json!({"ospf":[
            {"vrf":"blue","version":2,"process_id":"1","router_id":"192.0.2.1","enabled":true},
            {"vrf":"red","version":2,"process_id":"1","router_id":"192.0.2.2","enabled":false}
        ],"lldp":[{"interface":"Gi0/1","neighbor_id":"peer-1","chassis_id":"aa:bb:cc:dd:ee:ff",
            "port_id":"Gi0/2","system_name":"switch1","capabilities":["BRIDGE"],"ttl":120}]});
    graph
        .ingest(input("r1", snapshot.clone(), now))
        .await
        .unwrap();
    graph
        .ingest(input("r2", snapshot.clone(), now))
        .await
        .unwrap();
    graph.ingest(input("r1", snapshot, now)).await.unwrap();
    assert_eq!(graph.router_facts("ospf", "r1").await.unwrap().len(), 2);
    assert_eq!(graph.router_facts("ospf", "r2").await.unwrap().len(), 2);
    let subgraph = graph
        .get_subgraph(SubgraphRequest {
            roots: vec!["r1".into()],
            depth: 1,
            relations: vec![SubgraphRelation::Ospf, SubgraphRelation::Lldp],
        })
        .await
        .unwrap();
    assert_eq!(subgraph.edges.len(), 3);
    assert_eq!(subgraph.nodes.len(), 4);
    assert!(subgraph
        .nodes
        .iter()
        .any(|node| node["type"] == "lldp" && node["record"]["system_name"] == "switch1"));
    // Out-of-order observations retain the latest fact and its citation edge.
    graph
        .ingest(input(
            "r1",
            json!({"ospf":[{"vrf":"blue","version":2,"process_id":"1","enabled":false}]}),
            now - Duration::minutes(1),
        ))
        .await
        .unwrap();
    let rows = graph.router_facts("ospf", "r1").await.unwrap();
    assert_eq!(
        rows.iter().find(|r| r["vrf"] == "blue").unwrap()["enabled"],
        true
    );
    let query = graph
        .query_network(GraphQuery {
            query: "ospf".into(),
            device_name: Some("r1".into()),
            ip_address: None,
            vlan: None,
            acl: None,
        })
        .await
        .unwrap();
    assert!(query.fresh);
    assert_eq!(query.facts.len(), 3);
    graph
        .ingest(input(
            "stale",
            json!({"lldp":[{"interface":"Gi0/1","neighbor_id":"peer-1"}]}),
            now - Duration::minutes(30),
        ))
        .await
        .unwrap();
    graph
        .ingest(input(
            "stale",
            json!({"interfaces":[{"name":"Gi0/1"}]}),
            now,
        ))
        .await
        .unwrap();
    let stale = graph
        .query_network(GraphQuery {
            query: "lldp".into(),
            device_name: Some("stale".into()),
            ip_address: None,
            vlan: None,
            acl: None,
        })
        .await
        .unwrap();
    assert!(!stale.fresh && stale.requires_refresh);
    for invalid in [
        json!({"ospf":[{"vrf":"blue","version":2}]}),
        json!({"lldp":[{"interface":"Gi0/1","neighbor_id":"peer","ttl":"120"}]}),
        json!({"lldp":[{"interface":"Gi0/1","neighbor_id":"peer","device_name":"forged"}]}),
        json!({"lldp":{}}),
        json!({"ospf":[{"vrf":"blue","version":4,"process_id":"1"}]}),
        json!({"lldp":[{"interface":"Gi0/1","neighbor_id":"peer","ttl":65536}]}),
        json!({"lldp":[{"interface":"Gi0/1","neighbor_id":"peer"},{"interface":"Gi0/1","neighbor_id":"peer"}]}),
    ] {
        assert!(graph.ingest(input("invalid", invalid, now)).await.is_err());
    }
    assert!(graph
        .store
        .observations_for_device("invalid", 10)
        .unwrap()
        .is_empty());
    assert!(graph
        .router_facts("lldp; DELETE device", "r1")
        .await
        .is_err());
    assert!(graph.router_facts("openconfig", "r1").await.is_err());
    // Schema validation runs at the upsert boundary independently of ingestion.
    let mut bad = rows[0].clone();
    bad.as_object_mut().unwrap().remove("id");
    bad["version"] = json!(4);
    assert!(graph
        .upsert("ospf", "bad-version", bad.clone())
        .await
        .is_err());
    bad["version"] = json!("2");
    assert!(graph.upsert("ospf", "bad-type", bad).await.is_err());
    drop(graph);
    let graph = PortableGraph::initialize_at(&path).await.unwrap();
    assert_eq!(graph.router_facts("ospf", "r2").await.unwrap().len(), 2);
    drop(graph);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn mac_formats_normalize_and_mac_table_extracts_ports() {
    assert_eq!(
        normalize_mac("AABB.CCDD.EEFF").as_deref(),
        Some("aa:bb:cc:dd:ee:ff")
    );
    assert_eq!(
        mac_table_ports("10 aabb.ccdd.eeff DYNAMIC Gi1/0/2", "aa:bb:cc:dd:ee:ff"),
        vec!["Gi1/0/2"]
    );
    assert!(normalize_mac("not-a-mac").is_none());
}

#[tokio::test]
async fn ingested_observations_drive_graph_queries_and_endpoint_lookups() {
    let graph = PortableGraph::in_memory().await.unwrap();
    graph
        .ingest(GraphIngestInput {
            source_id: "swift:test".into(),
            collected_at: Utc::now(),
            device_name: "gw01".into(),
            kind: GraphDataKind::Interfaces,
            raw: String::new(),
            normalized: Some(json!({"interfaces":[{"name":"vlan10","ipv4_addresses":["10.0.0.1/24"]}],"routes":[{"destination":"10.1.0.0/16","gateway":"10.0.0.2"}]})),
            canonical: Some(
                json!({"interfaces":[{"name":"vlan10","ipv4_addresses":["10.0.0.1/24"]}]}),
            ),
            evidence: Some(json!({"source":"test"})),
            normalizer_version: "test".into(),
        })
        .await
        .unwrap();
    let graph_result = graph
        .query_network(GraphQuery {
            query: "10.0.0.10".into(),
            device_name: None,
            ip_address: Some("10.0.0.10".into()),
            vlan: None,
            acl: None,
        })
        .await
        .unwrap();
    assert_eq!(graph_result.candidate_devices[0]["device_name"], "gw01");
    let subgraph = graph
        .get_subgraph(SubgraphRequest {
            roots: vec!["gw01".into()],
            depth: 1,
            relations: vec![SubgraphRelation::Interface, SubgraphRelation::Route],
        })
        .await
        .unwrap();
    assert_eq!(subgraph.edges.len(), 2);
    assert!(subgraph
        .nodes
        .iter()
        .any(|node| node["type"] == "interface"));
    assert!(subgraph.nodes.iter().any(|node| node["type"] == "route"));
    graph.ingest(GraphIngestInput {
        source_id: "swift:arp".into(),
        collected_at: Utc::now(),
        device_name: "gw01".into(),
        kind: GraphDataKind::Arp,
        raw: String::new(),
        normalized: None,
        canonical: Some(json!({"arp_table":[{"ip_address":"10.0.0.10","mac_address":"aa:bb:cc:dd:ee:ff","interface":"vlan10"}]})),
        evidence: None,
        normalizer_version: "test".into(),
    }).await.unwrap();
    let by_mac = graph
        .find_endpoint(EndpointLookup::IpByMac, "AA-BB-CC-DD-EE-FF", None)
        .await
        .unwrap();
    assert_eq!(by_mac["matches"][0]["ip_address"], "10.0.0.10");
    let by_ip = graph
        .find_endpoint(EndpointLookup::MacByIp, "10.0.0.10", Some("GW01"))
        .await
        .unwrap();
    assert_eq!(by_ip["matches"][0]["mac_address"], "aa:bb:cc:dd:ee:ff");
    graph
        .ingest(GraphIngestInput {
            source_id: "swift:mac".into(),
            collected_at: Utc::now(),
            device_name: "sw01".into(),
            kind: GraphDataKind::MacTable,
            raw: "10 aabb.ccdd.eeff DYNAMIC Gi1/0/2".into(),
            normalized: None,
            canonical: None,
            evidence: None,
            normalizer_version: "test".into(),
        })
        .await
        .unwrap();
    let port = graph
        .find_endpoint(EndpointLookup::InterfaceByMac, "aa:bb:cc:dd:ee:ff", None)
        .await
        .unwrap();
    assert_eq!(port["matches"][0]["interface"], "Gi1/0/2");
}

#[cfg(test)]
mod app_document_tests {
    use super::*;
    #[tokio::test]
    async fn documents_share_the_graph_store_and_reject_unknown_collections() {
        let db = PortableGraph::in_memory().await.unwrap();
        assert!(db.load_app_document("sessions").await.unwrap().is_none());
        let payload = json!({"sessions":[{"id":"test","title":"","updatedAt":0.0,"messages":[{"text":"日本語\nquoted"}]}], "activeSessionID":"test"});
        db.save_app_document("sessions", &payload).await.unwrap();
        assert_eq!(
            db.clone().load_app_document("sessions").await.unwrap(),
            Some(payload.clone())
        );
        assert!(db
            .save_app_document("sessions;DELETE device", &json!({}))
            .await
            .is_err());
        assert_eq!(
            db.load_app_document("sessions").await.unwrap(),
            Some(payload)
        );
        db.store
            .with_conn(|conn| {
                conn.execute(
                    "INSERT INTO app_documents (collection, schema_version, payload, updated_at)
                     VALUES ('settings', 999, '{}', '2026-01-01T00:00:00Z')",
                    [],
                )
                .map_err(|e| e.to_string())?;
                Ok(())
            })
            .unwrap();
        assert!(db
            .load_app_document("settings")
            .await
            .unwrap_err()
            .contains("unsupported"));
        assert!(db
            .save_app_document("settings", &json!({}))
            .await
            .unwrap_err()
            .contains("unsupported"));
        assert!(db
            .load_app_document("settings")
            .await
            .unwrap_err()
            .contains("999"));
    }

    #[tokio::test]
    async fn normalized_v2_tables_stay_synced_with_app_writes() {
        let db = PortableGraph::in_memory().await.unwrap();
        db.save_app_document(
            "connections",
            &json!([{
                "id": "conn-1",
                "name": "core-r1",
                "host": "192.0.2.1",
                "port": 22,
                "deviceType": "cisco",
                "username": "admin",
                "hasPassword": true
            }]),
        )
        .await
        .unwrap();
        db.save_app_document(
            "sessions",
            &json!({
                "activeSessionID": "s-1",
                "sessions": [{
                    "id": "s-1",
                    "title": "VLAN inquiry",
                    "messages": [
                        {"id": "m-1", "role": "user", "text": "VLAN設定"},
                        {"id": "m-2", "role": "assistant", "text": "手順です"}
                    ]
                }]
            }),
        )
        .await
        .unwrap();
        db.merge_app_document(
            "tasks",
            &json!({}),
            &json!({
                "agent": {
                    "t-1": {
                        "snapshot": {"state": "completed", "kind": "agent", "result": "ok"},
                        "events": [{"kind": "started"}, {"kind": "finished"}]
                    }
                }
            }),
        )
        .await
        .unwrap();
        db.save_app_document(
            "audit",
            &json!([{
                "id": "a-1",
                "taskId": "t-1",
                "eventType": "approved",
                "integrityHash": "abc123"
            }]),
        )
        .await
        .unwrap();
        let plan = mikomai_core::OperationPlan::new(
            "network_config",
            Some("core-r1".into()),
            json!({"commands":["show version"]}),
            "sync test",
        )
        .unwrap();
        let id = plan.id.to_string();
        let hash = plan.plan_hash.clone();
        db.save_operation_state(&json!({id.clone(): plan}))
            .await
            .unwrap();
        db.approve_operation(&id, &hash).await.unwrap();

        let counts = db
            .store
            .with_conn(mikomai_store::app::normalized_table_counts)
            .unwrap();
        assert_eq!(counts["connections"], 1);
        assert_eq!(counts["sessions"], 1);
        assert_eq!(counts["messages"], 2);
        assert_eq!(counts["tasks"], 1);
        assert_eq!(counts["task_events"], 2);
        assert_eq!(counts["operations"], 1);
        assert_eq!(counts["approvals"], 1);
        assert_eq!(counts["audit_logs"], 1);
        let app_doc_count: i64 = db
            .store
            .with_conn(|conn| {
                conn.query_row(
                    "SELECT COUNT(*) FROM app_documents WHERE collection IN ('connections','sessions','tasks','operations','approvals','audit')",
                    [],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())
            })
            .unwrap();
        assert_eq!(
            app_doc_count, 0,
            "normalized collections must not double-write to app_documents"
        );
    }
}

#[cfg(test)]
mod canonical_concurrency_tests {
    use super::*;
    #[tokio::test]
    async fn clients_merge_disjoint_updates_claim_once_and_rollback_transaction_failure() {
        let path = std::env::temp_dir().join(format!("mikomai-canonical-{}", uuid::Uuid::new_v4()));
        let owner = PortableGraph::initialize_at(&path).await.unwrap();
        let client = PortableGraph::initialize_at(&path).await.unwrap();
        owner
            .merge_app_document("tasks", &json!({}), &json!({"scheduled":{"one":{"seq":1}}}))
            .await
            .unwrap();
        client
            .merge_app_document("tasks", &json!({}), &json!({"scheduled":{"two":{"seq":1}}}))
            .await
            .unwrap();
        let tasks = owner.load_app_document("tasks").await.unwrap().unwrap();
        assert_eq!(tasks["scheduled"].as_object().unwrap().len(), 2);
        let plan = mikomai_core::OperationPlan::new(
            "network_config",
            Some("fixture".into()),
            json!({"commands":["hostname fixture"]}),
            "test",
        )
        .unwrap();
        let hash = plan.plan_hash.clone();
        let id = plan.id.to_string();
        owner
            .save_operation_state(&json!({id.clone():plan}))
            .await
            .unwrap();
        assert!(client.approve_operation(&id, "wrong").await.is_err());
        // Simulate write failure in approvals table to confirm atomic rollback.
        owner
            .store
            .with_conn(|conn| {
                conn.execute_batch(
                    "CREATE TRIGGER fail_approvals_insert BEFORE INSERT ON approvals
                     BEGIN SELECT RAISE(ABORT, 'simulated approvals write failure'); END;",
                )
                .map_err(|e| e.to_string())?;
                Ok(())
            })
            .unwrap();
        assert!(client.approve_operation(&id, &hash).await.is_err());
        assert_eq!(
            owner
                .load_app_document("operations")
                .await
                .unwrap()
                .unwrap()[&id]["status"],
            "pending"
        );
        owner
            .store
            .with_conn(|conn| {
                conn.execute_batch("DROP TRIGGER fail_approvals_insert;")
                    .map_err(|e| e.to_string())?;
                Ok(())
            })
            .unwrap();
        assert_eq!(
            client.approve_operation(&id, &hash).await.unwrap()["status"],
            "approved"
        );
        assert!(owner.approve_operation(&id, &hash).await.is_err());
        assert!(client.claim_operation(&id, "wrong").await.is_err());
        owner
            .store
            .with_conn(|conn| {
                conn.execute_batch(
                    "CREATE TRIGGER fail_approvals_insert BEFORE INSERT ON approvals
                     BEGIN SELECT RAISE(ABORT, 'simulated approvals write failure'); END;",
                )
                .map_err(|e| e.to_string())?;
                Ok(())
            })
            .unwrap();
        assert!(client.claim_operation(&id, &hash).await.is_err());
        assert_eq!(
            owner
                .load_app_document("operations")
                .await
                .unwrap()
                .unwrap()[&id]["status"],
            "approved"
        );
        owner
            .store
            .with_conn(|conn| {
                conn.execute_batch("DROP TRIGGER fail_approvals_insert;")
                    .map_err(|e| e.to_string())?;
                Ok(())
            })
            .unwrap();
        assert_eq!(
            client.claim_operation(&id, &hash).await.unwrap()["status"],
            "executing"
        );
        assert!(owner.claim_operation(&id, &hash).await.is_err());
        assert_eq!(
            owner.load_app_document("approvals").await.unwrap().unwrap()[&id]["status"],
            "executing"
        );
        drop(owner);
        drop(client);
        let _ = std::fs::remove_dir_all(path);
    }
}
