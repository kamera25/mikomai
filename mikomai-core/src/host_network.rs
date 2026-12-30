//! Host-network observations. OS commands belong to infrastructure implementations.
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum RouteScope {
    Default,
    Destination,
    Table,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum HostNetworkRequest {
    Neighbors,
    Routes {
        scope: RouteScope,
        destination: Option<String>,
    },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HostNetworkObservation {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
    pub command: String,
    pub succeeded: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub enum HostNetworkError {
    InvalidInput(String),
    Unavailable(String),
    Unsupported,
}
impl std::fmt::Display for HostNetworkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidInput(message) | Self::Unavailable(message) => write!(f, "{message}"),
            Self::Unsupported => write!(
                f,
                "host network observations are unavailable on this platform"
            ),
        }
    }
}
impl std::error::Error for HostNetworkError {}
pub trait HostNetworkPort: Send + Sync {
    fn read(
        &self,
        request: &HostNetworkRequest,
    ) -> Result<HostNetworkObservation, HostNetworkError>;
    fn list_serial_ports(&self) -> Vec<String> {
        Vec::new()
    }
}
