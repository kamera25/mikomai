use super::query::{mac_table_ports, normalize_mac};
use super::*;
use crate::router_schema::ROUTER_RESOURCES;
use chrono::{DateTime, Duration, Utc};
use serde_json::json;
#[tokio::test]
async fn native_router_tables_enforce_schema_and_preserve_scoped_facts() {
    let path = std::env::temp_dir().join(format!("mikomai-router-schema-{}", uuid::Uuid::new_v4()));
    let graph = PortableGraph::initialize_at(&path).await.unwrap();
    graph.define_schema().await.unwrap();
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
    // Exercise every actual table, typed column and index against RocksDB.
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
        .select(
            "SELECT * FROM observation WHERE device_name = $value;",
            "invalid"
        )
        .await
        .unwrap()
        .is_empty());
    assert!(graph
        .router_facts("lldp; DELETE device", "r1")
        .await
        .is_err());
    assert!(graph.router_facts("openconfig", "r1").await.is_err());
    // The database enforces types and protocol ranges independently of ingestion.
    let mut bad = rows[0].clone();
    bad.as_object_mut().unwrap().remove("id");
    bad["version"] = json!(4);
    assert!(graph
        .upsert("ospf", "bad-version", bad.clone())
        .await
        .is_err());
    bad["version"] = json!("2");
    assert!(graph.upsert("ospf", "bad-type", bad).await.is_err());
    let mut response = graph
        .db
        .query("INFO FOR DB;")
        .await
        .unwrap()
        .check()
        .unwrap();
    let info: Option<Value> = response.take(0).unwrap();
    let info = info.unwrap();
    assert!(info["tables"].get("ospf").is_some());
    assert!(info["tables"].get("lldp").is_some());
    assert!(info["tables"].get("openconfig").is_none());
    drop(graph);
    let mut reopened = None;
    for _ in 0..100 {
        match PortableGraph::initialize_at(&path).await {
            Ok(graph) => {
                reopened = Some(graph);
                break;
            }
            Err(error) if error.contains("LOCK") || error.contains("lock") => {
                tokio::time::sleep(std::time::Duration::from_millis(20)).await
            }
            Err(error) => panic!("Reopening graph failed: {error}"),
        }
    }
    let graph = reopened.expect("RocksDB should release its lock after drop");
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
    let path =
        std::env::temp_dir().join(format!("mikomai-portable-graph-{}", uuid::Uuid::new_v4()));
    let graph = PortableGraph::initialize_at(&path).await.unwrap();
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
    graph.ingest(GraphIngestInput { source_id:"swift:arp".into(),collected_at:Utc::now(),device_name:"gw01".into(),kind:GraphDataKind::Arp,raw:String::new(),normalized:None,
            canonical:Some(json!({"arp_table":[{"ip_address":"10.0.0.10","mac_address":"aa:bb:cc:dd:ee:ff","interface":"vlan10"}]})),evidence:None,normalizer_version:"test".into() }).await.unwrap();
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
    drop(graph);
    let _ = std::fs::remove_dir_all(path);
}

#[cfg(test)]
mod app_document_tests {
    use super::*;
    #[tokio::test]
    async fn documents_share_the_graph_store_and_reject_unknown_collections() {
        let path = std::env::temp_dir().join(format!("mikomai-documents-{}", uuid::Uuid::new_v4()));
        let db = PortableGraph::initialize_at(&path).await.unwrap();
        assert!(db.load_app_document("sessions").await.unwrap().is_none());
        let payload = json!({"sessions":[{"id":"test","messages":[{"text":"日本語\nquoted"}]}], "activeSessionID":"test"});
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
        db.db
            .query("UPSERT settings:current CONTENT {schema_version: 999, payload: '{}'};")
            .await
            .unwrap()
            .check()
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
        owner
            .db
            .query("DEFINE FIELD OVERWRITE payload ON TABLE approvals TYPE int;")
            .await
            .unwrap()
            .check()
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
            .db
            .query("REMOVE FIELD payload ON TABLE approvals;")
            .await
            .unwrap()
            .check()
            .unwrap();
        assert_eq!(
            client.approve_operation(&id, &hash).await.unwrap()["status"],
            "approved"
        );
        assert!(owner.approve_operation(&id, &hash).await.is_err());
        assert!(client.claim_operation(&id, "wrong").await.is_err());
        owner
            .db
            .query("DEFINE FIELD OVERWRITE payload ON TABLE approvals TYPE int;")
            .await
            .unwrap()
            .check()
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
            .db
            .query("REMOVE FIELD payload ON TABLE approvals;")
            .await
            .unwrap()
            .check()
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
    }
}
