use mikomai_adapters::headless::{EchoToolExecutor, JsonTaskRepository, StdoutReporter};
use mikomai_adapters::knowledge::{KnowledgePlanner, KnowledgeStore};
use mikomai_app::api::TaskState;
use mikomai_app::error::{AppError, AppResult};
use mikomai_core::application::ChatService;
use mikomai_core::port::SearchPort;
use mikomai_core::TaskManager;
use std::path::PathBuf;

mod debug_trace;
mod feedback;

fn main() {
    // GUI and CLI use the same canonical path; an explicit override still wins.
    let home = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("LOCALAPPDATA"))
            .or_else(|| std::env::var_os("USERPROFILE"))
    } else {
        std::env::var_os("HOME")
    };
    if let Some(path) = cli_graph_path(std::env::var_os("MIKOMAI_GRAPH_DB_PATH"), home) {
        std::env::set_var("MIKOMAI_GRAPH_DB_PATH", path);
    }
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let json = args.iter().any(|arg| arg == "--json" || arg == "-j");
    match run(args, json) {
        Ok(output) => {
            if !output.is_empty() {
                println!("{output}");
            }
        }
        Err(error) => {
            eprintln!("mikomai-cli: {error}");
            std::process::exit(1);
        }
    }
}

fn cli_graph_path(
    explicit: Option<std::ffi::OsString>,
    base: Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    explicit.map(PathBuf::from).or_else(|| {
        base.map(|base| {
            let root = PathBuf::from(base);
            if cfg!(target_os = "windows") {
                root.join("Mikomai/mikomai.sqlite3")
            } else {
                root.join("Library/Application Support/Mikomai/mikomai.sqlite3")
            }
        })
    })
}

#[cfg(test)]
mod graph_path_tests {
    use super::*;

    #[test]
    fn cli_uses_the_canonical_database() {
        let home = PathBuf::from("/tmp/mikomai-path-test");
        let cli = cli_graph_path(None, Some(home.clone().into_os_string())).unwrap();
        assert_ne!(
            cli,
            home.join("Library/Application Support/com.mikomai.agent/mikomai.sqlite3")
        );
        assert_eq!(
            cli,
            if cfg!(target_os = "windows") {
                home.join("Mikomai/mikomai.sqlite3")
            } else {
                home.join("Library/Application Support/Mikomai/mikomai.sqlite3")
            }
        );
    }

    #[test]
    fn explicit_database_override_is_preserved_without_home() {
        let path = PathBuf::from("/tmp/explicit-graph");
        assert_eq!(
            cli_graph_path(Some(path.clone().into_os_string()), None),
            Some(path)
        );
        assert_eq!(cli_graph_path(None, None), None);
    }

    #[tokio::test]
    async fn cli_shares_the_canonical_store_while_desktop_owns_it() {
        use mikomai_adapters::graph::PortableGraph;
        let home =
            std::env::temp_dir().join(format!("mikomai-cli-lock-test-{}", uuid::Uuid::new_v4()));
        let path = cli_graph_path(None, Some(home.into_os_string())).unwrap();
        let desktop = PortableGraph::initialize_at(&path).await.unwrap();
        desktop
            .save_app_document("settings", &serde_json::json!({"marker":"desktop"}))
            .await
            .unwrap();
        let cli = PortableGraph::initialize_at(&path).await.unwrap();
        assert_eq!(
            cli.load_app_document("settings").await.unwrap().unwrap()["marker"],
            "desktop"
        );
        cli.save_app_document("settings", &serde_json::json!({"marker":"cli"}))
            .await
            .unwrap();
        assert_eq!(
            desktop
                .load_app_document("settings")
                .await
                .unwrap()
                .unwrap()["marker"],
            "cli"
        );
    }
}

pub fn run(args: Vec<String>, json: bool) -> AppResult<String> {
    let llama = std::sync::Arc::new(mikomai_llm_llamacpp::LocalInference::default());
    let embedder = std::sync::Arc::new(mikomai_llm_llamacpp::EmbeddingGemma2Gguf::new());
    let service = std::sync::Arc::new(mikomai_bindings::wire_default_adapters(
        mikomai_app::MikomaiService::default()
            .with_local_backend(llama)
            .with_embedder(embedder),
    ));
    let engine = std::sync::Arc::new(mikomai_app::api::Engine::new(service));
    let outcome = engine.with_scope(|| run_scoped(&engine, args, json));
    engine.shutdown();
    outcome
}
struct TaskWatcher {
    tx: std::sync::mpsc::Sender<mikomai_app::api::TaskEvent>,
}

impl mikomai_app::api::EventListener for TaskWatcher {
    fn on_event(&self, event: mikomai_app::api::TaskEvent) {
        let _ = self.tx.send(event);
    }
}

fn subscribe_events(
    engine: &mikomai_app::api::Engine,
) -> std::sync::mpsc::Receiver<mikomai_app::api::TaskEvent> {
    let (tx, rx) = std::sync::mpsc::channel();
    engine.subscribe(std::sync::Arc::new(TaskWatcher { tx }));
    rx
}

fn submit_and_wait(
    engine: &std::sync::Arc<mikomai_app::api::Engine>,
    command: mikomai_app::api::Command,
) -> AppResult<String> {
    let rx = subscribe_events(engine);
    let id = engine.submit(command)?;
    let mut handled_awaiting_seq = None;
    loop {
        let snapshot = engine.query(&id)?;
        match snapshot.state {
            TaskState::Completed => return Ok(snapshot.result),
            TaskState::Failed | TaskState::Cancelled | TaskState::Unknown => {
                return Err(AppError::internal(snapshot.result))
            }
            TaskState::AwaitingUser if handled_awaiting_seq != Some(snapshot.seq) => {
                handled_awaiting_seq = Some(snapshot.seq);
                eprintln!(
                    "{}\n待機を続ける場合は continue、中止する場合は cancel を入力してください。",
                    snapshot.result
                );
                let mut answer = String::new();
                std::io::stdin()
                    .read_line(&mut answer)
                    .map_err(|e| AppError::internal(e.to_string()))?;
                if answer.trim() == "continue" {
                    engine.resume(&id)?;
                } else {
                    engine.cancel(&id)?;
                }
                continue;
            }
            _ => {}
        }
        match rx.recv_timeout(std::time::Duration::from_millis(250)) {
            Ok(event) if event.task_id == id => {}
            Ok(_) | Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                let snapshot = engine.query(&id)?;
                if snapshot.state == TaskState::Completed {
                    return Ok(snapshot.result);
                }
                return Err(AppError::internal(snapshot.result));
            }
        }
    }
}

fn run_scoped(
    engine: &std::sync::Arc<mikomai_app::api::Engine>,
    mut args: Vec<String>,
    json: bool,
) -> AppResult<String> {
    mikomai_llm_llamacpp::logging::configure(
        args.iter()
            .any(|arg| matches!(arg.as_str(), "--debug" | "-d")),
    );
    let debug_jsonl = args.iter().any(|arg| arg == "--debug-jsonl");
    args.retain(|arg| {
        !matches!(
            arg.as_str(),
            "--json" | "-j" | "--debug" | "-d" | "--debug-jsonl"
        )
    });
    if debug_jsonl && json {
        return Err(AppError::internal(
            "--debug-jsonl cannot be combined with --json/-j",
        ));
    }
    if debug_jsonl && args.first().map(String::as_str) != Some("chat") {
        return Err(AppError::internal(
            "--debug-jsonl is only supported for chat",
        ));
    }
    match args.first().map(String::as_str) {
        Some("contract") => {
            let fixture =
                std::fs::read_to_string(args.get(1).ok_or_else(|| AppError::invalid_input("contract fixture required"))?)
                    .map_err(|e| AppError::internal(e.to_string()))?;
            let rx = subscribe_events(engine);
            let id = engine.submit(mikomai_app::api::Command::Contract {
                fixture_json: fixture,
            })?;
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
            loop {
                let snapshot = engine.query(&id)?;
                if snapshot.state == TaskState::Failed {
                    return Err(AppError::internal(snapshot.result));
                }
                if snapshot.state == TaskState::Completed {
                    return Ok(serde_json::json!({
                        "version": 1,
                        "kinds": snapshot.events.iter().map(|e| &e.kind).collect::<Vec<_>>(),
                        "result": snapshot.result
                    })
                    .to_string());
                }
                let now = std::time::Instant::now();
                if now >= deadline {
                    return Err(AppError::internal("contract timeout"));
                }
                let wait = (deadline - now).min(std::time::Duration::from_millis(250));
                let _ = rx.recv_timeout(wait);
            }
        }
        Some("task-query") => {
            let snapshot = engine.query(args.get(1).ok_or_else(|| AppError::invalid_input("task ID required"))?)?;
            serde_json::to_string(&snapshot).map_err(|e| AppError::internal(e.to_string()))
        }
        Some("device-register") => {
            if args.len()!=8{return Err(AppError::internal("device-register <id> <name> <host/serial-path> <device-type> <transport> <port> <username>"));}
            let record=serde_json::json!({"id":args[1],"name":args[2],"host":args[3],"deviceType":args[4],"connectionType":args[5],"port":args[6],"username":args[7]});
            mikomai_app::native_features::register_connection_for(engine.service(), &record)?;Ok("Device registered".into())
        }
        Some("operation-create") => {
            let connection_id = args.get(1).ok_or_else(|| AppError::invalid_input("connection ID required"))?.clone();
            let proposal = args.get(2).ok_or_else(|| AppError::invalid_input("config proposal required"))?.clone();
            let rationale = args.get(3).ok_or_else(|| AppError::invalid_input("rationale required"))?.clone();
            let (tx, rx) = std::sync::mpsc::channel();
            let listener = std::sync::Arc::new(TaskWatcher { tx });
            engine.subscribe(listener);
            let id = engine.submit(mikomai_app::api::Command::CreateOperationPlan {
                connection_id,
                proposal,
                rationale,
            })?;
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
            loop {
                let snapshot = engine.query(&id)?;
                if snapshot.state == TaskState::Completed {
                    let request = snapshot
                        .events
                        .iter()
                        .rev()
                        .find_map(|event| match &event.payload {
                            mikomai_app::api::TaskEventPayload::Approval { request } => {
                                Some(request)
                            }
                            _ => None,
                        })
                        .ok_or_else(|| AppError::invalid_input("created operation plan missing"))?;
                    return serde_json::to_string(request).map_err(|e| AppError::internal(e.to_string()));
                }
                if snapshot.state.is_terminal() {
                    return Err(AppError::internal(snapshot.result));
                }
                let remaining = deadline
                    .checked_duration_since(std::time::Instant::now())
                    .ok_or_else(|| AppError::invalid_input("operation-create timed out"))?;
                match rx.recv_timeout(remaining) {
                    Ok(_) => continue,
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                        return Err(AppError::internal("operation-create timed out"));
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                        return Err(AppError::internal("operation-create event stream disconnected"));
                    }
                }
            }
        }
        Some("operation-approve") => {
            submit_and_wait(engine, mikomai_app::api::Command::ApproveOperation {plan_id:args.get(1).ok_or_else(|| AppError::invalid_input("plan ID required"))?.clone(),plan_hash:args.get(2).ok_or_else(|| AppError::invalid_input("plan hash required"))?.clone()})?;
            Ok("Operation approved".into())
        }
        Some("operation-reject") => {
            submit_and_wait(engine, mikomai_app::api::Command::RejectOperation {plan_id:args.get(1).ok_or_else(|| AppError::invalid_input("plan ID required"))?.clone(),plan_hash:args.get(2).ok_or_else(|| AppError::invalid_input("plan hash required"))?.clone()})?;
            Ok("Operation rejected".into())
        }
        Some("operation-execute") => {
            submit_and_wait(engine, mikomai_app::api::Command::ExecuteApproved{plan_id:args.get(1).ok_or_else(|| AppError::invalid_input("plan ID required"))?.clone(),plan_hash:args.get(2).ok_or_else(|| AppError::invalid_input("plan hash required"))?.clone()})
        }
        Some("device-show") => {
            let target=args.get(1).ok_or_else(|| AppError::invalid_input("registered target required"))?.clone();let commands=vec![args.get(2).ok_or_else(|| AppError::invalid_input("show command required"))?.clone()];
            submit_and_wait(engine, mikomai_app::api::Command::ReadDevice{target,commands,timeout_seconds:60})
        }
        Some("credentials-stdin") => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct CredentialStdin {
                password: Option<String>,
                enable_password: Option<String>,
            }
            impl Drop for CredentialStdin {
                fn drop(&mut self) {
                    use zeroize::Zeroize;
                    self.password.zeroize();
                    self.enable_password.zeroize();
                }
            }
            let credential_id = args
                .get(1)
                .ok_or_else(|| AppError::invalid_input("credential reference required"))?
                .clone();
            // Secrets are read only from stdin and never accepted in argv/env.
            let mut input = zeroize::Zeroizing::new(String::new());
            use std::io::Read;
            std::io::stdin()
                .take(64 * 1024)
                .read_to_string(&mut input)
                .map_err(|_| AppError::invalid_input("credential stdin unavailable"))?;
            let value: CredentialStdin = serde_json::from_str(&input)
                .map_err(|_| AppError::invalid_input("invalid credential JSON"))?;
            let update = mikomai_app::credentials::CredentialUpdate {
                connection_id: credential_id,
                password: value.password.clone(),
                enable_password: value.enable_password.clone(),
            };
            submit_and_wait(engine, mikomai_app::api::Command::UpdateCredentials { update })?;
            Ok("Credentials updated".into())
        }
        Some("snmp-credentials-stdin") => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct SnmpCredentialStdin {
                community: Option<String>,
                auth_passphrase: Option<String>,
                priv_passphrase: Option<String>,
            }
            impl Drop for SnmpCredentialStdin {
                fn drop(&mut self) {
                    use zeroize::Zeroize;
                    self.community.zeroize();
                    self.auth_passphrase.zeroize();
                    self.priv_passphrase.zeroize();
                }
            }
            let credential_id = args
                .get(1)
                .ok_or_else(|| AppError::invalid_input("credential reference required"))?
                .clone();
            let mut input = zeroize::Zeroizing::new(String::new());
            use std::io::Read;
            std::io::stdin()
                .take(64 * 1024)
                .read_to_string(&mut input)
                .map_err(|_| AppError::invalid_input("credential stdin unavailable"))?;
            let value: SnmpCredentialStdin = serde_json::from_str(&input)
                .map_err(|_| AppError::invalid_input("invalid SNMP credential JSON"))?;
            let update = mikomai_app::credentials::SnmpCredentialUpdate {
                connection_id: credential_id,
                community: value.community.clone(),
                auth_passphrase: value.auth_passphrase.clone(),
                priv_passphrase: value.priv_passphrase.clone(),
            };
            submit_and_wait(
                engine,
                mikomai_app::api::Command::UpdateSnmpCredentials { update },
            )?;
            Ok("SNMP credentials updated".into())
        }
        Some("snmp-get") => {
            let target_name = args.get(1).ok_or_else(|| AppError::invalid_input("target required"))?;
            let oid = args.get(2).ok_or_else(|| AppError::invalid_input("OID or symbol required"))?;
            let timeout: u64 = args.get(3).and_then(|v| v.parse().ok()).unwrap_or(5);
            let connection =
                mikomai_app::native_execution::connection_for(engine.service(), target_name)
                    ?;
            mikomai_app::snmp_service::execute_snmp_tool(
                engine.service(),
                "snmp_get",
                &connection,
                &serde_json::json!({"oid": oid, "timeout": timeout}),
            )

        }
        Some("snmp-walk") => {
            let target_name = args.get(1).ok_or_else(|| AppError::invalid_input("target required"))?;
            let oid = args.get(2).ok_or_else(|| AppError::invalid_input("OID or symbol required"))?;
            let max_items: u64 = args.get(3).and_then(|v| v.parse().ok()).unwrap_or(200);
            let connection =
                mikomai_app::native_execution::connection_for(engine.service(), target_name)
                    ?;
            mikomai_app::snmp_service::execute_snmp_tool(
                engine.service(),
                "snmp_walk",
                &connection,
                &serde_json::json!({"oid": oid, "max_items": max_items}),
            )

        }
        Some("mib-list") => {
            let modules = mikomai_app::snmp_service::list_mib_modules(engine.service())?;
            if json {
                let data: Vec<_> = modules
                    .iter()
                    .map(mikomai_app::snmp_service::mib_module_to_json)
                    .collect();
                serde_json::to_string_pretty(&serde_json::json!({"ok": true, "modules": data}))
                    .map_err(|e| AppError::internal(e.to_string()))
            } else {
                Ok(modules
                    .iter()
                    .map(|m| format!("{} [{}] ({} objects, vendor={}, license={})", m.name, m.source, m.object_count, m.vendor, m.license))
                    .collect::<Vec<_>>()
                    .join("\n"))
            }
        }
        Some("mib-install") => {
            let path = PathBuf::from(args.get(1).ok_or_else(|| AppError::invalid_input("MIB file path required"))?);
            let vendor = args.get(2).map(String::as_str).unwrap_or("custom");
            let bytes = std::fs::read(&path).map_err(|e| AppError::internal(format!("failed to read MIB file: {e}")))?;
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("custom.mib");
            let module = mikomai_app::snmp_service::install_mib_bytes(engine.service(), name, &bytes, vendor)?;
            Ok(if json {
                mikomai_app::snmp_service::mib_module_to_json(&module).to_string()
            } else {
                format!("Installed MIB {} ({} objects)", module.name, module.object_count)
            })
        }
        Some("mib-delete") => {
            let name = args.get(1).ok_or_else(|| AppError::invalid_input("MIB module name required"))?;
            mikomai_app::snmp_service::delete_mib_module(engine.service(), name)?;
            Ok(format!("Deleted MIB {name}"))
        }
        Some("mib-resolve") => {
            let query = args.get(1).ok_or_else(|| AppError::invalid_input("OID or symbol required"))?;
            let objects = mikomai_app::snmp_service::load_mib_objects(engine.service())?;
            if let Some(sym) = mikomai_core::mib::translate_oid(query, &objects) {
                Ok(sym)
            } else if let Some(oid) = mikomai_core::mib::resolve_symbol_to_oid(query, &objects) {
                Ok(oid)
            } else {
                Err(AppError::not_found(format!("MIB-DB に一致する定義がありません: {query}")))
            }
        }
        Some("native-query") => {
            let request:serde_json::Value=serde_json::from_str(args.get(1).ok_or_else(|| AppError::invalid_input("query JSON required"))?).map_err(|e| AppError::invalid_input(e.to_string()))?;
            if request["op"]=="store_save"&&request["collection"]=="connections" {return Err(AppError::internal("bulk connection import is not supported; register devices individually"));}
            if request["op"]=="credential_update" {return Err(AppError::internal("use credentials-stdin; secrets must not appear in argv"));}
            Ok(
                mikomai_app::native_features::query_for(engine.service(), &request)
                    ?
                    .to_string(),
            )
        }
        Some("chat") => {
            let (attachments, goal_parts) = extract_attach_flags(&args[1..])?;
            chat(engine, goal_parts.join(" "), attachments, json, debug_jsonl)
        }
        Some("bad" | "--bad") => {
            let comment = if args.len() > 1 {
                Some(args[1..].join(" "))
            } else {
                None
            };
            let last_task = feedback::last_task_path()?;
            let log_path = feedback::feedback_log_path()?;
            let entry =
                feedback::record_bad_from_last_task(&last_task, &log_path, comment.as_deref())?;
            feedback::format_bad_output(&entry, &log_path, json)
        }
        Some("rag-ingest") => {
            let path = args.get(1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("nw-docs"));
            let store = knowledge_store();
            let chunks = if path.is_file()
                && path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "pdf" | "html" | "htm"))
            {
                let out_dir = std::env::var_os("MIKOMAI_KNOWLEDGE_DIR")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| std::env::temp_dir().join("mikomai-knowledge"))
                    .join("ingested");
                let summary = mikomai_rag_ingest::pipeline::ingest_file_to_dir(
                    &path,
                    &out_dir,
                    None,
                    None,
                    mikomai_rag_ingest::types::IngestMode::Local,
                    None,
                )?;
                let mut total = 0usize;
                for written in &summary.written_files {
                    total += store.ingest(written).map_err(|e| AppError::internal(e.to_string()))?;
                }
                total
            } else {
                store.ingest(path).map_err(|e| AppError::internal(e.to_string()))?
            };
            Ok(if json {
                serde_json::json!({"ok": true, "data": {"chunks": chunks}}).to_string()
            } else {
                format!("Ingested {chunks} knowledge documents.")
            })
        }
        Some("rag-validate") => {
            let vendor_str = args.get(1).ok_or_else(|| AppError::invalid_input("usage: rag-validate <cisco|fitelnet|yamaha> <config-file-or-text> [ir-dir]"))?;
            let vendor = mikomai_rag_ingest::types::Vendor::parse(vendor_str)
                .ok_or_else(|| AppError::invalid_input(format!("unknown vendor: {vendor_str}")))?;
            let target = args.get(2).ok_or_else(|| AppError::invalid_input("config file path or inline text required"))?;
            let config = if PathBuf::from(target).is_file() {
                std::fs::read_to_string(target).map_err(|e| AppError::internal(e.to_string()))?
            } else {
                target.clone()
            };
            let ir_dir = args.get(3).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("nw-docs/openconfig"));
            let report = mikomai_rag_ingest::validate::validate_config_against_dirs(
                &config,
                vendor,
                None,
                &[ir_dir.as_path()],
            );
            Ok(if json {
                serde_json::to_string_pretty(&report).map_err(|e| AppError::internal(e.to_string()))?
            } else {
                report.format_markdown()
            })
        }
        Some("rag-lint") => {
            let dir = args.get(1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("nw-docs/openconfig"));
            let copyright_safe = args.iter().any(|a| a == "--copyright-safe");
            let report = mikomai_rag_ingest::lint::lint_directory(&dir, copyright_safe, &[])?;
            Ok(if json {
                serde_json::to_string_pretty(&report).map_err(|e| AppError::internal(e.to_string()))?
            } else {
                format!(
                    "IR lint: ok={}, checked={}, errors={}, warnings={}",
                    report.ok, report.files_checked, report.errors, report.warnings
                )
            })
        }
        Some("rag-tree") => {
            let domain = args.get(1).map(String::as_str);
            let root = PathBuf::from("nw-docs/openconfig");
            let nodes = mikomai_rag_ingest::openconfig::inspect_tree(
                Some(root.as_path()),
                domain,
                None,
                None,
            );
            Ok(if json {
                serde_json::to_string_pretty(&nodes).map_err(|e| AppError::internal(e.to_string()))?
            } else {
                mikomai_rag_ingest::openconfig::format_tree_text(&nodes)
            })
        }
        Some("rag-search") => {
            let (limit, query) = parse_rag_search_args(&args[1..])?;
            let hits = mikomai_core::block_on(knowledge_store().search(&query, limit))?;
            Ok(if json {
                serde_json::json!({"ok": true, "data": hits}).to_string()
            } else {
                hits.into_iter()
                    .map(|hit| format!("## {}\n{}", hit.title, hit.content))
                    .collect::<Vec<_>>()
                    .join("\n\n")
            })
        }
        Some("devices") => {
            let mikomai_app::queries::QueryResponse::Connections {connections:devices}=engine.query_request(mikomai_app::queries::Query::LoadConnections)? else {return Err(AppError::internal("connection query contract mismatch"));};
            Ok(if json {
                serde_json::json!({"ok": true, "data": devices}).to_string()
            } else if devices.is_empty() {
                "No devices are registered.".into()
            } else {
                devices
                    .into_iter()
                    .map(|device| {
                        format!(
                            "{}\t{}\t{}",
                            device.name,
                            device.host,
                            device.connection_type.as_deref().unwrap_or("")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            })
        }
        Some("resources") => { let resources = ["interfaces", "routes", "arp", "ndp", "mac-table", "config", "system"]; Ok(if json { serde_json::json!({"ok": true, "data": resources}).to_string() } else { resources.join("\n") }) }
        Some("query-state" | "diff-state") => {
            if args.len()!=2 {return Err(AppError::internal("query-state/diff-state requires one JSON argument"));}
            let input=serde_json::from_str(&args[1]).map_err(|e| AppError::invalid_input(e.to_string()))?;
            let tool=if args[0]=="query-state" {"query_state"}else{"diff_state"};
            Ok(mikomai_app::native_execution::execute_stored_state_for(
                engine.service(),
                tool,
                &input,
            )
            ?
            .to_string())
        }
        Some("graph-route-impact" | "graph-common-transit" | "graph-vlan-continuity") => {
            if args.len() != 2 {
                return Err(AppError::invalid_input(
                    "graph-route-impact/graph-common-transit/graph-vlan-continuity requires one JSON argument",
                ));
            }
            let input: serde_json::Value =
                serde_json::from_str(&args[1]).map_err(|e| AppError::invalid_input(e.to_string()))?;
            let tool = match args[0].as_str() {
                "graph-route-impact" => "graph_route_impact",
                "graph-common-transit" => "graph_common_transit",
                _ => "graph_vlan_continuity",
            };
            let output = mikomai_app::native_execution::execute_tool_for(
                engine.service(),
                tool,
                &serde_json::json!({}),
                &input,
            )?;
            Ok(output)
        }
        Some("get-state") => {
            let device = args.get(1).ok_or_else(|| AppError::invalid_input("get-state device is required"))?;
            let resource = args.get(2).ok_or_else(|| AppError::invalid_input("get-state resource is required"))?;
            let output = mikomai_app::native_execution::execute_tool_for(
                engine.service(),
                "get_state",
                &serde_json::json!({"id":device}),
                &serde_json::json!({"resource":resource}),
            )
            ?;
            Ok(output)
        }
        _ => Err(AppError::invalid_input("usage: mikomai-cli [--json] [--debug|-d] [--debug-jsonl] <chat|bad|--bad|rag-ingest|rag-search|rag-validate|rag-lint|rag-tree|devices|resources|get-state|query-state|diff-state|device-register|operation-create|operation-approve|operation-reject|operation-execute> ...")),
    }
}

fn extract_attach_flags(
    args: &[String],
) -> AppResult<(Vec<mikomai_app::chat_input::ChatAttachment>, Vec<String>)> {
    let mut attachments = Vec::new();
    let mut rest = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        let path_str = if arg == "--attach" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| AppError::invalid_input("--attach requires a file path"))?;
            i += 2;
            Some(val.as_str())
        } else if let Some(val) = arg.strip_prefix("--attach=") {
            i += 1;
            Some(val)
        } else {
            rest.push(args[i].clone());
            i += 1;
            None
        };
        if let Some(p) = path_str {
            let path = PathBuf::from(p);
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| AppError::invalid_input(format!("Invalid attachment path: {p}")))?
                .to_owned();
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let data = std::fs::read(&path)
                .map_err(|e| AppError::internal(format!("Failed to read attachment {p}: {e}")))?;
            let mime_type = match ext.as_str() {
                "pdf" => "application/pdf",
                "html" | "htm" => "text/html",
                "md" | "markdown" => "text/markdown",
                _ => "text/plain",
            }
            .to_owned();
            attachments.push(mikomai_app::chat_input::ChatAttachment::File {
                name,
                mime_type,
                data,
            });
        }
    }
    Ok((attachments, rest))
}

fn chat(
    engine: &std::sync::Arc<mikomai_app::api::Engine>,
    goal: String,
    attachments: Vec<mikomai_app::chat_input::ChatAttachment>,
    json: bool,
    debug_jsonl: bool,
) -> AppResult<String> {
    if goal.trim().is_empty() && attachments.is_empty() {
        return Err(AppError::internal("chat message is required"));
    }
    let docs = std::env::var_os("MIKOMAI_DOCS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("nw-docs"));
    let port_check = mikomai_core::dispatch::fast_route(&goal)
        .filter(|route| route.tool.as_deref() == Some("self_network_test_connection"));
    let next_hop = mikomai_core::dispatch::local_next_hop_shortcut(&goal);
    let local_route = next_hop
        .clone()
        .or_else(|| mikomai_core::dispatch::local_route_shortcut(&goal));
    let local_ndp = mikomai_core::network::ndp::is_local_request(&goal);
    let local_mac = mikomai_core::dispatch::local_arp_mac_target(&goal);
    let interface_check = mikomai_core::network::interface_check::request(&goal);
    let greeting_reply = mikomai_core::dispatch::legacy_shortcut(&goal).and_then(|s| s.reply);
    let model_configuration = configured_model_path(engine);
    let model_path = model_configuration
        .as_ref()
        .ok()
        .and_then(|value| value.clone());
    let knowledge = std::env::var_os("MIKOMAI_KNOWLEDGE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("mikomai-knowledge"));
    let registered_devices =
        match engine.query_request(mikomai_app::queries::Query::LoadConnections) {
            Ok(mikomai_app::queries::QueryResponse::Connections { connections }) => connections
                .into_iter()
                .map(|c| mikomai_app::chat_input::RegisteredDevice {
                    id: c.id,
                    hostname: c.name,
                    ip: c.host,
                    device_type: c.device_type,
                })
                .collect::<Vec<_>>(),
            _ => vec![],
        };
    let device_names = registered_devices
        .iter()
        .flat_map(|d| [d.hostname.clone(), d.ip.clone()])
        .collect::<Vec<_>>();
    let use_agent = mikomai_core::dispatch::is_stored_state_request(&goal)
        || mikomai_core::dispatch::is_configuration_change_request(&goal)
        || (!registered_devices.is_empty()
            && mikomai_core::dispatch::select_dispatch_mode_for_devices(&goal, &device_names)
                == mikomai_core::DispatchMode::Agent);
    let attachment_names = attachments
        .iter()
        .map(|attachment| match attachment {
            mikomai_app::chat_input::ChatAttachment::File { name, .. }
            | mikomai_app::chat_input::ChatAttachment::Text { name, .. }
            | mikomai_app::chat_input::ChatAttachment::Image { name, .. } => name.clone(),
        })
        .collect::<Vec<_>>();
    let devices_json = serde_json::to_string(&registered_devices).unwrap_or_else(|_| "[]".into());
    let mut trace = debug_trace::Trace::journaled(std::io::stdout(), debug_jsonl, engine.clone());
    trace.emit(
        "cli_request",
        serde_json::json!({
            "query": goal, "history": "", "attachments": "", "devices_json": devices_json,
            "mode": if use_agent { "agent" } else if local_ndp { if mikomai_core::network::ndp::is_command(&goal) { "fast_router" } else { "agent" } } else if interface_check.is_some() || next_hop.is_some() || local_mac.is_some() { "agent" } else if local_route.is_some() || port_check.is_some() { "fast_router" } else { "worker" }, "documents": docs, "knowledge": knowledge,
            "backend": if greeting_reply.is_some() { "deterministic_reply" } else if local_ndp { "local_ndp" } else if interface_check.is_some() { "native_device_transport" } else if port_check.is_some() { "local_tcp" } else if local_route.is_some() { "local_route" } else if local_mac.is_some() { "local_arp" } else if model_path.is_some() { "local_model" } else { "markdown" }
        }),
    );
    let result = (|| {
        trace.check()?;
        model_configuration?;
        let answer = if !attachments.is_empty() {
            if let Some(path) = model_path.as_deref() {
                mikomai_app::load_local_model(engine.service(), path)?;
            }
            let rx = subscribe_events(engine);
            let id = engine.submit(mikomai_app::api::Command::Chat {
                request: mikomai_app::chat_input::ChatRequest {
                    version: 1,
                    message: goal.clone(),
                    history: vec![],
                    documents_dir: docs.to_string_lossy().into(),
                    knowledge_dir: knowledge.to_string_lossy().into(),
                    attachments,
                    devices: registered_devices,
                    agent: use_agent,
                },
            })?;
            let mut seq = 0;
            let emit_event = |trace: &mut debug_trace::Trace<_>,
                              event: &mikomai_app::api::TaskEvent| {
                use mikomai_app::api::TaskEventPayload as P;
                match &event.payload {
                    P::Stream { text, done } => trace.stream(text, *done),
                    P::Diagnostic { record } => {
                        trace.emit(record.kind.as_str(), record.data.clone().into())
                    }
                    P::Progress { .. } => trace.emit("agent_event", event.payload.trace_value()),
                    _ => trace.emit(event.kind.as_str(), event.payload.trace_value()),
                }
            };
            loop {
                while let Ok(event) = rx.try_recv() {
                    if event.task_id == id && event.seq > seq {
                        emit_event(&mut trace, &event);
                        seq = event.seq;
                    }
                }
                let snapshot = engine.query(&id)?;
                for event in snapshot.events.iter() {
                    if event.seq > seq {
                        emit_event(&mut trace, event);
                        seq = event.seq;
                    }
                }
                if snapshot.state.is_terminal()
                    || matches!(
                        snapshot.state,
                        TaskState::AwaitingUser | TaskState::AwaitingApproval
                    )
                {
                    if matches!(
                        snapshot.state,
                        TaskState::Failed | TaskState::Cancelled | TaskState::Unknown
                    ) {
                        return Err(AppError::internal(snapshot.result));
                    }
                    break snapshot.result;
                }
                if let Ok(event) = rx.recv_timeout(std::time::Duration::from_millis(250)) {
                    if event.task_id == id && event.seq > seq {
                        emit_event(&mut trace, &event);
                        seq = event.seq;
                    }
                }
            }
        } else if let Some(reply) = greeting_reply {
            trace.emit(
                "deterministic_reply",
                serde_json::json!({"reason":"greeting", "rag":false}),
            );
            trace.stream(&reply, true);
            reply
        } else if local_ndp {
            let args = serde_json::json!({"device":"localhost","resource":"ndp"});
            trace.emit("agent_event", serde_json::json!({"event_type":"tool_call", "tool":"get_state", "target":"localhost", "args":args, "command":"/usr/sbin/ndp -a"}));
            let raw = mikomai_app::native_execution::execute_tool_for(
                engine.service(),
                "self_network_ndp",
                &serde_json::Value::Null,
                &args,
            )?;
            trace.emit("agent_event", serde_json::json!({"event_type":"observation","tool":"get_state","target":"localhost","args":args,"success":true,"output":raw}));
            let answer = mikomai_core::network::ndp::local_answer(&raw)?;
            trace.stream(&answer, true);
            answer
        } else if let Some((device, interface)) = interface_check {
            let args =
                serde_json::json!({"resource":"interfaces","interface":interface,"refresh":true});
            trace.emit("agent_event", serde_json::json!({"event_type":"tool_call","tool":"get_state","target":device,"args":args}));
            let output = mikomai_app::native_execution::execute_tool_for(
                engine.service(),
                "get_state",
                &serde_json::json!({"hostname":device}),
                &args,
            )?;
            trace.emit("agent_event", serde_json::json!({"event_type":"observation","tool":"get_state","target":device,"success":true,"output":output}));
            let answer =
                mikomai_core::network::interface_check::answer(&device, &interface, &output);
            trace.stream(&answer, true);
            answer
        } else if let Some(check) = port_check {
            trace.emit("fast_route", serde_json::json!({"event_type":"tool_call","tool":check.tool,"target":"localhost","args":check.args}));
            let host = check.args["host"]
                .as_str()
                .ok_or_else(|| AppError::invalid_input("TCP接続確認のホストが不足しています"))?;
            let port = check.args["port"]
                .as_u64()
                .and_then(|p| u16::try_from(p).ok())
                .ok_or_else(|| AppError::invalid_input("TCP接続確認のポートが不正です"))?;
            let result = mikomai_app::test_tcp_connection_core(host, port, 3000);
            let success = result.is_ok();
            let answer = result.unwrap_or_else(|error| format!("TCP接続を確認できませんでした。{error}\n接続失敗だけではポート閉鎖と経路・フィルタによる遮断を区別できません。"));
            trace.emit("fast_route_result", serde_json::json!({"event_type":"observation","tool":check.tool,"target":"localhost","success":success,"output":answer}));
            trace.stream(&answer, true);
            answer
        } else if let Some(route) = local_route {
            trace.emit(if next_hop.is_some() { "agent_event" } else { "fast_route" }, serde_json::json!({"event_type":"tool_call", "tool":route.tool, "target":"localhost", "args":route.args}));
            let raw = mikomai_app::native_execution::execute_tool_for(
                engine.service(),
                "self_network_route",
                &serde_json::Value::Null,
                &route.args,
            )?
            .trim()
            .to_owned();
            trace.emit(if next_hop.is_some() { "agent_event" } else { "fast_route_result" }, serde_json::json!({"event_type":"observation","target":"localhost","tool":route.tool,"success":true,"output":raw}));
            if raw.is_empty() {
                return Err(AppError::internal("自機の経路の取得結果が空です。"));
            }
            let answer = mikomai_core::network::route::local_route_answer(
                route.args["destination"]
                    .as_str()
                    .or_else(|| route.args["scope"].as_str())
                    .unwrap_or("default"),
                &raw,
            );
            trace.stream(&answer, true);
            answer
        } else if let Some(mac) = local_mac {
            let args = serde_json::json!({"device":"localhost", "resource":"arp", "mac":mac});
            trace.emit("agent_event", serde_json::json!({"event_type":"tool_call", "tool":"get_state", "target":"localhost", "args":args}));
            if let Some(path) = model_path.as_deref() {
                mikomai_app::load_local_model(engine.service(), path)?;
            }
            let table = mikomai_app::local_arp_state(engine.service())?;
            trace.emit("agent_event", serde_json::json!({"event_type":"observation", "tool":"get_state", "target":"localhost", "success":true, "output":table}));
            let answer = mikomai_core::network::arp::mac_lookup_answer(
                "localhost",
                &mac,
                &table.to_string(),
            );
            trace.stream(&answer, true);
            answer
        } else if let Some(path) = model_path {
            mikomai_app::load_local_model(engine.service(), &path)?;
            let captured = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
            let sink_buf = captured.clone();
            let listener: std::sync::Arc<dyn mikomai_app::ChatListener> =
                std::sync::Arc::new(move |text: &str, _done: bool| {
                    if let Ok(mut buf) = sink_buf.lock() {
                        buf.push(text.to_owned());
                    }
                });
            let nev_shortcut = mikomai_app::with_debug_listener(Some(listener), || {
                mikomai_app::nev_fast_route_for(engine.service(), &goal)
            });
            if let Ok(events) = captured.lock() {
                for event in events.iter() {
                    trace.stream(event, false);
                }
            }
            let nev_output = nev_shortcut.and_then(|shortcut| {
                let tool = shortcut.tool.as_deref()?;
                trace.emit(
                    "fast_route",
                    serde_json::json!({"event_type":"tool_call","tool":tool,"target":"localhost","args":shortcut.args,"source":"nev"}),
                );
                match mikomai_app::native_execution::execute_tool_for(
                    engine.service(),
                    tool,
                    &serde_json::Value::Null,
                    &shortcut.args,
                ) {
                    Ok(output) => {
                        trace.emit(
                            "fast_route_result",
                            serde_json::json!({"event_type":"observation","tool":tool,"target":"localhost","success":true,"output":output}),
                        );
                        trace.stream(&output, true);
                        Some(output)
                    }
                    Err(error) => {
                        trace.emit(
                            "fast_route_result",
                            serde_json::json!({"event_type":"observation","tool":tool,"target":"localhost","success":false,"output":error}),
                        );
                        None
                    }
                }
            });
            if let Some(output) = nev_output {
                output
            } else {
                let rx = subscribe_events(engine);
                let id = engine.submit(mikomai_app::api::Command::Chat {
                    request: mikomai_app::chat_input::ChatRequest {
                        version: 1,
                        message: goal.clone(),
                        history: vec![],
                        documents_dir: docs.to_string_lossy().into(),
                        knowledge_dir: knowledge.to_string_lossy().into(),
                        attachments: vec![],
                        devices: registered_devices,
                        agent: use_agent,
                    },
                })?;
                let mut seq = 0;
                let mut check_snapshot = true;
                let emit_event =
                    |trace: &mut debug_trace::Trace<_>, event: &mikomai_app::api::TaskEvent| {
                        use mikomai_app::api::TaskEventPayload as P;
                        match &event.payload {
                            P::Stream { text, done } => trace.stream(text, *done),
                            P::Diagnostic { record } => {
                                trace.emit(record.kind.as_str(), record.data.clone().into())
                            }
                            P::Progress { .. } => {
                                trace.emit("agent_event", event.payload.trace_value())
                            }
                            _ => trace.emit(event.kind.as_str(), event.payload.trace_value()),
                        }
                    };
                let is_transient_kind = |kind: mikomai_app::api::TaskEventKind| {
                    matches!(
                        kind,
                        mikomai_app::api::TaskEventKind::Stream
                            | mikomai_app::api::TaskEventKind::Debug
                            | mikomai_app::api::TaskEventKind::AgentEvent
                    )
                };
                loop {
                    while let Ok(event) = rx.try_recv() {
                        if event.task_id == id && event.seq > seq {
                            if !is_transient_kind(event.kind) {
                                check_snapshot = true;
                            }
                            emit_event(&mut trace, &event);
                            seq = event.seq;
                        }
                    }
                    if check_snapshot {
                        check_snapshot = false;
                        let snapshot = engine.query(&id)?;
                        for event in snapshot.events.iter() {
                            if event.seq > seq {
                                emit_event(&mut trace, event);
                                seq = event.seq;
                            }
                        }
                        if snapshot.state.is_terminal()
                            || matches!(
                                snapshot.state,
                                TaskState::AwaitingUser | TaskState::AwaitingApproval
                            )
                        {
                            if matches!(
                                snapshot.state,
                                TaskState::Failed | TaskState::Cancelled | TaskState::Unknown
                            ) {
                                return Err(AppError::internal(snapshot.result));
                            }
                            break snapshot.result;
                        }
                    }
                    match rx.recv_timeout(std::time::Duration::from_millis(250)) {
                        Ok(event) => {
                            if event.task_id == id && event.seq > seq {
                                if !is_transient_kind(event.kind) {
                                    check_snapshot = true;
                                }
                                emit_event(&mut trace, &event);
                                seq = event.seq;
                            }
                        }
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                            check_snapshot = true;
                        }
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                            check_snapshot = true;
                        }
                    }
                }
            }
        } else if !mikomai_core::reference_context::needs_selected_references(&goal) {
            trace.emit(
                "reference_context",
                serde_json::json!({"prefetch":false,"characters":0,"policy":"without_references"}),
            );
            let answer = "会話を続けるには、設定画面で言語モデルを選択してください。".to_string();
            trace.stream(&answer, true);
            answer
        } else {
            // Keep a deterministic, explicitly non-generative fallback for headless
            // installations without a local model configured.
            let manager = TaskManager::new(JsonTaskRepository::default());
            let task = manager
                .start(goal.clone())
                .map_err(|e| AppError::internal(e.to_string()))?;
            let store = knowledge_store();
            if docs.exists() {
                store
                    .ingest(&docs)
                    .map_err(|e| AppError::internal(e.to_string()))?;
            }
            let planner = KnowledgePlanner::new(&store);
            let executor = EchoToolExecutor;
            let reporter = StdoutReporter::default();
            let service = ChatService::new(&planner, &executor, &reporter);
            let answer = mikomai_core::block_on(manager.run_chat(&service, task));
            if debug_jsonl {
                if let Ok(events) = reporter.events.lock() {
                    for event in events.iter() {
                        trace.report(event);
                    }
                }
            }
            let answer = answer?;
            trace.stream(&answer, true);
            answer
        };
        Ok::<_, AppError>(answer)
    })();
    match &result {
        Ok(answer) => trace.emit(
            "core_response",
            serde_json::json!({"status": 0, "text": answer}),
        ),
        Err(error) => trace.emit(
            "core_response",
            serde_json::json!({"status": 1, "text": error}),
        ),
    }
    let last_task_record = feedback::LastTaskRecord {
        agent_goal: use_agent.then(|| goal.clone()),
        agent_progress: trace.agent_progress(),
        assistant_response: match &result {
            Ok(answer) => answer.clone(),
            Err(error) => error.user_message.clone(),
        },
        message_id: uuid::Uuid::new_v4().to_string().to_uppercase(),
        probe_results: trace.probe_results(),
        task_id: trace.task_id().to_owned(),
        timestamp: feedback::now_iso8601(),
        user_attachments: attachment_names,
        user_prompt: goal,
    };
    if let Ok(path) = feedback::last_task_path() {
        if let Err(err) = feedback::save_last_task(&path, &last_task_record) {
            eprintln!("mikomai-cli: failed to save last task record: {err}");
        }
    }
    trace.finish()?;
    let answer = result?;
    Ok(if debug_jsonl {
        String::new()
    } else if json {
        serde_json::json!({"ok": true, "data": {"response": answer}}).to_string()
    } else {
        answer
    })
}

fn configured_model_path(engine: &mikomai_app::api::Engine) -> AppResult<Option<String>> {
    // Always load settings first so runtime flags (e.g. disableKeyring) are synchronized
    // even when MIKOMAI_MODEL_PATH overrides the configured model path.
    let mikomai_app::queries::QueryResponse::Settings { settings } =
        engine.query_request(mikomai_app::queries::Query::LoadSettings)?
    else {
        return Err(AppError::internal("settings query contract mismatch"));
    };
    let configured = if let Some(path) = std::env::var_os("MIKOMAI_MODEL_PATH") {
        Some(PathBuf::from(path))
    } else {
        settings
            .and_then(|settings| settings.model_path)
            .map(PathBuf::from)
    };
    Ok(configured.and_then(|path| {
        let text = path.to_string_lossy();
        let expanded = if let Some(relative) = text.strip_prefix("~/") {
            let home = if cfg!(target_os = "windows") {
                std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?
            } else {
                std::env::var_os("HOME")?
            };
            PathBuf::from(home).join(relative)
        } else {
            path
        };
        expanded
            .is_file()
            .then(|| expanded.to_string_lossy().into_owned())
    }))
}

fn knowledge_store() -> KnowledgeStore {
    let root = std::env::var_os("MIKOMAI_KNOWLEDGE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("mikomai-knowledge"));
    KnowledgeStore::at(root)
}

#[cfg(test)]
mod event_wait_tests {
    use super::*;

    #[test]
    fn submit_and_wait_returns_contract_result_and_propagates_failure() {
        let root = std::env::temp_dir().join(format!("mikomai-cli-wait-{}", uuid::Uuid::new_v4()));
        let service = std::sync::Arc::new(mikomai_bindings::wire_default_adapters(
            mikomai_app::MikomaiService::at(&root),
        ));
        let engine = std::sync::Arc::new(mikomai_app::api::Engine::new(service));
        let ok = submit_and_wait(
            &engine,
            mikomai_app::api::Command::Contract {
                fixture_json: r#"{"states":["running"],"result":"ok-contract"}"#.into(),
            },
        )
        .unwrap();
        assert_eq!(ok, "ok-contract");

        let err = submit_and_wait(
            &engine,
            mikomai_app::api::Command::Contract {
                fixture_json: r#"{"states":["invalid_state"]}"#.into(),
            },
        )
        .unwrap_err();
        assert!(
            err.user_message.contains("invalid contract transition"),
            "{err}"
        );

        engine.shutdown();
        let _ = std::fs::remove_dir_all(root);
    }
}

fn parse_rag_search_args(args: &[String]) -> AppResult<(usize, String)> {
    let mut limit = 8usize;
    let mut query_parts = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        if arg == "--limit" || arg == "-l" {
            let value = args.get(index + 1).ok_or_else(|| {
                AppError::invalid_input("rag-search --limit requires a positive integer")
            })?;
            limit = parse_rag_limit(value)?;
            index += 2;
            continue;
        }
        if let Some(value) = arg.strip_prefix("--limit=") {
            limit = parse_rag_limit(value)?;
            index += 1;
            continue;
        }
        query_parts.push(arg);
        index += 1;
    }
    let query = query_parts.join(" ");
    if query.trim().is_empty() {
        return Err(AppError::internal("rag-search query is required"));
    }
    Ok((limit, query))
}

fn parse_rag_limit(value: &str) -> AppResult<usize> {
    let parsed = value
        .parse::<usize>()
        .map_err(|_| AppError::internal(format!("invalid rag-search limit: {value}")))?;
    if parsed == 0 {
        return Err(AppError::internal("rag-search --limit must be at least 1"));
    }
    Ok(parsed)
}

#[cfg(test)]
mod rag_search_arg_tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|v| (*v).to_string()).collect()
    }

    #[test]
    fn parses_default_and_explicit_limit_forms() {
        assert_eq!(
            parse_rag_search_args(&s(&["F220", "VLAN"])).unwrap(),
            (8, "F220 VLAN".into())
        );
        assert_eq!(
            parse_rag_search_args(&s(&["--limit", "3", "F220"])).unwrap(),
            (3, "F220".into())
        );
        assert_eq!(
            parse_rag_search_args(&s(&["-l", "5", "VLAN", "trunk"])).unwrap(),
            (5, "VLAN trunk".into())
        );
        assert_eq!(
            parse_rag_search_args(&s(&["VLAN", "--limit=2"])).unwrap(),
            (2, "VLAN".into())
        );
    }

    #[test]
    fn rejects_invalid_limit_or_empty_query() {
        assert!(parse_rag_search_args(&s(&[])).is_err());
        assert!(parse_rag_search_args(&s(&["--limit", "0", "VLAN"])).is_err());
        assert!(parse_rag_search_args(&s(&["--limit", "abc", "VLAN"])).is_err());
        assert!(parse_rag_search_args(&s(&["--limit"])).is_err());
        assert!(parse_rag_search_args(&s(&["--limit", "3"])).is_err());
    }
}
