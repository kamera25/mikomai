use super::{
    TransferDirection, TransferProtocol, TransferRequest, MAX_TIMEOUT, MAX_TRANSFER_BYTES,
};
use crate::error::{AdapterError, AdapterResult};
use std::io::Write;
use std::net::{IpAddr, SocketAddr};
use std::path::{Component, Path};
use std::time::Duration;
use tokio::net::lookup_host;
use zeroize::{Zeroize, Zeroizing};

pub(super) fn validate_transfer_request(req: &TransferRequest) -> AdapterResult<()> {
    validate_host(&req.host)?;
    if req.port == 0 {
        return Err(AdapterError::invalid_input(
            "Transfer port must be between 1 and 65535",
        ));
    }
    if req.timeout_secs == 0 || Duration::from_secs(req.timeout_secs) > MAX_TIMEOUT {
        return Err(AdapterError::invalid_input(
            "Transfer timeout must be between 1 and 120 seconds",
        ));
    }
    validate_remote_path(&req.remote_path)?;
    if req.direction == TransferDirection::Download || req.content.is_none() {
        validate_local_path(&req.local_path, req.direction)?;
    }
    if let Some(content) = &req.content {
        if req.direction != TransferDirection::Upload {
            return Err(AdapterError::invalid_input(
                "Inline content is only valid for uploads",
            ));
        }
        if content.len() > MAX_TRANSFER_BYTES {
            return Err(AdapterError::invalid_input(
                "Transfer content exceeds the 16 MiB limit",
            ));
        }
    }
    if req.protocol == TransferProtocol::Tftp && (req.username.is_some() || req.password.is_some())
    {
        return Err(AdapterError::invalid_input(
            "TFTP does not support username or password credentials",
        ));
    }
    if let Some(mode) = &req.mode {
        if !["octet", "netascii", "mail"]
            .iter()
            .any(|supported| mode.eq_ignore_ascii_case(supported))
        {
            return Err(AdapterError::invalid_input(
                "TFTP mode must be octet, netascii, or mail",
            ));
        }
    }
    if req
        .username
        .as_ref()
        .is_some_and(|v| v.len() > 256 || v.contains('\0'))
        || req
            .password
            .as_ref()
            .is_some_and(|v| v.len() > 1024 || v.contains('\0'))
    {
        return Err(AdapterError::invalid_input("FTP credentials are invalid"));
    }
    Ok(())
}

pub(super) fn validate_host(host: &str) -> AdapterResult<()> {
    if host.is_empty() || host.len() > 253 || host.trim() != host {
        return Err(AdapterError::invalid_input("Transfer host is invalid"));
    }
    if host.parse::<IpAddr>().is_ok() {
        return Ok(());
    }
    if !host
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'-')
        || host.starts_with('.')
        || host.ends_with('.')
        || host.split('.').any(|label| {
            label.is_empty() || label.len() > 63 || label.starts_with('-') || label.ends_with('-')
        })
    {
        return Err(AdapterError::invalid_input(
            "Transfer host must be an IP address or DNS name",
        ));
    }
    Ok(())
}

pub(super) fn validate_remote_path(path: &str) -> AdapterResult<()> {
    if path.is_empty()
        || path.len() > 1024
        || path.contains('\0')
        || path.chars().any(char::is_control)
    {
        return Err(AdapterError::invalid_input("Remote path is invalid"));
    }
    if Path::new(path)
        .components()
        .any(|part| matches!(part, Component::ParentDir))
        || path.split(['/', '\\']).any(|part| part == "..")
    {
        return Err(AdapterError::invalid_input(
            "Remote path cannot contain parent-directory traversal",
        ));
    }
    Ok(())
}

pub(super) fn validate_local_path(path: &str, direction: TransferDirection) -> AdapterResult<()> {
    let path = Path::new(path);
    if !path.is_absolute() || path.as_os_str().len() > 4096 {
        return Err(AdapterError::invalid_input(
            "Local transfer path must be an absolute path of at most 4096 bytes",
        ));
    }
    if path
        .components()
        .any(|part| matches!(part, Component::ParentDir))
    {
        return Err(AdapterError::invalid_input(
            "Local path cannot contain parent-directory traversal",
        ));
    }
    match direction {
        TransferDirection::Upload => {
            let meta = std::fs::symlink_metadata(path)
                .map_err(|_| AdapterError::not_found("Upload source file is unavailable"))?;
            if !meta.file_type().is_file()
                || meta.file_type().is_symlink()
                || meta.len() > MAX_TRANSFER_BYTES as u64
            {
                return Err(AdapterError::invalid_input(
                    "Upload source must be a regular file no larger than 16 MiB",
                ));
            }
        }
        TransferDirection::Download => {
            let parent = path.parent().ok_or_else(|| {
                AdapterError::invalid_input("Download path has no parent directory")
            })?;
            if parent.exists() {
                let canonical_parent = parent.canonicalize().map_err(|_| {
                    AdapterError::storage("Download parent directory is unavailable")
                })?;
                let name = path
                    .file_name()
                    .ok_or_else(|| AdapterError::invalid_input("Download path must name a file"))?;
                let candidate = canonical_parent.join(name);
                if let Ok(meta) = std::fs::symlink_metadata(&candidate) {
                    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
                        return Err(AdapterError::invalid_input(
                            "Download destination must be a regular file",
                        ));
                    }
                }
            } else {
                let mut existing_parent = parent;
                while !existing_parent.exists() {
                    existing_parent = existing_parent.parent().ok_or_else(|| {
                        AdapterError::invalid_input("Download path has no existing parent")
                    })?;
                }
                if !existing_parent
                    .canonicalize()
                    .map_err(|_| AdapterError::storage("Download parent directory is unavailable"))?
                    .is_dir()
                {
                    return Err(AdapterError::invalid_input(
                        "Download parent is not a directory",
                    ));
                }
            }
        }
    }
    Ok(())
}

pub(super) async fn resolve_target(host: &str, port: u16) -> AdapterResult<SocketAddr> {
    lookup_host((host, port))
        .await
        .map_err(|_| AdapterError::network("Could not resolve transfer host"))?
        .next()
        .ok_or_else(|| AdapterError::network("Could not resolve transfer host"))
}

pub(super) async fn read_upload(req: &TransferRequest) -> AdapterResult<Vec<u8>> {
    if let Some(content) = &req.content {
        return Ok(content.clone());
    }
    let mut data = Zeroizing::new(
        tokio::fs::read(&req.local_path)
            .await
            .map_err(|_| AdapterError::storage("Could not read upload source file"))?,
    );
    if data.len() > MAX_TRANSFER_BYTES {
        data.zeroize();
        return Err(AdapterError::invalid_input(
            "Upload source exceeds the 16 MiB limit",
        ));
    }
    Ok(std::mem::take(&mut *data))
}

pub(super) fn save_download(path: &str, data: &[u8]) -> AdapterResult<()> {
    if data.len() > MAX_TRANSFER_BYTES {
        return Err(AdapterError::invalid_input(
            "Download exceeds the 16 MiB limit",
        ));
    }
    // Revalidate immediately before writing, and replace the directory entry
    // atomically so an existing hard link cannot redirect the write elsewhere.
    validate_local_path(path, TransferDirection::Download)?;
    let destination = Path::new(path);
    let original_parent = destination
        .parent()
        .ok_or_else(|| AdapterError::invalid_input("Download path has no parent directory"))?;
    std::fs::create_dir_all(original_parent)
        .map_err(|_| AdapterError::storage("Could not create download parent directory"))?;
    let parent = original_parent
        .canonicalize()
        .map_err(|_| AdapterError::storage("Download parent directory is unavailable"))?;
    let name = destination
        .file_name()
        .ok_or_else(|| AdapterError::invalid_input("Download path must name a file"))?;
    let resolved_destination = parent.join(name);
    if std::fs::symlink_metadata(&resolved_destination)
        .is_ok_and(|meta| meta.file_type().is_symlink() || !meta.file_type().is_file())
    {
        return Err(AdapterError::invalid_input(
            "Download destination must be a regular file",
        ));
    }
    let temporary = parent.join(format!(".mikomai-transfer-{}.tmp", uuid::Uuid::new_v4()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|_| AdapterError::storage("Could not create temporary download file"))?;
    if file.write_all(data).is_err() {
        let _ = std::fs::remove_file(&temporary);
        return Err(AdapterError::storage("Could not write downloaded file"));
    }
    drop(file);
    if std::fs::rename(&temporary, &resolved_destination).is_err() {
        let _ = std::fs::remove_file(&temporary);
        return Err(AdapterError::storage(
            "Could not replace download destination",
        ));
    }
    Ok(())
}
