//! Deterministic layered network bus layout engine.

use crate::{estimate_text_width, NodeKind, TopologyGraph};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct NodeBox {
    pub id: String,
    pub label: String,
    pub address: Option<String>,
    pub kind: NodeKind,
    pub color: Option<String>,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl NodeBox {
    pub fn cx(&self) -> f64 {
        self.x + self.w / 2.0
    }
    pub fn cy(&self) -> f64 {
        self.y + self.h / 2.0
    }
}

#[derive(Debug, Clone)]
pub struct BusLine {
    pub network_index: usize,
    pub label: String,
    pub address: Option<String>,
    pub color: Option<String>,
    pub x1: f64,
    pub x2: f64,
    pub y: f64,
    pub badge_w: f64,
}

#[derive(Debug, Clone)]
pub struct DropLink {
    pub x: f64,
    pub y1: f64,
    pub y2: f64,
    pub label: Option<String>,
}

#[derive(Debug, Clone)]
pub struct GroupBox {
    pub name: String,
    pub color: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone)]
pub struct Layout {
    pub width: f64,
    pub height: f64,
    pub buses: Vec<BusLine>,
    pub nodes: BTreeMap<String, NodeBox>,
    pub drops: Vec<DropLink>,
    pub groups: Vec<GroupBox>,
}

const MARGIN_X: f64 = 48.0;
const MARGIN_Y: f64 = 44.0;
const NODE_H: f64 = 56.0;
const NODE_MIN_W: f64 = 128.0;
const NODE_GAP_X: f64 = 38.0;
const TIER_GAP_Y: f64 = 112.0;
const BUS_TO_NODE_GAP: f64 = 34.0;
const BADGE_MIN_W: f64 = 132.0;
const BADGE_GAP_X: f64 = 36.0;

pub fn compute_layout(graph: &TopologyGraph) -> Layout {
    let mut node_sizes: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    for (id, node) in &graph.nodes {
        let label_w = estimate_text_width(node.display_name(), 13.0) + 46.0;
        let addr_w = node
            .address
            .as_deref()
            .map(|a| estimate_text_width(a, 10.5) + 28.0)
            .unwrap_or(0.0);
        let w = label_w.max(addr_w).max(NODE_MIN_W);
        node_sizes.insert(id.clone(), (w, NODE_H));
    }

    // Collect maximum badge width across all networks so buses line up cleanly.
    let mut max_badge_w = BADGE_MIN_W;
    for net in &graph.networks {
        let name_w = estimate_text_width(net.display_name(), 12.0) + 28.0;
        let addr_w = net
            .address
            .as_deref()
            .map(|a| estimate_text_width(a, 10.0) + 28.0)
            .unwrap_or(0.0);
        max_badge_w = max_badge_w.max(name_w).max(addr_w);
    }

    let content_x = MARGIN_X
        + if graph.networks.is_empty() {
            0.0
        } else {
            max_badge_w + BADGE_GAP_X
        };
    let title_offset = if graph.title.is_some() { 40.0 } else { 0.0 };

    // Assign a stable horizontal column slot per node so multi-homed nodes sit
    // vertically aligned between the buses they connect!
    let mut ordered_node_ids: Vec<String> = Vec::new();
    for net in &graph.networks {
        for m in &net.members {
            if !ordered_node_ids.contains(&m.node_id) {
                ordered_node_ids.push(m.node_id.clone());
            }
        }
    }
    for id in graph.nodes.keys() {
        if !ordered_node_ids.contains(id) {
            ordered_node_ids.push(id.clone());
        }
    }

    // Compute x coordinate per node slot.
    let mut node_x: BTreeMap<String, f64> = BTreeMap::new();
    let mut cursor_x = content_x;
    for id in &ordered_node_ids {
        let (w, _) = node_sizes.get(id).copied().unwrap_or((NODE_MIN_W, NODE_H));
        node_x.insert(id.clone(), cursor_x);
        cursor_x += w + NODE_GAP_X;
    }
    let bus_right = (cursor_x - NODE_GAP_X + 28.0).max(content_x + 260.0);

    // Place horizontal bus lines.
    let mut buses: Vec<BusLine> = Vec::new();
    for (idx, net) in graph.networks.iter().enumerate() {
        let y = MARGIN_Y + title_offset + (idx as f64) * (TIER_GAP_Y + NODE_H * 0.55);
        buses.push(BusLine {
            network_index: idx,
            label: net.display_name().to_owned(),
            address: net.address.clone(),
            color: net.color.clone(),
            x1: content_x - 16.0,
            x2: bus_right,
            y,
            badge_w: max_badge_w,
        });
    }

    // Place nodes:
    // - If node belongs to 1 network -> sit directly below that bus.
    // - If node belongs to 2+ networks -> sit centered vertically between first & last bus!
    // - If node belongs to 0 networks (peer-only) -> sit in bottom row.
    let mut nodes: BTreeMap<String, NodeBox> = BTreeMap::new();
    let mut drops: Vec<DropLink> = Vec::new();
    let fallback_y = MARGIN_Y
        + title_offset
        + (graph.networks.len() as f64) * (TIER_GAP_Y + NODE_H * 0.55)
        + 16.0;

    for id in &ordered_node_ids {
        let node = &graph.nodes[id];
        let (w, h) = node_sizes.get(id).copied().unwrap_or((NODE_MIN_W, NODE_H));
        let x = node_x.get(id).copied().unwrap_or(content_x);
        let nets = graph.node_networks(id);

        let y = if nets.is_empty() {
            fallback_y
        } else if nets.len() == 1 {
            buses[nets[0]].y + BUS_TO_NODE_GAP
        } else {
            let first_y = buses[nets[0]].y;
            let last_y = buses[*nets.last().unwrap_or(&nets[0])].y;
            (first_y + last_y) / 2.0 - h / 2.0
        };

        let boxed = NodeBox {
            id: id.clone(),
            label: node.display_name().to_owned(),
            address: node.address.clone(),
            kind: NodeKind::infer(id, node.display_name(), node.shape.as_deref()),
            color: node.color.clone(),
            x,
            y,
            w,
            h,
        };
        let cx = boxed.cx();
        for net_idx in nets {
            let bus_y = buses[net_idx].y;
            let member_addr = graph.networks[net_idx]
                .members
                .iter()
                .find(|m| m.node_id == *id)
                .and_then(|m| m.address.clone());
            let (y1, y2) = if bus_y <= boxed.y {
                (bus_y, boxed.y)
            } else {
                (boxed.y + boxed.h, bus_y)
            };
            drops.push(DropLink {
                x: cx,
                y1,
                y2,
                label: member_addr,
            });
        }
        nodes.insert(id.clone(), boxed);
    }

    // Compute group bounding boxes.
    let mut groups = Vec::new();
    for g in &graph.groups {
        let member_boxes: Vec<&NodeBox> = g.members.iter().filter_map(|id| nodes.get(id)).collect();
        if member_boxes.is_empty() {
            continue;
        }
        let min_x = member_boxes
            .iter()
            .map(|b| b.x)
            .fold(f64::INFINITY, f64::min)
            - 18.0;
        let min_y = member_boxes
            .iter()
            .map(|b| b.y)
            .fold(f64::INFINITY, f64::min)
            - 28.0;
        let max_x = member_boxes
            .iter()
            .map(|b| b.x + b.w)
            .fold(f64::NEG_INFINITY, f64::max)
            + 18.0;
        let max_y = member_boxes
            .iter()
            .map(|b| b.y + b.h)
            .fold(f64::NEG_INFINITY, f64::max)
            + 18.0;
        groups.push(GroupBox {
            name: g.label.clone().unwrap_or_else(|| g.name.clone()),
            color: g.color.clone().unwrap_or_else(|| "#eef4ff".into()),
            x: min_x,
            y: min_y,
            w: max_x - min_x,
            h: max_y - min_y,
        });
    }

    let max_x = nodes
        .values()
        .map(|b| b.x + b.w)
        .fold(bus_right, f64::max)
        .max(groups.iter().map(|g| g.x + g.w).fold(0.0f64, f64::max))
        + MARGIN_X;

    let max_y = nodes
        .values()
        .map(|b| b.y + b.h)
        .fold(0.0f64, f64::max)
        .max(buses.iter().map(|b| b.y + 24.0).fold(0.0f64, f64::max))
        .max(groups.iter().map(|g| g.y + g.h).fold(0.0f64, f64::max))
        + MARGIN_Y;

    Layout {
        width: max_x.max(480.0),
        height: max_y.max(240.0),
        buses,
        nodes,
        drops,
        groups,
    }
}
