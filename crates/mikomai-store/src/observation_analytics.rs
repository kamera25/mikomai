//! SQLite-backed deterministic observation analytics engine.
//!
//! Normalizes raw observation JSON tables (such as `arp_table`, `ndp`,
//! `mac_entry`, and any array of >= 2 JSON objects) and routing tables (JSON or
//! CLI text) into a dedicated in-memory SQLite database so aggregations,
//! cross-tabulations, ARP x NDP MAC joins, and default-route extraction are all
//! executed via SQL without contending on the persistent WAL lock.

use crate::error::{StoreError, StoreResult};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::net::{IpAddr, Ipv4Addr};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObservationInput {
    pub tool: Option<String>,
    pub request: Option<String>,
    pub success: Option<bool>,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TableAggregateRow {
    pub table_key: String,
    pub total: usize,
    pub by_iface: BTreeMap<String, usize>,
    pub state_field: Option<String>,
    pub by_state: BTreeMap<String, usize>,
    pub by_iface_state: BTreeMap<String, BTreeMap<String, usize>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DualStackMacRow {
    pub mac: String,
    pub ipv4_entries: Vec<(String, String)>,
    pub ipv6_entries: Vec<(String, String)>,
    pub ndp_total_count: usize,
    pub ndp_by_iface: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ArpNdpDualStackRow {
    pub arp_total: usize,
    pub ndp_total: usize,
    pub arp_by_iface: BTreeMap<String, usize>,
    pub arp_unique_macs_by_iface: BTreeMap<String, usize>,
    pub ndp_by_iface: BTreeMap<String, usize>,
    pub ndp_unique_macs_by_iface: BTreeMap<String, usize>,
    pub dual_stack_macs: Vec<DualStackMacRow>,
    pub ipv6_to_macs: HashMap<String, BTreeSet<String>>,
    pub all_macs: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DefaultRouteRow {
    pub family: String,
    pub destination: String,
    pub gateway: String,
    pub interface: String,
    pub route_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ObservationAnalyticsOutput {
    pub tables: Vec<TableAggregateRow>,
    pub arp_ndp_dual_stack: Option<ArpNdpDualStackRow>,
    pub default_routes: Vec<DefaultRouteRow>,
}

/// Normalizes a MAC address string to lowercase colon-separated form when
/// valid hexadecimal octets are detected, otherwise returns trimmed lowercase.
pub fn normalize_mac_address(raw: &str) -> String {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return String::new();
    }
    let hex_only: String = trimmed
        .chars()
        .filter(|ch| ch.is_ascii_hexdigit())
        .collect();
    if hex_only.len() == 12
        && trimmed
            .chars()
            .all(|ch| ch.is_ascii_hexdigit() || matches!(ch, ':' | '-' | '.'))
    {
        let mut out = String::with_capacity(17);
        for (i, byte) in hex_only.as_bytes().chunks(2).enumerate() {
            if i > 0 {
                out.push(':');
            }
            out.push(byte[0] as char);
            out.push(byte[1] as char);
        }
        return out;
    }
    trimmed
}

/// Runs SQL-based aggregation, ARP x NDP dual-stack join, and default-route
/// extraction across `inputs` using a fresh in-memory SQLite connection.
pub fn analyze_observations(
    inputs: &[ObservationInput],
) -> StoreResult<ObservationAnalyticsOutput> {
    let mut conn = Connection::open_in_memory().map_err(|e| {
        StoreError::sqlite(format!(
            "Failed to open in-memory SQLite analytics database: {e}"
        ))
    })?;
    conn.execute_batch(
        "CREATE TABLE obs_table_rows (
             table_key   TEXT NOT NULL,
             row_idx     INTEGER NOT NULL,
             interface   TEXT,
             state_field TEXT,
             state_value TEXT,
             ip_address  TEXT,
             mac_address TEXT
         ) STRICT;
         CREATE INDEX idx_obs_table_rows_mac ON obs_table_rows(table_key, mac_address);
         CREATE INDEX idx_obs_table_rows_iface ON obs_table_rows(table_key, interface);
         CREATE TABLE obs_routes (
             row_idx     INTEGER NOT NULL,
             family      TEXT NOT NULL,
             destination TEXT NOT NULL,
             gateway     TEXT NOT NULL,
             interface   TEXT NOT NULL,
             route_type  TEXT
         ) STRICT;",
    )
    .map_err(|e| StoreError::sqlite(format!("Failed to initialize analytics schema: {e}")))?;

    load_observations(&mut conn, inputs)?;

    let tables = query_table_aggregates(&conn)?;
    let arp_ndp_dual_stack = query_arp_ndp_dual_stack(&conn)?;
    let default_routes = query_default_routes(&conn)?;

    Ok(ObservationAnalyticsOutput {
        tables,
        arp_ndp_dual_stack,
        default_routes,
    })
}

fn load_observations(conn: &mut Connection, inputs: &[ObservationInput]) -> StoreResult<()> {
    let tx = conn
        .transaction()
        .map_err(|e| StoreError::sqlite(format!("Failed to begin analytics transaction: {e}")))?;
    {
        let mut insert_row = tx
            .prepare(
                "INSERT INTO obs_table_rows (
                     table_key, row_idx, interface, state_field, state_value, ip_address, mac_address
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )
            .map_err(|e| StoreError::sqlite(format!("Failed to prepare obs_table_rows insert: {e}")))?;
        let mut insert_route = tx
            .prepare(
                "INSERT INTO obs_routes (
                     row_idx, family, destination, gateway, interface, route_type
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )
            .map_err(|e| StoreError::sqlite(format!("Failed to prepare obs_routes insert: {e}")))?;

        let mut table_row_idx: i64 = 0;
        let mut route_row_idx: i64 = 0;

        for input in inputs {
            if input.success == Some(false) {
                continue;
            }
            if let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(&input.content) {
                for (key, value) in &obj {
                    let min_len = if matches!(key.as_str(), "arp_table" | "ndp") {
                        1
                    } else {
                        2
                    };
                    let Some(arr) = value
                        .as_array()
                        .filter(|a| a.len() >= min_len && a.first().is_some_and(Value::is_object))
                    else {
                        continue;
                    };
                    for entry in arr {
                        let interface = entry
                            .get("interface")
                            .and_then(Value::as_str)
                            .map(str::to_owned);
                        let (state_field, state_value) = extract_state(entry);
                        let ip_address = entry
                            .get("ip_address")
                            .and_then(Value::as_str)
                            .map(str::to_owned);
                        let mac_address = entry
                            .get("mac_address")
                            .or_else(|| entry.get("link_layer_address"))
                            .and_then(Value::as_str)
                            .map(normalize_mac_address)
                            .filter(|m| !m.is_empty());

                        insert_row
                            .execute(params![
                                key,
                                table_row_idx,
                                interface,
                                state_field,
                                state_value,
                                ip_address,
                                mac_address,
                            ])
                            .map_err(|e| {
                                StoreError::sqlite(format!("Failed to insert obs_table_rows: {e}"))
                            })?;
                        table_row_idx += 1;
                    }
                }
            }

            if is_route_observation(input) {
                for route in parse_default_routes(&input.content) {
                    insert_route
                        .execute(params![
                            route_row_idx,
                            route.family,
                            route.destination,
                            route.gateway,
                            route.interface,
                            route.route_type,
                        ])
                        .map_err(|e| {
                            StoreError::sqlite(format!("Failed to insert obs_routes: {e}"))
                        })?;
                    route_row_idx += 1;
                }
            }
        }
    }
    tx.commit()
        .map_err(|e| StoreError::sqlite(format!("Failed to commit analytics transaction: {e}")))?;
    Ok(())
}

fn extract_state(entry: &Value) -> (Option<&'static str>, Option<String>) {
    for field in ["neighbor_state", "status"] {
        if let Some(val) = entry.get(field).and_then(Value::as_str) {
            return (Some(field), Some(val.to_string()));
        }
    }
    (None, None)
}

fn query_table_aggregates(conn: &Connection) -> StoreResult<Vec<TableAggregateRow>> {
    let mut table_keys: Vec<(String, usize)> = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT table_key, COUNT(*)
                 FROM obs_table_rows
                 GROUP BY table_key
                 HAVING COUNT(*) >= 2
                 ORDER BY MIN(row_idx)",
            )
            .map_err(|e| {
                StoreError::sqlite(format!("Failed to prepare table totals query: {e}"))
            })?;
        let rows = stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? as usize))
            })
            .map_err(|e| StoreError::sqlite(format!("Failed to run table totals query: {e}")))?;
        for r in rows {
            table_keys.push(r.map_err(|e| StoreError::sqlite(e.to_string()))?);
        }
    }

    let mut result = Vec::with_capacity(table_keys.len());
    for (table_key, total) in table_keys {
        let mut by_iface = BTreeMap::new();
        {
            let mut stmt = conn
                .prepare(
                    "SELECT interface, COUNT(*)
                     FROM obs_table_rows
                     WHERE table_key = ?1 AND interface IS NOT NULL
                     GROUP BY interface
                     ORDER BY interface",
                )
                .map_err(|e| StoreError::sqlite(e.to_string()))?;
            let rows = stmt
                .query_map(params![&table_key], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? as usize))
                })
                .map_err(|e| StoreError::sqlite(e.to_string()))?;
            for r in rows {
                let (iface, count) = r.map_err(|e| StoreError::sqlite(e.to_string()))?;
                by_iface.insert(iface, count);
            }
        }

        let state_field: Option<String> = conn
            .query_row(
                "SELECT state_field
                 FROM obs_table_rows
                 WHERE table_key = ?1 AND state_field IS NOT NULL
                 ORDER BY CASE state_field WHEN 'neighbor_state' THEN 0 ELSE 1 END, row_idx
                 LIMIT 1",
                params![&table_key],
                |row| row.get(0),
            )
            .ok();

        let mut by_state = BTreeMap::new();
        let mut by_iface_state: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
        if state_field.is_some() {
            {
                let mut stmt = conn
                    .prepare(
                        "SELECT state_value, COUNT(*)
                         FROM obs_table_rows
                         WHERE table_key = ?1 AND state_value IS NOT NULL
                         GROUP BY state_value
                         ORDER BY state_value",
                    )
                    .map_err(|e| StoreError::sqlite(e.to_string()))?;
                let rows = stmt
                    .query_map(params![&table_key], |row| {
                        Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? as usize))
                    })
                    .map_err(|e| StoreError::sqlite(e.to_string()))?;
                for r in rows {
                    let (state, count) = r.map_err(|e| StoreError::sqlite(e.to_string()))?;
                    by_state.insert(state, count);
                }
            }
            {
                let mut stmt = conn
                    .prepare(
                        "SELECT interface, state_value, COUNT(*)
                         FROM obs_table_rows
                         WHERE table_key = ?1 AND interface IS NOT NULL AND state_value IS NOT NULL
                         GROUP BY interface, state_value
                         ORDER BY interface, state_value",
                    )
                    .map_err(|e| StoreError::sqlite(e.to_string()))?;
                let rows = stmt
                    .query_map(params![&table_key], |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, i64>(2)? as usize,
                        ))
                    })
                    .map_err(|e| StoreError::sqlite(e.to_string()))?;
                for r in rows {
                    let (iface, state, count) = r.map_err(|e| StoreError::sqlite(e.to_string()))?;
                    by_iface_state
                        .entry(iface)
                        .or_default()
                        .insert(state, count);
                }
            }
        }

        result.push(TableAggregateRow {
            table_key,
            total,
            by_iface,
            state_field,
            by_state,
            by_iface_state,
        });
    }
    Ok(result)
}

fn query_arp_ndp_dual_stack(conn: &Connection) -> StoreResult<Option<ArpNdpDualStackRow>> {
    let arp_total: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM obs_table_rows WHERE table_key = 'arp_table' AND ip_address IS NOT NULL",
            [],
            |row| row.get::<_, i64>(0),
        )
        .map_err(|e| StoreError::sqlite(e.to_string()))? as usize;
    let ndp_total: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM obs_table_rows WHERE table_key = 'ndp' AND ip_address IS NOT NULL",
            [],
            |row| row.get::<_, i64>(0),
        )
        .map_err(|e| StoreError::sqlite(e.to_string()))? as usize;

    if arp_total == 0 || ndp_total == 0 {
        return Ok(None);
    }

    let arp_by_iface = query_iface_counts(conn, "arp_table", false)?;
    let arp_unique_macs_by_iface = query_iface_counts(conn, "arp_table", true)?;
    let ndp_by_iface = query_iface_counts(conn, "ndp", false)?;
    let ndp_unique_macs_by_iface = query_iface_counts(conn, "ndp", true)?;

    let mut all_macs = BTreeSet::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT DISTINCT mac_address
                 FROM obs_table_rows
                 WHERE table_key IN ('arp_table', 'ndp')
                   AND ip_address IS NOT NULL
                   AND mac_address IS NOT NULL
                 ORDER BY mac_address",
            )
            .map_err(|e| StoreError::sqlite(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|e| StoreError::sqlite(e.to_string()))?;
        for r in rows {
            all_macs.insert(r.map_err(|e| StoreError::sqlite(e.to_string()))?);
        }
    }

    let mut ipv6_to_macs: HashMap<String, BTreeSet<String>> = HashMap::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT DISTINCT LOWER(ip_address), mac_address
                 FROM obs_table_rows
                 WHERE table_key = 'ndp'
                   AND ip_address IS NOT NULL
                   AND mac_address IS NOT NULL",
            )
            .map_err(|e| StoreError::sqlite(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|e| StoreError::sqlite(e.to_string()))?;
        for r in rows {
            let (ip, mac) = r.map_err(|e| StoreError::sqlite(e.to_string()))?;
            ipv6_to_macs.entry(ip).or_default().insert(mac);
        }
    }

    let mut joined_macs = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT DISTINCT a.mac_address
                 FROM obs_table_rows a
                 INNER JOIN obs_table_rows n
                   ON a.mac_address = n.mac_address
                 WHERE a.table_key = 'arp_table'
                   AND n.table_key = 'ndp'
                   AND a.ip_address IS NOT NULL
                   AND n.ip_address IS NOT NULL
                   AND a.mac_address IS NOT NULL
                 ORDER BY a.mac_address",
            )
            .map_err(|e| StoreError::sqlite(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|e| StoreError::sqlite(e.to_string()))?;
        for r in rows {
            joined_macs.push(r.map_err(|e| StoreError::sqlite(e.to_string()))?);
        }
    }

    let mut dual_stack_macs = Vec::with_capacity(joined_macs.len());
    for mac in joined_macs {
        let ipv4_entries = query_mac_ip_iface_pairs(conn, "arp_table", &mac)?;
        let ipv6_entries = query_mac_ip_iface_pairs(conn, "ndp", &mac)?;
        let ndp_total_count: usize =
            conn.query_row(
                "SELECT COUNT(*)
                 FROM obs_table_rows
                 WHERE table_key = 'ndp' AND ip_address IS NOT NULL AND mac_address = ?1",
                params![&mac],
                |row| row.get::<_, i64>(0),
            )
            .map_err(|e| StoreError::sqlite(e.to_string()))? as usize;
        let mut ndp_by_iface_mac = BTreeMap::new();
        {
            let mut stmt = conn
                .prepare(
                    "SELECT COALESCE(interface, 'unknown') AS iface, COUNT(*)
                     FROM obs_table_rows
                     WHERE table_key = 'ndp' AND ip_address IS NOT NULL AND mac_address = ?1
                     GROUP BY iface
                     ORDER BY iface",
                )
                .map_err(|e| StoreError::sqlite(e.to_string()))?;
            let rows = stmt
                .query_map(params![&mac], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? as usize))
                })
                .map_err(|e| StoreError::sqlite(e.to_string()))?;
            for r in rows {
                let (iface, count) = r.map_err(|e| StoreError::sqlite(e.to_string()))?;
                ndp_by_iface_mac.insert(iface, count);
            }
        }
        dual_stack_macs.push(DualStackMacRow {
            mac,
            ipv4_entries,
            ipv6_entries,
            ndp_total_count,
            ndp_by_iface: ndp_by_iface_mac,
        });
    }

    Ok(Some(ArpNdpDualStackRow {
        arp_total,
        ndp_total,
        arp_by_iface,
        arp_unique_macs_by_iface,
        ndp_by_iface,
        ndp_unique_macs_by_iface,
        dual_stack_macs,
        ipv6_to_macs,
        all_macs,
    }))
}

fn query_iface_counts(
    conn: &Connection,
    table_key: &str,
    distinct_macs: bool,
) -> StoreResult<BTreeMap<String, usize>> {
    let sql = if distinct_macs {
        "SELECT COALESCE(interface, 'unknown') AS iface, COUNT(DISTINCT mac_address)
         FROM obs_table_rows
         WHERE table_key = ?1 AND ip_address IS NOT NULL AND mac_address IS NOT NULL
         GROUP BY iface
         ORDER BY iface"
    } else {
        "SELECT COALESCE(interface, 'unknown') AS iface, COUNT(*)
         FROM obs_table_rows
         WHERE table_key = ?1 AND ip_address IS NOT NULL
         GROUP BY iface
         ORDER BY iface"
    };
    let mut map = BTreeMap::new();
    let mut stmt = conn
        .prepare(sql)
        .map_err(|e| StoreError::sqlite(e.to_string()))?;
    let rows = stmt
        .query_map(params![table_key], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? as usize))
        })
        .map_err(|e| StoreError::sqlite(e.to_string()))?;
    for r in rows {
        let (iface, count) = r.map_err(|e| StoreError::sqlite(e.to_string()))?;
        map.insert(iface, count);
    }
    Ok(map)
}

fn query_mac_ip_iface_pairs(
    conn: &Connection,
    table_key: &str,
    mac: &str,
) -> StoreResult<Vec<(String, String)>> {
    let mut pairs = Vec::new();
    let mut stmt = conn
        .prepare(
            "SELECT ip_address, COALESCE(interface, 'unknown') AS iface
             FROM obs_table_rows
             WHERE table_key = ?1 AND ip_address IS NOT NULL AND mac_address = ?2
             GROUP BY ip_address, iface
             ORDER BY MIN(row_idx)",
        )
        .map_err(|e| StoreError::sqlite(e.to_string()))?;
    let rows = stmt
        .query_map(params![table_key, mac], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|e| StoreError::sqlite(e.to_string()))?;
    for r in rows {
        pairs.push(r.map_err(|e| StoreError::sqlite(e.to_string()))?);
    }
    Ok(pairs)
}

fn query_default_routes(conn: &Connection) -> StoreResult<Vec<DefaultRouteRow>> {
    let mut routes = Vec::new();
    let mut stmt = conn
        .prepare(
            "SELECT family, destination, gateway, interface, route_type
             FROM obs_routes
             WHERE destination IN ('default', '0.0.0.0/0', '::/0')
             GROUP BY family, destination, gateway, interface, route_type
             ORDER BY MIN(row_idx)",
        )
        .map_err(|e| StoreError::sqlite(e.to_string()))?;
    let rows = stmt
        .query_map([], |row| {
            Ok(DefaultRouteRow {
                family: row.get(0)?,
                destination: row.get(1)?,
                gateway: row.get(2)?,
                interface: row.get(3)?,
                route_type: row.get(4)?,
            })
        })
        .map_err(|e| StoreError::sqlite(e.to_string()))?;
    for r in rows {
        routes.push(r.map_err(|e| StoreError::sqlite(e.to_string()))?);
    }
    Ok(routes)
}

fn is_route_observation(input: &ObservationInput) -> bool {
    if input.success == Some(false) {
        return false;
    }
    match input.tool.as_deref() {
        Some("fetch_routing") => true,
        Some("get_state") => input.request.as_deref().is_some_and(|raw| {
            serde_json::from_str::<Value>(raw)
                .ok()
                .is_some_and(|args| args["resource"] == "routes")
        }),
        Some("network_show") => input
            .request
            .as_deref()
            .is_some_and(|raw| raw.to_ascii_lowercase().contains("route")),
        _ => false,
    }
}

fn is_ip_or_cidr_token(token: &str) -> bool {
    let token = token.trim_matches(|ch: char| matches!(ch, ',' | '(' | ')' | '[' | ']'));
    if let Some((ip, prefix)) = token.split_once('/') {
        ip.parse::<IpAddr>().is_ok() && prefix.parse::<u8>().is_ok()
    } else {
        token.parse::<IpAddr>().is_ok()
    }
}

fn parse_default_routes(raw: &str) -> Vec<DefaultRouteRow> {
    let mut routes = Vec::new();
    if let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(raw) {
        if let Some(arr) = obj.get("routes").and_then(Value::as_array) {
            for entry in arr {
                let dest = entry
                    .get("destination")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .trim();
                if !matches!(dest, "default" | "0.0.0.0/0" | "::/0") {
                    continue;
                }
                let gateway = entry
                    .get("gateway")
                    .and_then(Value::as_str)
                    .unwrap_or("-")
                    .trim()
                    .to_string();
                let interface = entry
                    .get("interface")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let route_type = entry
                    .get("flags")
                    .or_else(|| entry.get("type"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                let family = if dest == "::/0" || gateway.contains(':') {
                    "IPv6"
                } else if dest == "0.0.0.0/0" || gateway.parse::<Ipv4Addr>().is_ok() {
                    "IPv4"
                } else {
                    "IPv4/IPv6"
                };
                if !interface.is_empty() || (!gateway.is_empty() && gateway != "-") {
                    routes.push(DefaultRouteRow {
                        family: family.to_string(),
                        destination: dest.to_string(),
                        gateway,
                        interface,
                        route_type,
                    });
                }
            }
            if !routes.is_empty() {
                return routes;
            }
        }
    }

    let lines: Vec<&str> = raw.lines().collect();
    let mut section_family: Option<&'static str> = None;
    let mut flags_before_netif = false;
    let mut idx = 0;
    while idx < lines.len() {
        let line = lines[idx];
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        if trimmed.contains("タイプ") || lower.contains("ipv6") || lower.contains("inet6") {
            section_family = Some("IPv6");
        } else if trimmed.contains("付加情報")
            || trimmed.contains("種別")
            || lower.contains("show ip route")
            || lower.contains("inet.0")
        {
            section_family = Some("IPv4");
        }
        if lower.contains("flags") && lower.contains("netif") {
            flags_before_netif = true;
        } else if trimmed.contains("ゲートウェイ") && trimmed.contains("インタフェース")
        {
            flags_before_netif = false;
        }

        let words: Vec<&str> = trimmed.split_whitespace().collect();
        if words.is_empty() {
            idx += 1;
            continue;
        }
        let dest_pos = if matches!(words[0], "default" | "0.0.0.0/0" | "::/0") {
            Some(0)
        } else if words.len() >= 2
            && words[0].len() <= 6
            && words[0]
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '*')
            && matches!(words[1], "default" | "0.0.0.0/0" | "::/0")
        {
            Some(1)
        } else {
            None
        };

        let Some(pos) = dest_pos else {
            idx += 1;
            continue;
        };

        let dest = words[pos].to_string();
        let mut rest: Vec<String> = words[pos + 1..].iter().map(|s| (*s).to_string()).collect();
        let mut next_idx = idx + 1;
        while next_idx < lines.len() {
            let next_raw = lines[next_idx];
            let next_trim = next_raw.trim();
            if next_trim.is_empty() || !(next_raw.starts_with(' ') || next_raw.starts_with('\t')) {
                break;
            }
            let first = next_trim.split_whitespace().next().unwrap_or_default();
            if matches!(first, "default" | "0.0.0.0/0" | "::/0")
                || is_ip_or_cidr_token(first)
                || next_trim.contains("宛先ネットワーク")
                || next_trim.to_ascii_lowercase().starts_with("destination")
            {
                break;
            }
            rest.extend(next_trim.split_whitespace().map(str::to_string));
            next_idx += 1;
        }

        let mut gateway = String::new();
        let mut interface = String::new();
        let mut route_type = None;

        if let Some(via_pos) = rest.iter().position(|t| t.eq_ignore_ascii_case("via")) {
            if let Some(gw) = rest.get(via_pos + 1) {
                gateway = gw.trim_end_matches(',').to_string();
            }
            if let Some(iface) = rest.get(via_pos + 2) {
                interface = iface.trim_end_matches(',').to_string();
            }
        } else if let Some(dir_pos) = rest.windows(2).position(|w| {
            w[0].eq_ignore_ascii_case("directly") && w[1].eq_ignore_ascii_case("connected")
        }) {
            gateway = "-".to_string();
            if let Some(iface) = rest.get(dir_pos + 2) {
                interface = iface.trim_matches(',').to_string();
            }
        } else if flags_before_netif && rest.len() >= 3 {
            gateway = rest[0].clone();
            route_type = Some(rest[1].clone());
            interface = rest[2].clone();
        } else if rest.len() >= 2 {
            gateway = rest[0].clone();
            interface = rest[1].clone();
            route_type = rest.get(2).cloned();
        }

        if !interface.is_empty() || (!gateway.is_empty() && gateway != "-") {
            let family = if dest == "::/0" || gateway.contains(':') {
                "IPv6"
            } else if dest == "0.0.0.0/0" || gateway.parse::<Ipv4Addr>().is_ok() {
                "IPv4"
            } else {
                section_family.unwrap_or("IPv4/IPv6")
            };
            routes.push(DefaultRouteRow {
                family: family.to_string(),
                destination: dest,
                gateway,
                interface,
                route_type,
            });
        }
        idx = next_idx;
    }
    routes
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn normalizes_mac_formats_consistently() {
        assert_eq!(
            normalize_mac_address("00-00-5E-00-53-01"),
            "00:00:5e:00:53:01"
        );
        assert_eq!(normalize_mac_address("0000.5e00.530a"), "00:00:5e:00:53:0a");
        assert_eq!(
            normalize_mac_address(" 00:00:5E:00:53:FF "),
            "00:00:5e:00:53:ff"
        );
    }

    #[test]
    fn sql_aggregates_tables_and_cross_tabulates_interface_and_state() {
        let payload = json!({
            "ndp": [
                {"interface": "LAN1", "ip_address": "2001:db8::1", "neighbor_state": "STALE", "link_layer_address": "00:00:5e:00:53:01"},
                {"interface": "LAN1", "ip_address": "2001:db8::2", "neighbor_state": "REACHABLE", "link_layer_address": "00:00:5e:00:53:02"},
                {"interface": "LAN2", "ip_address": "2001:db8:1::1", "neighbor_state": "DELAY", "link_layer_address": "00:00:5e:00:53:03"}
            ]
        })
        .to_string();
        let report = analyze_observations(&[ObservationInput {
            tool: Some("get_state".into()),
            request: Some(r#"{"resource":"ndp"}"#.into()),
            success: Some(true),
            content: payload,
        }])
        .unwrap();

        assert_eq!(report.tables.len(), 1);
        let t = &report.tables[0];
        assert_eq!(t.table_key, "ndp");
        assert_eq!(t.total, 3);
        assert_eq!(t.by_iface.get("LAN1"), Some(&2));
        assert_eq!(t.by_iface.get("LAN2"), Some(&1));
        assert_eq!(t.state_field.as_deref(), Some("neighbor_state"));
        assert_eq!(t.by_state.get("STALE"), Some(&1));
        assert_eq!(t.by_state.get("REACHABLE"), Some(&1));
        assert_eq!(t.by_state.get("DELAY"), Some(&1));
        assert_eq!(t.by_iface_state["LAN1"]["STALE"], 1);
        assert_eq!(t.by_iface_state["LAN2"]["DELAY"], 1);
    }

    #[test]
    fn sql_joins_arp_and_ndp_dual_stack_macs_and_ignores_failed_observations() {
        let arp_json = json!({
            "arp_table": [
                {"ip_address": "192.0.2.10", "mac_address": "00-00-5E-00-53-01", "interface": "LAN1"},
                {"ip_address": "192.0.2.20", "mac_address": "00:00:5e:00:53:02", "interface": "LAN2"}
            ]
        })
        .to_string();
        let ndp_json = json!({
            "ndp": [
                {"ip_address": "2001:db8::10", "link_layer_address": "0000.5e00.5301", "interface": "LAN1"},
                {"ip_address": "2001:db8:1::10", "link_layer_address": "00:00:5e:00:53:01", "interface": "LAN2"},
                {"ip_address": "2001:db8::99", "link_layer_address": "00:00:5e:00:53:09", "interface": "LAN1"}
            ]
        })
        .to_string();
        let failed_arp = json!({
            "arp_table": [
                {"ip_address": "198.51.100.1", "mac_address": "00:00:5e:00:53:09", "interface": "LAN1"}
            ]
        })
        .to_string();

        let report = analyze_observations(&[
            ObservationInput {
                tool: Some("get_state".into()),
                request: Some(r#"{"resource":"arp"}"#.into()),
                success: Some(true),
                content: arp_json,
            },
            ObservationInput {
                tool: Some("get_state".into()),
                request: Some(r#"{"resource":"ndp"}"#.into()),
                success: Some(true),
                content: ndp_json,
            },
            ObservationInput {
                tool: Some("get_state".into()),
                request: Some(r#"{"resource":"arp"}"#.into()),
                success: Some(false),
                content: failed_arp,
            },
        ])
        .unwrap();

        let ds = report.arp_ndp_dual_stack.expect("dual-stack summary");
        assert_eq!(ds.arp_total, 2);
        assert_eq!(ds.ndp_total, 3);
        assert_eq!(ds.arp_unique_macs_by_iface["LAN1"], 1);
        assert_eq!(ds.arp_unique_macs_by_iface["LAN2"], 1);
        assert_eq!(ds.ndp_unique_macs_by_iface["LAN1"], 2);
        assert_eq!(ds.ndp_unique_macs_by_iface["LAN2"], 1);
        assert_eq!(ds.dual_stack_macs.len(), 1);
        let entry = &ds.dual_stack_macs[0];
        assert_eq!(entry.mac, "00:00:5e:00:53:01");
        assert_eq!(entry.ndp_total_count, 2);
        assert_eq!(entry.ndp_by_iface["LAN1"], 1);
        assert_eq!(entry.ndp_by_iface["LAN2"], 1);
        assert_eq!(
            entry.ipv4_entries,
            vec![("192.0.2.10".to_string(), "LAN1".to_string())]
        );
        assert_eq!(
            ds.ipv6_to_macs["2001:db8::10"],
            BTreeSet::from(["00:00:5e:00:53:01".to_string()])
        );
        assert_eq!(ds.all_macs.len(), 3);
    }

    #[test]
    fn sql_extracts_and_deduplicates_default_routes_from_yamaha_and_json() {
        let yamaha = "宛先ネットワーク    ゲートウェイ     インタフェース  種別  付加情報\n\
default             192.0.2.1        LAN2(DHCP)      DHCP\n\
\n\
宛先ネットワーク    ゲートウェイ     インタフェース  タイプ\n\
default             -                TUNNEL[1]       static\n";
        let json_routes = json!({
            "routes": [
                {"destination": "0.0.0.0/0", "gateway": "203.0.113.1", "interface": "WAN1", "flags": "UG"},
                {"destination": "0.0.0.0/0", "gateway": "203.0.113.1", "interface": "WAN1", "flags": "UG"},
                {"destination": "198.51.100.0/24", "gateway": "-", "interface": "LAN1"}
            ]
        })
        .to_string();

        let report = analyze_observations(&[
            ObservationInput {
                tool: Some("fetch_routing".into()),
                request: None,
                success: Some(true),
                content: yamaha.into(),
            },
            ObservationInput {
                tool: Some("get_state".into()),
                request: Some(r#"{"resource":"routes"}"#.into()),
                success: Some(true),
                content: json_routes,
            },
        ])
        .unwrap();

        assert_eq!(report.default_routes.len(), 3);
        assert_eq!(report.default_routes[0].family, "IPv4");
        assert_eq!(report.default_routes[0].interface, "LAN2(DHCP)");
        assert_eq!(report.default_routes[1].family, "IPv6");
        assert_eq!(report.default_routes[1].interface, "TUNNEL[1]");
        assert_eq!(report.default_routes[2].family, "IPv4");
        assert_eq!(report.default_routes[2].interface, "WAN1");
    }
}
