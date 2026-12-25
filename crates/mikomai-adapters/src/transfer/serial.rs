use serde::{Deserialize, Serialize};
use std::io::Write;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct SerialConsoleRequest {
    pub port_path: String,
    pub message: String,
    pub baud_rate: Option<u32>,
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerialConsoleResult {
    pub output: String,
    pub bytes_written: usize,
}

/// Send a single command to a serial console at 9600 baud and collect its response.
pub fn send_serial_console(req: SerialConsoleRequest) -> Result<SerialConsoleResult, String> {
    validate_serial_port(&req.port_path)?;
    validate_console_message(&req.message)?;
    let baud_rate = req.baud_rate.unwrap_or(9600);
    let timeout_ms = req.timeout_ms.unwrap_or(1000);
    if !(300..=4_000_000).contains(&baud_rate) || timeout_ms == 0 || timeout_ms > 120_000 {
        return Err("Serial baud rate or timeout is outside the supported range".into());
    }
    let mut port = serialport::new(&req.port_path, baud_rate)
        .timeout(Duration::from_millis(timeout_ms))
        .open()
        .map_err(|e| format!("Failed to open serial port: {e}"))?;
    let written = write_console_message(&mut port, &req.message)?;
    std::thread::sleep(Duration::from_millis(500));
    let mut output = Vec::new();
    let mut buffer = [0u8; 1024];
    while output.len() < 4096 {
        let remaining = (4096 - output.len()).min(buffer.len());
        match std::io::Read::read(&mut port, &mut buffer[..remaining]) {
            Ok(0) => break,
            Ok(n) => output.extend_from_slice(&buffer[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut => break,
            Err(e) => return Err(format!("Failed to read serial response: {e}")),
        }
    }
    Ok(SerialConsoleResult {
        output: String::from_utf8_lossy(&output).into_owned(),
        bytes_written: written,
    })
}

pub(super) fn write_console_message(
    writer: &mut impl Write,
    message: &str,
) -> Result<usize, String> {
    let mut bytes = message.as_bytes().to_vec();
    if !bytes.ends_with(b"\n") && !bytes.ends_with(b"\r") {
        bytes.push(b'\r');
    }
    writer
        .write_all(&bytes)
        .map_err(|e| format!("Failed to write serial command: {e}"))?;
    Ok(bytes.len())
}

pub(super) fn validate_serial_port(port: &str) -> Result<(), String> {
    let trimmed = port.trim();
    if trimmed.is_empty()
        || trimmed.len() > 256
        || trimmed.contains('\0')
        || trimmed.contains("..")
        || trimmed.chars().any(char::is_control)
    {
        return Err("Serial port path is invalid".into());
    }
    if trimmed
        .get(..3)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("COM"))
    {
        let n = &trimmed[3..];
        if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && !n.starts_with('0') {
            return Ok(());
        }
    }
    if let Some(name) = trimmed.strip_prefix("/dev/") {
        if !name.contains('/')
            && !name.contains('\\')
            && (name.starts_with("tty") || name.starts_with("cu."))
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        {
            return Ok(());
        }
    }
    Err("Serial port must be COM<N>, /dev/tty*, or /dev/cu.*".into())
}

pub(super) fn validate_console_message(message: &str) -> Result<(), String> {
    let trimmed = message.trim();
    if trimmed.is_empty() || message.len() > 8192 || message.contains('\0') {
        return Err("Serial command is empty or too long".into());
    }
    let body = message.trim_end_matches(['\r', '\n']);
    if body.contains(['\r', '\n'])
        || body.chars().any(|c| c.is_control() && c != '\t')
        || body.contains([';', '|', '&', '$', '(', ')', '`', '>', '<', '\\', '"', '\''])
    {
        return Err("Serial command contains forbidden characters".into());
    }
    Ok(())
}
