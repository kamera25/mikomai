//! Outbound ports. Implementations belong to adapters and application entry points.
use crate::error::CoreResult;
use crate::{Evidence, OperationPlan, TaskSnapshot};
use serde::{Deserialize, Serialize};
use std::future::Future;
use std::pin::Pin;
use uuid::Uuid;
pub type PortFuture<'a, T> = Pin<Box<dyn Future<Output = CoreResult<T>> + Send + 'a>>;
pub trait PlannerPort: Send + Sync {
    fn plan<'a>(&'a self, task: &'a TaskSnapshot) -> PortFuture<'a, PlanDecision>;
}
pub trait ToolExecutorPort: Send + Sync {
    fn execute<'a>(
        &'a self,
        task_id: Uuid,
        tool: &'a str,
        target: Option<&'a str>,
        args: &'a serde_json::Value,
    ) -> PortFuture<'a, ToolResult>;
}
pub trait ReporterPort: Send + Sync {
    fn report(&self, event: ReportEvent);
}
/// Capabilities exposed by the integration, not everything the model might do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InferenceCapabilities {
    pub text_generation: bool,
    pub structured_output: bool,
    pub tool_calling: bool,
    pub token_limits: TokenLimits,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TokenLimits {
    /// Total prompt and generated response budget. None means unknown.
    pub context_window: Option<u32>,
    /// Configured generation cap, if the transport enforces one.
    pub max_output_tokens: Option<u32>,
}

impl Default for InferenceCapabilities {
    fn default() -> Self {
        Self {
            text_generation: true,
            structured_output: false,
            tool_calling: false,
            token_limits: TokenLimits::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelAvailability {
    Available,
    Unavailable {
        reason: String,
    },
    /// Legacy or callback integrations may not have a preflight check.
    Unknown,
}

pub trait InferencePort: Send + Sync {
    fn complete<'a>(&'a self, prompt: &'a str) -> PortFuture<'a, String>;
    fn capabilities(&self) -> InferenceCapabilities {
        InferenceCapabilities::default()
    }
    /// Runtime status, independent of whether the backend was compiled.
    fn availability(&self) -> ModelAvailability {
        ModelAvailability::Unknown
    }
    fn cancel(&self) {}
}
pub trait SearchPort: Send + Sync {
    fn search<'a>(&'a self, query: &'a str, limit: usize) -> PortFuture<'a, Vec<SearchHit>>;
}
pub trait TaskRepository: Send + Sync {
    fn save(&self, snapshot: &TaskSnapshot) -> Result<(), crate::ApplicationError>;
    fn load(&self, id: Uuid) -> Result<Option<TaskSnapshot>, crate::ApplicationError>;
}
pub trait OperationRepository: Send + Sync {
    fn prepare(&self) -> Result<(), crate::ApplicationError> {
        Ok(())
    }
    fn save(&self, plan: &OperationPlan) -> Result<(), crate::ApplicationError>;
    fn load(&self, id: Uuid) -> Result<Option<OperationPlan>, crate::ApplicationError>;
}
pub trait HistoryRepository: Send + Sync {
    /// Preflight the durable write so a change is not executed when its audit
    /// record cannot be persisted.
    fn prepare(&self, _task_id: Uuid) -> Result<(), crate::ApplicationError> {
        Ok(())
    }
    fn append(&self, task_id: Uuid, evidence: &Evidence) -> Result<(), crate::ApplicationError>;
}
#[derive(Debug, Clone)]
pub enum PlanDecision {
    Complete {
        brief: String,
    },
    Observe {
        tool: String,
        target: Option<String>,
        args: serde_json::Value,
    },
    AskUser {
        message: String,
    },
    AwaitApproval {
        plan: OperationPlan,
        message: String,
    },
    Fail {
        message: String,
    },
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolResult {
    pub success: bool,
    pub output: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    pub title: String,
    pub content: String,
    pub score: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}
#[derive(Debug, Clone)]
pub enum ReportEvent {
    TaskStarted {
        task_id: Uuid,
    },
    Evidence {
        task_id: Uuid,
        evidence: Evidence,
    },
    ApprovalRequired {
        task_id: Uuid,
        plan: OperationPlan,
        message: String,
    },
    Status {
        task_id: Uuid,
        status: String,
    },
    Completed {
        task_id: Uuid,
        answer: String,
    },
}

/// Creates a reviewable operation proposal; this port never authorizes execution.
pub trait OperationProposalPort: Send + Sync {
    fn propose<'a>(
        &'a self,
        target: &'a str,
        tool: &'a str,
        args: &'a serde_json::Value,
        rationale: &'a str,
    ) -> PortFuture<'a, OperationPlan>;
}

pub trait StreamingInferencePort: Send + Sync {
    fn complete_streaming(
        &self,
        prompt: &str,
        on_chunk: &mut dyn FnMut(&str, bool),
    ) -> CoreResult<String>;
}

/// Receives actual image bytes, never a fabricated text substitute for vision.
pub trait VisionPort: Send + Sync {
    fn analyze<'a>(&'a self, request: &'a crate::vision::VisionRequest) -> PortFuture<'a, String>;
}

/// Platform-specific application directory paths.
pub trait PathsPort: Send + Sync {
    fn data_dir(&self) -> crate::error::CoreResult<std::path::PathBuf>;
    fn model_cache_dir(&self) -> crate::error::CoreResult<std::path::PathBuf>;
    fn knowledge_dir(&self) -> crate::error::CoreResult<std::path::PathBuf>;
}

/// Host OS network inspection (ARP/NDP tables, routing table, serial ports).
pub trait HostNetworkPort: Send + Sync {
    fn arp_table(&self) -> crate::error::CoreResult<String>;
    fn route_table(&self) -> crate::error::CoreResult<String>;
    fn serial_ports(&self) -> crate::error::CoreResult<Vec<String>>;
}

/// Raw UDP request/response exchange for SNMP so `mikomai-core` PDU logic can
/// run without owning OS sockets.
pub trait SnmpTransportPort: Send + Sync {
    fn exchange(
        &self,
        remote: std::net::SocketAddr,
        payload: &[u8],
        timeout: std::time::Duration,
        retries: u8,
    ) -> crate::error::CoreResult<Vec<u8>>;
}

/// Device credential payload returned by `SecretPort::load_device`.
/// Zeroes in-memory buffers on drop and must never be serialized or logged.
pub struct DeviceSecretValues {
    pub password: String,
    pub enable_password: String,
    pub private_key: String,
    pub passphrase: String,
}

impl DeviceSecretValues {
    pub fn secret_values(&self) -> Vec<String> {
        let mut out = Vec::new();
        for value in [
            &self.password,
            &self.enable_password,
            &self.private_key,
            &self.passphrase,
        ] {
            if !value.is_empty() {
                out.push(value.clone());
            }
        }
        out
    }

    pub fn to_worker_json(&self) -> serde_json::Value {
        serde_json::json!({
            "password": self.password,
            "enable_password": self.enable_password,
            "private_key": self.private_key,
            "passphrase": self.passphrase,
        })
    }

    pub fn to_zeroized_json_string(&self) -> String {
        self.to_worker_json().to_string()
    }
}

/// Recursively wipe secret string fields inside a JSON value.
pub fn wipe_secret_json(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            for entry in map.values_mut() {
                wipe_secret_json(entry);
            }
        }
        serde_json::Value::Array(items) => {
            for item in items.iter_mut() {
                wipe_secret_json(item);
            }
        }
        serde_json::Value::String(text) => {
            unsafe { text.as_bytes_mut().fill(0) };
            std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
            text.clear();
        }
        _ => {}
    }
}

impl Drop for DeviceSecretValues {
    fn drop(&mut self) {
        for field in [
            &mut self.password,
            &mut self.enable_password,
            &mut self.private_key,
            &mut self.passphrase,
        ] {
            // SAFETY: replacing UTF-8 bytes with ASCII 0x00 preserves valid UTF-8.
            unsafe { field.as_bytes_mut().fill(0) };
            std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
            field.clear();
        }
    }
}

/// SNMP credential payload returned by `SecretPort::load_snmp`.
/// Zeroes in-memory buffers on drop and must never be serialized or logged.
pub struct SnmpSecretValues {
    pub community: String,
    pub auth_passphrase: String,
    pub priv_passphrase: String,
}

impl Drop for SnmpSecretValues {
    fn drop(&mut self) {
        for field in [
            &mut self.community,
            &mut self.auth_passphrase,
            &mut self.priv_passphrase,
        ] {
            unsafe { field.as_bytes_mut().fill(0) };
            std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
            field.clear();
        }
    }
}

/// Credential reference operations backed by the OS keychain / credential manager.
/// Implementations must never write secret values to logs or error messages.
pub trait SecretPort: Send + Sync {
    fn load_device(&self, id: &str) -> crate::error::CoreResult<DeviceSecretValues>;
    fn load_snmp(&self, id: &str) -> crate::error::CoreResult<SnmpSecretValues>;
    fn update_device(
        &self,
        id: &str,
        password: Option<&str>,
        enable_password: Option<&str>,
    ) -> crate::error::CoreResult<()>;
    fn update_snmp(
        &self,
        id: &str,
        community: Option<&str>,
        auth_passphrase: Option<&str>,
        priv_passphrase: Option<&str>,
    ) -> crate::error::CoreResult<()>;
    fn fingerprint(&self, id: &str) -> crate::error::CoreResult<String>;
    fn is_keyring_disabled(&self) -> bool {
        false
    }
    fn set_keyring_disabled(&self, _disabled: bool) {}
}

/// Canonical document persistence port backed by SQLite WAL.
/// Payloads are JSON-encoded strings to avoid leaking untyped JSON ASTs across port boundaries.
pub trait StorePort: Send + Sync {
    fn load_document_json(&self, collection: &str) -> crate::error::CoreResult<Option<String>>;
    fn save_document_json(&self, collection: &str, json: &str) -> crate::error::CoreResult<()>;
}

/// Summary of a locally ingested document produced by `DocIngestPort`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalIngestSummary {
    pub source_name: String,
    pub format: String,
    pub vendor: String,
    pub domain: String,
    pub command_count: usize,
    pub constraint_count: usize,
    pub openconfig_paths: Vec<String>,
    pub written_files: Vec<String>,
}

/// Result of validating candidate CLI commands against OpenConfig IR constraints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrValidationOutcome {
    pub valid: bool,
    pub warnings: usize,
    pub markdown: String,
}

/// Document ingestion and OpenConfig IR validation port.
pub trait DocIngestPort: Send + Sync {
    fn ingest_local_document(
        &self,
        name: &str,
        mime: &str,
        bytes: &[u8],
        target_dir: &std::path::Path,
    ) -> crate::error::CoreResult<LocalIngestSummary>;
    fn inspect_openconfig_tree_json(
        &self,
        root: Option<&std::path::Path>,
        domain: Option<&str>,
        vendor_hint: Option<&str>,
        query: Option<&str>,
    ) -> crate::error::CoreResult<String>;
    fn validate_commands_against_openconfig_dirs(
        &self,
        config_text: &str,
        device_type: &str,
        model: Option<&str>,
        dirs: &[&std::path::Path],
    ) -> Option<IrValidationOutcome>;
}

/// Supported file transfer protocols for approved operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferProtocol {
    Ftp,
    Tftp,
}

/// Direction of an approved file transfer operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferDirection {
    Upload,
    Download,
}

/// Serial console transmission request for approved operations.
#[derive(Debug, Clone)]
pub struct SerialConsoleRequest {
    pub port_path: String,
    pub message: String,
    pub baud_rate: Option<u32>,
    pub timeout_ms: Option<u64>,
}

/// Approved file transfer request. Zeroes credential and payload buffers on drop.
pub struct TransferRequest {
    pub host: String,
    pub port: u16,
    pub protocol: TransferProtocol,
    pub direction: TransferDirection,
    pub username: Option<String>,
    pub password: Option<String>,
    pub remote_path: String,
    pub local_path: String,
    pub content: Option<Vec<u8>>,
    pub mode: Option<String>,
    pub timeout_secs: u64,
}

impl Drop for TransferRequest {
    fn drop(&mut self) {
        if let Some(username) = &mut self.username {
            unsafe { username.as_bytes_mut().fill(0) };
            std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
            username.clear();
        }
        if let Some(password) = &mut self.password {
            unsafe { password.as_bytes_mut().fill(0) };
            std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
            password.clear();
        }
        if let Some(content) = &mut self.content {
            content.fill(0);
            std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
            content.clear();
        }
    }
}

/// Serial-console and FTP/TFTP file transfer port returning JSON-encoded results.
pub trait TransferPort: Send + Sync {
    fn send_serial_console(
        &self,
        request: SerialConsoleRequest,
    ) -> crate::error::CoreResult<String>;
    fn execute_file_transfer<'a>(&'a self, request: TransferRequest) -> PortFuture<'a, String>;
}

/// Output of constrained router observation canonicalization.
#[derive(Debug, Clone)]
pub struct CanonicalRouterOutput {
    pub version: String,
    pub normalized: serde_json::Value,
    pub canonical: serde_json::Value,
}

/// Router resource schema and constrained canonicalization port.
pub trait CanonicalizerPort: Send + Sync {
    fn supports_resource(&self, resource: &str) -> bool;
    fn is_cli_error(&self, output: &str) -> bool;
    fn canonicalize(
        &self,
        raw: &str,
        table: &str,
        device_name: &str,
        os_type: &str,
        observed_at: chrono::DateTime<chrono::Utc>,
        infer: &dyn Fn(&str, &str) -> crate::error::CoreResult<String>,
    ) -> crate::error::CoreResult<CanonicalRouterOutput>;
}

/// Platform-native inference session (e.g. Apple Foundation Models on macOS).
pub trait AppleSessionPort: Send + Sync {
    fn availability(&self) -> ModelAvailability;
    fn respond(&self, prompt: &str) -> crate::error::CoreResult<String>;
    fn respond_structured(
        &self,
        prompt: &str,
        schema_json: &str,
    ) -> crate::error::CoreResult<String>;
}

/// Factory creating platform-native inference sessions with shared cancellation.
pub trait AppleModelFactory: Send + Sync {
    fn open(
        &self,
        instructions: &str,
        cancellation: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> crate::error::CoreResult<Box<dyn AppleSessionPort>>;
}

/// Citation entry returned by `RagPort`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RagCitation {
    pub source_path: String,
    pub similarity_score: f32,
    pub rank: usize,
}

/// Search output returned by `RagPort`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RagSearchResult {
    pub success: bool,
    pub output: String,
    pub citations: Vec<RagCitation>,
}

/// Knowledge retrieval and ingestion port backed by SQLite FTS5 / hybrid RAG.
pub trait RagPort: Send + Sync {
    fn ingest_path<'a>(&'a self, path: &'a std::path::Path) -> PortFuture<'a, usize>;
    fn search<'a>(
        &'a self,
        query: &'a str,
        brand: Option<&'a str>,
    ) -> PortFuture<'a, RagSearchResult>;
    fn search_hybrid_lexical<'a>(
        &'a self,
        query: &'a str,
        brand: Option<&'a str>,
    ) -> PortFuture<'a, RagSearchResult>;
    fn expand_selected_documents_for_brand<'a>(
        &'a self,
        paths: &'a [String],
        brand: Option<&'a str>,
    ) -> PortFuture<'a, String>;
}
