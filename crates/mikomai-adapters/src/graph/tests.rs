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
                )?;
                Ok(())
            })
            .unwrap();
        assert!(db
            .load_app_document("settings")
            .await
            .unwrap_err()
            .message
            .contains("unsupported"));
        assert!(db
            .save_app_document("settings", &json!({}))
            .await
            .unwrap_err()
            .message
            .contains("unsupported"));
        assert!(db
            .load_app_document("settings")
            .await
            .unwrap_err()
            .message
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
                .map_err(Into::into)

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
                )?;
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
                conn.execute_batch("DROP TRIGGER fail_approvals_insert;")?;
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
                )?;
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
                conn.execute_batch("DROP TRIGGER fail_approvals_insert;")?;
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

mod traversal_tests {
    use super::*;

    async fn seed_three_node_topology() -> PortableGraph {
        let graph = PortableGraph::in_memory().await.unwrap();
        let now = Utc::now();

        // EdgeGW: 192.0.2.1/30 towards CoreSW, LLDP to CoreSW
        graph
            .ingest(GraphIngestInput {
                source_id: "test:edgegw:if".into(),
                collected_at: now,
                device_name: "EdgeGW".into(),
                kind: GraphDataKind::Interfaces,
                raw: "interfaces".into(),
                normalized: Some(json!({
                    "interfaces": [
                        {"name": "Gi0/0", "ipv4_addresses": ["192.0.2.1/30"], "status": "up"},
                        {"name": "Gi0/1", "ipv4_addresses": ["198.51.100.1/24"], "status": "up"}
                    ]
                })),
                canonical: None,
                evidence: None,
                normalizer_version: "test-v1".into(),
            })
            .await
            .unwrap();
        graph
            .ingest(GraphIngestInput {
                source_id: "test:edgegw:lldp".into(),
                collected_at: now,
                device_name: "EdgeGW".into(),
                kind: GraphDataKind::Lldp,
                raw: "lldp".into(),
                normalized: Some(json!({
                    "lldp": [
                        {"interface": "Gi0/0", "neighbor_id": "core-1", "system_name": "CoreSW", "port_id": "Gi0/1"}
                    ]
                })),
                canonical: None,
                evidence: None,
                normalizer_version: "test-v1".into(),
            })
            .await
            .unwrap();
        graph
            .ingest(GraphIngestInput {
                source_id: "test:edgegw:arp".into(),
                collected_at: now,
                device_name: "EdgeGW".into(),
                kind: GraphDataKind::Arp,
                raw: "arp".into(),
                normalized: None,
                canonical: Some(json!({
                    "arp_table": [
                        {"ip_address": "198.51.100.20", "mac_address": "00:00:5e:00:53:20", "interface": "Gi0/1"}
                    ]
                })),
                evidence: None,
                normalizer_version: "test-v1".into(),
            })
            .await
            .unwrap();

        // CoreSW: connects to EdgeGW (192.0.2.2/30), BranchSW (LLDP), and unregistered UnregAP (LLDP)
        graph
            .ingest(GraphIngestInput {
                source_id: "test:coresw:if".into(),
                collected_at: now,
                device_name: "CoreSW".into(),
                kind: GraphDataKind::Interfaces,
                raw: "interfaces".into(),
                normalized: Some(json!({
                    "interfaces": [
                        {"name": "Gi0/1", "ipv4_addresses": ["192.0.2.2/30"], "status": "up"},
                        {"name": "Gi0/2", "status": "up"},
                        {"name": "Gi0/3", "status": "up"}
                    ]
                })),
                canonical: None,
                evidence: None,
                normalizer_version: "test-v1".into(),
            })
            .await
            .unwrap();
        graph
            .ingest(GraphIngestInput {
                source_id: "test:coresw:lldp".into(),
                collected_at: now,
                device_name: "CoreSW".into(),
                kind: GraphDataKind::Lldp,
                raw: "lldp".into(),
                normalized: Some(json!({
                    "lldp": [
                        {"interface": "Gi0/1", "neighbor_id": "edge-1", "system_name": "EdgeGW", "port_id": "Gi0/0"},
                        {"interface": "Gi0/2", "neighbor_id": "branch-1", "system_name": "BranchSW", "port_id": "Gi0/1"},
                        {"interface": "Gi0/3", "neighbor_id": "ap-1", "system_name": "UnregAP", "management_address": "203.0.113.50"}
                    ]
                })),
                canonical: None,
                evidence: None,
                normalizer_version: "test-v1".into(),
            })
            .await
            .unwrap();
        graph
            .ingest(GraphIngestInput {
                source_id: "test:coresw:mac".into(),
                collected_at: now,
                device_name: "CoreSW".into(),
                kind: GraphDataKind::MacEntry,
                raw: "mac".into(),
                normalized: Some(json!({
                    "mac_entry": [
                        {"vrf": "global", "mac_address": "00:00:5e:00:53:20", "vlan": 10, "interface": "Gi0/2"}
                    ]
                })),
                canonical: None,
                evidence: None,
                normalizer_version: "test-v1".into(),
            })
            .await
            .unwrap();

        // BranchSW: uplink Gi0/1 to CoreSW, endpoint on edge port Gi0/12
        graph
            .ingest(GraphIngestInput {
                source_id: "test:branchsw:lldp".into(),
                collected_at: now,
                device_name: "BranchSW".into(),
                kind: GraphDataKind::Lldp,
                raw: "lldp".into(),
                normalized: Some(json!({
                    "lldp": [
                        {"interface": "Gi0/1", "neighbor_id": "core-1", "system_name": "CoreSW", "port_id": "Gi0/2"}
                    ]
                })),
                canonical: None,
                evidence: None,
                normalizer_version: "test-v1".into(),
            })
            .await
            .unwrap();
        graph
            .ingest(GraphIngestInput {
                source_id: "test:branchsw:mac".into(),
                collected_at: now,
                device_name: "BranchSW".into(),
                kind: GraphDataKind::MacEntry,
                raw: "mac".into(),
                normalized: Some(json!({
                    "mac_entry": [
                        {"vrf": "global", "mac_address": "00:00:5e:00:53:20", "vlan": 10, "interface": "Gi0/12"}
                    ]
                })),
                canonical: None,
                evidence: None,
                normalizer_version: "test-v1".into(),
            })
            .await
            .unwrap();

        // Re-resolve after all peers are present to confirm bidirectional edges.
        graph.resolve_all_edges().await.unwrap();
        graph
    }

    #[tokio::test]
    async fn resolver_and_neighbors_traverse_multi_hop() {
        let graph = seed_three_node_topology().await;
        let res = graph
            .graph_neighbors(NeighborsRequest {
                device: "EdgeGW".into(),
                depth: 2,
                relations: vec![],
                include_stale: true,
            })
            .await
            .unwrap();
        let neighbors = res["neighbors"].as_array().unwrap();
        let core = neighbors.iter().find(|n| n["device"] == "CoreSW").unwrap();
        assert_eq!(core["depth"], 1);
        assert_eq!(core["confidence"], "confirmed_lldp_and_l3");
        let branch = neighbors
            .iter()
            .find(|n| n["device"] == "BranchSW")
            .unwrap();
        assert_eq!(branch["depth"], 2);
        let unresolved = res["unresolved_peers"].as_array().unwrap();
        assert!(unresolved.iter().any(|u| u["name"] == "UnregAP"));
    }

    #[tokio::test]
    async fn locate_endpoint_follows_arp_mac_and_lldp() {
        let graph = seed_three_node_topology().await;
        let res = graph
            .locate_endpoint(LocateEndpointRequest {
                ip: Some("198.51.100.20".into()),
                mac: None,
                include_stale: true,
            })
            .await
            .unwrap();
        assert_eq!(res["found"], true);
        assert_eq!(res["resolved_mac"], "00:00:5e:00:53:20");
        let edge_ports = res["edge_ports"].as_array().unwrap();
        assert_eq!(edge_ports.len(), 1);
        assert_eq!(edge_ports[0]["device_name"], "BranchSW");
        assert_eq!(edge_ports[0]["interface"], "Gi0/12");
        assert_eq!(edge_ports[0]["role"], "edge_port");

        // find_endpoint (InterfaceByMac) must also prefer canonical mac_entry entities.
        let lookup = graph
            .find_endpoint(
                EndpointLookup::InterfaceByMac,
                "00:00:5e:00:53:20",
                Some("BranchSW"),
            )
            .await
            .unwrap();
        assert_eq!(lookup["found"], true);
        assert_eq!(lookup["resource"], "mac_entry");
        assert_eq!(lookup["matches"][0]["interface"], "Gi0/12");
    }

    #[tokio::test]
    async fn path_and_impact_traverse_resolved_topology() {
        let graph = seed_three_node_topology().await;
        let path = graph
            .graph_path(PathRequest {
                src: "EdgeGW".into(),
                dst: "BranchSW".into(),
                max_hops: 6,
                include_stale: true,
            })
            .await
            .unwrap();
        assert_eq!(path["found"], true);
        assert_eq!(path["hop_count"], 2);
        assert_eq!(path["hops"][0]["from"], "EdgeGW");
        assert_eq!(path["hops"][0]["to"], "CoreSW");
        assert_eq!(path["hops"][1]["from"], "CoreSW");
        assert_eq!(path["hops"][1]["to"], "BranchSW");

        let impact = graph
            .graph_impact(ImpactRequest {
                device: "CoreSW".into(),
                interface: None,
                include_stale: true,
            })
            .await
            .unwrap();
        assert_eq!(impact["is_single_point_of_failure"], true);
        assert_eq!(impact["component_count_after_failure"], 2);
        assert!(!impact["affected_endpoints"].as_array().unwrap().is_empty());
    }

    #[tokio::test]
    async fn soft_invalidation_hides_removed_edges() {
        let graph = seed_three_node_topology().await;
        let later = Utc::now() + chrono::Duration::seconds(5);
        // Remove BranchSW LLDP entry from CoreSW
        graph
            .ingest(GraphIngestInput {
                source_id: "test:coresw:lldp:2".into(),
                collected_at: later,
                device_name: "CoreSW".into(),
                kind: GraphDataKind::Lldp,
                raw: "lldp".into(),
                normalized: Some(json!({
                    "lldp": [
                        {"interface": "Gi0/1", "neighbor_id": "edge-1", "system_name": "EdgeGW", "port_id": "Gi0/0"}
                    ]
                })),
                canonical: None,
                evidence: None,
                normalizer_version: "test-v1".into(),
            })
            .await
            .unwrap();

        let core_edges = graph
            .store()
            .edges_from_including_invalid(&mikomai_core::graph_identity::record_key("CoreSW"))
            .unwrap();
        assert!(core_edges.iter().any(|e| e.kind == "peer_lldp" && !e.valid));

        let active_edges = graph
            .store()
            .edges_from(&mikomai_core::graph_identity::record_key("CoreSW"))
            .unwrap();
        assert!(active_edges.iter().all(|e| e.valid));
        assert!(active_edges
            .iter()
            .filter(|e| e.kind == "peer_lldp")
            .all(|e| e.to_id != mikomai_core::graph_identity::record_key("BranchSW")));
    }

    #[tokio::test]
    async fn core_network_graph_snapshot_supports_all_five_analyses() {
        let graph = PortableGraph::in_memory().await.unwrap();
        let now = Utc::now();

        for dev in ["SW1", "SW2", "CORE"] {
            graph
                .upsert(
                    "device",
                    &mikomai_core::graph_identity::record_key(dev),
                    json!({
                        "name": dev,
                        "observation_id": format!("obs-{dev}"),
                        "observed_at": now.to_rfc3339(),
                    }),
                )
                .await
                .unwrap();
        }
        // VLAN 10 defined on SW1, SW2, CORE
        for dev in ["SW1", "SW2", "CORE"] {
            let vid_key = format!("{dev}:10");
            graph
                .upsert(
                    "vlan",
                    &mikomai_core::graph_identity::record_key(&vid_key),
                    json!({
                        "key": 10,
                        "device_name": dev,
                        "data": {"id": 10, "name": "CORP", "status": "up"},
                        "observation_id": format!("obs-{dev}"),
                        "observed_at": now.to_rfc3339(),
                    }),
                )
                .await
                .unwrap();
        }
        // Interfaces with switchport metadata (SW2 missing VLAN 10 on trunk to CORE)
        for (dev, name, allowed) in [
            ("SW1", "Gi0/1", "1,10"),
            ("CORE", "Gi0/1", "1,10"),
            ("CORE", "Gi0/2", "1,10"),
            ("SW2", "Gi0/1", "1,20"),
        ] {
            let if_key = format!("{dev}:{name}");
            graph
                .upsert(
                    "interface",
                    &mikomai_core::graph_identity::record_key(&if_key),
                    json!({
                        "key": name,
                        "name": name,
                        "device_name": dev,
                        "data": {
                            "name": name,
                            "status": "up",
                            "switchport": {
                                "mode": "trunk",
                                "native_vlan": 1,
                                "trunk_allowed_vlans": allowed,
                            }
                        },
                        "observation_id": format!("obs-{dev}"),
                        "observed_at": now.to_rfc3339(),
                    }),
                )
                .await
                .unwrap();
        }
        // LLDP peer edges
        graph
            .edge_with_data(
                "peer_lldp",
                &mikomai_core::graph_identity::record_key("SW1"),
                &mikomai_core::graph_identity::record_key("CORE"),
                Some("obs-SW1"),
                json!({"from_interface": "Gi0/1", "to_interface": "Gi0/1", "confidence": "observed_lldp"}),
            )
            .unwrap();
        graph
            .edge_with_data(
                "peer_lldp",
                &mikomai_core::graph_identity::record_key("CORE"),
                &mikomai_core::graph_identity::record_key("SW2"),
                Some("obs-CORE"),
                json!({"from_interface": "Gi0/2", "to_interface": "Gi0/1", "confidence": "observed_lldp"}),
            )
            .unwrap();

        // Route on CORE for RFC 5737 prefix (no default -> blackhole on removal)
        graph
            .upsert(
                "route",
                &mikomai_core::graph_identity::record_key("CORE:203.0.113.0/24"),
                json!({
                    "key": "203.0.113.0/24",
                    "device_name": "CORE",
                    "data": {"destination": "203.0.113.0/24", "gateway": "192.0.2.1", "interface": "Gi0/3", "protocol": "static"},
                    "observation_id": "obs-CORE",
                    "observed_at": now.to_rfc3339(),
                }),
            )
            .await
            .unwrap();

        // UC3: Route impact
        let r_imp = graph
            .graph_route_impact(mikomai_core::network::graph::RouteImpactRequest {
                prefix: "203.0.113.0/24".into(),
                device: None,
                vrf: None,
                next_hop: None,
                include_stale: true,
            })
            .await
            .unwrap();
        assert_eq!(r_imp["removed_count"], 1);
        assert_eq!(r_imp["blackholed_scopes"].as_array().unwrap().len(), 1);

        // UC4: Common transit
        let ct = graph
            .graph_common_transit(mikomai_core::network::graph::CommonTransitRequest {
                flows: vec![mikomai_core::network::graph::FlowSpec {
                    src: "SW1".into(),
                    dst: "SW2".into(),
                    vrf: None,
                }],
                targets: Vec::new(),
                anchor_src: None,
                include_stale: true,
            })
            .await
            .unwrap();
        assert!(ct["dominators"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["device"] == "CORE"));

        // UC5: VLAN continuity detects SW2 trunk mismatch
        let vc = graph
            .graph_vlan_continuity(mikomai_core::network::graph::VlanContinuityRequest {
                vlan_id: 10,
                devices: Vec::new(),
                src_device: Some("SW1".into()),
                dst_device: Some("SW2".into()),
                include_stale: true,
            })
            .await
            .unwrap();
        assert_eq!(vc["is_continuous"], false);
        assert_eq!(vc["src_dst_reachable"], false);
        assert_eq!(vc["breaks"][0]["reason"], "trunk_vlan_not_allowed");

        // UC1 v2: Impact analysis
        let imp = graph
            .graph_impact_v2(mikomai_core::network::graph::ImpactRequest {
                device: "CORE".into(),
                interface: None,
                include_stale: true,
            })
            .await
            .unwrap();
        assert_eq!(imp["is_single_point_of_failure"], true);
        assert_eq!(imp["severity"], "outage");
    }
}
