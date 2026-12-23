use super::validation::read_upload;
use super::{TransferRequest, MAX_TRANSFER_BYTES, TFTP_BLOCK_SIZE, TFTP_RETRIES};
use std::net::SocketAddr;
use std::time::Duration;
use tokio::net::UdpSocket;
use zeroize::Zeroizing;

pub(super) async fn tftp_upload(
    req: &TransferRequest,
    target: SocketAddr,
) -> Result<(Vec<u8>, usize), String> {
    let data = Zeroizing::new(read_upload(req).await?);
    let socket = UdpSocket::bind(if target.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    })
    .await
    .map_err(|_| "Could not bind TFTP socket".to_string())?;
    let wrq = tftp_request(2, &req.remote_path, req.mode.as_deref().unwrap_or("octet"));
    socket
        .send_to(&wrq, target)
        .await
        .map_err(|_| "Could not send TFTP request".to_string())?;
    let mut packet = [0u8; 516];
    let mut retries = 0;
    let tid = loop {
        match tokio::time::timeout(
            Duration::from_secs(req.timeout_secs),
            socket.recv_from(&mut packet),
        )
        .await
        {
            Ok(Ok((n, addr))) if n >= 4 && addr.ip() == target.ip() => {
                if packet_opcode(&packet[..n]) == Some(5) {
                    return Err(parse_tftp_error(&packet[..n]));
                }
                if packet_opcode(&packet[..n]) != Some(4) || packet_block(&packet[..n]) != Some(0) {
                    return Err("Unexpected TFTP response to upload request".into());
                }
                break addr;
            }
            Ok(Ok(_)) => return Err("Malformed TFTP response to upload request".into()),
            Ok(Err(_)) => return Err("TFTP receive failed".into()),
            Err(_) => {
                retries += 1;
                if retries >= TFTP_RETRIES {
                    return Err("TFTP upload timed out waiting for acknowledgement".into());
                }
                socket
                    .send_to(&wrq, target)
                    .await
                    .map_err(|_| "Could not resend TFTP request".to_string())?;
            }
        }
    };
    let mut block: u16 = 1;
    let mut offset = 0;
    loop {
        let end = (offset + TFTP_BLOCK_SIZE).min(data.len());
        let chunk = &data[offset..end];
        let data_packet = Zeroizing::new(tftp_data(block, chunk));
        let mut retries = 0;
        loop {
            socket
                .send_to(&data_packet, tid)
                .await
                .map_err(|_| "Could not send TFTP data".to_string())?;
            match tokio::time::timeout(
                Duration::from_secs(req.timeout_secs),
                socket.recv_from(&mut packet),
            )
            .await
            {
                Ok(Ok((n, addr))) if addr == tid && n >= 4 => {
                    if packet_opcode(&packet[..n]) == Some(5) {
                        return Err(parse_tftp_error(&packet[..n]));
                    }
                    if packet_opcode(&packet[..n]) == Some(4)
                        && packet_block(&packet[..n]) == Some(block)
                    {
                        break;
                    }
                }
                Ok(Err(_)) => return Err("TFTP receive failed".into()),
                _ => {}
            }
            retries += 1;
            if retries >= TFTP_RETRIES {
                return Err("TFTP upload timed out waiting for acknowledgement".into());
            }
        }
        offset = end;
        if chunk.len() < TFTP_BLOCK_SIZE {
            break;
        }
        block = block.wrapping_add(1);
        if block == 0 {
            return Err("TFTP transfer exceeds supported block count".into());
        }
    }
    Ok((Vec::new(), data.len()))
}

pub(super) async fn tftp_download(
    req: &TransferRequest,
    target: SocketAddr,
) -> Result<(Vec<u8>, usize), String> {
    let socket = UdpSocket::bind(if target.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    })
    .await
    .map_err(|_| "Could not bind TFTP socket".to_string())?;
    let rrq = tftp_request(1, &req.remote_path, req.mode.as_deref().unwrap_or("octet"));
    socket
        .send_to(&rrq, target)
        .await
        .map_err(|_| "Could not send TFTP request".to_string())?;
    let mut bytes = Zeroizing::new(Vec::new());
    let mut packet = [0u8; 516];
    let mut tid = None;
    let mut expected: u16 = 1;
    loop {
        let mut retries = 0;
        let n = loop {
            match tokio::time::timeout(
                Duration::from_secs(req.timeout_secs),
                socket.recv_from(&mut packet),
            )
            .await
            {
                Ok(Ok((n, addr))) => {
                    if tid.is_none() && addr.ip() != target.ip() {
                        continue;
                    }
                    if tid.is_some_and(|expected_tid| expected_tid != addr) {
                        continue;
                    }
                    tid = Some(addr);
                    break n;
                }
                Ok(Err(_)) => return Err("TFTP receive failed".into()),
                Err(_) => {
                    retries += 1;
                    if retries >= TFTP_RETRIES {
                        return Err("TFTP download timed out waiting for data".into());
                    }
                    if expected == 1 {
                        let _ = socket.send_to(&rrq, target).await;
                    } else if let Some(addr) = tid {
                        let _ = socket
                            .send_to(&tftp_ack(expected.wrapping_sub(1)), addr)
                            .await;
                    }
                }
            }
        };
        if n < 4 {
            return Err("Malformed TFTP packet".into());
        }
        match packet_opcode(&packet[..n]) {
            Some(3) if packet_block(&packet[..n]) == Some(expected) => {
                let chunk = &packet[4..n];
                if bytes.len() + chunk.len() > MAX_TRANSFER_BYTES {
                    return Err("Download exceeds the 16 MiB limit".into());
                }
                bytes.extend_from_slice(chunk);
                let peer = tid.ok_or_else(|| "TFTP transfer ID missing".to_string())?;
                socket
                    .send_to(&tftp_ack(expected), peer)
                    .await
                    .map_err(|_| "Could not acknowledge TFTP data".to_string())?;
                expected = expected.wrapping_add(1);
                if chunk.len() < TFTP_BLOCK_SIZE {
                    break;
                }
                if expected == 0 {
                    return Err("TFTP transfer exceeds supported block count".into());
                }
            }
            Some(5) => return Err(parse_tftp_error(&packet[..n])),
            Some(3) if packet_block(&packet[..n]) == Some(expected.wrapping_sub(1)) => {
                let peer = tid.ok_or_else(|| "TFTP transfer ID missing".to_string())?;
                socket
                    .send_to(&tftp_ack(expected.wrapping_sub(1)), peer)
                    .await
                    .map_err(|_| "Could not acknowledge repeated TFTP data".to_string())?;
            }
            _ => return Err("Unexpected TFTP response".into()),
        }
    }
    let len = bytes.len();
    Ok((bytes.to_vec(), len))
}

pub(super) fn tftp_request(op: u16, path: &str, mode: &str) -> Vec<u8> {
    let mut packet = op.to_be_bytes().to_vec();
    packet.extend_from_slice(path.as_bytes());
    packet.push(0);
    packet.extend_from_slice(mode.to_ascii_lowercase().as_bytes());
    packet.push(0);
    packet
}
pub(super) fn tftp_data(block: u16, bytes: &[u8]) -> Vec<u8> {
    let mut packet = vec![0, 3];
    packet.extend_from_slice(&block.to_be_bytes());
    packet.extend_from_slice(bytes);
    packet
}
pub(super) fn tftp_ack(block: u16) -> Vec<u8> {
    vec![0, 4, (block >> 8) as u8, block as u8]
}
pub(super) fn packet_opcode(packet: &[u8]) -> Option<u16> {
    (packet.len() >= 2).then(|| u16::from_be_bytes([packet[0], packet[1]]))
}
pub(super) fn packet_block(packet: &[u8]) -> Option<u16> {
    (packet.len() >= 4).then(|| u16::from_be_bytes([packet[2], packet[3]]))
}
pub(super) fn parse_tftp_error(packet: &[u8]) -> String {
    if packet.len() < 4 {
        return "Malformed TFTP error packet".into();
    }
    let code = u16::from_be_bytes([packet[2], packet[3]]);
    let message = packet[4..]
        .split(|byte| *byte == 0)
        .next()
        .unwrap_or_default();
    format!(
        "TFTP server returned error {code}: {}",
        String::from_utf8_lossy(message)
    )
}
