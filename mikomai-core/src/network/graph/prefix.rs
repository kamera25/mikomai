//! Pure IPv4/IPv6 CIDR prefix utilities and Longest Prefix Match (LPM) helpers.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::str::FromStr;

/// Canonicalized IPv4 or IPv6 CIDR prefix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct IpPrefix {
    addr: IpAddr,
    prefix_len: u8,
}

impl IpPrefix {
    /// Construct a canonical (masked) prefix. Returns `None` if `prefix_len` exceeds family width.
    pub fn new(addr: IpAddr, prefix_len: u8) -> Option<Self> {
        match addr {
            IpAddr::V4(v4) if prefix_len <= 32 => {
                let mask = if prefix_len == 0 {
                    0
                } else {
                    u32::MAX << (32 - prefix_len)
                };
                Some(Self {
                    addr: IpAddr::V4(Ipv4Addr::from(u32::from(v4) & mask)),
                    prefix_len,
                })
            }
            IpAddr::V6(v6) if prefix_len <= 128 => {
                let mask = if prefix_len == 0 {
                    0
                } else {
                    u128::MAX << (128 - prefix_len)
                };
                Some(Self {
                    addr: IpAddr::V6(Ipv6Addr::from(u128::from(v6) & mask)),
                    prefix_len,
                })
            }
            _ => None,
        }
    }

    pub fn network(&self) -> IpAddr {
        self.addr
    }

    pub fn prefix_len(&self) -> u8 {
        self.prefix_len
    }

    pub fn is_default(&self) -> bool {
        self.prefix_len == 0
    }

    pub fn is_v4(&self) -> bool {
        self.addr.is_ipv4()
    }

    pub fn is_v6(&self) -> bool {
        self.addr.is_ipv6()
    }

    /// Parse a CIDR string, `"default"`, or a host IP (treated as `/32` or `/128`).
    pub fn parse_loose(raw: &str) -> Option<Self> {
        let s = raw.trim();
        if s.eq_ignore_ascii_case("default") {
            return Self::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0);
        }
        if let Some((ip_part, len_part)) = s.split_once('/') {
            let ip: IpAddr = ip_part.trim().parse().ok()?;
            let len: u8 = len_part.trim().parse().ok()?;
            return Self::new(ip, len);
        }
        let ip: IpAddr = s.parse().ok()?;
        let len = if ip.is_ipv4() { 32 } else { 128 };
        Self::new(ip, len)
    }

    /// Parse a CIDR prefix strictly (or `"default"` -> `0.0.0.0/0`).
    pub fn parse_cidr(raw: &str) -> Option<Self> {
        let s = raw.trim();
        if s.eq_ignore_ascii_case("default") {
            return Self::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0);
        }
        let (ip_part, len_part) = s.split_once('/')?;
        let ip: IpAddr = ip_part.trim().parse().ok()?;
        let len: u8 = len_part.trim().parse().ok()?;
        Self::new(ip, len)
    }

    /// Returns true if `ip` falls inside this prefix.
    pub fn contains_ip(&self, ip: IpAddr) -> bool {
        match (self.addr, ip) {
            (IpAddr::V4(net), IpAddr::V4(target)) => {
                if self.prefix_len == 0 {
                    return true;
                }
                let mask = u32::MAX << (32 - self.prefix_len);
                (u32::from(net) & mask) == (u32::from(target) & mask)
            }
            (IpAddr::V6(net), IpAddr::V6(target)) => {
                if self.prefix_len == 0 {
                    return true;
                }
                let mask = u128::MAX << (128 - self.prefix_len);
                (u128::from(net) & mask) == (u128::from(target) & mask)
            }
            _ => false,
        }
    }

    /// Returns true if `other` is completely contained within `self` (or equal).
    pub fn covers(&self, other: &IpPrefix) -> bool {
        match (self.addr, other.addr) {
            (IpAddr::V4(_), IpAddr::V4(_)) | (IpAddr::V6(_), IpAddr::V6(_)) => {
                self.prefix_len <= other.prefix_len && self.contains_ip(other.addr)
            }
            _ => false,
        }
    }

    /// Parse an IPv4/IPv6 address with optional `/prefix` or a fallback prefix length,
    /// returning both the original host IP and the masked canonical prefix.
    pub fn parse_with_default(raw: &str, default_prefix: Option<u8>) -> Option<(IpAddr, Self)> {
        let trimmed = raw.trim();
        let (base, inline) = trimmed
            .split_once('/')
            .map_or((trimmed, None), |(a, b)| (a.trim(), Some(b.trim())));
        let ip = base.parse::<IpAddr>().ok()?;
        let bits = match inline {
            Some(p) => p.parse::<u8>().ok()?,
            None => default_prefix?,
        };
        let prefix = Self::new(ip, bits)?;
        Some((ip, prefix))
    }

    /// Canonical representative host/network IP for prefix matching.
    pub fn representative_ip(&self) -> IpAddr {
        self.addr
    }
}

impl fmt::Display for IpPrefix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.addr, self.prefix_len)
    }
}

impl FromStr for IpPrefix {
    type Err = &'static str;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse_loose(s).ok_or("invalid IP prefix")
    }
}

/// Normalize MAC address to lowercase colon-separated format (`aa:bb:cc:dd:ee:ff`).
pub fn normalize_mac(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_hexdigit() || matches!(c, ':' | '-' | '.'))
    {
        return None;
    }
    if trimmed.contains(':') || trimmed.contains('-') {
        let octets: Vec<&str> = trimmed.split([':', '-']).collect();
        if octets.len() == 6
            && octets
                .iter()
                .all(|o| (1..=2).contains(&o.len()) && o.chars().all(|c| c.is_ascii_hexdigit()))
        {
            return Some(
                octets
                    .iter()
                    .map(|o| format!("{:0>2}", o.to_ascii_lowercase()))
                    .collect::<Vec<_>>()
                    .join(":"),
            );
        }
    }
    let hex: String = trimmed
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if hex.len() != 12 {
        return None;
    }
    let bytes: Vec<&str> = (0..6).map(|i| &hex[i * 2..i * 2 + 2]).collect();
    Some(bytes.join(":"))
}

/// Strip optional `/prefix` from an IP address string and parse it.
pub fn parse_ip_strip_prefix(raw: &str) -> Option<IpAddr> {
    let trimmed = raw.split_once('/').map_or(raw, |(a, _)| a).trim();
    trimmed.parse::<IpAddr>().ok()
}
