//! Single-device port accommodation diagram catalog and pure-Rust SVG renderer.
//!
//! Layout templates (e.g. `router_8p_2wan_1row` shared by Fujitsu Si-R G210,
//! F220, and Yamaha RTX1210/1220) are stored as structured JSON in
//! `port_layouts.json`. Users can extend or override templates and models by
//! placing a matching JSON file at `<data_dir>/port_layouts.json`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

const FONT_STACK: &str =
    "'Hiragino Sans','Yu Gothic UI','Meiryo','Noto Sans JP',system-ui,-apple-system,sans-serif";

const BUILTIN_CATALOG_JSON: &str = include_str!("port_layouts.json");

pub const COLOR_UNUSED: &str = "#8C959F";
pub const COLOR_SHUTDOWN: &str = "#374151";
pub const COLOR_USED_DEFAULT: &str = "#3B82F6";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PortKind {
    #[default]
    Rj45,
    Sfp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PortRow {
    Top,
    #[default]
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PortStatus {
    #[default]
    #[serde(alias = "unknown", alias = "inactive", alias = "none")]
    Unused,
    #[serde(alias = "active", alias = "connected")]
    Up,
    #[serde(alias = "admin_down", alias = "disabled", alias = "down")]
    Shutdown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortSlot {
    pub index: usize,
    #[serde(default)]
    pub row: PortRow,
    pub col: usize,
    #[serde(default)]
    pub kind: PortKind,
    pub default_label: String,
    #[serde(default)]
    pub group: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortLayoutTemplate {
    pub id: String,
    #[serde(default)]
    pub description: Option<String>,
    pub ports: Vec<PortSlot>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortModelEntry {
    pub id: String,
    pub vendor: String,
    pub model: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub template: String,
    #[serde(default)]
    pub port_labels: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PortCatalogFile {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub templates: Vec<PortLayoutTemplate>,
    #[serde(default)]
    pub models: Vec<PortModelEntry>,
}

fn default_schema_version() -> u32 {
    1
}

#[derive(Debug, Clone)]
pub struct PortCatalog {
    pub templates: BTreeMap<String, PortLayoutTemplate>,
    pub models: BTreeMap<String, PortModelEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortDiagramError {
    UnknownTemplate { model_id: String, template: String },
    MissingPorts,
    EmptySlots,
}

impl std::fmt::Display for PortDiagramError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownTemplate { model_id, template } => {
                write!(
                    f,
                    "Model '{model_id}' references unknown template '{template}'"
                )
            }
            Self::MissingPorts => write!(
                f,
                "未登録の機種です。ポート一覧（ports）または登録済みテンプレートを指定してください。"
            ),
            Self::EmptySlots => write!(f, "ポート情報が空です。"),
        }
    }
}

impl std::error::Error for PortDiagramError {}

impl PortCatalog {
    pub fn builtin() -> Self {
        let parsed: PortCatalogFile =
            serde_json::from_str(BUILTIN_CATALOG_JSON).expect("builtin port_layouts.json is valid");
        let mut catalog = Self {
            templates: BTreeMap::new(),
            models: BTreeMap::new(),
        };
        catalog.merge_file(parsed);
        catalog
    }

    pub fn load_with_user_file(user_path: Option<&Path>) -> Self {
        let mut catalog = Self::builtin();
        if let Some(path) = user_path {
            if let Ok(raw) = std::fs::read_to_string(path) {
                if let Ok(parsed) = serde_json::from_str::<PortCatalogFile>(&raw) {
                    catalog.merge_file(parsed);
                }
            }
        }
        catalog
    }

    pub fn merge_file(&mut self, file: PortCatalogFile) {
        for tpl in file.templates {
            self.templates.insert(tpl.id.clone(), tpl);
        }
        for model in file.models {
            self.models.insert(model.id.clone(), model);
        }
    }

    pub fn find_model(&self, query: &str) -> Option<&PortModelEntry> {
        let needle = normalize_key(query);
        if needle.is_empty() {
            return None;
        }
        // 1. Exact id / model / alias match
        for entry in self.models.values() {
            if normalize_key(&entry.id) == needle
                || normalize_key(&entry.model) == needle
                || normalize_key(&format!("{} {}", entry.vendor, entry.model)) == needle
                || entry.aliases.iter().any(|a| normalize_key(a) == needle)
            {
                return Some(entry);
            }
        }
        // 2. Substring match on model name or alias (prefer longest match)
        self.models
            .values()
            .filter(|entry| {
                let model_key = normalize_key(&entry.model);
                (!model_key.is_empty() && needle.contains(&model_key))
                    || entry.aliases.iter().any(|a| {
                        let ak = normalize_key(a);
                        !ak.is_empty() && needle.contains(&ak)
                    })
            })
            .max_by_key(|entry| normalize_key(&entry.model).len())
    }

    /// Resolve a model's physical slots, or synthesize a clean 1-row/2-row layout
    /// when the model is not yet registered in the catalog.
    pub fn resolve_slots(
        &self,
        spec: &PortDiagramSpec,
    ) -> Result<(Vec<ResolvedSlot>, Option<String>), PortDiagramError> {
        if let Some(model_name) = spec.model.as_deref() {
            if let Some(entry) = self.find_model(model_name) {
                let tpl = self.templates.get(&entry.template).ok_or_else(|| {
                    PortDiagramError::UnknownTemplate {
                        model_id: entry.id.clone(),
                        template: entry.template.clone(),
                    }
                })?;
                let mut slots = Vec::with_capacity(tpl.ports.len());
                for slot in &tpl.ports {
                    let label = entry
                        .port_labels
                        .as_ref()
                        .and_then(|labels| labels.get(slot.index))
                        .cloned()
                        .unwrap_or_else(|| slot.default_label.clone());
                    slots.push(ResolvedSlot {
                        index: slot.index,
                        row: slot.row,
                        col: slot.col,
                        kind: slot.kind,
                        label,
                    });
                }
                let display_model = format!("{} {}", entry.vendor, entry.model);
                return Ok((slots, Some(display_model)));
            }
        }
        // Also allow directly specifying a template id via `template` field.
        if let Some(tpl_id) = spec.template.as_deref() {
            if let Some(tpl) = self.templates.get(tpl_id) {
                let slots = tpl
                    .ports
                    .iter()
                    .map(|slot| ResolvedSlot {
                        index: slot.index,
                        row: slot.row,
                        col: slot.col,
                        kind: slot.kind,
                        label: slot.default_label.clone(),
                    })
                    .collect();
                return Ok((slots, spec.model.clone()));
            }
        }
        // Dynamic fallback: synthesize slots from explicit ports list.
        if spec.ports.is_empty() {
            return Err(PortDiagramError::MissingPorts);
        }
        let use_two_rows = spec.ports.len() > 10;
        let mut slots = Vec::with_capacity(spec.ports.len());
        for (i, port) in spec.ports.iter().enumerate() {
            let (row, col) = if use_two_rows {
                (
                    if i % 2 == 0 {
                        PortRow::Top
                    } else {
                        PortRow::Bottom
                    },
                    i / 2,
                )
            } else {
                (PortRow::Bottom, i)
            };
            let kind = port.kind.unwrap_or_else(|| infer_port_kind(&port.port));
            slots.push(ResolvedSlot {
                index: i,
                row,
                col,
                kind,
                label: port.port.clone(),
            });
        }
        Ok((slots, spec.model.clone()))
    }
}

#[derive(Debug, Clone)]
pub struct ResolvedSlot {
    pub index: usize,
    pub row: PortRow,
    pub col: usize,
    pub kind: PortKind,
    pub label: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PortDiagramSpec {
    #[serde(default)]
    pub hostname: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub template: Option<String>,
    #[serde(default)]
    pub ports: Vec<PortAssignment>,
    #[serde(default)]
    pub legend: Vec<LegendEntry>,
    #[serde(
        default,
        alias = "remarks",
        alias = "note",
        alias = "remark",
        alias = "memo",
        deserialize_with = "deserialize_string_or_vec"
    )]
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PortAssignment {
    pub port: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub status: Option<PortStatus>,
    #[serde(default)]
    pub connected_to: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub kind: Option<PortKind>,
    #[serde(default, alias = "ip_address")]
    pub ip: Option<String>,
    #[serde(
        default,
        alias = "notes",
        alias = "remark",
        alias = "remarks",
        alias = "memo",
        alias = "description"
    )]
    pub note: Option<String>,
}

fn deserialize_string_or_vec<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = Option::<serde_json::Value>::deserialize(deserializer)?;
    let Some(val) = val else {
        return Ok(Vec::new());
    };
    match val {
        serde_json::Value::Null => Ok(Vec::new()),
        serde_json::Value::String(s) => Ok(s
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(ToOwned::to_owned)
            .collect()),
        serde_json::Value::Array(arr) => {
            let mut out = Vec::new();
            for item in arr {
                if let Some(s) = item.as_str() {
                    let trimmed = s.trim();
                    if !trimmed.is_empty() {
                        out.push(trimmed.to_owned());
                    }
                } else if let Some(obj) = item.as_object() {
                    let text = obj
                        .get("note")
                        .or_else(|| obj.get("remark"))
                        .or_else(|| obj.get("text"))
                        .and_then(serde_json::Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty());
                    let port = obj
                        .get("port")
                        .or_else(|| obj.get("label"))
                        .and_then(serde_json::Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty());
                    match (port, text) {
                        (Some(p), Some(t)) => out.push(format!("{p}: {t}")),
                        (None, Some(t)) => out.push(t.to_owned()),
                        _ => {}
                    }
                }
            }
            Ok(out)
        }
        _ => Err(serde::de::Error::custom(
            "notes must be a string or array of strings",
        )),
    }
}

fn format_port_remark(ip: Option<&str>, note: Option<&str>) -> Option<String> {
    let ip = ip.map(str::trim).filter(|s| !s.is_empty());
    let note = note.map(str::trim).filter(|s| !s.is_empty());
    match (ip, note) {
        (Some(ip), Some(note)) => {
            if note.contains(ip) {
                Some(note.to_string())
            } else {
                Some(format!("{ip} / {note}"))
            }
        }
        (Some(ip), None) => Some(ip.to_string()),
        (None, Some(note)) => Some(note.to_string()),
        (None, None) => None,
    }
}

fn estimate_text_px(text: &str, font_size: f64) -> f64 {
    text.chars()
        .map(|c| {
            if c.is_ascii() {
                font_size * 0.60
            } else {
                font_size * 1.05
            }
        })
        .sum()
}

fn wrap_text_by_px(text: &str, font_size: f64, max_px: f64) -> Vec<String> {
    let mut lines = Vec::new();
    for raw_line in text.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut current = String::new();
        let mut width = 0.0_f64;
        for ch in trimmed.chars() {
            let cw = if ch.is_ascii() {
                font_size * 0.60
            } else {
                font_size * 1.05
            };
            if !current.is_empty() && width + cw > max_px {
                lines.push(current);
                current = String::new();
                width = 0.0;
            }
            current.push(ch);
            width += cw;
        }
        if !current.is_empty() {
            lines.push(current);
        }
    }
    lines
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LegendEntry {
    pub label: String,
    pub color: String,
}

fn normalize_key(input: &str) -> String {
    input
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn normalize_port_match(input: &str) -> String {
    input
        .trim()
        .to_ascii_lowercase()
        .replace([' ', '_', '-', ':', '/'], "")
        .replace("gigabitethernet", "gi")
        .replace("fastethernet", "fa")
        .replace("tengigabitethernet", "te")
        .replace("port", "")
}

fn infer_port_kind(name: &str) -> PortKind {
    let lower = name.to_ascii_lowercase();
    if lower.contains("sfp") || lower.contains("xfp") || lower.contains("fiber") {
        PortKind::Sfp
    } else {
        PortKind::Rj45
    }
}

pub fn resolve_color(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let named = match trimmed.to_ascii_lowercase().as_str() {
        "blue" | "青" => Some("#3B82F6"),
        "red" | "赤" => Some("#EF4444"),
        "green" | "緑" => Some("#10B981"),
        "orange" | "橙" | "オレンジ" => Some("#F59E0B"),
        "yellow" | "黄" => Some("#EAB308"),
        "purple" | "紫" => Some("#8B5CF6"),
        "teal" | "青緑" => Some("#14B8A6"),
        "pink" | "ピンク" => Some("#EC4899"),
        "cyan" | "水色" => Some("#06B6D4"),
        "gray" | "grey" | "グレー" | "灰" => Some(COLOR_UNUSED),
        "dark_gray" | "dark_grey" | "darkgray" | "darkgrey" | "濃いグレー" | "濃灰" => {
            Some(COLOR_SHUTDOWN)
        }
        "black" | "黒" => Some("#1F2937"),
        _ => None,
    };
    if let Some(hex) = named {
        return Some(hex.to_string());
    }
    if let Some(hex) = trimmed.strip_prefix('#') {
        if (hex.len() == 3 || hex.len() == 6) && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(format!("#{hex}"));
        }
    }
    None
}

fn find_assignment_with_index<'a>(
    spec: &'a PortDiagramSpec,
    slot: &ResolvedSlot,
    all_slots: &[ResolvedSlot],
) -> Option<(usize, &'a PortAssignment)> {
    let slot_norm = normalize_port_match(&slot.label);
    let idx_1 = (slot.index + 1).to_string();
    let idx_0 = slot.index.to_string();
    if let Some((idx, exact)) = spec.ports.iter().enumerate().find(|(_, p)| {
        let p_norm = normalize_port_match(&p.port);
        p_norm == slot_norm
            || p.port.eq_ignore_ascii_case(&slot.label)
            || (p_norm == idx_1 && slot_norm == idx_1)
            || (p_norm == idx_0 && slot_norm == idx_0)
    }) {
        return Some((idx, exact));
    }
    // On compact Yamaha routers (e.g. NVR510 / RTX830), the physical WAN RJ45
    // port is reported by the OS as `LAN2` while the faceplate template labels it `WAN`.
    if slot_norm == "wan"
        && !all_slots
            .iter()
            .any(|s| normalize_port_match(&s.label) == "lan2")
    {
        if let Some((idx, lan2)) = spec
            .ports
            .iter()
            .enumerate()
            .find(|(_, p)| normalize_port_match(&p.port) == "lan2")
        {
            return Some((idx, lan2));
        }
    }
    None
}

fn find_assignment<'a>(
    spec: &'a PortDiagramSpec,
    slot: &ResolvedSlot,
    all_slots: &[ResolvedSlot],
) -> Option<&'a PortAssignment> {
    find_assignment_with_index(spec, slot, all_slots).map(|(_, assignment)| assignment)
}

pub fn render_port_diagram_svg(spec: &PortDiagramSpec) -> Result<String, PortDiagramError> {
    render_port_diagram_svg_with_catalog(spec, &PortCatalog::builtin())
}

pub fn render_port_diagram_svg_with_user_file(
    spec: &PortDiagramSpec,
    user_catalog_path: Option<&Path>,
) -> Result<String, PortDiagramError> {
    let catalog = PortCatalog::load_with_user_file(user_catalog_path);
    render_port_diagram_svg_with_catalog(spec, &catalog)
}

pub fn render_port_diagram_svg_with_catalog(
    spec: &PortDiagramSpec,
    catalog: &PortCatalog,
) -> Result<String, PortDiagramError> {
    let (slots, resolved_model) = catalog.resolve_slots(spec)?;
    if slots.is_empty() {
        return Err(PortDiagramError::EmptySlots);
    }

    let has_top = slots.iter().any(|s| s.row == PortRow::Top);
    let has_bottom = slots.iter().any(|s| s.row == PortRow::Bottom);
    let max_col = slots.iter().map(|s| s.col).max().unwrap_or(0);

    // Geometry constants
    let col_step = 56.0_f64;
    let pad_x = 40.0_f64;
    let chassis_pad_x = 24.0_f64;
    let chassis_w = (max_col as f64) * col_step + 48.0 + chassis_pad_x * 2.0;

    let icon_w = 24.0_f64;
    let icon_h = 20.0_f64;

    let title_h = 46.0_f64;
    let has_top_labels = slots.iter().any(|s| {
        s.row == PortRow::Top
            && find_assignment(spec, s, &slots)
                .and_then(|a| a.connected_to.as_deref())
                .is_some_and(|t| !t.trim().is_empty())
    });
    let has_bottom_labels = slots.iter().any(|s| {
        s.row == PortRow::Bottom
            && find_assignment(spec, s, &slots)
                .and_then(|a| a.connected_to.as_deref())
                .is_some_and(|t| !t.trim().is_empty())
    });

    let top_callout_space = if has_top_labels {
        76.0
    } else if has_top {
        24.0
    } else {
        16.0
    };
    let bottom_callout_space = if has_bottom_labels {
        76.0
    } else if has_bottom {
        24.0
    } else {
        16.0
    };
    let chassis_h = if has_top && has_bottom { 112.0 } else { 70.0 };

    let chassis_y = title_h + top_callout_space;

    // Collect effective legend entries
    let mut used_default_used = false;
    let mut used_default_unused = false;
    let mut used_default_shutdown = false;

    struct PortDraw {
        rel_cx: f64,
        cy: f64,
        row: PortRow,
        kind: PortKind,
        label: String,
        fill: String,
        connected_to: Option<String>,
        is_connected: bool,
        remark: Option<String>,
    }

    let mut matched_indices = vec![false; spec.ports.len()];
    let mut draws = Vec::with_capacity(slots.len());
    for slot in &slots {
        let matched = find_assignment_with_index(spec, slot, &slots);
        if let Some((idx, _)) = matched {
            matched_indices[idx] = true;
        }
        let assignment = matched.map(|(_, a)| a);
        let label = assignment
            .and_then(|a| a.label.clone())
            .filter(|l| !l.trim().is_empty())
            .unwrap_or_else(|| slot.label.clone());
        let connected_to = assignment
            .and_then(|a| a.connected_to.clone())
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty());
        let status = assignment
            .and_then(|a| a.status)
            .unwrap_or(if connected_to.is_some() {
                PortStatus::Up
            } else {
                PortStatus::Unused
            });
        let custom_color = assignment
            .and_then(|a| a.color.as_deref())
            .and_then(resolve_color);

        let fill = if let Some(c) = custom_color {
            c
        } else {
            match status {
                PortStatus::Shutdown => {
                    used_default_shutdown = true;
                    COLOR_SHUTDOWN.to_string()
                }
                PortStatus::Up => {
                    used_default_used = true;
                    COLOR_USED_DEFAULT.to_string()
                }
                PortStatus::Unused => {
                    used_default_unused = true;
                    COLOR_UNUSED.to_string()
                }
            }
        };
        let is_connected = connected_to.is_some() || matches!(status, PortStatus::Up);
        let kind = assignment.and_then(|a| a.kind).unwrap_or(slot.kind);
        let remark =
            assignment.and_then(|a| format_port_remark(a.ip.as_deref(), a.note.as_deref()));

        let rel_cx = chassis_pad_x + 24.0 + (slot.col as f64) * col_step;
        let cy = match (has_top, has_bottom, slot.row) {
            (true, true, PortRow::Top) => chassis_y + 24.0,
            (true, true, PortRow::Bottom) => chassis_y + chassis_h - 24.0,
            _ => chassis_y + chassis_h - 24.0,
        };

        draws.push(PortDraw {
            rel_cx,
            cy,
            row: slot.row,
            kind,
            label,
            fill,
            connected_to,
            is_connected,
            remark,
        });
    }

    struct RemarkRow {
        dot_color: Option<String>,
        prefix: Option<String>,
        text: String,
    }

    let mut raw_remarks: Vec<RemarkRow> = Vec::new();
    for p in &draws {
        if let Some(text) = &p.remark {
            raw_remarks.push(RemarkRow {
                dot_color: Some(p.fill.clone()),
                prefix: Some(p.label.clone()),
                text: text.clone(),
            });
        }
    }
    for (idx, p) in spec.ports.iter().enumerate() {
        if matched_indices[idx] {
            continue;
        }
        if let Some(text) = format_port_remark(p.ip.as_deref(), p.note.as_deref()) {
            let label = p
                .label
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(p.port.trim());
            raw_remarks.push(RemarkRow {
                dot_color: None,
                prefix: if label.is_empty() {
                    None
                } else {
                    Some(label.to_string())
                },
                text,
            });
        }
    }
    for line in &spec.notes {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            raw_remarks.push(RemarkRow {
                dot_color: None,
                prefix: None,
                text: trimmed.to_string(),
            });
        }
    }

    let remark_font_size = 10.5_f64;
    let remark_box_pad_x = 12.0_f64;
    let remark_box_pad_y = 10.0_f64;
    let remark_row_h = 18.0_f64;
    let remark_max_text_px = 520.0_f64;

    let mut remark_rows: Vec<RemarkRow> = Vec::new();
    for row in raw_remarks {
        let prefix_px = match (&row.dot_color, &row.prefix) {
            (Some(_), Some(lbl)) => 14.0 + estimate_text_px(&format!("{lbl}: "), remark_font_size),
            (None, Some(lbl)) => 12.0 + estimate_text_px(&format!("{lbl}: "), remark_font_size),
            _ => 12.0,
        };
        let available_px = (remark_max_text_px - prefix_px).max(220.0);
        let wrapped = wrap_text_by_px(&row.text, remark_font_size, available_px);
        for (i, part) in wrapped.into_iter().enumerate() {
            if i == 0 {
                remark_rows.push(RemarkRow {
                    dot_color: row.dot_color.clone(),
                    prefix: row.prefix.clone(),
                    text: part,
                });
            } else {
                remark_rows.push(RemarkRow {
                    dot_color: None,
                    prefix: None,
                    text: part,
                });
            }
        }
    }

    let mut max_remark_row_w = 0.0_f64;
    for row in &remark_rows {
        let prefix_px = match (&row.dot_color, &row.prefix) {
            (Some(_), Some(lbl)) => 14.0 + estimate_text_px(&format!("{lbl}: "), remark_font_size),
            (None, Some(lbl)) => 12.0 + estimate_text_px(&format!("{lbl}: "), remark_font_size),
            _ => 12.0,
        };
        let row_w = prefix_px + estimate_text_px(&row.text, remark_font_size);
        if row_w > max_remark_row_w {
            max_remark_row_w = row_w;
        }
    }
    let needed_remarks_w = if remark_rows.is_empty() {
        0.0
    } else {
        max_remark_row_w.max(estimate_text_px("備考", 11.0)) + remark_box_pad_x * 2.0
    };

    let mut legend_items: Vec<(String, String)> = Vec::new();
    if !spec.legend.is_empty() {
        for item in &spec.legend {
            let color =
                resolve_color(&item.color).unwrap_or_else(|| COLOR_USED_DEFAULT.to_string());
            legend_items.push((item.label.clone(), color));
        }
    }
    let ensure_legend = |items: &mut Vec<(String, String)>, label: &str, color: &str| {
        if !items.iter().any(|(_, c)| c.eq_ignore_ascii_case(color)) {
            items.push((label.to_string(), color.to_string()));
        }
    };
    if used_default_used {
        ensure_legend(&mut legend_items, "使用中", COLOR_USED_DEFAULT);
    }
    if used_default_unused {
        ensure_legend(&mut legend_items, "未使用", COLOR_UNUSED);
    }
    if used_default_shutdown {
        ensure_legend(&mut legend_items, "shutdown", COLOR_SHUTDOWN);
    }

    let total_w = (chassis_w + pad_x * 2.0)
        .max(needed_remarks_w + pad_x * 2.0)
        .max(380.0);
    let chassis_x = (total_w - chassis_w) / 2.0;

    let remarks_section_h = if remark_rows.is_empty() {
        0.0
    } else {
        let box_h = remark_box_pad_y * 2.0 + (remark_rows.len() as f64) * remark_row_h - 4.0;
        18.0 + box_h + 16.0
    };
    let legend_h = if remark_rows.is_empty() {
        if legend_items.is_empty() {
            20.0
        } else {
            44.0
        }
    } else if legend_items.is_empty() {
        10.0
    } else {
        38.0
    };
    let total_h = chassis_y + chassis_h + bottom_callout_space + legend_h + remarks_section_h;

    let mut s = String::with_capacity(6144);
    let iw = total_w.ceil() as i32;
    let ih = total_h.ceil() as i32;

    let _ = write!(
        s,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{iw}" height="{ih}" viewBox="0 0 {iw} {ih}" font-family="{FONT_STACK}">"##
    );
    let _ = write!(
        s,
        r##"<rect x="0" y="0" width="{iw}" height="{ih}" rx="10" fill="#ffffff"/>"##
    );

    // Header / title
    let heading = spec
        .title
        .as_deref()
        .or(spec.hostname.as_deref())
        .or(resolved_model.as_deref())
        .unwrap_or("ポート収容図");
    let _ = write!(
        s,
        r##"<text x="{:.1}" y="28" font-size="16" font-weight="700" fill="#0f172a">{}</text>"##,
        pad_x,
        xml_escape(heading)
    );
    if let Some(model_label) = resolved_model.as_deref() {
        if model_label != heading {
            let _ = write!(
                s,
                r##"<text x="{:.1}" y="28" text-anchor="end" font-size="11.5" font-weight="600" fill="#475569">{}</text>"##,
                total_w - pad_x,
                xml_escape(model_label)
            );
        }
    }

    // Chassis rectangle (matches reference image: crisp border + corner dots)
    let _ = write!(
        s,
        r##"<rect x="{chassis_x:.1}" y="{chassis_y:.1}" width="{chassis_w:.1}" height="{chassis_h:.1}" rx="3" fill="#ffffff" stroke="#0f172a" stroke-width="2"/>"##
    );
    for (dx, dy) in [
        (chassis_x, chassis_y),
        (chassis_x + chassis_w, chassis_y),
        (chassis_x, chassis_y + chassis_h),
        (chassis_x + chassis_w, chassis_y + chassis_h),
    ] {
        let _ = write!(
            s,
            r##"<circle cx="{dx:.1}" cy="{dy:.1}" r="2.8" fill="#0f172a"/>"##
        );
    }

    // Connection callout lines & labels (staggered vertically to minimize overlap)
    let mut top_tier = 0usize;
    let mut bottom_tier = 0usize;
    for p in &draws {
        if !p.is_connected && p.connected_to.is_none() {
            continue;
        }
        let cx = chassis_x + p.rel_cx;
        let line_color = if p.fill == COLOR_UNUSED {
            COLOR_USED_DEFAULT
        } else {
            p.fill.as_str()
        };
        let has_label = p.connected_to.is_some();
        match p.row {
            PortRow::Top => {
                let tier = if has_label {
                    let t = top_tier % 3;
                    top_tier += 1;
                    t
                } else {
                    0
                };
                let y_start = p.cy - icon_h / 2.0;
                let y_end = chassis_y - 16.0 - (tier as f64) * 18.0;
                let _ = write!(
                    s,
                    r##"<line x1="{cx:.1}" y1="{y_start:.1}" x2="{cx:.1}" y2="{y_end:.1}" stroke="{}" stroke-width="1.6"/>"##,
                    xml_escape(line_color)
                );
                if let Some(target) = &p.connected_to {
                    let _ = write!(
                        s,
                        r##"<text x="{cx:.1}" y="{:.1}" text-anchor="middle" font-size="9.5" font-weight="600" fill="#1e293b">{}</text>"##,
                        y_end - 4.0,
                        xml_escape(target)
                    );
                }
            }
            PortRow::Bottom => {
                let tier = if has_label {
                    let t = bottom_tier % 3;
                    bottom_tier += 1;
                    t
                } else {
                    0
                };
                let y_start = p.cy + icon_h / 2.0;
                let y_end = chassis_y + chassis_h + 16.0 + (tier as f64) * 18.0;
                let _ = write!(
                    s,
                    r##"<line x1="{cx:.1}" y1="{y_start:.1}" x2="{cx:.1}" y2="{y_end:.1}" stroke="{}" stroke-width="1.6"/>"##,
                    xml_escape(line_color)
                );
                if let Some(target) = &p.connected_to {
                    let _ = write!(
                        s,
                        r##"<text x="{cx:.1}" y="{:.1}" text-anchor="middle" font-size="9.5" font-weight="600" fill="#1e293b">{}</text>"##,
                        y_end + 11.0,
                        xml_escape(target)
                    );
                }
            }
        }
    }

    // Ports & port labels
    for p in &draws {
        let cx = chassis_x + p.rel_cx;
        let half_w = icon_w / 2.0;
        let half_h = icon_h / 2.0;
        match p.kind {
            PortKind::Rj45 => {
                // Outer stepped RJ45 silhouette ONLY (no inner pins).
                let step1_hw = half_w * 0.65;
                let step2_hw = half_w * 0.35;
                let body_h = icon_h * 0.60;
                let tab_h = icon_h * 0.22;
                let points = match p.row {
                    // Stepped clip pointing UP (top row, inverted orientation)
                    PortRow::Top => format!(
                        "{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}",
                        cx - step2_hw,
                        p.cy - half_h,
                        cx + step2_hw,
                        p.cy - half_h,
                        cx + step2_hw,
                        p.cy - half_h + tab_h,
                        cx + step1_hw,
                        p.cy - half_h + tab_h,
                        cx + step1_hw,
                        p.cy + half_h - body_h,
                        cx + half_w,
                        p.cy + half_h - body_h,
                        cx + half_w,
                        p.cy + half_h,
                        cx - half_w,
                        p.cy + half_h,
                        cx - half_w,
                        p.cy + half_h - body_h,
                        cx - step1_hw,
                        p.cy + half_h - body_h,
                        cx - step1_hw,
                        p.cy - half_h + tab_h,
                        cx - step2_hw,
                        p.cy - half_h + tab_h,
                    ),
                    // Stepped clip pointing DOWN (bottom row, matches reference image)
                    PortRow::Bottom => format!(
                        "{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}",
                        cx - half_w,
                        p.cy - half_h,
                        cx + half_w,
                        p.cy - half_h,
                        cx + half_w,
                        p.cy - half_h + body_h,
                        cx + step1_hw,
                        p.cy - half_h + body_h,
                        cx + step1_hw,
                        p.cy + half_h - tab_h,
                        cx + step2_hw,
                        p.cy + half_h - tab_h,
                        cx + step2_hw,
                        p.cy + half_h,
                        cx - step2_hw,
                        p.cy + half_h,
                        cx - step2_hw,
                        p.cy + half_h - tab_h,
                        cx - step1_hw,
                        p.cy + half_h - tab_h,
                        cx - step1_hw,
                        p.cy - half_h + body_h,
                        cx - half_w,
                        p.cy - half_h + body_h,
                    ),
                };
                let _ = write!(
                    s,
                    r##"<polygon points="{points}" fill="{}"/>"##,
                    xml_escape(&p.fill)
                );
            }
            PortKind::Sfp => {
                // Outer rounded rectangle ONLY (no inner pins or "100/1000 SFP" text).
                let _ = write!(
                    s,
                    r##"<rect x="{:.1}" y="{:.1}" width="{icon_w:.1}" height="{icon_h:.1}" rx="4.5" fill="{}" stroke="{}" stroke-width="1.2"/>"##,
                    cx - half_w,
                    p.cy - half_h,
                    xml_escape(&p.fill),
                    xml_escape(&p.fill)
                );
            }
        }

        let label_y = match (has_top, has_bottom, p.row) {
            (true, true, PortRow::Top) => p.cy + half_h + 13.0,
            _ => p.cy - half_h - 6.0,
        };
        let _ = write!(
            s,
            r##"<text x="{cx:.1}" y="{label_y:.1}" text-anchor="middle" font-size="9.5" font-weight="600" fill="#0f172a">{}</text>"##,
            xml_escape(&p.label)
        );
    }

    // Legend bar
    if !legend_items.is_empty() {
        let mut lx = pad_x;
        let ly = chassis_y + chassis_h + bottom_callout_space + 16.0;
        for (label, color) in legend_items {
            let _ = write!(
                s,
                r##"<rect x="{lx:.1}" y="{:.1}" width="12" height="12" rx="2.5" fill="{}"/>"##,
                ly - 9.5,
                xml_escape(&color)
            );
            let _ = write!(
                s,
                r##"<text x="{:.1}" y="{ly:.1}" font-size="11" fill="#334155">{}</text>"##,
                lx + 17.0,
                xml_escape(&label)
            );
            lx += 24.0 + (label.chars().count() as f64) * 11.5 + 16.0;
        }
    }

    // Remarks / notes section (備考)
    if !remark_rows.is_empty() {
        let remarks_top = chassis_y + chassis_h + bottom_callout_space + legend_h;
        let box_x = pad_x;
        let box_w = total_w - pad_x * 2.0;
        let box_y = remarks_top + 18.0;
        let box_h = remark_box_pad_y * 2.0 + (remark_rows.len() as f64) * remark_row_h - 4.0;

        let _ = write!(
            s,
            r##"<text x="{box_x:.1}" y="{:.1}" font-size="11" font-weight="700" fill="#0f172a">備考</text>"##,
            remarks_top + 11.0
        );
        let _ = write!(
            s,
            r##"<rect x="{box_x:.1}" y="{box_y:.1}" width="{box_w:.1}" height="{box_h:.1}" rx="6" fill="#f8fafc" stroke="#e2e8f0" stroke-width="1"/>"##
        );

        for (idx, row) in remark_rows.iter().enumerate() {
            let ry = box_y + remark_box_pad_y + 10.5 + (idx as f64) * remark_row_h;
            let text_x = box_x + remark_box_pad_x;
            if let Some(color) = &row.dot_color {
                let _ = write!(
                    s,
                    r##"<circle cx="{:.1}" cy="{:.1}" r="3.5" fill="{}"/>"##,
                    text_x + 3.5,
                    ry - 3.5,
                    xml_escape(color)
                );
            } else if row.prefix.is_some() {
                let _ = write!(
                    s,
                    r##"<text x="{text_x:.1}" y="{ry:.1}" font-size="{remark_font_size}" fill="#64748b">•</text>"##
                );
            }
            let content_x = if row.dot_color.is_some() {
                text_x + 14.0
            } else if row.prefix.is_some() {
                text_x + 12.0
            } else if !row.text.is_empty() {
                let _ = write!(
                    s,
                    r##"<text x="{text_x:.1}" y="{ry:.1}" font-size="{remark_font_size}" fill="#64748b">•</text>"##
                );
                text_x + 12.0
            } else {
                text_x
            };
            if let Some(prefix) = &row.prefix {
                let prefix_str = format!("{prefix}: ");
                let _ = write!(
                    s,
                    r##"<text x="{content_x:.1}" y="{ry:.1}" font-size="{remark_font_size}" fill="#334155"><tspan font-weight="600" fill="#0f172a">{}</tspan>{}</text>"##,
                    xml_escape(&prefix_str),
                    xml_escape(&row.text)
                );
            } else {
                let _ = write!(
                    s,
                    r##"<text x="{content_x:.1}" y="{ry:.1}" font-size="{remark_font_size}" fill="#334155">{}</text>"##,
                    xml_escape(&row.text)
                );
            }
        }
    }

    s.push_str("</svg>");
    Ok(s)
}

fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_template_resolves_f220_sir_g210_and_rtx1210() {
        let catalog = PortCatalog::builtin();
        let f220 = catalog.find_model("F220").expect("F220 should exist");
        let g210 = catalog
            .find_model("Si-R G210")
            .expect("Si-R G210 should exist");
        let rtx1210 = catalog.find_model("RTX1210").expect("RTX1210 should exist");
        assert_eq!(f220.template, g210.template);
        assert_eq!(f220.template, rtx1210.template);
        assert!(catalog.find_model("NVR510").is_some());
    }

    #[test]
    fn renders_sfp_outer_rect_shutdown_dark_gray_and_custom_fill() {
        let spec = PortDiagramSpec {
            hostname: Some("core-sw01".into()),
            title: None,
            model: Some("SWX2310-28GT".into()),
            template: None,
            ports: vec![
                PortAssignment {
                    port: "1".into(),
                    label: None,
                    status: Some(PortStatus::Up),
                    connected_to: Some("PC-01".into()),
                    color: Some("green".into()),
                    kind: None,
                    ..Default::default()
                },
                PortAssignment {
                    port: "2".into(),
                    label: None,
                    status: Some(PortStatus::Shutdown),
                    connected_to: None,
                    color: None,
                    kind: None,
                    ..Default::default()
                },
                PortAssignment {
                    port: "25".into(),
                    label: None,
                    status: Some(PortStatus::Up),
                    connected_to: Some("Uplink".into()),
                    color: Some("#8B5CF6".into()),
                    kind: None,
                    ..Default::default()
                },
            ],
            legend: vec![],
            notes: vec![],
        };
        let svg = render_port_diagram_svg(&spec).expect("svg should render");
        assert!(svg.starts_with("<svg "));
        assert!(svg.ends_with("</svg>"));
        assert!(svg.contains("core-sw01"));
        assert!(svg.contains("PC-01"));
        assert!(svg.contains("Uplink"));
        // Green custom fill, shutdown dark gray, purple SFP fill
        assert!(svg.contains("#10B981"));
        assert!(svg.contains(COLOR_SHUTDOWN));
        assert!(svg.contains("#8B5CF6"));
        // RJ45 ports use the 12-vertex stepped outer silhouette without inner pins
        let polygon_count = svg.matches("<polygon points=\"").count();
        assert!(polygon_count >= 2);
        for chunk in svg.split("<polygon points=\"").skip(1) {
            let points = chunk.split('"').next().unwrap_or("");
            assert_eq!(points.split_whitespace().count(), 12);
        }
        // SFP outer shape must NOT include literal icon text
        assert!(!svg.contains("100/1000 SFP"));
    }

    #[test]
    fn synthesizes_layout_for_unknown_model() {
        let spec = PortDiagramSpec {
            hostname: Some("custom-box".into()),
            title: None,
            model: Some("UNKNOWN-XYZ-999".into()),
            template: None,
            ports: vec![
                PortAssignment {
                    port: "eth0".into(),
                    label: None,
                    status: Some(PortStatus::Up),
                    connected_to: Some("WAN".into()),
                    color: None,
                    kind: None,
                    ..Default::default()
                },
                PortAssignment {
                    port: "sfp0".into(),
                    label: None,
                    status: Some(PortStatus::Unused),
                    connected_to: None,
                    color: None,
                    kind: None,
                    ..Default::default()
                },
            ],
            legend: vec![],
            notes: vec![],
        };
        let svg = render_port_diagram_svg(&spec).expect("dynamic fallback should render");
        assert!(svg.contains("eth0"));
        assert!(svg.contains("sfp0"));
        assert!(svg.contains(COLOR_USED_DEFAULT));
        assert!(svg.contains(COLOR_UNUSED));
    }

    #[test]
    fn merges_user_catalog_override() {
        let mut catalog = PortCatalog::builtin();
        let custom: PortCatalogFile = serde_json::from_str(
            r#"{
              "schema_version": 1,
              "templates": [],
              "models": [
                {
                  "id": "custom-gw",
                  "vendor": "Acme",
                  "model": "AC-100",
                  "aliases": ["ac100"],
                  "template": "router_5p_1row"
                }
              ]
            }"#,
        )
        .unwrap();
        catalog.merge_file(custom);
        assert!(catalog.find_model("ac100").is_some());
    }

    #[test]
    fn renders_per_port_and_diagram_remarks_in_notes_box() {
        let spec: PortDiagramSpec = serde_json::from_str(
            r#"{
              "hostname": "NakaokuGW",
              "model": "NVR510",
              "ports": [
                {
                  "port": "LAN1-1",
                  "status": "up",
                  "connected_to": "SW-01",
                  "ip": "192.168.50.1/24",
                  "remark": "Nakaoku Home Lan"
                },
                {
                  "port": "LAN2",
                  "status": "up",
                  "ip_address": "124.245.62.138/30 (DHCP)",
                  "note": "So-net IPoE"
                }
              ],
              "remarks": "保守窓口: 平日9-17時\nラック2U設置"
            }"#,
        )
        .expect("spec with remarks should deserialize");
        let svg = render_port_diagram_svg(&spec).expect("svg should render");
        assert!(svg.contains("備考"), "SVG should include 備考 header");
        assert!(svg.contains("LAN1-1: "), "SVG should include port prefix");
        assert!(svg.contains("192.168.50.1/24 / Nakaoku Home Lan"));
        assert!(svg.contains("WAN: "));
        assert!(svg.contains("124.245.62.138/30 (DHCP) / So-net IPoE"));
        assert!(svg.contains("保守窓口: 平日9-17時"));
        assert!(svg.contains("ラック2U設置"));
    }

    #[test]
    fn deserializes_canonical_interface_status_aliases() {
        let spec: PortDiagramSpec = serde_json::from_str(
            r#"{
              "hostname": "NakaokuGW",
              "model": "NVR510",
              "ports": [
                {"port": "LAN1-1", "status": "active"},
                {"port": "WAN1", "status": "unknown"},
                {"port": "LAN1-2", "status": "down"}
              ]
            }"#,
        )
        .expect("canonical status aliases should deserialize");
        assert_eq!(spec.ports[0].status, Some(PortStatus::Up));
        assert_eq!(spec.ports[1].status, Some(PortStatus::Unused));
        assert_eq!(spec.ports[2].status, Some(PortStatus::Shutdown));
    }

    #[test]
    fn appends_missing_used_default_status_to_custom_legend() {
        let spec: PortDiagramSpec = serde_json::from_str(
            r#"{
              "hostname": "NakaokuGW",
              "model": "NVR510",
              "ports": [
                {"port": "LAN1-1", "status": "up"},
                {"port": "LAN1-2", "status": "shutdown"},
                {"port": "WAN", "status": "up"}
              ],
              "legend": [{"label": "up", "color": "blue"}]
            }"#,
        )
        .unwrap();
        let svg = render_port_diagram_svg(&spec).expect("svg should render");
        assert!(svg.contains(">up</text>"));
        assert!(svg.contains(">shutdown</text>"));
    }
}
