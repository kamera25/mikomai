use super::*;
use crate::error::{CoreError, CoreResult};
use crate::schema::arp::ArpEntryType;
use chrono::Utc;
#[test]
fn generic_canonicalization_preserves_yamaha_relationships_and_retries_invalid_selection() {
    let raw = include_str!("../fixtures/yamaha-show-arp.txt");
    let extracted = extract(raw);
    assert_eq!(extracted.candidates.interfaces, ["LAN2", "LAN1(port1)"]);
    let mut attempts = 0;
    let result = canonicalize(raw, "router", "yamaha", Utc::now(), |prompt, grammar| {
            attempts += 1;
            assert!(grammar.contains("ip ::= \"0\" | \"1\""));
            if attempts == 1 {
                // Valid indexes but MACs on different source rows must be rejected.
                return Ok(r#"{"is_arp_table":true,"entries":[{"ip_idx":0,"mac_idx":1,"interface_idx":0,"type":"dynamic","age_seconds":765},{"ip_idx":1,"mac_idx":0,"interface_idx":1,"type":"dynamic","age_seconds":1194}]}"#.into());
            }
            assert!(prompt.contains("rejected"));
            Ok(r#"{"is_arp_table":true,"entries":[{"ip_idx":0,"mac_idx":0,"interface_idx":0,"type":"dynamic","age_seconds":765},{"ip_idx":1,"mac_idx":1,"interface_idx":1,"type":"dynamic","age_seconds":1194}]}"#.into())
        }).unwrap();
    assert_eq!(attempts, 2);
    assert_eq!(result.table.arp_table[1].ip_address, "192.0.2.10");
    assert_eq!(
        result.table.arp_table[1].interface.as_deref(),
        Some("LAN1(port1)")
    );
    assert_eq!(result.table.arp_table[1].age_seconds, Some(1194));
    assert_eq!(
        result.table.arp_table[1].mac_address.as_deref(),
        Some("44:55:66:b3:37:22")
    );
}

#[test]
fn rejects_unrecognized_output_and_missing_or_invented_relationships() {
    assert!(
        canonicalize("permission denied", "r", "unknown", Utc::now(), |_, _| Ok(
            r#"{"is_arp_table":false,"entries":[]}"#.into()
        ))
        .is_err()
    );
    assert!(canonicalize("", "r", "unknown", Utc::now(), |_, _| panic!(
        "empty output must not infer"
    ))
    .is_err());
    let raw = "custom header\nport-z aa:bb:cc:dd:ee:ff 192.0.2.10 static\nport-y 192.0.2.11 00:11:22:33:44:55 50";
    let output = r#"{"is_arp_table":true,"entries":[{"ip_idx":0,"mac_idx":0,"interface_idx":0,"type":"static","age_seconds":null}]}"#;
    assert!(
        canonicalize(raw, "r", "unknown", Utc::now(), |_, _| Ok(output.into()))
            .unwrap_err()
            .message
            .contains("missing")
    );
    let empty = canonicalize(
        "Empty ARP table: 0 entries",
        "r",
        "unknown",
        Utc::now(),
        |_, _| Ok(r#"{"is_arp_table":true,"entries":[]}"#.into()),
    )
    .unwrap();
    assert!(empty.table.arp_table.is_empty());
}

#[test]
fn lookup_native_and_canonical_tables_without_inventing_absence() {
    let mac = "ea:f1:92:50:7b:c3";
    let raw = "? (192.0.2.10) at ea:f1:92:50:7b:c3 on en0 ifscope [ethernet]";
    assert!(mac_lookup_answer("localhost", mac, raw).contains("対応IP: 192.0.2.10"));
    assert!(mac_lookup_answer(
        "localhost",
        "00:01:02:03:04:05",
        "? (192.0.2.11) at 0:1:2:3:4:5 on en0"
    )
    .contains("192.0.2.11"));
    for raw in [
        "? (192.0.2.12) at (incomplete) on en0",
        r#"{"arp_table":[]}"#,
    ] {
        assert!(mac_lookup_answer("localhost", mac, raw).contains("存在しません"));
    }
    for raw in ["", "  \n", "permission denied", "not JSON", "{}"] {
        assert!(mac_lookup_answer("localhost", mac, raw).contains("判定できません"));
    }
    let observed = "setup.netvolante.jp (192.168.50.1) at ac:44:f2:91:fa:f8 on en0 ifscope [ethernet]\n? (192.168.50.3) at (incomplete) on en0 ifscope [ethernet]\n? (192.168.50.8) at 0:2b:f5:3c:cc:7c on en0 ifscope [ethernet]\n? (192.168.50.27) at ea:f1:92:50:7b:c3 on en0 ifscope [ethernet]\nmdns.mcast.net (224.0.0.251) at 1:0:5e:0:0:fb on en0 ifscope permanent [ethernet]";
    assert!(mac_lookup_answer("localhost", mac, observed).contains("対応IP: 192.168.50.27"));
    assert!(mac_lookup_answer(
        "router",
        mac,
        r#"{"arp_table":[{"ip_address":"192.0.2.10","mac_address":"EA-F1-92-50-7B-C3"}]}"#
    )
    .contains("192.0.2.10"));
}

#[test]
fn lookup_router_headers_dotted_mac_and_reject_partial_or_error_output() {
    let mac = "62:4f:b0:f6:25:23";
    let cisco = "Protocol  Address          Age (min)  Hardware Addr   Type   Interface\nInternet  192.168.50.23  2  624f.b0f6.2523  ARPA  Vlan1\nInternet 192.168.50.24 0 Incomplete ARPA";
    assert!(mac_lookup_answer("NakaokuGW", mac, cisco).contains("対応IP: 192.168.50.23"));
    assert!(mac_lookup_answer("NakaokuGW", "00:11:22:33:44:55", cisco).contains("存在しません"));
    assert!(mac_lookup_answer(
        "NakaokuGW",
        mac,
        "Protocol Address Age (min) Hardware Addr Type Interface"
    )
    .contains("存在しません"));
    let yamaha =
        "IP Address MAC Address TTL(sec) Interface\n192.168.50.23 62:4f:b0:f6:25:23 100 LAN1";
    assert!(mac_lookup_answer("NakaokuGW", mac, yamaha).contains("192.168.50.23"));
    for raw in [
        "% Invalid input detected at '^' marker.",
        "Protocol Address Age Hardware Addr Type Interface\npermission denied",
        "Internet 192.168.50.23 broken ARPA Vlan1",
        r#"{"arp_table":[{}]}"#,
        r#"{"arp_table":[{"ip_address":"192.168.50.23","mac_address":"broken"}]}"#,
    ] {
        assert!(parse_observed_table(raw).is_err(), "{raw}");
        assert!(!mac_lookup_answer("NakaokuGW", mac, raw).contains("存在しません"));
    }
}

#[test]
fn extracts_reconstructs_and_rejects_non_cooccurring_candidates() {
    let raw = "Protocol Address Age Hardware Addr Type Interface\nInternet 192.0.2.1 2 0011.2233.4455 ARPA Gi1/0/1\nInternet 192.0.2.2 3 00aa.bbcc.ddee ARPA Gi1/0/2";
    let extracted = extract(raw);
    assert_eq!(
        extracted.candidates.ip_addresses,
        ["192.0.2.1", "192.0.2.2"]
    );
    assert_eq!(
        extracted.candidates.mac_addresses,
        ["00:11:22:33:44:55", "00:aa:bb:cc:dd:ee"]
    );
    let table = reconstruct_and_validate(
        ArpSelection {
            entries: vec![
                ArpEntrySelection {
                    ip_idx: 0,
                    mac_idx: Some(0),
                    interface_idx: Some(0),
                    entry_type: ArpEntryType::Dynamic,
                    age_seconds: Some(2),
                },
                ArpEntrySelection {
                    ip_idx: 1,
                    mac_idx: Some(1),
                    interface_idx: Some(1),
                    entry_type: ArpEntryType::Dynamic,
                    age_seconds: Some(3),
                },
            ],
        },
        &extracted,
        "r1",
        "ios",
        Utc::now(),
    )
    .unwrap();
    assert_eq!(table.arp_table[0].interface.as_deref(), Some("Gi1/0/1"));
    let error = reconstruct_and_validate(
        ArpSelection {
            entries: vec![
                ArpEntrySelection {
                    ip_idx: 0,
                    mac_idx: Some(1),
                    interface_idx: Some(0),
                    entry_type: ArpEntryType::Dynamic,
                    age_seconds: Some(2),
                },
                ArpEntrySelection {
                    ip_idx: 1,
                    mac_idx: Some(1),
                    interface_idx: Some(1),
                    entry_type: ArpEntryType::Dynamic,
                    age_seconds: Some(3),
                },
            ],
        },
        &extracted,
        "r1",
        "ios",
        Utc::now(),
    )
    .unwrap_err();
    assert!(error.message.contains("co-occur") || error.message.contains("missing source-line"));
}

#[test]
fn keeps_ttl_scalar_out_of_interfaces_and_allows_incomplete() {
    let raw = "192.0.2.10 1004 0011.2233.4455 dynamic LAN1\n192.0.2.11 (incomplete)";
    let extracted = extract(raw);
    assert_eq!(extracted.candidates.interfaces, ["LAN1"]);
    let table = reconstruct_and_validate(
        ArpSelection {
            entries: vec![
                ArpEntrySelection {
                    ip_idx: 0,
                    mac_idx: Some(0),
                    interface_idx: Some(0),
                    entry_type: ArpEntryType::Dynamic,
                    age_seconds: Some(1004),
                },
                ArpEntrySelection {
                    ip_idx: 1,
                    mac_idx: None,
                    interface_idx: None,
                    entry_type: ArpEntryType::Incomplete,
                    age_seconds: None,
                },
            ],
        },
        &extracted,
        "r1",
        "yamaha",
        Utc::now(),
    )
    .unwrap();
    assert_eq!(table.arp_table[1].mac_address, None);
    assert_eq!(table.arp_table[1].interface, None);
}

#[test]
fn nev_canonicalizes_per_line_with_strict_error_and_threshold_rejection() {
    use crate::nev::{ChoiceDecision, ChoiceQuestion, DecisionPort, NevPolicy};
    struct MockArpNev {
        table_yes: bool,
        line_override: Option<(&'static str, &'static str, f32)>,
    }
    impl DecisionPort for MockArpNev {
        fn score_choice(&self, q: &ChoiceQuestion, _: f32) -> CoreResult<ChoiceDecision> {
            let (label, conf) = match q.task {
                "arp.is_table" => {
                    if self.table_yes {
                        ("yes", 0.95)
                    } else {
                        ("no", 0.92)
                    }
                }
                "arp.line_kind" => {
                    if let Some((needle, lbl, c)) = self.line_override {
                        if q.context.contains(needle) {
                            return Ok(ChoiceDecision {
                                task: q.task.into(),
                                selected_key: "X".into(),
                                selected_label: lbl.into(),
                                confidence: c,
                                scores: vec![],
                                backend: "mock".into(),
                                elapsed_ms: 0,
                            });
                        }
                    }
                    if q.context.starts_with("IP Address") {
                        ("header", 0.95)
                    } else if q.context.starts_with("Total:") {
                        ("footer_or_blank", 0.90)
                    } else if q.context.contains("% Invalid") {
                        ("error", 0.99)
                    } else {
                        ("data", 0.96)
                    }
                }
                "arp.entry_type" => {
                    if q.context.contains("incomplete") {
                        ("incomplete", 0.97)
                    } else if q.context.contains("static") {
                        ("static", 0.91)
                    } else {
                        ("dynamic", 0.93)
                    }
                }
                other => return Err(CoreError::internal(format!("unexpected task: {other}"))),
            };
            Ok(ChoiceDecision {
                task: q.task.into(),
                selected_key: "A".into(),
                selected_label: label.into(),
                confidence: conf,
                scores: vec![],
                backend: "mock".into(),
                elapsed_ms: 0,
            })
        }
        fn extract_structured(
            &self,
            task: &str,
            prompt: &str,
            grammar: &str,
            _: &serde_json::Value,
        ) -> CoreResult<String> {
            assert_eq!(task, "arp.row_extract");
            assert!(grammar.contains("ip ::= \"0\""));
            if prompt.contains("192.0.2.10") {
                Ok(r#"{"ip_idx":0,"mac_idx":0,"interface_idx":0,"age_seconds":1004}"#.into())
            } else {
                Ok(r#"{"ip_idx":0,"mac_idx":0,"interface_idx":0,"age_seconds":null}"#.into())
            }
        }
    }

    let policy = NevPolicy::default();
    let raw = "IP Address MAC Address TTL(sec) Interface\n192.0.2.10 00:11:22:33:44:55 1004 LAN1\n192.0.2.11 (incomplete)\nTotal: 2 entries";
    let result = canonicalize_nev(
        raw,
        "r1",
        "yamaha",
        Utc::now(),
        &MockArpNev {
            table_yes: true,
            line_override: None,
        },
        &policy,
    )
    .unwrap();
    assert_eq!(result.table.arp_table.len(), 2);
    assert_eq!(result.table.arp_table[0].age_seconds, Some(1004));
    assert_eq!(result.table.arp_table[0].interface.as_deref(), Some("LAN1"));
    assert_eq!(result.table.arp_table[1].r#type, ArpEntryType::Incomplete);
    assert_eq!(result.table.arp_table[1].mac_address, None);

    // Table rejected by is_table judgment.
    assert!(canonicalize_nev(
        "permission denied",
        "r1",
        "unknown",
        Utc::now(),
        &MockArpNev {
            table_yes: false,
            line_override: None,
        },
        &policy,
    )
    .is_err());

    // Strict error-line rejection even if table_yes=true.
    assert!(canonicalize_nev(
        "192.0.2.10 00:11:22:33:44:55 LAN1\n% Invalid input",
        "r1",
        "cisco",
        Utc::now(),
        &MockArpNev {
            table_yes: true,
            line_override: None,
        },
        &policy,
    )
    .is_err());

    // Low-confidence line rejects the whole table.
    assert!(canonicalize_nev(
        "192.0.2.10 00:11:22:33:44:55 LAN1\nmystery line",
        "r1",
        "unknown",
        Utc::now(),
        &MockArpNev {
            table_yes: true,
            line_override: Some(("mystery", "footer_or_blank", 0.40)),
        },
        &policy,
    )
    .is_err());

    // IP-bearing line misclassified as header rejects the whole table.
    assert!(canonicalize_nev(
        "192.0.2.10 00:11:22:33:44:55 LAN1",
        "r1",
        "unknown",
        Utc::now(),
        &MockArpNev {
            table_yes: true,
            line_override: Some(("192.0.2.10", "header", 0.95)),
        },
        &policy,
    )
    .is_err());
}

#[test]
fn nev_recovers_dropped_ttl_or_age_from_header_unit() {
    use crate::nev::{ChoiceDecision, ChoiceQuestion, DecisionPort, NevPolicy};
    struct NullAgeNev;
    impl DecisionPort for NullAgeNev {
        fn score_choice(&self, q: &ChoiceQuestion, _: f32) -> CoreResult<ChoiceDecision> {
            let label = match q.task {
                "arp.is_table" => "yes",
                "arp.line_kind" => {
                    if q.context.contains("TTL(") || q.context.contains("Age (min)") {
                        "header"
                    } else if q.context.starts_with("カウント数") {
                        "footer_or_blank"
                    } else {
                        "data"
                    }
                }
                "arp.entry_type" => {
                    if q.context.contains("Incomplete") {
                        "incomplete"
                    } else {
                        "dynamic"
                    }
                }
                other => return Err(CoreError::internal(format!("unexpected task: {other}"))),
            };
            Ok(ChoiceDecision {
                task: q.task.into(),
                selected_key: "A".into(),
                selected_label: label.into(),
                confidence: 0.95,
                scores: vec![],
                backend: "mock".into(),
                elapsed_ms: 0,
            })
        }

        fn extract_structured(
            &self,
            task: &str,
            prompt: &str,
            _: &str,
            _: &serde_json::Value,
        ) -> CoreResult<String> {
            assert_eq!(task, "arp.row_extract");
            assert!(prompt.contains("Table header:"));
            if prompt.contains("Incomplete") {
                Ok(r#"{"ip_idx":0,"mac_idx":null,"interface_idx":null,"age_seconds":null}"#.into())
            } else {
                Ok(r#"{"ip_idx":0,"mac_idx":0,"interface_idx":0,"age_seconds":null}"#.into())
            }
        }
    }

    let policy = NevPolicy::default();
    let yamaha_raw = "カウント数: 2\nインタフェース IPアドレス        MACアドレス       TTL(秒)\nLAN2           124.245.62.137    cc:ef:48:2b:62:c6  365\nLAN1(port1)    192.168.50.4      62:85:59:82:87:8b 1037";
    let yamaha = canonicalize_nev(
        yamaha_raw,
        "NakaokuGW",
        "yamaha",
        Utc::now(),
        &NullAgeNev,
        &policy,
    )
    .unwrap();
    assert_eq!(yamaha.table.arp_table[0].age_seconds, Some(365));
    assert_eq!(yamaha.table.arp_table[1].age_seconds, Some(1037));

    let cisco_raw = "Protocol  Address          Age (min)  Hardware Addr   Type   Interface\nInternet  192.168.50.23           2   624f.b0f6.2523  ARPA   Vlan1\nInternet  192.168.50.24           -   0011.2233.4455  ARPA   Vlan1\nInternet  192.168.50.25           0   Incomplete      ARPA";
    let cisco = canonicalize_nev(
        cisco_raw,
        "gw",
        "cisco_ios",
        Utc::now(),
        &NullAgeNev,
        &policy,
    )
    .unwrap();
    assert_eq!(cisco.table.arp_table[0].age_seconds, Some(120));
    assert_eq!(cisco.table.arp_table[1].age_seconds, None);
    assert_eq!(cisco.table.arp_table[2].age_seconds, None);
}
