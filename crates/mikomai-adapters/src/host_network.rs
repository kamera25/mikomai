//! Host-network command execution. Requests are a fixed capability set.
use mikomai_core::host_network::{
    HostNetworkError, HostNetworkObservation, HostNetworkPort, HostNetworkRequest, RouteScope,
};
#[derive(Default)]
pub struct SystemHostNetwork;
fn destination(value: &str) -> Result<(), HostNetworkError> {
    if value.is_empty()
        || value.starts_with('-')
        || value.len() > 255
        || !value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".:/%-".contains(c))
    {
        return Err(HostNetworkError::InvalidInput(
            "invalid route destination".into(),
        ));
    }
    Ok(())
}
#[cfg(target_os = "macos")]
fn command(request: &HostNetworkRequest) -> Result<(&'static str, Vec<String>), HostNetworkError> {
    Ok(match request {
        HostNetworkRequest::Neighbors => ("/usr/sbin/ndp", vec!["-a".into()]),
        HostNetworkRequest::Routes {
            scope,
            destination: Some(value),
        } => {
            destination(value)?;
            if matches!(scope, RouteScope::Table) {
                return Err(HostNetworkError::InvalidInput(
                    "route table request cannot specify a destination".into(),
                ));
            }
            let mut args = vec!["-n".into(), "get".into()];
            if value.contains(':') {
                args.push("-inet6".into());
            }
            args.push(value.clone());
            ("/sbin/route", args)
        }
        HostNetworkRequest::Routes {
            scope: RouteScope::Table,
            destination: None,
        } => ("/usr/sbin/netstat", vec!["-rn".into()]),
        HostNetworkRequest::Routes {
            scope: RouteScope::Default,
            destination: None,
        } => (
            "/sbin/route",
            vec!["-n".into(), "get".into(), "default".into()],
        ),
        HostNetworkRequest::Routes {
            scope: RouteScope::Destination,
            destination: None,
        } => {
            return Err(HostNetworkError::InvalidInput(
                "route destination is required".into(),
            ))
        }
    })
}
impl HostNetworkPort for SystemHostNetwork {
    fn read(
        &self,
        request: &HostNetworkRequest,
    ) -> Result<HostNetworkObservation, HostNetworkError> {
        #[cfg(target_os = "macos")]
        {
            let (path, args) = command(request)?;
            let output = std::process::Command::new(path)
                .args(&args)
                .output()
                .map_err(|e| HostNetworkError::Unavailable(e.to_string()))?;
            Ok(HostNetworkObservation {
                stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
                stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
                exit_code: output.status.code(),
                command: std::iter::once(path.to_string())
                    .chain(args)
                    .collect::<Vec<_>>()
                    .join(" "),
                succeeded: output.status.success(),
            })
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = request;
            Err(HostNetworkError::Unsupported)
        }
    }
}
#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    #[test]
    fn fixed_commands_validate_destination_and_address_family() {
        assert_eq!(
            command(&HostNetworkRequest::Neighbors).unwrap(),
            ("/usr/sbin/ndp", vec!["-a".into()])
        );
        assert_eq!(
            command(&HostNetworkRequest::Routes {
                scope: RouteScope::Destination,
                destination: Some("2001:db8::1".into())
            })
            .unwrap()
            .1,
            vec!["-n", "get", "-inet6", "2001:db8::1"]
        );
        for value in ["", "-interface", "192.0.2.1;touch", "192.0.2.1\n"] {
            assert!(matches!(
                command(&HostNetworkRequest::Routes {
                    scope: RouteScope::Destination,
                    destination: Some(value.into())
                }),
                Err(HostNetworkError::InvalidInput(_))
            ));
        }
        assert!(command(&HostNetworkRequest::Routes {
            scope: RouteScope::Destination,
            destination: None
        })
        .is_err());
    }
}
