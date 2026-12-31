//! Connection metadata and editor policy. Credentials never enter these records.
use crate::error::{AppError, ErrorCode};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SnmpConfig {
    #[serde(default)]
    pub enabled: bool,
    /// "v1" | "v2c" | "v3"
    #[serde(default = "default_snmp_version")]
    pub version: String,
    #[serde(default = "default_snmp_port")]
    pub port: String,
    /// "noAuthNoPriv" | "authNoPriv" | "authPriv" (SNMPv3)
    #[serde(default = "default_snmp_security_level")]
    pub security_level: String,
    #[serde(default)]
    pub username: String,
    /// "MD5" | "SHA1" | "SHA256" (SNMPv3)
    #[serde(default = "default_snmp_auth_protocol")]
    pub auth_protocol: String,
    /// "DES" | "AES128" (SNMPv3)
    #[serde(default = "default_snmp_priv_protocol")]
    pub priv_protocol: String,
    #[serde(default)]
    pub context_name: String,
    #[serde(default)]
    pub has_community: bool,
    #[serde(default)]
    pub has_auth_passphrase: bool,
    #[serde(default)]
    pub has_priv_passphrase: bool,
}

fn default_snmp_version() -> String {
    "v2c".into()
}
fn default_snmp_port() -> String {
    "161".into()
}
fn default_snmp_security_level() -> String {
    "authPriv".into()
}
fn default_snmp_auth_protocol() -> String {
    "SHA256".into()
}
fn default_snmp_priv_protocol() -> String {
    "AES128".into()
}

impl Default for SnmpConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            version: default_snmp_version(),
            port: default_snmp_port(),
            security_level: default_snmp_security_level(),
            username: String::new(),
            auth_protocol: default_snmp_auth_protocol(),
            priv_protocol: default_snmp_priv_protocol(),
            context_name: String::new(),
            has_community: false,
            has_auth_passphrase: false,
            has_priv_passphrase: false,
        }
    }
}

impl SnmpConfig {
    pub fn effective_port(&self) -> u16 {
        self.port
            .parse::<u16>()
            .ok()
            .filter(|p| *p > 0)
            .unwrap_or(161)
    }
    pub fn issue(&self) -> Option<ConnectionIssue> {
        let problem = |code, message: &str| {
            Some(ConnectionIssue {
                code,
                message: message.into(),
            })
        };
        if !self.port.is_empty() && !self.port.parse::<u16>().is_ok_and(|p| p > 0) {
            return problem(
                ConnectionIssueCode::Port,
                "SNMP ポートは 1 から 65535 の数値で入力してください。",
            );
        }
        let version = self.version.to_ascii_lowercase();
        if !matches!(version.as_str(), "v1" | "v2c" | "v3") {
            return problem(
                ConnectionIssueCode::Snmp,
                "SNMP バージョンは v1 / v2c / v3 のいずれかを指定してください。",
            );
        }
        if version == "v3" {
            let level = self.security_level.as_str();
            if !matches!(level, "noAuthNoPriv" | "authNoPriv" | "authPriv") {
                return problem(
                    ConnectionIssueCode::Snmp,
                    "SNMPv3 セキュリティレベルが不正です。",
                );
            }
            if self.enabled
                && (self.username.trim().is_empty()
                    || self.username.chars().count() > 128
                    || self.username.chars().any(char::is_control))
            {
                return problem(
                    ConnectionIssueCode::Snmp,
                    "SNMPv3 ユーザー名は 1 から 128 文字で入力してください。",
                );
            }
            if matches!(level, "authNoPriv" | "authPriv")
                && !matches!(
                    self.auth_protocol.to_ascii_uppercase().as_str(),
                    "MD5" | "SHA1" | "SHA256"
                )
            {
                return problem(
                    ConnectionIssueCode::Snmp,
                    "SNMPv3 認証プロトコルは MD5 / SHA1 / SHA256 を指定してください。",
                );
            }
            if level == "authPriv"
                && !matches!(
                    self.priv_protocol.to_ascii_uppercase().as_str(),
                    "DES" | "AES128"
                )
            {
                return problem(
                    ConnectionIssueCode::Snmp,
                    "SNMPv3 暗号化プロトコルは DES / AES128 を指定してください。",
                );
            }
        }
        if self.context_name.chars().count() > 128
            || self.context_name.chars().any(char::is_control)
        {
            return problem(
                ConnectionIssueCode::Snmp,
                "SNMP コンテキスト名が長すぎるか不正な文字を含んでいます。",
            );
        }
        None
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectionRecord {
    pub id: String,
    #[serde(rename = "sourceID")]
    pub source_id: Option<String>,
    pub name: String,
    pub host: String,
    #[serde(default)]
    pub port: String,
    pub connection_type: Option<String>,
    #[serde(default)]
    pub username: String,
    pub device_type: String,
    #[serde(default)]
    pub has_password: bool,
    #[serde(default)]
    pub has_enable_password: bool,
    #[serde(default)]
    pub snmp: Option<SnmpConfig>,
    #[serde(default)]
    pub snmp_prompted: bool,
    #[serde(default)]
    pub last_connected_at: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ConnectionIssueCode {
    Name,
    Host,
    Port,
    Username,
    DeviceType,
    Snmp,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConnectionIssue {
    pub code: ConnectionIssueCode,
    pub message: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConnectionPolicy {
    pub issue: Option<ConnectionIssue>,
    pub default_port: String,
    pub effective_port: String,
    pub driver: String,
}
impl ConnectionRecord {
    pub fn issue(&self) -> Option<ConnectionIssue> {
        let problem = |code, message: &str| {
            Some(ConnectionIssue {
                code,
                message: message.into(),
            })
        };
        let safe = |s: &str| {
            !s.is_empty()
                && s.chars().count() <= 255
                && s.chars().all(|c| c.is_alphanumeric() || ".-_".contains(c))
        };
        if !safe(&self.name) {
            return problem(
                ConnectionIssueCode::Name,
                "名前は文字・数字と . - _ で入力してください。",
            );
        }
        let serial = matches!(
            self.connection_type
                .as_deref()
                .unwrap_or("SSH")
                .to_ascii_lowercase()
                .as_str(),
            "console" | "serial"
        );
        let serial_path = serial
            && self.host.starts_with("/dev/")
            && self.host.len() <= 255
            && !self.host.contains("..")
            && self
                .host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c));
        if serial {
            if !serial_path {
                return problem(
                    ConnectionIssueCode::Host,
                    "シリアルデバイスを選択してください（例: /dev/tty.usbserial-0001）。",
                );
            }
        } else if !safe(&self.host)
            && !(self.host.len() <= 255 && self.host.parse::<std::net::Ipv6Addr>().is_ok())
        {
            return problem(
                ConnectionIssueCode::Host,
                "ホストは IP アドレスまたは文字・数字と . - _ で入力してください。",
            );
        }
        if !serial && !self.port.is_empty() && !self.port.parse::<u16>().is_ok_and(|p| p > 0) {
            return problem(
                ConnectionIssueCode::Port,
                "ポートは 1 から 65535 の数値で入力してください。",
            );
        }
        if self.username.chars().count() > 128 || self.username.chars().any(char::is_control) {
            return problem(
                ConnectionIssueCode::Username,
                "ユーザー名が長すぎるか、使用できない文字を含んでいます。",
            );
        }
        if self.device_type.is_empty()
            || self.device_type.chars().count() > 128
            || self.device_type.chars().any(char::is_control)
        {
            return problem(
                ConnectionIssueCode::DeviceType,
                "機器タイプは 1 から 128 文字で入力してください。",
            );
        }
        if let Some(snmp) = &self.snmp {
            if let Some(issue) = snmp.issue() {
                return Some(issue);
            }
        }
        None
    }
    pub fn policy(&self, base: &str) -> ConnectionPolicy {
        let telnet = self
            .connection_type
            .as_deref()
            .unwrap_or("SSH")
            .eq_ignore_ascii_case("telnet");
        let default_port = if telnet { "23" } else { "22" }.to_string();
        let driver = if telnet && !base.ends_with("_telnet") {
            format!("{}_telnet", base.strip_suffix("_ssh").unwrap_or(base))
        } else {
            base.into()
        };
        ConnectionPolicy {
            issue: self.issue(),
            effective_port: if self.port.is_empty() {
                default_port.clone()
            } else {
                self.port.clone()
            },
            default_port,
            driver,
        }
    }
    pub fn select_type(mut self, kind: String) -> Self {
        let previous = self.policy("").default_port;
        let uses_default = self.port.is_empty() || self.port == previous;
        self.connection_type = Some(kind);
        if uses_default {
            self.port = self.policy("").default_port;
        }
        self
    }
}
pub(crate) fn same_id(a: &str, b: &str) -> bool {
    match (uuid::Uuid::parse_str(a), uuid::Uuid::parse_str(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}
pub(crate) fn validate_save(records: &[ConnectionRecord]) -> Result<(), AppError> {
    let invalid = |message| AppError::new(ErrorCode::InvalidInput, false, message);
    let mut ids = std::collections::HashSet::new();
    for record in records {
        let id = uuid::Uuid::parse_str(&record.id)
            .map_err(|_| invalid("connection ID must be a UUID".to_string()))?;
        if !ids.insert(id) {
            return Err(invalid("duplicate connection ID".to_string()));
        }
        if let Some(issue) = record.issue() {
            return Err(invalid(issue.message));
        }
    }
    Ok(())
}

/// Ephemeral connection-test request: secret fields are excluded from serialization and zeroized on drop.
#[derive(Clone, Serialize, Deserialize)]
pub struct ConnectionTestRequest {
    pub connection: ConnectionRecord,
    #[serde(skip)]
    pub password: Option<String>,
    #[serde(skip)]
    pub enable_password: Option<String>,
    pub timeout_seconds: u32,
}
impl ConnectionTestRequest {
    pub(crate) fn validate(&self) -> Result<(), AppError> {
        let invalid = |message: String| AppError::new(ErrorCode::InvalidInput, false, message);
        uuid::Uuid::parse_str(&self.connection.id)
            .map_err(|_| invalid("connection ID must be a UUID".to_string()))?;
        if let Some(issue) = self.connection.issue() {
            return Err(invalid(issue.message));
        }
        if !(1..=60).contains(&self.timeout_seconds) {
            return Err(invalid(
                "接続テストのタイムアウトは 1 から 60 秒で指定してください。".to_string(),
            ));
        }
        Ok(())
    }
}
impl Drop for ConnectionTestRequest {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        if let Some(value) = &mut self.password {
            value.zeroize();
        }
        if let Some(value) = &mut self.enable_password {
            value.zeroize();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        api::{Command, TaskState},
        queries::{Query, QueryResponse},
    };
    fn record() -> ConnectionRecord {
        ConnectionRecord {
            id: uuid::Uuid::new_v4().to_string(),
            source_id: None,
            name: "router".into(),
            host: "192.0.2.1".into(),
            port: "22".into(),
            connection_type: Some("SSH".into()),
            username: "admin".into(),
            device_type: "cisco_ios".into(),
            has_password: true,
            has_enable_password: false,
            snmp: None,
            snmp_prompted: false,
            last_connected_at: None,
        }
    }
    #[test]
    fn metadata_roundtrips_through_owned_store_and_invalid_save_preserves_it() {
        let engine = crate::api::test_engine();
        let original = record();
        let id = engine
            .submit(Command::SaveConnections {
                connections: vec![original.clone()],
            })
            .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let snapshot = engine.query(&id).unwrap();
            if snapshot.state == TaskState::Completed {
                break;
            }
            assert!(
                !matches!(
                    snapshot.state,
                    TaskState::Failed | TaskState::Cancelled | TaskState::Unknown
                ),
                "{snapshot:?}"
            );
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let mut invalid = original.clone();
        invalid.host = "localhost;touch".into();
        assert_eq!(
            engine
                .submit(Command::SaveConnections {
                    connections: vec![invalid]
                })
                .unwrap_err()
                .code,
            ErrorCode::InvalidInput
        );
        assert_eq!(
            engine
                .submit(Command::SaveConnections {
                    connections: vec![original.clone(), original.clone()]
                })
                .unwrap_err()
                .code,
            ErrorCode::InvalidInput
        );
        let QueryResponse::Connections { connections } =
            engine.query_request(Query::LoadConnections).unwrap()
        else {
            panic!("wrong result")
        };
        assert_eq!(connections, vec![original.clone()]);
        let mut json = serde_json::to_value(original).unwrap();
        json["password"] = serde_json::json!("forbidden");
        assert!(serde_json::from_value::<ConnectionRecord>(json).is_err());
    }
    #[test]
    fn test_connection_request_skips_secrets_in_serialization_and_validates_inputs() {
        let req = ConnectionTestRequest {
            connection: record(),
            password: Some("ephemeral-secret".into()),
            enable_password: Some("ephemeral-enable".into()),
            timeout_seconds: 15,
        };
        let serialized = serde_json::to_string(&Command::TestConnection {
            request: req.clone(),
        })
        .unwrap();
        assert!(!serialized.contains("ephemeral-") && !serialized.contains("password"));
        assert!(req.validate().is_ok());

        let mut bad_id = req.clone();
        bad_id.connection.id = "not-a-uuid".into();
        assert_eq!(bad_id.validate().unwrap_err().code, ErrorCode::InvalidInput);

        let mut bad_host = req.clone();
        bad_host.connection.host = "192.0.2.1;id".into();
        assert_eq!(
            bad_host.validate().unwrap_err().code,
            ErrorCode::InvalidInput
        );

        let mut bad_timeout = req.clone();
        bad_timeout.timeout_seconds = 0;
        assert_eq!(
            bad_timeout.validate().unwrap_err().code,
            ErrorCode::InvalidInput
        );
        bad_timeout.timeout_seconds = 61;
        assert_eq!(
            bad_timeout.validate().unwrap_err().code,
            ErrorCode::InvalidInput
        );
    }

    #[test]
    fn console_validation_requires_serial_device_path_with_console_message() {
        let mut console = record();
        console.connection_type = Some("Console".into());

        console.host = String::new();
        let issue = console.issue().expect("empty console host should fail");
        assert_eq!(issue.code, ConnectionIssueCode::Host);
        assert!(issue.message.contains("シリアルデバイス"));
        assert!(!issue.message.contains("IP アドレス"));

        console.host = "192.0.2.1".into();
        let issue = console.issue().expect("IP host should fail for console");
        assert_eq!(issue.code, ConnectionIssueCode::Host);
        assert!(issue.message.contains("シリアルデバイス"));

        console.host = "/dev/../etc/passwd".into();
        let issue = console.issue().expect("traversal path should fail");
        assert_eq!(issue.code, ConnectionIssueCode::Host);
        assert!(issue.message.contains("シリアルデバイス"));

        console.host = "/dev/tty.usbserial-0001".into();
        assert!(console.issue().is_none());
    }
}
