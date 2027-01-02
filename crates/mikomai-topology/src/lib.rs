//! Pure-Rust native network topology parser, deterministic layout engine, and SVG renderer.
//!
//! Replaces the Python `nwdiag` / `blockdiag` / `fontTools` pipeline with a
//! fast, zero-dependency, cross-platform SVG renderer that supports both
//! `nwdiag { ... }` DSL input and programmatic Network Twin graphs.

pub mod from_network_graph;
pub mod layout;
pub mod parser;
pub mod port_diagram;
pub mod svg;

pub use from_network_graph::{render_network_graph_svg, topology_from_network_graph};

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    Router,
    Switch,
    Firewall,
    Server,
    Cloud,
    Client,
}

impl NodeKind {
    pub fn infer(id: &str, label: &str, shape: Option<&str>) -> Self {
        let hint = format!("{} {} {}", shape.unwrap_or(""), id, label).to_ascii_lowercase();
        if hint.contains("cloud")
            || hint.contains("internet")
            || hint.contains("wan")
            || hint.contains("isp")
        {
            Self::Cloud
        } else if hint.contains("fw")
            || hint.contains("firewall")
            || hint.contains("utm")
            || hint.contains("forti")
            || hint.contains("palo")
        {
            Self::Firewall
        } else if hint.contains("sw")
            || hint.contains("switch")
            || hint.contains("l2")
            || hint.contains("catalyst")
            || hint.contains("ap")
        {
            Self::Switch
        } else if hint.contains("rt")
            || hint.contains("rtr")
            || hint.contains("router")
            || hint.contains("gw")
            || hint.contains("rtx")
            || hint.contains("ix")
            || hint.contains("f220")
            || hint.contains("cisco")
            || hint.contains("juniper")
        {
            Self::Router
        } else if hint.contains("pc")
            || hint.contains("client")
            || hint.contains("user")
            || hint.contains("host")
            || hint.contains("laptop")
            || hint.contains("mac")
        {
            Self::Client
        } else {
            Self::Server
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TopologyNode {
    pub id: String,
    pub label: Option<String>,
    pub address: Option<String>,
    pub shape: Option<String>,
    pub color: Option<String>,
}

impl TopologyNode {
    pub fn display_name(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.id)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NetworkMembership {
    pub node_id: String,
    pub address: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TopologyNetwork {
    pub id: String,
    pub label: Option<String>,
    pub address: Option<String>,
    pub color: Option<String>,
    pub members: Vec<NetworkMembership>,
}

impl TopologyNetwork {
    pub fn display_name(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.id)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TopologyGroup {
    pub name: String,
    pub label: Option<String>,
    pub color: Option<String>,
    pub members: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PeerLink {
    pub from: String,
    pub to: String,
    pub label: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TopologyGraph {
    pub title: Option<String>,
    pub nodes: BTreeMap<String, TopologyNode>,
    pub networks: Vec<TopologyNetwork>,
    pub groups: Vec<TopologyGroup>,
    pub peers: Vec<PeerLink>,
}

impl TopologyGraph {
    pub fn ensure_node(&mut self, id: &str) -> &mut TopologyNode {
        self.nodes
            .entry(id.to_owned())
            .or_insert_with(|| TopologyNode {
                id: id.to_owned(),
                ..Default::default()
            })
    }

    /// Return all networks a node belongs to (in definition order).
    pub fn node_networks(&self, node_id: &str) -> Vec<usize> {
        self.networks
            .iter()
            .enumerate()
            .filter(|(_, net)| net.members.iter().any(|m| m.node_id == node_id))
            .map(|(idx, _)| idx)
            .collect()
    }
}

use mikomai_core::error::{CoreError, CoreResult};

/// Validate an `nwdiag { ... }` DSL string using the canonical `mikomai-topology` parser
/// so validation and SVG rendering never drift apart.
pub fn validate_nwdiag(schema: &str) -> CoreResult<()> {
    let graph = parser::parse_nwdiag(schema)?;
    if graph.nodes.is_empty() && graph.networks.is_empty() {
        return Err(CoreError::validation(
            "nwdiag schema defines no nodes or networks",
        ));
    }
    Ok(())
}

/// Parse an `nwdiag { ... }` DSL string and render it directly to a standalone SVG.
pub fn render_nwdiag_svg(schema: &str) -> CoreResult<String> {
    let graph = parser::parse_nwdiag(schema)?;
    render_graph_svg(&graph)
}

/// Lay out a `TopologyGraph` deterministically and render it to a standalone SVG.
pub fn render_graph_svg(graph: &TopologyGraph) -> CoreResult<String> {
    let laid_out = layout::compute_layout(graph);
    let rendered = svg::render_svg(graph, &laid_out);
    if rendered.len() > 4 * 1024 * 1024 {
        return Err(CoreError::validation(
            "Rendered SVG diagram exceeds 4 MiB limit",
        ));
    }
    Ok(rendered)
}

/// Estimate visual display width in pixels for a string at `font_size` px.
/// Treats CJK / full-width characters as ~1.0em and ASCII as ~0.58em.
pub(crate) fn estimate_text_width(text: &str, font_size: f64) -> f64 {
    text.chars()
        .map(|ch| {
            if is_wide_char(ch) {
                font_size * 1.02
            } else {
                font_size * 0.58
            }
        })
        .sum()
}

fn is_wide_char(ch: char) -> bool {
    let code = ch as u32;
    (0x1100..=0x115F).contains(&code)
        || (0x2E80..=0x9FFF).contains(&code)
        || (0xAC00..=0xD7A3).contains(&code)
        || (0xF900..=0xFAFF).contains(&code)
        || (0xFE10..=0xFE6F).contains(&code)
        || (0xFF00..=0xFF60).contains(&code)
        || (0xFFE0..=0xFFE6).contains(&code)
        || (0x20000..=0x2FFFD).contains(&code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_multi_network_japanese_topology_to_valid_svg() {
        let schema = r##"
nwdiag {
  network wan {
    address = "203.0.113.0/24";
    inet [label = "インターネット", shape = cloud];
    fw01 [address = "203.0.113.10"];
  }
  network dmz {
    address = "192.168.10.0/24";
    fw01 [address = "192.168.10.1"];
    web01 [label = "Webサーバ", address = "192.168.10.20"];
    core_sw01 [address = "192.168.10.2"];
  }
  network lan {
    address = "10.0.0.0/24";
    core_sw01 [address = "10.0.0.1"];
    pc01 [label = "管理端末"];
  }
  group office {
    color = "#e8f0fe";
    core_sw01;
    pc01;
  }
}
"##;
        let svg = render_nwdiag_svg(schema).unwrap();
        assert!(
            svg.starts_with("<svg "),
            "svg header missing: {}",
            &svg[..40.min(svg.len())]
        );
        assert!(svg.ends_with("</svg>"));
        assert!(svg.contains("viewBox="));
        assert!(svg.contains("インターネット"));
        assert!(svg.contains("Webサーバ"));
        assert!(svg.contains("192.168.10.0/24"));
        assert!(svg.contains("fw01"));
        assert!(svg.contains("core_sw01"));
    }

    #[test]
    fn handles_peer_links_and_xml_escaping() {
        let schema = r#"
nwdiag {
  r1 -- r2;
  network "lan<1>" {
    r1 [label = "R1 & Core"];
  }
}
"#;
        let svg = render_nwdiag_svg(schema).unwrap();
        assert!(svg.contains("R1 &amp; Core"));
        assert!(svg.contains("lan&lt;1&gt;"));
        assert!(!svg.contains("R1 & Core"));
    }

    #[test]
    fn rejects_empty_schema() {
        assert!(render_nwdiag_svg("   ").is_err());
        assert!(render_nwdiag_svg("nwdiag { }").is_err());
    }
}
