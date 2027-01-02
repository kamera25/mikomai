//! OS-independent interpretation and validation of network command output.

pub mod arp;
pub mod arp_state;
pub mod canonicalization;
pub mod cisco_config;
pub mod graph;
pub mod interface;
pub mod interface_check;
pub mod interface_state;
pub mod ndp;
pub mod packet;
pub mod route;
pub mod state;
pub mod switchport;
pub mod worker_policy;
