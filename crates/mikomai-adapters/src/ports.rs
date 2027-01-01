//! Concrete adapter implementations of `mikomai_core::port` infrastructure traits.
use crate::error::{AdapterError, AdapterErrorKind};
use mikomai_core::error::{CoreError, CoreResult};
use mikomai_core::port::{SecretPort, SnmpTransportPort, StorePort};
use mikomai_store::SqliteStore;
use std::net::{SocketAddr, UdpSocket};
use std::time::Duration;

fn adapter_to_core(error: AdapterError) -> CoreError {
    match error.kind {
        AdapterErrorKind::InvalidInput => CoreError::invalid_input(error.message),
        AdapterErrorKind::NotFound => CoreError::not_found(error.message),
        AdapterErrorKind::Unavailable => CoreError::unsupported(error.message),
        AdapterErrorKind::Device => CoreError::protocol(error.message),
        _ => CoreError::internal(error.message),
    }
}

/// OS Keychain / Credential Manager implementation of `SecretPort`.
#[derive(Debug, Default, Clone, Copy)]
pub struct OsSecretPort;

impl SecretPort for OsSecretPort {
    fn load_device(&self, id: &str) -> CoreResult<mikomai_core::port::DeviceSecretValues> {
        let loaded = crate::secrets::load(id).map_err(adapter_to_core)?;
        Ok(mikomai_core::port::DeviceSecretValues {
            password: loaded.password.clone(),
            enable_password: loaded.enable_password.clone(),
            private_key: String::new(),
            passphrase: String::new(),
        })
    }

    fn load_snmp(&self, id: &str) -> CoreResult<mikomai_core::port::SnmpSecretValues> {
        let loaded = crate::secrets::load_snmp(id).map_err(adapter_to_core)?;
        Ok(mikomai_core::port::SnmpSecretValues {
            community: loaded.community.clone(),
            auth_passphrase: loaded.auth_passphrase.clone(),
            priv_passphrase: loaded.priv_passphrase.clone(),
        })
    }

    fn update_device(
        &self,
        id: &str,
        password: Option<&str>,
        enable_password: Option<&str>,
    ) -> CoreResult<()> {
        crate::secrets::update(id, password, enable_password).map_err(adapter_to_core)
    }

    fn update_snmp(
        &self,
        id: &str,
        community: Option<&str>,
        auth_passphrase: Option<&str>,
        priv_passphrase: Option<&str>,
    ) -> CoreResult<()> {
        crate::secrets::update_snmp(id, community, auth_passphrase, priv_passphrase)
            .map_err(adapter_to_core)
    }

    fn fingerprint(&self, id: &str) -> CoreResult<String> {
        crate::secrets::fingerprint(id).map_err(adapter_to_core)
    }

    fn is_keyring_disabled(&self) -> bool {
        crate::secrets::is_keyring_disabled()
    }

    fn set_keyring_disabled(&self, disabled: bool) {
        crate::secrets::set_keyring_disabled(disabled);
    }
}

/// SQLite WAL-backed implementation of `StorePort`.
#[derive(Clone)]
pub struct SqliteStorePort {
    store: SqliteStore,
}

impl SqliteStorePort {
    pub fn new(store: SqliteStore) -> Self {
        Self { store }
    }
}

impl StorePort for SqliteStorePort {
    fn load_document_json(&self, collection: &str) -> CoreResult<Option<String>> {
        self.store
            .load_document(collection)
            .map(|opt| opt.map(|v| v.to_string()))
            .map_err(CoreError::internal)
    }

    fn save_document_json(&self, collection: &str, json: &str) -> CoreResult<()> {
        let value = serde_json::from_str(json)
            .map_err(|e| CoreError::invalid_input(format!("invalid JSON document: {e}")))?;
        self.store
            .save_document(collection, &value)
            .map_err(CoreError::internal)
    }
}

/// Blocking UDP socket implementation of `SnmpTransportPort`.
#[derive(Debug, Default, Clone, Copy)]
pub struct UdpSnmpTransport;

/// Default `DocIngestPort` implementation backed by `mikomai-rag-ingest`.
#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultDocIngestPort;

impl mikomai_core::port::DocIngestPort for DefaultDocIngestPort {
    fn ingest_local_document(
        &self,
        name: &str,
        mime: &str,
        bytes: &[u8],
        target_dir: &std::path::Path,
    ) -> CoreResult<mikomai_core::port::LocalIngestSummary> {
        let s = crate::doc_ingest::ingest_local_document(name, mime, bytes, target_dir)
            .map_err(adapter_to_core)?;
        Ok(mikomai_core::port::LocalIngestSummary {
            source_name: s.source_name,
            format: s.format,
            vendor: s.vendor,
            domain: s.domain,
            command_count: s.command_count,
            constraint_count: s.constraint_count,
            openconfig_paths: s.openconfig_paths,
            written_files: s.written_files,
        })
    }

    fn inspect_openconfig_tree_json(
        &self,
        root: Option<&std::path::Path>,
        domain: Option<&str>,
        vendor_hint: Option<&str>,
        query: Option<&str>,
    ) -> CoreResult<String> {
        crate::doc_ingest::inspect_openconfig_tree_json(root, domain, vendor_hint, query)
            .map_err(adapter_to_core)
    }

    fn validate_commands_against_openconfig_dirs(
        &self,
        config_text: &str,
        device_type: &str,
        model: Option<&str>,
        dirs: &[&std::path::Path],
    ) -> Option<mikomai_core::port::IrValidationOutcome> {
        crate::doc_ingest::validate_commands_against_openconfig_dirs(
            config_text,
            device_type,
            model,
            dirs,
        )
        .map(|o| mikomai_core::port::IrValidationOutcome {
            valid: o.valid,
            warnings: o.warnings,
            markdown: o.markdown,
        })
    }
}

/// Default `TransferPort` implementation backed by serial/FTP/TFTP adapters.
#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultTransferPort;

impl mikomai_core::port::TransferPort for DefaultTransferPort {
    fn send_serial_console(
        &self,
        request: mikomai_core::port::SerialConsoleRequest,
    ) -> CoreResult<String> {
        let result = crate::transfer::send_serial_console(crate::transfer::SerialConsoleRequest {
            port_path: request.port_path,
            message: request.message,
            baud_rate: request.baud_rate,
            timeout_ms: request.timeout_ms,
        })
        .map_err(adapter_to_core)?;
        serde_json::to_string(&result).map_err(|e| CoreError::internal(e.to_string()))
    }

    fn execute_file_transfer<'a>(
        &'a self,
        mut request: mikomai_core::port::TransferRequest,
    ) -> mikomai_core::port::PortFuture<'a, String> {
        let protocol = match request.protocol {
            mikomai_core::port::TransferProtocol::Ftp => crate::transfer::TransferProtocol::Ftp,
            mikomai_core::port::TransferProtocol::Tftp => crate::transfer::TransferProtocol::Tftp,
        };
        let direction = match request.direction {
            mikomai_core::port::TransferDirection::Upload => {
                crate::transfer::TransferDirection::Upload
            }
            mikomai_core::port::TransferDirection::Download => {
                crate::transfer::TransferDirection::Download
            }
        };
        let mapped = crate::transfer::TransferRequest {
            host: std::mem::take(&mut request.host),
            port: request.port,
            protocol,
            direction,
            username: request.username.take(),
            password: request.password.take(),
            remote_path: std::mem::take(&mut request.remote_path),
            local_path: std::mem::take(&mut request.local_path),
            content: request.content.take(),
            mode: request.mode.take(),
            timeout_secs: request.timeout_secs,
        };
        Box::pin(async move {
            let result = crate::transfer::execute_file_transfer(mapped)
                .await
                .map_err(adapter_to_core)?;
            serde_json::to_string(&result).map_err(|e| CoreError::internal(e.to_string()))
        })
    }
}

/// Default `CanonicalizerPort` implementation backed by `router_schema` and `router_canonicalization`.
#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultCanonicalizerPort;

impl mikomai_core::port::CanonicalizerPort for DefaultCanonicalizerPort {
    fn supports_resource(&self, resource: &str) -> bool {
        crate::router_schema::resource_schema(resource).is_ok()
    }

    fn is_cli_error(&self, output: &str) -> bool {
        crate::router_canonicalization::is_cli_error(output)
    }

    fn canonicalize_deterministic(
        &self,
        raw: &str,
        table: &str,
        device_name: &str,
        os_type: &str,
        observed_at: chrono::DateTime<chrono::Utc>,
    ) -> CoreResult<Option<mikomai_core::port::CanonicalRouterOutput>> {
        let Some(result) = crate::router_canonicalization::canonicalize_deterministic(
            raw,
            table,
            device_name,
            os_type,
            observed_at,
        )
        .map_err(adapter_to_core)?
        else {
            return Ok(None);
        };
        Ok(Some(mikomai_core::port::CanonicalRouterOutput {
            version: crate::router_canonicalization::VERSION.into(),
            normalized_json: result.normalized.to_string(),
            canonical_json: result.canonical.to_string(),
        }))
    }

    fn canonicalize(
        &self,
        raw: &str,
        table: &str,
        device_name: &str,
        os_type: &str,
        observed_at: chrono::DateTime<chrono::Utc>,
        infer: &dyn Fn(&str, &str) -> CoreResult<String>,
    ) -> CoreResult<mikomai_core::port::CanonicalRouterOutput> {
        let adapter_infer = |prompt: &str, grammar: &str| {
            infer(prompt, grammar).map_err(|e| AdapterError::internal(e.to_string()))
        };
        let result = crate::router_canonicalization::canonicalize(
            raw,
            table,
            device_name,
            os_type,
            observed_at,
            adapter_infer,
        )
        .map_err(adapter_to_core)?;
        Ok(mikomai_core::port::CanonicalRouterOutput {
            version: crate::router_canonicalization::VERSION.into(),
            normalized_json: result.normalized.to_string(),
            canonical_json: result.canonical.to_string(),
        })
    }
}

#[cfg(target_os = "macos")]
struct AppleSessionAdapter(crate::apple::AppleInference);

#[cfg(target_os = "macos")]
impl mikomai_core::port::AppleSessionPort for AppleSessionAdapter {
    fn availability(&self) -> mikomai_core::port::ModelAvailability {
        use mikomai_core::port::InferencePort;
        self.0.availability()
    }

    fn respond(&self, prompt: &str) -> CoreResult<String> {
        self.0.respond(prompt)
    }

    fn respond_structured(&self, prompt: &str, schema_json: &str) -> CoreResult<String> {
        self.0.respond_structured(prompt, schema_json)
    }
}

/// Default `AppleModelFactory` backed by `mikomai-llm-apple` on macOS.
#[cfg(target_os = "macos")]
#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultAppleModelFactory;

#[cfg(target_os = "macos")]
impl mikomai_core::port::AppleModelFactory for DefaultAppleModelFactory {
    fn open(
        &self,
        instructions: &str,
        cancellation: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> CoreResult<Box<dyn mikomai_core::port::AppleSessionPort>> {
        let session = crate::apple::AppleInference::with_cancellation(instructions, cancellation)?;
        Ok(Box::new(AppleSessionAdapter(session)))
    }
}

impl mikomai_core::port::RagPort for crate::rag::PortableRag {
    fn ingest_path<'a>(
        &'a self,
        path: &'a std::path::Path,
    ) -> mikomai_core::port::PortFuture<'a, usize> {
        Box::pin(async move { self.ingest_path(path).await.map_err(adapter_to_core) })
    }

    fn search<'a>(
        &'a self,
        query: &'a str,
        brand: Option<&'a str>,
    ) -> mikomai_core::port::PortFuture<'a, mikomai_core::port::RagSearchResult> {
        Box::pin(async move {
            let result = self.search(query, brand).await.map_err(adapter_to_core)?;
            Ok(mikomai_core::port::RagSearchResult {
                success: result.success,
                output: result.output,
                citations: result
                    .citations
                    .into_iter()
                    .map(|c| mikomai_core::port::RagCitation {
                        source_path: c.source_path,
                        similarity_score: c.similarity_score,
                        rank: c.rank,
                    })
                    .collect(),
            })
        })
    }

    fn search_hybrid_lexical<'a>(
        &'a self,
        query: &'a str,
        brand: Option<&'a str>,
    ) -> mikomai_core::port::PortFuture<'a, mikomai_core::port::RagSearchResult> {
        Box::pin(async move {
            let result = self
                .search_hybrid_lexical(query, brand)
                .await
                .map_err(adapter_to_core)?;
            Ok(mikomai_core::port::RagSearchResult {
                success: result.success,
                output: result.output,
                citations: result
                    .citations
                    .into_iter()
                    .map(|c| mikomai_core::port::RagCitation {
                        source_path: c.source_path,
                        similarity_score: c.similarity_score,
                        rank: c.rank,
                    })
                    .collect(),
            })
        })
    }

    fn expand_selected_documents_for_brand<'a>(
        &'a self,
        paths: &'a [String],
        brand: Option<&'a str>,
    ) -> mikomai_core::port::PortFuture<'a, String> {
        Box::pin(async move {
            self.expand_selected_documents_for_brand(paths, brand)
                .await
                .map_err(adapter_to_core)
        })
    }
}

impl SnmpTransportPort for UdpSnmpTransport {
    fn exchange(
        &self,
        remote: SocketAddr,
        payload: &[u8],
        timeout: Duration,
        retries: u8,
    ) -> CoreResult<Vec<u8>> {
        let local = if remote.is_ipv6() {
            "[::]:0"
        } else {
            "0.0.0.0:0"
        };
        let sock = UdpSocket::bind(local).map_err(|e| {
            CoreError::protocol(format!("SNMP UDP ソケット作成に失敗しました: {e}"))
        })?;
        sock.set_read_timeout(Some(timeout))
            .map_err(|e| CoreError::protocol(e.to_string()))?;
        let mut buf = vec![0u8; 65_535];
        let mut last_err = String::new();
        for _ in 0..=retries {
            if let Err(e) = sock.send_to(payload, remote) {
                last_err = format!("SNMP 送信エラー: {e}");
                continue;
            }
            match sock.recv_from(&mut buf) {
                Ok((n, _)) => {
                    buf.truncate(n);
                    return Ok(buf);
                }
                Err(e) => {
                    last_err = format!("SNMP 応答タイムアウトまたは受信エラー: {e}");
                }
            }
        }
        Err(CoreError::protocol(last_err))
    }
}
