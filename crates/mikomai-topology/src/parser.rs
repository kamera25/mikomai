//! Lenient parser for `nwdiag { ... }` DSL schemas.

use crate::{NetworkMembership, PeerLink, TopologyGraph, TopologyGroup, TopologyNetwork};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BlockKind {
    Root,
    Network(usize),
    Group(usize),
}

pub fn parse_nwdiag(input: &str) -> Result<TopologyGraph, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Topology schema cannot be empty".into());
    }

    let mut graph = TopologyGraph::default();
    let mut stack: Vec<BlockKind> = Vec::new();
    let mut started = false;

    for raw_line in trimmed.lines() {
        let line = strip_comments(raw_line);
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        // Split inline `{` and `}` safely outside double quotes.
        for token in split_structural_tokens(line) {
            let tok = token.trim();
            if tok.is_empty() {
                continue;
            }
            if tok == "}" {
                stack.pop();
                continue;
            }
            if let Some(header) = tok.strip_suffix('{') {
                let header = header.trim();
                if !started {
                    if header.eq_ignore_ascii_case("nwdiag") || header.starts_with("nwdiag") {
                        started = true;
                        stack.push(BlockKind::Root);
                        continue;
                    }
                    return Err(format!(
                        "Schema must start with 'nwdiag {{', got '{header}'"
                    ));
                }
                if let Some(name) = header.strip_prefix("network ") {
                    let net_id = unquote(name.trim());
                    let idx = graph.networks.len();
                    graph.networks.push(TopologyNetwork {
                        id: net_id,
                        ..Default::default()
                    });
                    stack.push(BlockKind::Network(idx));
                } else if let Some(name) = header.strip_prefix("group ") {
                    let group_name = unquote(name.trim());
                    let idx = graph.groups.len();
                    graph.groups.push(TopologyGroup {
                        name: group_name,
                        ..Default::default()
                    });
                    stack.push(BlockKind::Group(idx));
                } else if header == "group" {
                    let idx = graph.groups.len();
                    graph.groups.push(TopologyGroup {
                        name: format!("group_{}", idx + 1),
                        ..Default::default()
                    });
                    stack.push(BlockKind::Group(idx));
                } else {
                    let idx = graph.networks.len();
                    graph.networks.push(TopologyNetwork {
                        id: unquote(header),
                        ..Default::default()
                    });
                    stack.push(BlockKind::Network(idx));
                }
                continue;
            }

            if !started {
                if tok.eq_ignore_ascii_case("nwdiag") {
                    started = true;
                    continue;
                }
                return Err(format!("Unexpected token before 'nwdiag {{': {tok}"));
            }

            // Statements may be semicolon-separated on one line.
            for stmt in split_statements(tok) {
                let stmt = stmt.trim();
                if stmt.is_empty() {
                    continue;
                }
                apply_statement(&mut graph, stack.last().copied(), stmt);
            }
        }
    }

    if graph.networks.is_empty() && graph.peers.is_empty() && graph.nodes.is_empty() {
        return Err("No network blocks or nodes defined in nwdiag schema".into());
    }
    Ok(graph)
}

fn apply_statement(graph: &mut TopologyGraph, scope: Option<BlockKind>, stmt: &str) {
    // Peer link: `a -- b` (outside attribute brackets)
    if let Some((lhs, rhs)) = split_peer_link(stmt) {
        let (to, attrs) = split_node_and_attrs(rhs);
        let from_id = unquote(lhs.trim());
        let to_id = unquote(to.trim());
        if !from_id.is_empty() && !to_id.is_empty() {
            graph.ensure_node(&from_id);
            graph.ensure_node(&to_id);
            graph.peers.push(PeerLink {
                from: from_id,
                to: to_id,
                label: attrs.get("label").cloned(),
            });
        }
        return;
    }

    // Block-level property: `key = value` (no `[` attribute list before `=`)
    if !stmt.contains('[') {
        if let Some((key, value)) = stmt.split_once('=') {
            let k = key.trim().to_ascii_lowercase();
            let v = unquote(value.trim());
            match scope {
                Some(BlockKind::Network(idx)) => {
                    if let Some(net) = graph.networks.get_mut(idx) {
                        match k.as_str() {
                            "address" => net.address = Some(v),
                            "description" | "label" => net.label = Some(v),
                            "color" => net.color = Some(v),
                            _ => {}
                        }
                    }
                    return;
                }
                Some(BlockKind::Group(idx)) => {
                    if let Some(group) = graph.groups.get_mut(idx) {
                        match k.as_str() {
                            "description" | "label" => group.label = Some(v),
                            "color" => group.color = Some(v),
                            _ => {}
                        }
                    }
                    return;
                }
                Some(BlockKind::Root) | None => {
                    if k == "title" || k == "label" {
                        graph.title = Some(v);
                    }
                    return;
                }
            }
        }
    }

    // Node declaration (possibly with `[attr = "val", ...]`)
    let (node_part, attrs) = split_node_and_attrs(stmt);
    let node_id = unquote(node_part.trim());
    if node_id.is_empty()
        || matches!(
            node_id.as_str(),
            "default_node_color" | "default_network_color" | "default_group_color"
        )
    {
        return;
    }
    let node = graph.ensure_node(&node_id);
    if let Some(label) = attrs.get("label").or_else(|| attrs.get("description")) {
        node.label = Some(label.clone());
    }
    if let Some(shape) = attrs.get("shape") {
        node.shape = Some(shape.clone());
    }
    if let Some(color) = attrs.get("color") {
        node.color = Some(color.clone());
    }
    if let Some(address) = attrs.get("address") {
        if node.address.is_none() {
            node.address = Some(address.clone());
        }
    }

    match scope {
        Some(BlockKind::Network(idx)) => {
            if let Some(net) = graph.networks.get_mut(idx) {
                if !net.members.iter().any(|m| m.node_id == node_id) {
                    net.members.push(NetworkMembership {
                        node_id,
                        address: attrs.get("address").cloned(),
                        description: attrs.get("description").cloned(),
                    });
                }
            }
        }
        Some(BlockKind::Group(idx)) => {
            if let Some(group) = graph.groups.get_mut(idx) {
                if !group.members.contains(&node_id) {
                    group.members.push(node_id);
                }
            }
        }
        Some(BlockKind::Root) | None => {}
    }
}

fn split_node_and_attrs(stmt: &str) -> (&str, BTreeMap<String, String>) {
    let mut attrs = BTreeMap::new();
    let Some(open) = find_unquoted_char(stmt, '[') else {
        return (stmt, attrs);
    };
    let Some(close) = find_unquoted_char_rev(stmt, ']') else {
        return (&stmt[..open], attrs);
    };
    let name = &stmt[..open];
    if close > open {
        let inner = &stmt[open + 1..close];
        for pair in split_attr_pairs(inner) {
            if let Some((k, v)) = pair.split_once('=') {
                attrs.insert(k.trim().to_ascii_lowercase(), unquote(v.trim()));
            }
        }
    }
    (name, attrs)
}

fn split_attr_pairs(inner: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quote = false;
    let mut escape = false;
    for ch in inner.chars() {
        if in_quote {
            cur.push(ch);
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_quote = false;
            }
        } else if ch == '"' {
            in_quote = true;
            cur.push(ch);
        } else if ch == ',' || ch == ';' {
            if !cur.trim().is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

fn split_peer_link(stmt: &str) -> Option<(&str, &str)> {
    let mut in_quote = false;
    let mut bracket = 0usize;
    let bytes = stmt.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let ch = bytes[i];
        if ch == b'"' && (i == 0 || bytes[i - 1] != b'\\') {
            in_quote = !in_quote;
        } else if !in_quote {
            if ch == b'[' {
                bracket += 1;
            } else if ch == b']' {
                bracket = bracket.saturating_sub(1);
            } else if bracket == 0 && ch == b'-' && bytes.get(i + 1) == Some(&b'-') {
                return Some((&stmt[..i], &stmt[i + 2..]));
            }
        }
        i += 1;
    }
    None
}

fn strip_comments(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_quote = false;
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '"' && (i == 0 || chars[i - 1] != '\\') {
            in_quote = !in_quote;
            out.push(ch);
        } else if !in_quote && ((ch == '/' && chars.get(i + 1) == Some(&'/')) || ch == '#') {
            break;
        } else {
            out.push(ch);
        }
        i += 1;
    }
    out
}

fn split_structural_tokens(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quote = false;
    let mut escape = false;
    for ch in line.chars() {
        if in_quote {
            cur.push(ch);
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_quote = false;
            }
            continue;
        }
        match ch {
            '"' => {
                in_quote = true;
                cur.push(ch);
            }
            '{' => {
                cur.push('{');
                out.push(std::mem::take(&mut cur));
            }
            '}' => {
                if !cur.trim().is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                out.push("}".into());
            }
            _ => cur.push(ch),
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

fn split_statements(tok: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quote = false;
    let mut bracket = 0usize;
    let mut escape = false;
    for ch in tok.chars() {
        if in_quote {
            cur.push(ch);
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_quote = false;
            }
            continue;
        }
        match ch {
            '"' => {
                in_quote = true;
                cur.push(ch);
            }
            '[' => {
                bracket += 1;
                cur.push(ch);
            }
            ']' => {
                bracket = bracket.saturating_sub(1);
                cur.push(ch);
            }
            ';' if bracket == 0 => {
                if !cur.trim().is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(ch),
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

fn find_unquoted_char(s: &str, target: char) -> Option<usize> {
    let mut in_quote = false;
    let mut escape = false;
    for (i, ch) in s.char_indices() {
        if in_quote {
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_quote = false;
            }
        } else if ch == '"' {
            in_quote = true;
        } else if ch == target {
            return Some(i);
        }
    }
    None
}

fn find_unquoted_char_rev(s: &str, target: char) -> Option<usize> {
    let mut last = None;
    let mut in_quote = false;
    let mut escape = false;
    for (i, ch) in s.char_indices() {
        if in_quote {
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_quote = false;
            }
        } else if ch == '"' {
            in_quote = true;
        } else if ch == target {
            last = Some(i);
        }
    }
    last
}

fn unquote(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        trimmed[1..trimmed.len() - 1]
            .replace("\\\"", "\"")
            .replace("\\\\", "\\")
            .replace("\\n", " ")
    } else {
        trimmed.to_owned()
    }
}
