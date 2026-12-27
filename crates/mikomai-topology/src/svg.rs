//! Clean vector SVG serializer for laid-out network topologies.

use crate::layout::{Layout, NodeBox};
use crate::{NodeKind, TopologyGraph};
use std::fmt::Write as _;

const FONT_STACK: &str =
    "'Hiragino Sans','Yu Gothic UI','Meiryo','Noto Sans JP',system-ui,-apple-system,sans-serif";

pub fn render_svg(graph: &TopologyGraph, layout: &Layout) -> String {
    let w = layout.width.ceil() as i32;
    let h = layout.height.ceil() as i32;
    let mut s = String::with_capacity(4096);

    let _ = write!(
        s,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" font-family="{FONT_STACK}">\"##
    );
    s.push_str(
        r##"<defs><filter id="cardShadow" x="-8%" y="-8%" width="116%" height="124%"><feDropShadow dx="0" dy="1.5" stdDeviation="2" flood-color="#0f172a" flood-opacity="0.10"/></filter></defs>"##,
    );
    // Clean white rounded canvas background
    let _ = write!(
        s,
        r##"<rect x="0" y="0" width="{w}" height="{h}" rx="10" fill="#ffffff"/>\"##
    );

    // Optional diagram title
    if let Some(title) = &graph.title {
        let _ = write!(
            s,
            r##"<text x="28" y="30" font-size="16" font-weight="700" fill="#0f172a">{}</text>\"##,
            xml_escape(title)
        );
    }

    // 1. Groups (behind buses & nodes)
    for g in &layout.groups {
        let _ = write!(
            s,
            r##"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="10" fill="{}" fill-opacity="0.65" stroke="#94a3b8" stroke-dasharray="5,4" stroke-width="1.2"/>\"##,
            g.x,
            g.y,
            g.w,
            g.h,
            xml_escape(&g.color)
        );
        let _ = write!(
            s,
            r##"<text x="{:.1}" y="{:.1}" font-size="11" font-weight="600" fill="#475569">{}</text>\"##,
            g.x + 12.0,
            g.y + 17.0,
            xml_escape(&g.name)
        );
    }

    // 2. Network bus bars & subnet pill badges
    for bus in &layout.buses {
        let stroke = bus.color.as_deref().unwrap_or("#2563eb");
        let _ = write!(
            s,
            r##"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{}" stroke-width="4" stroke-linecap="round"/>\"##,
            bus.x1,
            bus.y,
            bus.x2,
            bus.y,
            xml_escape(stroke)
        );
        let badge_x = bus.x1 - bus.badge_w - 16.0;
        let badge_h = if bus.address.is_some() { 38.0 } else { 26.0 };
        let badge_y = bus.y - badge_h / 2.0;
        let _ = write!(
            s,
            r##"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="7" fill="#eff6ff" stroke="{}" stroke-width="1.4"/>\"##,
            badge_x,
            badge_y,
            bus.badge_w,
            badge_h,
            xml_escape(stroke)
        );
        if let Some(addr) = &bus.address {
            let _ = write!(
                s,
                r##"<text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="12" font-weight="700" fill="#1e3a8a">{}</text>\"##,
                badge_x + bus.badge_w / 2.0,
                badge_y + 16.0,
                xml_escape(&bus.label)
            );
            let _ = write!(
                s,
                r##"<text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="10" fill="#334155">{}</text>\"##,
                badge_x + bus.badge_w / 2.0,
                badge_y + 30.0,
                xml_escape(addr)
            );
        } else {
            let _ = write!(
                s,
                r##"<text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="12" font-weight="700" fill="#1e3a8a">{}</text>\"##,
                badge_x + bus.badge_w / 2.0,
                badge_y + 17.0,
                xml_escape(&bus.label)
            );
        }
        // Connector tick from badge to bus
        let _ = write!(
            s,
            r##"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{}" stroke-width="2"/>\"##,
            badge_x + bus.badge_w,
            bus.y,
            bus.x1,
            bus.y,
            xml_escape(stroke)
        );
    }

    // 3. Vertical drops from buses to nodes
    for drop in &layout.drops {
        let _ = write!(
            s,
            r##"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="#64748b" stroke-width="1.8"/>\"##,
            drop.x, drop.y1, drop.x, drop.y2
        );
        let dot_y = if (drop.y1 - drop.y2).abs() > 0.1 {
            drop.y1
        } else {
            drop.y2
        };
        let _ = write!(
            s,
            r##"<circle cx="{:.1}" cy="{:.1}" r="3.2" fill="#2563eb"/>"##,
            drop.x, dot_y
        );
        if let Some(addr) = &drop.label {
            let mid_y = (drop.y1 + drop.y2) / 2.0 + 3.5;
            let _ = write!(
                s,
                r##"<text x="{:.1}" y="{:.1}" font-size="9.5" fill="#475569">{}</text>\"##,
                drop.x + 6.0,
                mid_y,
                xml_escape(addr)
            );
        }
    }

    // 4. Direct peer-to-peer links
    for peer in &graph.peers {
        if let (Some(a), Some(b)) = (layout.nodes.get(&peer.from), layout.nodes.get(&peer.to)) {
            let _ = write!(
                s,
                r##"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="#475569" stroke-width="1.8" stroke-dasharray="4,3"/>\"##,
                a.cx(),
                a.cy(),
                b.cx(),
                b.cy()
            );
            if let Some(label) = &peer.label {
                let _ = write!(
                    s,
                    r##"<text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="10" fill="#334155">{}</text>\"##,
                    (a.cx() + b.cx()) / 2.0,
                    (a.cy() + b.cy()) / 2.0 - 6.0,
                    xml_escape(label)
                );
            }
        }
    }

    // 5. Device cards with role-aware crisp vector icons
    for node in layout.nodes.values() {
        draw_node(&mut s, node);
    }

    s.push_str("</svg>");
    s
}

fn draw_node(s: &mut String, node: &NodeBox) {
    let (accent, default_fill) = match node.kind {
        NodeKind::Router => ("#2563eb", "#ffffff"),
        NodeKind::Switch => ("#0d9488", "#ffffff"),
        NodeKind::Firewall => ("#dc2626", "#fef2f2"),
        NodeKind::Cloud => ("#4f46e5", "#eef2ff"),
        NodeKind::Client => ("#64748b", "#f8fafc"),
        NodeKind::Server => ("#334155", "#f8fafc"),
    };
    let fill = node.color.as_deref().unwrap_or(default_fill);
    let rx = if node.kind == NodeKind::Cloud {
        24.0
    } else {
        8.0
    };

    let _ = write!(
        s,
        r##"<g filter="url(#cardShadow)"><rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{rx:.1}" fill="{}" stroke="{accent}" stroke-width="1.6"/></g>\"##,
        node.x,
        node.y,
        node.w,
        node.h,
        xml_escape(fill)
    );

    // Role icon badge on the left
    let ix = node.x + 18.0;
    let iy = node.y + node.h / 2.0;
    draw_icon(s, node.kind, ix, iy, accent);

    let text_x = node.x + 34.0 + (node.w - 40.0) / 2.0;
    if let Some(addr) = &node.address {
        let _ = write!(
            s,
            r##"<text x="{text_x:.1}" y="{:.1}" text-anchor="middle" font-size="13" font-weight="600" fill="#0f172a">{}</text>"##,
            node.y + 25.0,
            xml_escape(&node.label)
        );
        let _ = write!(
            s,
            r##"<text x="{text_x:.1}" y="{:.1}" text-anchor="middle" font-size="10.5" fill="#475569">{}</text>"##,
            node.y + 42.0,
            xml_escape(addr)
        );
    } else {
        let _ = write!(
            s,
            r##"<text x="{text_x:.1}" y="{:.1}" text-anchor="middle" font-size="13" font-weight="600" fill="#0f172a">{}</text>"##,
            node.y + node.h / 2.0 + 4.5,
            xml_escape(&node.label)
        );
    }
}

fn draw_icon(s: &mut String, kind: NodeKind, cx: f64, cy: f64, accent: &str) {
    match kind {
        NodeKind::Router => {
            let _ = write!(
                s,
                r##"<circle cx="{cx:.1}" cy="{cy:.1}" r="10" fill="{accent}" fill-opacity="0.12" stroke="{accent}" stroke-width="1.4"/><path d="M{:.1} {cy:.1}h10M{cx:.1} {:.1}v10" stroke="{accent}" stroke-width="1.4" stroke-linecap="round"/>\"##,
                cx - 5.0,
                cy - 5.0
            );
        }
        NodeKind::Switch => {
            let _ = write!(
                s,
                r##"<rect x="{:.1}" y="{:.1}" width="20" height="14" rx="2" fill="{accent}" fill-opacity="0.12" stroke="{accent}" stroke-width="1.4"/><path d="M{:.1} {:.1}h12M{:.1} {:.1}h12" stroke="{accent}" stroke-width="1.3" stroke-linecap="round"/>\"##,
                cx - 10.0,
                cy - 7.0,
                cx - 6.0,
                cy - 2.5,
                cx - 6.0,
                cy + 2.5
            );
        }
        NodeKind::Firewall => {
            let _ = write!(
                s,
                r##"<rect x="{:.1}" y="{:.1}" width="18" height="16" rx="2" fill="{accent}" fill-opacity="0.16" stroke="{accent}" stroke-width="1.4"/><path d="M{:.1} {cy:.1}h18M{cx:.1} {:.1}v8" stroke="{accent}" stroke-width="1.2"/>\"##,
                cx - 9.0,
                cy - 8.0,
                cx - 9.0,
                cy - 8.0
            );
        }
        NodeKind::Cloud => {
            let _ = write!(
                s,
                r##"<ellipse cx="{cx:.1}" cy="{cy:.1}" rx="10" ry="7" fill="{accent}" fill-opacity="0.18" stroke="{accent}" stroke-width="1.4"/>\"##,
            );
        }
        NodeKind::Client | NodeKind::Server => {
            let _ = write!(
                s,
                r##"<rect x="{:.1}" y="{:.1}" width="16" height="18" rx="2" fill="{accent}" fill-opacity="0.12" stroke="{accent}" stroke-width="1.4"/><circle cx="{cx:.1}" cy="{:.1}" r="1.4" fill="{accent}"/>\"##,
                cx - 8.0,
                cy - 9.0,
                cy + 4.0
            );
        }
    }
}

fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}
