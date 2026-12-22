// Device connection, credential update, and connection-test contracts.
#[derive(uniffi::Record)]
pub struct ConnectionRecord {
    pub id: String,
    pub source_id: Option<String>,
    pub name: String,
    pub host: String,
    pub port: String,
    pub connection_type: Option<String>,
    pub username: String,
    pub device_type: String,
    pub has_password: bool,
    pub has_enable_password: bool,
}
impl From<ConnectionRecord> for mikomai_app::connections::ConnectionRecord {
    fn from(v: ConnectionRecord) -> Self {
        Self {
            id: v.id,
            source_id: v.source_id,
            name: v.name,
            host: v.host,
            port: v.port,
            connection_type: v.connection_type,
            username: v.username,
            device_type: v.device_type,
            has_password: v.has_password,
            has_enable_password: v.has_enable_password,
        }
    }
}
impl From<mikomai_app::connections::ConnectionRecord> for ConnectionRecord {
    fn from(v: mikomai_app::connections::ConnectionRecord) -> Self {
        Self {
            id: v.id,
            source_id: v.source_id,
            name: v.name,
            host: v.host,
            port: v.port,
            connection_type: v.connection_type,
            username: v.username,
            device_type: v.device_type,
            has_password: v.has_password,
            has_enable_password: v.has_enable_password,
        }
    }
}
#[derive(uniffi::Enum)]
pub enum ConnectionIssueCode {
    Name,
    Host,
    Port,
    Username,
    DeviceType,
}
impl From<mikomai_app::connections::ConnectionIssueCode> for ConnectionIssueCode {
    fn from(v: mikomai_app::connections::ConnectionIssueCode) -> Self {
        use mikomai_app::connections::ConnectionIssueCode as V;
        match v {
            V::Name => Self::Name,
            V::Host => Self::Host,
            V::Port => Self::Port,
            V::Username => Self::Username,
            V::DeviceType => Self::DeviceType,
        }
    }
}
#[derive(uniffi::Record)]
pub struct ConnectionIssue {
    pub code: ConnectionIssueCode,
    pub message: String,
}
impl From<mikomai_app::connections::ConnectionIssue> for ConnectionIssue {
    fn from(v: mikomai_app::connections::ConnectionIssue) -> Self {
        Self {
            code: v.code.into(),
            message: v.message,
        }
    }
}
#[derive(uniffi::Record)]
pub struct ConnectionPolicy {
    pub issue: Option<ConnectionIssue>,
    pub default_port: String,
    pub effective_port: String,
    pub driver: String,
}
impl From<mikomai_app::connections::ConnectionPolicy> for ConnectionPolicy {
    fn from(v: mikomai_app::connections::ConnectionPolicy) -> Self {
        Self {
            issue: v.issue.map(Into::into),
            default_port: v.default_port,
            effective_port: v.effective_port,
            driver: v.driver,
        }
    }
}


#[derive(uniffi::Record)]
pub struct CredentialUpdate {
    pub connection_id: String,
    pub password: Option<String>,
    pub enable_password: Option<String>,
}
impl From<CredentialUpdate> for mikomai_app::credentials::CredentialUpdate {
    fn from(v: CredentialUpdate) -> Self {
        Self {
            connection_id: v.connection_id,
            password: v.password,
            enable_password: v.enable_password,
        }
    }
}
#[derive(uniffi::Record)]
pub struct ConnectionTestRequest {
    pub connection: ConnectionRecord,
    pub password: Option<String>,
    pub enable_password: Option<String>,
    pub timeout_seconds: u32,
}
impl From<ConnectionTestRequest> for mikomai_app::connections::ConnectionTestRequest {
    fn from(v: ConnectionTestRequest) -> Self {
        Self {
            connection: v.connection.into(),
            password: v.password,
            enable_password: v.enable_password,
            timeout_seconds: v.timeout_seconds,
        }
    }
}
