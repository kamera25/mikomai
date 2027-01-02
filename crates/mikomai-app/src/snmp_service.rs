//! App-layer SNMP execution and SQLite MIB-DB integration.

use crate::connections::ConnectionRecord;
use crate::error::{AppError, AppResult};
use crate::runtime_support::{portable_graph_for, portable_runtime_for};
use mikomai_core::mib::{
    parse_mib_text, resolve_symbol_to_oid, translate_oid, MibModuleRecord, MibObjectRecord,
};
use mikomai_core::snmp::{
    resolve_addr, snmp_get_with, snmp_walk_with, SnmpAuthProtocol, SnmpPrivProtocol,
    SnmpSecurityLevel, SnmpTarget, SnmpVarBind, SnmpVersion,
};
use serde_json::{json, Value};
use std::time::Duration;
use zeroize::Zeroizing;

/// Build a `SnmpTarget` from a `ConnectionRecord` JSON value and Keychain secrets.
pub fn target_from_connection_value(
    service: &crate::MikomaiService,
    connection: &Value,
    timeout_secs: u64,
) -> AppResult<SnmpTarget> {
    let record: ConnectionRecord = serde_json::from_value(connection.clone()).map_err(|e| {
        AppError::invalid_input(format!("接続情報のデシリアライズに失敗しました: {e}"))
    })?;
    target_from_record(service, &record, None, None, None, timeout_secs)
}

/// Build a `SnmpTarget` from a `ConnectionRecord` with optional ephemeral secret overrides.
pub fn target_from_record(
    service: &crate::MikomaiService,
    record: &ConnectionRecord,
    override_community: Option<&str>,
    override_auth: Option<&str>,
    override_priv: Option<&str>,
    timeout_secs: u64,
) -> AppResult<SnmpTarget> {
    let snmp = record
        .snmp
        .as_ref()
        .ok_or_else(|| AppError::invalid_input("この機器には SNMP 設定が登録されていません。"))?;
    if !snmp.enabled {
        return Err(AppError::invalid_state(
            "この機器の SNMP 設定は無効になっています。",
        ));
    }
    let stored = service.secrets().load_snmp(&record.id)?;
    let community = override_community
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| stored.community.clone());
    let auth_pass = override_auth
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| stored.auth_passphrase.clone());
    let priv_pass = override_priv
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| stored.priv_passphrase.clone());
    drop(stored);

    let version = SnmpVersion::parse(&snmp.version)?;
    let security_level = SnmpSecurityLevel::parse(&snmp.security_level)?;
    let auth_protocol = SnmpAuthProtocol::parse(&snmp.auth_protocol)?;
    let priv_protocol = SnmpPrivProtocol::parse(&snmp.priv_protocol)?;

    let community = Zeroizing::new(community);
    let auth_pass = Zeroizing::new(auth_pass);
    let priv_pass = Zeroizing::new(priv_pass);

    Ok(SnmpTarget {
        host: record.host.clone(),
        port: snmp.effective_port(),
        version,
        community: community.to_string(),
        v3_username: snmp.username.clone(),
        v3_security_level: security_level,
        v3_auth_protocol: auth_protocol,
        v3_auth_passphrase: auth_pass.to_string(),
        v3_priv_protocol: priv_protocol,
        v3_priv_passphrase: priv_pass.to_string(),
        v3_context_name: snmp.context_name.clone(),
        timeout: Duration::from_secs(timeout_secs.clamp(1, 30)),
        retries: 1,
        max_repetitions: 25,
    })
}

/// Ensure built-in IETF/IANA standard MIBs are seeded into SQLite, and return all MIB objects.
pub fn load_mib_objects(service: &crate::MikomaiService) -> AppResult<Vec<MibObjectRecord>> {
    let graph = portable_graph_for(service).map_err(AppError::storage)?;
    portable_runtime_for(service)
        .map_err(AppError::internal)?
        .block_on(async {
            let _ = graph.seed_builtin_mibs().await;
            graph.load_all_mib_objects().await
        })
        .map_err(AppError::storage)
}

/// List all MIB modules currently installed in SQLite (auto-seeding built-ins).
pub fn list_mib_modules(service: &crate::MikomaiService) -> AppResult<Vec<MibModuleRecord>> {
    let graph = portable_graph_for(service).map_err(AppError::storage)?;
    portable_runtime_for(service)
        .map_err(AppError::internal)?
        .block_on(async {
            let _ = graph.seed_builtin_mibs().await;
            graph.list_mib_modules().await
        })
        .map_err(AppError::storage)
}

/// Parse and install a dropped MIB file into SQLite MIB-DB.
pub fn install_mib_bytes(
    service: &crate::MikomaiService,
    filename: &str,
    bytes: &[u8],
    vendor: &str,
) -> AppResult<MibModuleRecord> {
    let text = std::str::from_utf8(bytes).map_err(|_| {
        AppError::invalid_input(format!(
            "MIB ファイルは UTF-8/ASCII テキストである必要があります: {filename}"
        ))
    })?;
    let fallback = std::path::Path::new(filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("CUSTOM-MIB");
    let vendor_label = if vendor.trim().is_empty() {
        "custom"
    } else {
        vendor.trim()
    };
    let (module, objects) =
        parse_mib_text(text, fallback, vendor_label).map_err(AppError::invalid_input)?;
    let graph = portable_graph_for(service).map_err(AppError::storage)?;
    portable_runtime_for(service)
        .map_err(AppError::internal)?
        .block_on(async {
            let _ = graph.seed_builtin_mibs().await;
            graph.install_mib_module(&module, &objects).await
        })
        .map_err(AppError::storage)?;
    Ok(module)
}

/// Delete a user-installed MIB module from SQLite.
pub fn delete_mib_module(service: &crate::MikomaiService, module_name: &str) -> AppResult<()> {
    let graph = portable_graph_for(service).map_err(AppError::storage)?;
    portable_runtime_for(service)
        .map_err(AppError::internal)?
        .block_on(async { graph.delete_mib_module(module_name).await })
        .map_err(AppError::storage)
}

/// Resolve an OID or symbol (e.g. `"sysDescr.0"`, `"IF-MIB::ifName"`) using SQLite MIB-DB.
pub fn resolve_oid(service: &crate::MikomaiService, input: &str) -> AppResult<String> {
    let objects = load_mib_objects(service).unwrap_or_else(|_| {
        mikomai_core::mib::builtin_mib_modules()
            .into_iter()
            .flat_map(|(_, o)| o)
            .collect()
    });
    if let Some(oid) = resolve_symbol_to_oid(input, &objects) {
        return Ok(oid);
    }
    Ok(input.trim().trim_start_matches('.').to_string())
}

/// Format SNMP varbinds with MIB symbol translation (e.g. `SNMPv2-MIB::sysDescr.0 = STRING: ...`).
pub fn format_varbinds_with_mib(service: &crate::MikomaiService, vbs: &[SnmpVarBind]) -> String {
    let objects = load_mib_objects(service).unwrap_or_else(|_| {
        mikomai_core::mib::builtin_mib_modules()
            .into_iter()
            .flat_map(|(_, o)| o)
            .collect()
    });
    vbs.iter()
        .map(|vb| {
            let label = translate_oid(&vb.oid, &objects).unwrap_or_else(|| vb.oid.clone());
            format!("{label} = {}: {}", vb.value_type, vb.value)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Execute SNMP GET or WALK tool call against a registered connection.
pub fn execute_snmp_tool(
    service: &crate::MikomaiService,
    tool: &str,
    connection: &Value,
    args: &Value,
) -> AppResult<String> {
    let timeout = args["timeout"].as_u64().unwrap_or(5);
    let target = target_from_connection_value(service, connection, timeout)?;
    let raw_oid = args["oid"]
        .as_str()
        .or_else(|| args["symbol"].as_str())
        .unwrap_or("1.3.6.1.2.1.1");
    let resolved = resolve_oid(service, raw_oid)?;
    let remote = resolve_addr(&target.host, target.port)?;
    let transport = service.snmp_transport();
    let vbs = match tool {
        "snmp_get" => snmp_get_with(transport.as_ref(), remote, &target, &[resolved.as_str()])?,
        "snmp_walk" => {
            let max_items = args["max_items"].as_u64().unwrap_or(200).clamp(1, 2000) as usize;
            snmp_walk_with(
                transport.as_ref(),
                remote,
                &target,
                resolved.as_str(),
                max_items,
            )?
        }
        _ => {
            return Err(AppError::invalid_input(format!(
                "未対応の SNMP ツールです: {tool}"
            )))
        }
    };
    if vbs.is_empty() {
        return Ok(format!("SNMP 応答は空でした（OID: {resolved}）"));
    }
    Ok(format_varbinds_with_mib(service, &vbs))
}

/// Default OID subtree for standard `get_state` resources so SNMP can fulfill or back up SSH/Telnet.
pub fn resource_to_snmp_oid(resource: &str) -> Option<&'static str> {
    match resource {
        "system" => Some("1.3.6.1.2.1.1"),       // SNMPv2-MIB::system
        "interfaces" => Some("1.3.6.1.2.1.2.2"), // IF-MIB::ifTable
        "arp" => Some("1.3.6.1.2.1.4.22"),       // IP-MIB::ipNetToMediaTable
        "routes" => Some("1.3.6.1.2.1.4.24.4"),  // IP-FORWARD-MIB::ipCidrRouteTable
        "cpu" => Some("1.3.6.1.2.1.25.3.3.1.2"), // HOST-RESOURCES-MIB::hrProcessorLoad
        "lldp" => Some("1.0.8802.1.1.2.1.4.1"),  // LLDP-MIB::lldpRemTable
        "mac_table" | "mac_entry" => Some("1.3.6.1.2.1.17.4.3"), // BRIDGE-MIB::dot1dTpFdbTable
        "platform_component" => Some("1.3.6.1.2.1.47.1.1.1.1"), // ENTITY-MIB::entPhysicalTable
        _ => None,
    }
}

/// Check SNMP connectivity by querying `sysDescr.0` and `sysName.0`.
pub fn test_snmp_connection(
    service: &crate::MikomaiService,
    record: &ConnectionRecord,
    override_community: Option<&str>,
    override_auth: Option<&str>,
    override_priv: Option<&str>,
    timeout_secs: u64,
) -> (bool, String) {
    let target = match target_from_record(
        service,
        record,
        override_community,
        override_auth,
        override_priv,
        timeout_secs,
    ) {
        Ok(t) => t,
        Err(e) => return (false, e.user_message),
    };
    let remote = match resolve_addr(&target.host, target.port) {
        Ok(addr) => addr,
        Err(e) => return (false, e.message),
    };
    let transport = service.snmp_transport();
    match snmp_get_with(transport.as_ref(), remote, &target, &["1.3.6.1.2.1.1.5.0"]) {
        Ok(vbs) => {
            let sys_name = vbs.first().map(|v| v.value.as_str()).unwrap_or("(empty)");
            (
                true,
                format!(
                    "SNMP 疎通に成功しました（{}:{}、sysName={sys_name}）",
                    target.host, target.port
                ),
            )
        }
        Err(e) => (false, format!("SNMP 疎通に失敗しました: {e}")),
    }
}

/// Check whether `name` has a MIB file extension (`.mib`, `.my`, `.smi`).
pub fn is_mib_filename(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".mib") || lower.ends_with(".my") || lower.ends_with(".smi")
}

/// Helper to build a JSON status payload for SNMP MIB operations.
pub fn mib_module_to_json(module: &MibModuleRecord) -> Value {
    json!({
        "name": module.name,
        "vendor": module.vendor,
        "source": module.source,
        "license": module.license,
        "objectCount": module.object_count,
    })
}
