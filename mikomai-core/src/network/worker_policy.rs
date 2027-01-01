//! Pure-Rust policies for device-worker interactions.
//!
//! Moves command dry-run validation, Netmiko driver resolution, connection
//! error classification, and multi-command output joining out of the Python
//! worker so Python only keeps minimal Netmiko session management.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DryRunCommandResult {
    pub command: String,
    pub ok: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DryRunResult {
    pub success: bool,
    pub results: Vec<DryRunCommandResult>,
}

/// Validates a batch of commands for a dry run without invoking Python.
///
/// A command is accepted only when it is non-blank and contains no line breaks
/// (`\n`, `\r`) or NUL bytes (`\0`).
pub fn dry_run_commands(commands: &[String]) -> DryRunResult {
    let results: Vec<DryRunCommandResult> = commands
        .iter()
        .map(|command| {
            let ok = !command.trim().is_empty()
                && !command.contains('\n')
                && !command.contains('\r')
                && !command.contains('\0');
            DryRunCommandResult {
                command: command.clone(),
                ok,
            }
        })
        .collect();
    let success = !results.is_empty() && results.iter().all(|r| r.ok);
    DryRunResult { success, results }
}

/// Resolves the Netmiko `device_type` string for the selected transport.
pub fn resolve_netmiko_driver(device_type: &str, transport: &str) -> String {
    let driver = device_type.trim();
    match transport {
        "telnet" if !driver.ends_with("_telnet") => {
            format!("{}_telnet", driver.strip_suffix("_ssh").unwrap_or(driver))
        }
        "serial" if !driver.ends_with("_serial") => {
            format!("{}_serial", driver.strip_suffix("_ssh").unwrap_or(driver))
        }
        _ => driver.to_owned(),
    }
}

/// Classifies a Python/Netmiko exception class name into a stable reason code.
pub fn classify_connection_error(error_code: &str, transport: &str, is_os_error: bool) -> &'static str {
    match error_code {
        "NetmikoAuthenticationException" | "AuthenticationException" => "auth_failed",
        "NetmikoTimeoutException" | "ReadTimeout" | "TimeoutError" | "timeout" => "timeout",
        "ConnectionRefusedError" => "connection_refused",
        "gaierror" => "dns_failed",
        "BadHostKeyException" | "SSHException" => "ssh_error",
        "ValueError" => "unsupported_device_type",
        "ReadException" => "login_failed",
        "FileNotFoundError" | "PermissionError" | "SerialException" | "OSError"
            if transport == "serial" =>
        {
            "serial_error"
        }
        _ if is_os_error => "network_error",
        _ => "connect_failed",
    }
}

/// Joins per-command outputs returned by the worker into a single string.
pub fn join_command_outputs(outputs: &[&str]) -> String {
    outputs.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dry_run_validates_non_empty_single_line_commands() {
        let ok = dry_run_commands(&["show version".into(), "show vlan".into()]);
        assert!(ok.success);
        assert!(ok.results.iter().all(|r| r.ok));

        let bad = dry_run_commands(&["show\nreload".into(), "  ".into(), "show\0ver".into()]);
        assert!(!bad.success);
        assert!(bad.results.iter().all(|r| !r.ok));

        assert!(!dry_run_commands(&[]).success);
    }

    #[test]
    fn resolve_netmiko_driver_maps_transport_suffixes() {
        assert_eq!(resolve_netmiko_driver("cisco_ios", "ssh"), "cisco_ios");
        assert_eq!(
            resolve_netmiko_driver("cisco_ios_ssh", "telnet"),
            "cisco_ios_telnet"
        );
        assert_eq!(
            resolve_netmiko_driver("yamaha", "serial"),
            "yamaha_serial"
        );
        assert_eq!(
            resolve_netmiko_driver("cisco_ios_telnet", "telnet"),
            "cisco_ios_telnet"
        );
        assert_eq!(
            resolve_netmiko_driver("cisco_ios_serial", "serial"),
            "cisco_ios_serial"
        );
    }

    #[test]
    fn classify_connection_error_maps_python_exception_names() {
        assert_eq!(
            classify_connection_error("NetmikoAuthenticationException", "ssh", false),
            "auth_failed"
        );
        assert_eq!(
            classify_connection_error("TimeoutError", "ssh", true),
            "timeout"
        );
        assert_eq!(
            classify_connection_error("ConnectionRefusedError", "ssh", true),
            "connection_refused"
        );
        assert_eq!(
            classify_connection_error("PermissionError", "serial", true),
            "serial_error"
        );
        assert_eq!(
            classify_connection_error("ValueError", "ssh", false),
            "unsupported_device_type"
        );
        assert_eq!(
            classify_connection_error("BrokenPipeError", "ssh", true),
            "network_error"
        );
        assert_eq!(
            classify_connection_error("RuntimeError", "ssh", false),
            "connect_failed"
        );
    }

    #[test]
    fn join_command_outputs_joins_with_newlines() {
        assert_eq!(join_command_outputs(&["a", "b"]), "a\nb");
        assert_eq!(join_command_outputs(&[]), "");
    }
}
