use super::validation::read_upload;
use super::{TransferRequest, MAX_TRANSFER_BYTES};
use std::net::SocketAddr;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use zeroize::Zeroizing;

pub(super) async fn ftp_connect(
    target: SocketAddr,
    req: &TransferRequest,
) -> Result<(BufReader<TcpStream>, SocketAddr), String> {
    let stream = TcpStream::connect(target)
        .await
        .map_err(|_| "Could not connect to FTP server".to_string())?;
    let peer = stream
        .peer_addr()
        .map_err(|_| "Could not inspect FTP peer".to_string())?;
    let mut control = BufReader::new(stream);
    let (code, _) = ftp_reply(&mut control).await?;
    if code != 220 {
        return Err("FTP server rejected the connection".into());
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
            return Err("FTP authentication failed".into());
        }
    } else if code != 230 {
        return Err("FTP authentication failed".into());
    }
    ftp_command(&mut control, "TYPE", "I").await?;
    let (code, _) = ftp_reply(&mut control).await?;
    if code != 200 {
        return Err("FTP server rejected binary transfer mode".into());
    }
    Ok((control, peer))
}

pub(super) async fn ftp_passive(
    control: &mut BufReader<TcpStream>,
    peer: SocketAddr,
) -> Result<SocketAddr, String> {
    ftp_command(control, "EPSV", "").await?;
    let (code, response) = ftp_reply(control).await?;
    let port = if code == 229 {
        let start = response
            .find('(')
            .ok_or_else(|| "Malformed FTP passive response".to_string())?;
        let end = response[start..]
            .find(')')
            .map(|i| start + i)
            .ok_or_else(|| "Malformed FTP passive response".to_string())?;
        let fields: Vec<_> = response[start + 1..end]
            .split('|')
            .filter(|v| !v.is_empty())
            .collect();
        if fields.len() != 1 {
            return Err("Malformed FTP passive response".into());
        }
        fields[0]
            .parse::<u16>()
            .ok()
            .filter(|v| *v != 0)
            .ok_or_else(|| "Malformed FTP passive response".to_string())?
    } else {
        ftp_command(control, "PASV", "").await?;
        let (code, response) = ftp_reply(control).await?;
        if code != 227 {
            return Err("FTP server did not provide a passive data port".into());
        }
        let start = response
            .find('(')
            .ok_or_else(|| "Malformed FTP passive response".to_string())?;
        let end = response[start..]
            .find(')')
            .map(|i| start + i)
            .ok_or_else(|| "Malformed FTP passive response".to_string())?;
        let nums: Vec<u16> = response[start + 1..end]
            .split(',')
            .filter_map(|v| v.trim().parse().ok())
            .collect();
        if nums.len() != 6 || nums.iter().any(|v| *v > 255) {
            return Err("Malformed FTP passive response".into());
        }
        nums[4] * 256 + nums[5]
    };
    Ok(SocketAddr::new(peer.ip(), port))
}

pub(super) async fn ftp_upload(
    req: &TransferRequest,
    target: SocketAddr,
) -> Result<(Vec<u8>, usize), String> {
    let data = Zeroizing::new(read_upload(req).await?);
    let (mut control, peer) = ftp_connect(target, req).await?;
    let data_addr = ftp_passive(&mut control, peer).await?;
    let mut data_stream = TcpStream::connect(data_addr)
        .await
        .map_err(|_| "Could not open FTP data connection".to_string())?;
    ftp_command(&mut control, "STOR", &req.remote_path).await?;
    let (code, _) = ftp_reply(&mut control).await?;
    if code != 125 && code != 150 {
        return Err("FTP server refused the upload".into());
    }
    data_stream
        .write_all(&data)
        .await
        .map_err(|_| "FTP upload failed while sending data".to_string())?;
    data_stream
        .shutdown()
        .await
        .map_err(|_| "FTP upload failed while closing data connection".to_string())?;
    let (code, _) = ftp_reply(&mut control).await?;
    if code != 226 && code != 250 {
        return Err("FTP server did not confirm the upload".into());
    }
    Ok((Vec::new(), data.len()))
}

pub(super) async fn ftp_download(
    req: &TransferRequest,
    target: SocketAddr,
) -> Result<(Vec<u8>, usize), String> {
    let (mut control, peer) = ftp_connect(target, req).await?;
    let data_addr = ftp_passive(&mut control, peer).await?;
    let data_stream = TcpStream::connect(data_addr)
        .await
        .map_err(|_| "Could not open FTP data connection".to_string())?;
    ftp_command(&mut control, "RETR", &req.remote_path).await?;
    let (code, _) = ftp_reply(&mut control).await?;
    if code != 125 && code != 150 {
        return Err("FTP server refused the download".into());
    }
    let mut data = Zeroizing::new(Vec::new());
    data_stream
        .take((MAX_TRANSFER_BYTES + 1) as u64)
        .read_to_end(&mut data)
        .await
        .map_err(|_| "FTP download failed while receiving data".to_string())?;
    if data.len() > MAX_TRANSFER_BYTES {
        return Err("Download exceeds the 16 MiB limit".into());
    }
    let (code, _) = ftp_reply(&mut control).await?;
    if code != 226 && code != 250 {
        return Err("FTP server did not confirm the download".into());
    }
    let count = data.len();
    Ok((data.to_vec(), count))
}

pub(super) async fn ftp_command(
    control: &mut BufReader<TcpStream>,
    command: &str,
    arg: &str,
) -> Result<(), String> {
    if arg.contains(['\r', '\n', '\0']) {
        return Err("FTP argument contains forbidden characters".into());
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
        .map_err(|_| "Could not send FTP command".to_string())
}

pub(super) async fn ftp_reply(control: &mut BufReader<TcpStream>) -> Result<(u16, String), String> {
    let mut line = String::new();
    control
        .read_line(&mut line)
        .await
        .map_err(|_| "Could not read FTP response".to_string())?;
    let bytes = line.as_bytes();
    if bytes.len() < 3 || !bytes[..3].iter().all(u8::is_ascii_digit) {
        return Err("Malformed FTP response".into());
    }
    let code = std::str::from_utf8(&bytes[..3])
        .map_err(|_| "Malformed FTP response".to_string())?
        .parse::<u16>()
        .map_err(|_| "Malformed FTP response".to_string())?;
    let multi = line.as_bytes().get(3) == Some(&b'-');
    let mut total = line.len();
    if multi {
        loop {
            line.clear();
            let n = control
                .read_line(&mut line)
                .await
                .map_err(|_| "Could not read FTP response".to_string())?;
            if n == 0 {
                return Err("Truncated FTP response".into());
            }
            total += n;
            if total > 8192 {
                return Err("FTP response is too large".into());
            }
            if line.starts_with(&format!("{code} ")) {
                break;
            }
        }
    }
    Ok((code, line.trim().to_owned()))
}
