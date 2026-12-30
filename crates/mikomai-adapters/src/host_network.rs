//! Host-network command execution. Requests are a fixed capability set.
use mikomai_core::host_network::{
    HostNetworkError, HostNetworkObservation, HostNetworkPort, HostNetworkRequest, RouteScope,
};
#[derive(Default)]
pub struct SystemHostNetwork;

/// Enumerate host serial ports (`COMn` on Windows, `/dev/cu.*` on macOS).
pub fn list_serial_ports() -> Vec<String> {
    #[cfg(target_os = "macos")]
    {
        let mut ports: Vec<String> = std::fs::read_dir("/dev")
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter(|p| p.file_name().to_string_lossy().starts_with("cu."))
            .map(|p| p.path().to_string_lossy().into_owned())
            .collect();
        ports.sort();
        ports
    }
    #[cfg(not(target_os = "macos"))]
    {
        let mut ports: Vec<String> = serialport::available_ports()
            .into_iter()
            .flatten()
            .map(|p| p.port_name)
            .collect();
        ports.sort();
        ports
    }
}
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
        #[cfg(target_os = "windows")]
        {
            windows_impl::read(request)
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let _ = request;
            Err(HostNetworkError::Unsupported)
        }
    }

    fn list_serial_ports(&self) -> Vec<String> {
        list_serial_ports()
    }
}

#[cfg(target_os = "windows")]
mod windows_impl {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    use windows::Win32::Foundation::NO_ERROR;
    use windows::Win32::NetworkManagement::IpHelper::{
        FreeMibTable, GetIpForwardTable2, GetIpNetTable2, MIB_IPFORWARD_TABLE2, MIB_IPNET_TABLE2,
    };
    use windows::Win32::Networking::WinSock::{
        NlnsDelay, NlnsIncomplete, NlnsPermanent, NlnsProbe, NlnsReachable, NlnsStale,
        NlnsUnreachable, AF_INET, AF_INET6, AF_UNSPEC, NL_NEIGHBOR_STATE, SOCKADDR_INET,
    };

    fn sockaddr_to_ip(addr: &SOCKADDR_INET) -> Option<IpAddr> {
        unsafe {
            match addr.si_family {
                AF_INET => Some(IpAddr::V4(Ipv4Addr::from(
                    addr.Ipv4.sin_addr.S_un.S_addr.to_ne_bytes(),
                ))),
                AF_INET6 => Some(IpAddr::V6(Ipv6Addr::from(addr.Ipv6.sin6_addr.u.Byte))),
                _ => None,
            }
        }
    }

    fn format_mac(bytes: &[u8], len: u32) -> String {
        let len = (len as usize).min(bytes.len());
        if len == 0 {
            return "(incomplete)".to_string();
        }
        bytes[..len]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .join(":")
    }

    fn neighbor_state_label(state: NL_NEIGHBOR_STATE) -> &'static str {
        match state {
            NlnsUnreachable => "Unreachable",
            NlnsIncomplete => "Incomplete",
            NlnsProbe => "Probe",
            NlnsDelay => "Delay",
            NlnsStale => "Stale",
            NlnsReachable => "Reachable",
            NlnsPermanent => "Permanent",
            _ => "Unknown",
        }
    }

    fn prefix_contains(network: IpAddr, prefix_len: u8, target: IpAddr) -> bool {
        match (network, target) {
            (IpAddr::V4(net), IpAddr::V4(dst)) if prefix_len <= 32 => {
                let net_u = u32::from(net);
                let dst_u = u32::from(dst);
                let mask = if prefix_len == 0 {
                    0
                } else {
                    !0u32 << (32 - prefix_len)
                };
                (net_u & mask) == (dst_u & mask)
            }
            (IpAddr::V6(net), IpAddr::V6(dst)) if prefix_len <= 128 => {
                let net_u = u128::from(net);
                let dst_u = u128::from(dst);
                let mask = if prefix_len == 0 {
                    0
                } else {
                    !0u128 << (128 - prefix_len)
                };
                (net_u & mask) == (dst_u & mask)
            }
            _ => false,
        }
    }

    fn read_neighbors() -> Result<HostNetworkObservation, HostNetworkError> {
        let mut table_ptr: *mut MIB_IPNET_TABLE2 = std::ptr::null_mut();
        let status = unsafe { GetIpNetTable2(AF_UNSPEC, &mut table_ptr) };
        if status != NO_ERROR || table_ptr.is_null() {
            return Err(HostNetworkError::Unavailable(format!(
                "GetIpNetTable2 failed with code {}",
                status.0
            )));
        }
        let mut lines = Vec::new();
        unsafe {
            let count = (*table_ptr).NumEntries as usize;
            let rows = std::slice::from_raw_parts((*table_ptr).Table.as_ptr(), count);
            for row in rows {
                let Some(ip) = sockaddr_to_ip(&row.Address) else {
                    continue;
                };
                let mac = format_mac(&row.PhysicalAddress, row.PhysicalAddressLength);
                let state = neighbor_state_label(row.State);
                lines.push(format!(
                    "{ip} at {mac} on if{} [{state}]",
                    row.InterfaceIndex
                ));
            }
            FreeMibTable(table_ptr.cast());
        }
        Ok(HostNetworkObservation {
            stdout: lines.join("\n"),
            stderr: String::new(),
            exit_code: Some(0),
            command: "iphlpapi::GetIpNetTable2(AF_UNSPEC)".to_string(),
            succeeded: true,
        })
    }

    fn read_routes(
        scope: &RouteScope,
        dest: Option<&str>,
    ) -> Result<HostNetworkObservation, HostNetworkError> {
        let parsed_target = match (scope, dest) {
            (RouteScope::Table, Some(_)) => {
                return Err(HostNetworkError::InvalidInput(
                    "route table request cannot specify a destination".into(),
                ));
            }
            (RouteScope::Destination, None) => {
                return Err(HostNetworkError::InvalidInput(
                    "route destination is required".into(),
                ));
            }
            (RouteScope::Destination, Some(value)) => {
                destination(value)?;
                value.parse::<IpAddr>().ok()
            }
            (RouteScope::Default, Some(value)) => {
                destination(value)?;
                value.parse::<IpAddr>().ok()
            }
            _ => None,
        };
        let family = match parsed_target {
            Some(IpAddr::V4(_)) => AF_INET,
            Some(IpAddr::V6(_)) => AF_INET6,
            None => AF_UNSPEC,
        };
        let mut table_ptr: *mut MIB_IPFORWARD_TABLE2 = std::ptr::null_mut();
        let status = unsafe { GetIpForwardTable2(family, &mut table_ptr) };
        if status != NO_ERROR || table_ptr.is_null() {
            return Err(HostNetworkError::Unavailable(format!(
                "GetIpForwardTable2 failed with code {}",
                status.0
            )));
        }
        let mut lines = Vec::new();
        let mut best_match: Option<(u8, u32, String)> = None;
        unsafe {
            let count = (*table_ptr).NumEntries as usize;
            let rows = std::slice::from_raw_parts((*table_ptr).Table.as_ptr(), count);
            for row in rows {
                let Some(prefix_ip) = sockaddr_to_ip(&row.DestinationPrefix.Prefix) else {
                    continue;
                };
                let prefix_len = row.DestinationPrefix.PrefixLength;
                let gateway = sockaddr_to_ip(&row.NextHop)
                    .map(|ip| ip.to_string())
                    .unwrap_or_else(|| "on-link".to_string());
                let line = format!(
                    "{prefix_ip}/{prefix_len} via {gateway} on if{} metric {}",
                    row.InterfaceIndex, row.Metric
                );
                match scope {
                    RouteScope::Table => lines.push(line),
                    RouteScope::Default => {
                        if prefix_len == 0 {
                            lines.push(line);
                        }
                    }
                    RouteScope::Destination => {
                        if let Some(target_ip) = parsed_target {
                            if prefix_contains(prefix_ip, prefix_len, target_ip) {
                                let replace = match &best_match {
                                    None => true,
                                    Some((len, metric, _)) => {
                                        prefix_len > *len
                                            || (prefix_len == *len && row.Metric < *metric)
                                    }
                                };
                                if replace {
                                    best_match = Some((prefix_len, row.Metric, line));
                                }
                            }
                        } else if let Some(raw) = dest {
                            if line.contains(raw) {
                                lines.push(line);
                            }
                        }
                    }
                }
            }
            FreeMibTable(table_ptr.cast());
        }
        if matches!(scope, RouteScope::Destination) {
            if let Some((_, _, line)) = best_match {
                lines.push(line);
            }
        }
        Ok(HostNetworkObservation {
            stdout: lines.join("\n"),
            stderr: String::new(),
            exit_code: Some(0),
            command: format!("iphlpapi::GetIpForwardTable2({:?})", family.0),
            succeeded: true,
        })
    }

    pub fn read(request: &HostNetworkRequest) -> Result<HostNetworkObservation, HostNetworkError> {
        match request {
            HostNetworkRequest::Neighbors => read_neighbors(),
            HostNetworkRequest::Routes { scope, destination } => {
                read_routes(scope, destination.as_deref())
            }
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
