use super::canonical::{
    evidence, extract, reconstruct_and_validate, validate_canonical_table, ArpEntrySelection,
    ArpSelection, CanonicalArpResult,
};
use crate::error::{CoreError, CoreResult};
use crate::network::canonicalization::EvidenceLine;
use crate::schema::arp::{ArpEntryType, ArpMetadata, UniversalArpTable};
use chrono::{DateTime, Utc};
use serde::Deserialize;

fn arp_table_question(raw: &str) -> crate::nev::ChoiceQuestion {
    crate::nev::ChoiceQuestion {
        task: "arp.is_table",
        instructions: "Decide whether the raw CLI output represents ARP/neighbor table entries (or a positively identified empty ARP table) with no command errors. Different OS/vendor column orders, space-separated IP/MAC/TTL/interface columns, or a single entry row are valid. Answer 'no' only for command errors, permission denied, truncated error messages, or unrelated non-ARP text.",
        context: raw.to_string(),
        options: vec![
            crate::nev::ChoiceOption {
                key: "A",
                label: "yes",
                description: "Contains ARP/neighbor IP-MAC entries (even 1 row or unusual column order) or positively indicates an empty ARP table, with no error lines.",
            },
            crate::nev::ChoiceOption {
                key: "B",
                label: "no",
                description: "Command error, permission denied, invalid input, truncated output, or unrelated text that is not an ARP table.",
            },
        ],
    }
}

fn arp_line_question(line: &str) -> crate::nev::ChoiceQuestion {
    crate::nev::ChoiceQuestion {
        task: "arp.line_kind",
        instructions: "Classify this single line from a network CLI ARP output.",
        context: line.to_string(),
        options: vec![
            crate::nev::ChoiceOption {
                key: "A",
                label: "data",
                description: "An ARP table entry row containing an IP address and a MAC address or incomplete state.",
            },
            crate::nev::ChoiceOption {
                key: "B",
                label: "header",
                description: "A column header line, divider line (---/===), or command delimiter (=== command: ... ===).",
            },
            crate::nev::ChoiceOption {
                key: "C",
                label: "footer_or_blank",
                description: "A harmless summary/metadata count line (e.g. 'Total: 3 entries') or decorative footer.",
            },
            crate::nev::ChoiceOption {
                key: "D",
                label: "error",
                description: "An error message, permission failure, invalid input, truncated marker, or unrecognized non-ARP line.",
            },
        ],
    }
}

fn arp_entry_type_question(line: &str) -> crate::nev::ChoiceQuestion {
    crate::nev::ChoiceQuestion {
        task: "arp.entry_type",
        instructions: "Select the ARP entry type for this single ARP table row.",
        context: line.to_string(),
        options: vec![
            crate::nev::ChoiceOption {
                key: "A",
                label: "dynamic",
                description: "Learned dynamically / normal active ARP entry without explicit static/permanent/incomplete marker.",
            },
            crate::nev::ChoiceOption {
                key: "B",
                label: "static",
                description: "Explicitly marked static / manual.",
            },
            crate::nev::ChoiceOption {
                key: "C",
                label: "incomplete",
                description: "Marked incomplete / (incomplete) / unresolved with no MAC address.",
            },
            crate::nev::ChoiceOption {
                key: "D",
                label: "permanent",
                description: "Explicitly marked permanent (e.g. multicast/fixed macOS entry).",
            },
        ],
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RowRelationSelection {
    ip_idx: usize,
    mac_idx: Option<usize>,
    interface_idx: Option<usize>,
    age_seconds: Option<u32>,
}

fn row_relation_grammar(ip_count: usize, mac_count: usize, interface_count: usize) -> String {
    fn indexes(count: usize, nullable: bool) -> String {
        let mut values = (0..count).map(|i| format!("\"{i}\"")).collect::<Vec<_>>();
        if nullable || values.is_empty() {
            values.push("\"null\"".into());
        }
        values.join(" | ")
    }
    format!(
        r#"root ::= "{{" ws "\"ip_idx\"" ws ":" ws ip ws "," ws "\"mac_idx\"" ws ":" ws mac ws "," ws "\"interface_idx\"" ws ":" ws interface ws "," ws "\"age_seconds\"" ws ":" ws age ws "}}" ws
ip ::= {ip}
mac ::= {mac}
interface ::= {interface}
age ::= "null" | "0" | [1-9] [0-9]{{0,9}}
ws ::= [ \t\n\r]*
"#,
        ip = indexes(ip_count, false),
        mac = indexes(mac_count, true),
        interface = indexes(interface_count, true)
    )
}

fn row_relation_schema(
    ip_count: usize,
    mac_count: usize,
    interface_count: usize,
) -> serde_json::Value {
    let opt_idx = |count: usize| -> serde_json::Value {
        if count == 0 {
            serde_json::json!({"type": "null"})
        } else {
            serde_json::json!({
                "anyOf": [
                    { "type": "integer", "minimum": 0, "maximum": count - 1 },
                    { "type": "null" }
                ]
            })
        }
    };
    serde_json::json!({
        "type": "object",
        "properties": {
            "ip_idx": { "type": "integer", "minimum": 0, "maximum": ip_count.saturating_sub(1) },
            "mac_idx": opt_idx(mac_count),
            "interface_idx": opt_idx(interface_count),
            "age_seconds": { "anyOf": [{ "type": "integer", "minimum": 0, "maximum": 1_000_000_000 }, { "type": "null" }] }
        },
        "required": ["ip_idx", "mac_idx", "interface_idx", "age_seconds"]
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AgeUnit {
    Seconds,
    Minutes,
}

fn detect_header_age_unit(header_lines: &[&str]) -> Option<AgeUnit> {
    if header_lines.is_empty() {
        return None;
    }
    let joined = header_lines.join(" ").to_ascii_lowercase();
    if ["vlan", "metric", "mtu", "hops"]
        .iter()
        .any(|ambiguous| joined.contains(ambiguous))
    {
        return None;
    }
    let has_minutes = [
        "age(min)",
        "age (min)",
        "age(分)",
        "age (分)",
        "ttl(min)",
        "ttl (min)",
        "ttl(分)",
        "ttl (分)",
    ]
    .iter()
    .any(|marker| joined.contains(marker));
    let has_seconds = [
        "ttl(秒)",
        "ttl (秒)",
        "ttl(sec)",
        "ttl (sec)",
        "age(sec)",
        "age (sec)",
        "age(秒)",
        "age (秒)",
        "age_seconds",
    ]
    .iter()
    .any(|marker| joined.contains(marker))
        || (!has_minutes
            && joined
                .split(|c: char| !c.is_alphanumeric())
                .any(|tok| tok == "ttl"));
    match (has_seconds, has_minutes) {
        (true, false) => Some(AgeUnit::Seconds),
        (false, true) => Some(AgeUnit::Minutes),
        _ => None,
    }
}

/// Nev-style one-judgment-per-request ARP canonicalization:
/// 1. Table validity gate (`arp.is_table` against `policy.arp_table_min`).
/// 2. Per-line stateless classification (`data`/`header`/`footer_or_blank`/`error`).
///    Any `error` line, uncertain line, or dropped IP-bearing line rejects the table.
/// 3. Per-data-row `type` judgment (`arp.entry_type` against `policy.arp_type_min`).
/// 4. Per-data-row constrained relation/age extraction when ambiguous.
/// 5. Shared deterministic validation (`reconstruct_and_validate`).
pub fn canonicalize_nev(
    raw: &str,
    device: &str,
    os_type: &str,
    collected_at: DateTime<Utc>,
    decision_port: &dyn crate::nev::DecisionPort,
    policy: &crate::nev::NevPolicy,
) -> CoreResult<CanonicalArpResult> {
    if raw.trim().is_empty() {
        return Err(CoreError::internal(
            "ARP取得結果が空のため、有無を判定できません。",
        ));
    }
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(raw) {
        if let Ok(table) = validate_canonical_table(&value, device) {
            return Ok(CanonicalArpResult {
                table,
                evidence: evidence(&extract(raw)),
            });
        }
    }
    let extracted = extract(raw);

    // 1. Table-level validity judgment.
    let table_decision =
        decision_port.score_choice(&arp_table_question(raw), policy.arp_table_min)?;
    if table_decision.accepted_label(policy.arp_table_min) != Some("yes") {
        return Err(CoreError::internal(
            "Output is not a complete ARP table (nev rejected)",
        ));
    }

    // 2. Per-line stateless classification (strict error/uncertainty rejection).
    let mut data_line_numbers = std::collections::HashSet::new();
    let mut header_lines = Vec::new();
    let mut pre_data_non_numeric_lines = Vec::new();
    for (idx, text) in raw.lines().enumerate() {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            continue;
        }
        let line_decision =
            decision_port.score_choice(&arp_line_question(trimmed), policy.arp_line_min)?;
        let Some(kind) = line_decision.accepted_label(policy.arp_line_min) else {
            return Err(CoreError::validation(format!(
                "ARP line {} classification below confidence threshold ({:.2} < {:.2}): {}",
                idx + 1,
                line_decision.confidence,
                policy.arp_line_min,
                trimmed
            )));
        };
        match kind {
            "data" => {
                data_line_numbers.insert(idx + 1);
            }
            "header" => {
                header_lines.push(trimmed);
            }
            "footer_or_blank" => {
                if data_line_numbers.is_empty() && !trimmed.chars().any(|c| c.is_ascii_digit()) {
                    pre_data_non_numeric_lines.push(trimmed);
                }
            }
            "error" => {
                return Err(CoreError::validation(format!(
                    "ARP output contains error/invalid line {}: {}",
                    idx + 1,
                    trimmed
                )));
            }
            other => {
                return Err(CoreError::internal(format!(
                    "unexpected ARP line classification: {other}"
                )))
            }
        }
    }
    let header_context = if !header_lines.is_empty() {
        header_lines
    } else {
        pre_data_non_numeric_lines
    };
    let header_age_unit = detect_header_age_unit(&header_context);
    let header_text = if header_context.is_empty() {
        String::from("(none)")
    } else {
        header_context.join("\n")
    };

    // 3. Completeness invariant: every IP-bearing line must be classified as `data`.
    for line in &extracted.evidence {
        if !line.ip_indexes.is_empty() && !data_line_numbers.contains(&line.line) {
            return Err(CoreError::validation(format!(
                "ARP IP-bearing line {} was not classified as data",
                line.line
            )));
        }
    }
    let data_evidence: Vec<&EvidenceLine> = extracted
        .evidence
        .iter()
        .filter(|line| data_line_numbers.contains(&line.line) && !line.ip_indexes.is_empty())
        .collect();
    if data_evidence.is_empty() {
        if extracted.candidates.ip_addresses.is_empty() {
            return Ok(CanonicalArpResult {
                table: UniversalArpTable {
                    version: "1.0".into(),
                    metadata: ArpMetadata {
                        generated_at: collected_at,
                        source_device: device.into(),
                        os_type: os_type.into(),
                    },
                    arp_table: vec![],
                },
                evidence: evidence(&extracted),
            });
        }
        return Err(CoreError::internal(
            "ARP output contains IP candidates without classified data rows",
        ));
    }

    // 4. Per-data-row judgment & row-scoped extraction (no cross-row batching).
    let mut entries = Vec::with_capacity(data_evidence.len());
    for line in data_evidence {
        let type_decision = decision_port
            .score_choice(&arp_entry_type_question(&line.text), policy.arp_type_min)?;
        let Some(entry_type_label) = type_decision.accepted_label(policy.arp_type_min) else {
            return Err(CoreError::validation(format!(
                "ARP entry type on line {} below confidence threshold ({:.2} < {:.2})",
                line.line, type_decision.confidence, policy.arp_type_min
            )));
        };
        let entry_type = match entry_type_label {
            "dynamic" => ArpEntryType::Dynamic,
            "static" => ArpEntryType::Static,
            "incomplete" => ArpEntryType::Incomplete,
            "permanent" => ArpEntryType::Permanent,
            other => {
                return Err(CoreError::internal(format!(
                    "unexpected ARP entry type: {other}"
                )))
            }
        };

        let needs_extraction = line.ip_indexes.len() > 1
            || line.mac_indexes.len() > 1
            || line.interface_indexes.len() > 1
            || !line.scalar_values.is_empty();

        let (ip_idx, mac_idx, interface_idx, age_seconds) = if !needs_extraction {
            let ip_idx = line.ip_indexes[0];
            let mac_idx = line.mac_indexes.first().copied();
            let interface_idx = line.interface_indexes.first().copied();
            (ip_idx, mac_idx, interface_idx, None)
        } else {
            let row_ips: Vec<&str> = line
                .ip_indexes
                .iter()
                .map(|&i| extracted.candidates.ip_addresses[i].as_str())
                .collect();
            let row_macs: Vec<&str> = line
                .mac_indexes
                .iter()
                .map(|&i| extracted.candidates.mac_addresses[i].as_str())
                .collect();
            let row_ifaces: Vec<&str> = line
                .interface_indexes
                .iter()
                .map(|&i| extracted.candidates.interfaces[i].as_str())
                .collect();
            let grammar = row_relation_grammar(row_ips.len(), row_macs.len(), row_ifaces.len());
            let schema = row_relation_schema(row_ips.len(), row_macs.len(), row_ifaces.len());
            let prompt = format!(
                "Select candidate indexes and optional age_seconds for this SINGLE ARP row. Return JSON only.\n\
Rules:\n\
- ip_idx: index into IP candidates.\n\
- mac_idx: index into MAC candidates, or null when incomplete/missing.\n\
- interface_idx: index into Interface candidates, or null when absent.\n\
- age_seconds: convert explicit minutes (e.g. Age (min)) to seconds, keep TTL/seconds (e.g. TTL(秒) or TTL(sec)) as seconds, or null if unknown/not an age.\n\
- Never invent values.\n\n\
Table header:\n{header_text}\n\
IP candidates: {row_ips:?}\n\
MAC candidates: {row_macs:?}\n\
Interface candidates: {row_ifaces:?}\n\
Numeric scalars on line: {:?}\n\
Row:\n{}",
                line.scalar_values, line.text
            );
            let output =
                decision_port.extract_structured("arp.row_extract", &prompt, &grammar, &schema)?;
            let parsed: RowRelationSelection = serde_json::from_str(&output).map_err(|e| {
                CoreError::internal(format!(
                    "Invalid ARP row selection on line {}: {e}",
                    line.line
                ))
            })?;
            let ip_idx = *line.ip_indexes.get(parsed.ip_idx).ok_or_else(|| {
                CoreError::validation(format!(
                    "row ip_idx {} out of bounds on line {}",
                    parsed.ip_idx, line.line
                ))
            })?;
            let mac_idx = parsed
                .mac_idx
                .map(|idx| {
                    line.mac_indexes.get(idx).copied().ok_or_else(|| {
                        CoreError::validation(format!(
                            "row mac_idx {idx} out of bounds on line {}",
                            line.line
                        ))
                    })
                })
                .transpose()?;
            let interface_idx = parsed
                .interface_idx
                .map(|idx| {
                    line.interface_indexes.get(idx).copied().ok_or_else(|| {
                        CoreError::validation(format!(
                            "row interface_idx {idx} out of bounds on line {}",
                            line.line
                        ))
                    })
                })
                .transpose()?;
            let age_seconds = parsed.age_seconds.or_else(|| {
                if entry_type == ArpEntryType::Incomplete || line.scalar_values.len() != 1 {
                    return None;
                }
                let scalar = line.scalar_values[0];
                match header_age_unit? {
                    AgeUnit::Seconds => Some(scalar),
                    AgeUnit::Minutes => scalar.checked_mul(60),
                }
            });
            (ip_idx, mac_idx, interface_idx, age_seconds)
        };

        entries.push(ArpEntrySelection {
            ip_idx,
            mac_idx,
            interface_idx,
            entry_type,
            age_seconds,
        });
    }

    // 5. Shared deterministic validation (uniqueness, co-occurrence, completeness, age grounding).
    let table = reconstruct_and_validate(
        ArpSelection { entries },
        &extracted,
        device,
        os_type,
        collected_at,
    )?;
    Ok(CanonicalArpResult {
        table,
        evidence: evidence(&extracted),
    })
}
