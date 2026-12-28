use crate::error::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct UniversalRouteTable {
    pub version: String,
    pub metadata: RouteMetadata,
    pub routes: Vec<RouteEntry>,
}

impl UniversalRouteTable {
    pub fn validate(&self) -> CoreResult<()> {
        if self.version != "1.0" {
            return Err(CoreError::internal("version: invalid_version"));
        }
        self.metadata.validate()?;
        for (idx, route) in self.routes.iter().enumerate() {
            route
                .validate()
                .map_err(|err| CoreError::internal(format!("routes[{idx}].{err}")))?;
        }
        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct RouteMetadata {
    pub generated_at: String,
    pub source_device: String,
    pub os_type: String,
}

impl RouteMetadata {
    pub fn validate(&self) -> CoreResult<()> {
        if chrono::DateTime::parse_from_rfc3339(&self.generated_at).is_err() {
            return Err(CoreError::internal(
                "metadata.generated_at: invalid_iso8601",
            ));
        }
        if self.source_device.is_empty() {
            return Err(CoreError::internal(
                "metadata.source_device: must not be empty",
            ));
        }
        if self.os_type.is_empty() {
            return Err(CoreError::internal("metadata.os_type: must not be empty"));
        }
        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct RouteEntry {
    pub destination: String,
    pub gateway: String,
    pub flags: Option<String>,
    pub interface: String,
    pub metric: Option<i32>,
}

impl RouteEntry {
    pub fn validate(&self) -> CoreResult<()> {
        if self.destination.is_empty() {
            return Err(CoreError::internal("destination: must not be empty"));
        }
        if self.gateway.is_empty() {
            return Err(CoreError::internal("gateway: must not be empty"));
        }
        if self.interface.is_empty() {
            return Err(CoreError::internal("interface: must not be empty"));
        }
        if let Some(metric) = self.metric {
            if metric < 0 {
                return Err(CoreError::internal("metric: must be non-negative"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_universal_route_validation_success() {
        let yaml_content = r#"
version: "1.0"
metadata:
  generated_at: "2026-06-13T13:51:38Z"
  source_device: "Core-Router-01"
  os_type: "routeros"
routes:
  - destination: "default"
    gateway: "192.168.1.1"
    flags: "UG"
    interface: "Ethernet1"
    metric: 10
  - destination: "192.168.1.0/24"
    gateway: "link#11"
    flags: "U"
    interface: "Ethernet2"
"#;
        let parsed: UniversalRouteTable = serde_yaml::from_str(yaml_content).unwrap();
        assert!(parsed.validate().is_ok());

        assert_eq!(parsed.version, "1.0");
        assert_eq!(parsed.metadata.source_device, "Core-Router-01");
        assert_eq!(parsed.routes[0].destination, "default");
        assert_eq!(parsed.routes[0].gateway, "192.168.1.1");
        assert_eq!(parsed.routes[0].flags, Some("UG".to_string()));
        assert_eq!(parsed.routes[0].interface, "Ethernet1");
        assert_eq!(parsed.routes[0].metric, Some(10));

        assert_eq!(parsed.routes[1].destination, "192.168.1.0/24");
        assert_eq!(parsed.routes[1].gateway, "link#11");
        assert_eq!(parsed.routes[1].flags, Some("U".to_string()));
        assert_eq!(parsed.routes[1].interface, "Ethernet2");
        assert_eq!(parsed.routes[1].metric, None);
    }

    #[test]
    fn test_universal_route_validation_fail_invalid_version() {
        let yaml_content = r#"
version: "2.0"
metadata:
  generated_at: "2026-06-13T13:51:38Z"
  source_device: "Core-Router-01"
  os_type: "routeros"
routes:
  - destination: "default"
    gateway: "192.168.1.1"
    interface: "Ethernet1"
"#;
        let parsed: UniversalRouteTable = serde_yaml::from_str(yaml_content).unwrap();
        let validation_res = parsed.validate();
        assert!(validation_res.is_err());
    }

    #[test]
    fn test_universal_route_validation_fail_invalid_timestamp() {
        let yaml_content = r#"
version: "1.0"
metadata:
  generated_at: "2026-06-13 13:51:38"
  source_device: "Core-Router-01"
  os_type: "routeros"
routes:
  - destination: "default"
    gateway: "192.168.1.1"
    interface: "Ethernet1"
"#;
        let parsed: UniversalRouteTable = serde_yaml::from_str(yaml_content).unwrap();
        let validation_res = parsed.validate();
        assert!(validation_res.is_err());
    }
}
