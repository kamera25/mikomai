//! Concrete serial-console and FTP/TFTP transfer adapters.
//!
//! Callers must invoke these functions only after the approved operation plan
//! has been claimed. Credentials are deliberately kept out of serialized
//! request types and all returned messages.

use crate::error::{AdapterError, AdapterResult};
mod ftp;
mod serial;
#[cfg(test)]
mod tests;
mod tftp;
mod validation;

pub use serial::{send_serial_console, SerialConsoleRequest, SerialConsoleResult};

use ftp::{ftp_download, ftp_upload};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tftp::{tftp_download, tftp_upload};
use validation::{resolve_target, save_download, validate_transfer_request};
use zeroize::{Zeroize, Zeroizing};

pub(super) const MAX_TRANSFER_BYTES: usize = 16 * 1024 * 1024;
pub(super) const MAX_TIMEOUT: Duration = Duration::from_secs(120);
pub(super) const TFTP_BLOCK_SIZE: usize = 512;
pub(super) const TFTP_RETRIES: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferProtocol {
    Ftp,
    Tftp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferDirection {
    Upload,
    Download,
}

/// The host and paths are expected to have been bound to the approved plan.
/// `content` is accepted only for uploads and is capped at 16 MiB.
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
            username.zeroize();
        }
        if let Some(password) = &mut self.password {
            password.zeroize();
        }
        if let Some(content) = &mut self.content {
            content.zeroize();
        }
    }
}

impl std::fmt::Debug for TransferRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TransferRequest")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("protocol", &self.protocol)
            .field("direction", &self.direction)
            .field("username", &self.username.as_ref().map(|_| "[REDACTED]"))
            .field("password", &self.password.as_ref().map(|_| "[REDACTED]"))
            .field("remote_path", &self.remote_path)
            .field("local_path", &self.local_path)
            .field(
                "content",
                &self.content.as_ref().map(|content| content.len()),
            )
            .field("mode", &self.mode)
            .field("timeout_secs", &self.timeout_secs)
            .finish()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferResult {
    pub output: String,
    pub file_path: Option<PathBuf>,
    pub bytes_transferred: usize,
    pub duration_ms: u64,
}

/// Execute one approved FTP or TFTP upload/download.
pub async fn execute_file_transfer(req: TransferRequest) -> AdapterResult<TransferResult> {
    validate_transfer_request(&req)?;
    let target = resolve_target(&req.host, req.port).await?;
    let started = Instant::now();
    let transfer = async {
        match (req.protocol, req.direction) {
            (TransferProtocol::Ftp, TransferDirection::Upload) => ftp_upload(&req, target).await,
            (TransferProtocol::Ftp, TransferDirection::Download) => {
                ftp_download(&req, target).await
            }
            (TransferProtocol::Tftp, TransferDirection::Upload) => tftp_upload(&req, target).await,
            (TransferProtocol::Tftp, TransferDirection::Download) => {
                tftp_download(&req, target).await
            }
        }
    };
    let total_timeout = match req.protocol {
        TransferProtocol::Ftp => Duration::from_secs(req.timeout_secs),
        TransferProtocol::Tftp => Duration::from_secs(
            req.timeout_secs
                .saturating_mul(TFTP_RETRIES as u64)
                .min(120),
        ),
    };
    let (bytes, count) = tokio::time::timeout(total_timeout, transfer)
        .await
        .map_err(|_| AdapterError::internal("File transfer timed out"))??;
    let bytes = Zeroizing::new(bytes);
    if req.direction == TransferDirection::Download {
        save_download(&req.local_path, &bytes)?;
    }
    let duration_ms = started.elapsed().as_millis().min(u64::MAX as u128) as u64;
    let action = match req.direction {
        TransferDirection::Upload => "uploaded",
        TransferDirection::Download => "downloaded",
    };
    Ok(TransferResult {
        output: format!(
            "{} {} bytes via {:?} {}:{} to {}",
            action, count, req.protocol, req.host, req.port, req.remote_path
        ),
        file_path: match req.direction {
            TransferDirection::Download => Some(PathBuf::from(&req.local_path)),
            TransferDirection::Upload if req.content.is_none() => {
                Some(PathBuf::from(&req.local_path))
            }
            TransferDirection::Upload => None,
        },
        bytes_transferred: count,
        duration_ms,
    })
}
