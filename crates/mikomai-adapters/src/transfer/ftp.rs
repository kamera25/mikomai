use super::validation::read_upload;
use super::{TransferRequest, MAX_TRANSFER_BYTES};
use crate::error::{AdapterError, AdapterResult};
use std::net::SocketAddr;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use zeroize::Zeroizing;

pub(super) async fn ftp_connect(
    target: SocketAddr,
    req: &TransferRequest,
) -> AdapterResult<(BufReader<TcpStream>, SocketAddr)> {
    let stream = TcpStream::connect(target)
        .await
        .map_err(|_| AdapterError::internal("Could not connect to FTP server"))?;
    let peer = stream
        .peer_addr()
        .map_err(|_| AdapterError::internal("Could not inspect FTP peer"))?;
    let mut control = BufReader::new(stream);
    let (code, _) = ftp_reply(&mut control).await?;
    if code != 220 {
        return Err(AdapterError::internal("FTP server rejected the connection"));
    }
    ftp_command(
        &mut control,
        "USER",
        req.username.as_deref().unwrap_or("anonymous"),
    )
    .await?;
    let (code, _) = ftp_reply(&mut control).await?;
    if code == 331 {
        ftp_command(
            &mut control,
            "PASS",
            req.password.as_deref().unwrap_or("anonymous@"),
        )
        .await?;
        let (code, _) = ftp_reply(&mut control).await?;
        if code != 230 {
            return Err(AdapterError::internal("FTP authentication failed"));
        }
    } else if code != 230 {
        return Err(AdapterError::internal("FTP authentication failed"));
    }
    ftp_command(&mut control, "TYPE", "I").await?;
    let (code, _) = ftp_reply(&mut control).await?;
    if code != 200 {
        return Err(AdapterError::internal(
            "FTP server rejected binary transfer mode",
        ));
    }
    Ok((control, peer))
}

pub(super) async fn ftp_passive(
    control: &mut BufReader<TcpStream>,
    peer: SocketAddr,
) -> AdapterResult<SocketAddr> {
    ftp_command(control, "EPSV", "").await?;
    let (code, response) = ftp_reply(control).await?;
    let port = if code == 229 {
        let start = response
            .find('(')
            .ok_or_else(|| AdapterError::invalid_input("Malformed FTP passive response"))?;
        let end = response[start..]
            .find(')')
            .map(|i| start + i)
            .ok_or_else(|| AdapterError::invalid_input("Malformed FTP passive response"))?;
        let fields: Vec<_> = response[start + 1..end]
            .split('|')
            .filter(|v| !v.is_empty())
            .collect();
        if fields.len() != 1 {
            return Err(AdapterError::internal("Malformed FTP passive response"));
        }
        fields[0]
            .parse::<u16>()
            .ok()
            .filter(|v| *v != 0)
            .ok_or_else(|| AdapterError::invalid_input("Malformed FTP passive response"))?
    } else {
        ftp_command(control, "PASV", "").await?;
        let (code, response) = ftp_reply(control).await?;
        if code != 227 {
            return Err(AdapterError::internal(
                "FTP server did not provide a passive data port",
            ));
        }
        let start = response
            .find('(')
            .ok_or_else(|| AdapterError::invalid_input("Malformed FTP passive response"))?;
        let end = response[start..]
            .find(')')
            .map(|i| start + i)
            .ok_or_else(|| AdapterError::invalid_input("Malformed FTP passive response"))?;
        let nums: Vec<u16> = response[start + 1..end]
            .split(',')
            .filter_map(|v| v.trim().parse().ok())
            .collect();
        if nums.len() != 6 || nums.iter().any(|v| *v > 255) {
            return Err(AdapterError::internal("Malformed FTP passive response"));
        }
        nums[4] * 256 + nums[5]
    };
    Ok(SocketAddr::new(peer.ip(), port))
}

pub(super) async fn ftp_upload(
    req: &TransferRequest,
    target: SocketAddr,
) -> AdapterResult<(Vec<u8>, usize)> {
    let data = Zeroizing::new(read_upload(req).await?);
    let (mut control, peer) = ftp_connect(target, req).await?;
    let data_addr = ftp_passive(&mut control, peer).await?;
    let mut data_stream = TcpStream::connect(data_addr)
        .await
        .map_err(|_| AdapterError::internal("Could not open FTP data connection"))?;
    ftp_command(&mut control, "STOR", &req.remote_path).await?;
    let (code, _) = ftp_reply(&mut control).await?;
    if code != 125 && code != 150 {
        return Err(AdapterError::internal("FTP server refused the upload"));
    }
    data_stream
        .write_all(&data)
        .await
        .map_err(|_| AdapterError::internal("FTP upload failed while sending data"))?;
    data_stream
        .shutdown()
        .await
        .map_err(|_| AdapterError::internal("FTP upload failed while closing data connection"))?;
    let (code, _) = ftp_reply(&mut control).await?;
    if code != 226 && code != 250 {
        return Err(AdapterError::internal(
            "FTP server did not confirm the upload",
        ));
    }
    Ok((Vec::new(), data.len()))
}

pub(super) async fn ftp_download(
    req: &TransferRequest,
    target: SocketAddr,
) -> AdapterResult<(Vec<u8>, usize)> {
    let (mut control, peer) = ftp_connect(target, req).await?;
    let data_addr = ftp_passive(&mut control, peer).await?;
    let data_stream = TcpStream::connect(data_addr)
        .await
        .map_err(|_| AdapterError::internal("Could not open FTP data connection"))?;
    ftp_command(&mut control, "RETR", &req.remote_path).await?;
    let (code, _) = ftp_reply(&mut control).await?;
    if code != 125 && code != 150 {
        return Err(AdapterError::internal("FTP server refused the download"));
    }
    let mut data = Zeroizing::new(Vec::new());
    data_stream
        .take((MAX_TRANSFER_BYTES + 1) as u64)
        .read_to_end(&mut data)
        .await
        .map_err(|_| AdapterError::internal("FTP download failed while receiving data"))?;
    if data.len() > MAX_TRANSFER_BYTES {
        return Err(AdapterError::internal("Download exceeds the 16 MiB limit"));
    }
    let (code, _) = ftp_reply(&mut control).await?;
    if code != 226 && code != 250 {
        return Err(AdapterError::internal(
            "FTP server did not confirm the download",
        ));
    }
    let count = data.len();
    Ok((data.to_vec(), count))
}

pub(super) async fn ftp_command(
    control: &mut BufReader<TcpStream>,
    command: &str,
    arg: &str,
) -> AdapterResult<()> {
    if arg.contains(['\r', '\n', '\0']) {
        return Err(AdapterError::internal(
            "FTP argument contains forbidden characters",
        ));
    }
    let mut line = Zeroizing::new(Vec::new());
    line.extend_from_slice(command.as_bytes());
    if !arg.is_empty() {
        line.push(b' ');
        line.extend_from_slice(arg.as_bytes());
    }
    line.extend_from_slice(b"\r\n");
    control
        .get_mut()
        .write_all(&line)
        .await
        .map_err(|_| AdapterError::internal("Could not send FTP command"))
}

pub(super) async fn ftp_reply(control: &mut BufReader<TcpStream>) -> AdapterResult<(u16, String)> {
    let mut line = String::new();
    control
        .read_line(&mut line)
        .await
        .map_err(|_| AdapterError::internal("Could not read FTP response"))?;
    let bytes = line.as_bytes();
    if bytes.len() < 3 || !bytes[..3].iter().all(u8::is_ascii_digit) {
        return Err(AdapterError::internal("Malformed FTP response"));
    }
    let code = std::str::from_utf8(&bytes[..3])
        .map_err(|_| AdapterError::internal("Malformed FTP response"))?
        .parse::<u16>()
        .map_err(|_| AdapterError::internal("Malformed FTP response"))?;
    let multi = line.as_bytes().get(3) == Some(&b'-');
    let mut total = line.len();
    if multi {
        loop {
            line.clear();
            let n = control
                .read_line(&mut line)
                .await
                .map_err(|_| AdapterError::internal("Could not read FTP response"))?;
            if n == 0 {
                return Err(AdapterError::internal("Truncated FTP response"));
            }
            total += n;
            if total > 8192 {
                return Err(AdapterError::internal("FTP response is too large"));
            }
            if line.starts_with(&format!("{code} ")) {
                break;
            }
        }
    }
    Ok((code, line.trim().to_owned()))
}
