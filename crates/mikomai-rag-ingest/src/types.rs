use mikomai_core::error::CoreResult;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const IR_SCHEMA_VERSION: &str = "mikomai-ir-v1";

/// Controls how much prose is retained during IR generation.
/// - `Repo`: Copyright-safe compressed mode for repository storage (`nw-docs/openconfig/`).
///   Strips original prose descriptions and retains structural concepts, command templates,
///   parameter specs, OpenConfig paths, and validation constraints.
/// - `Local`: Full-detail mode for user-supplied documents ingested via Mikomai chat.
///   Retains extracted explanations, examples, and outputs alongside OpenConfig metadata and IR constraints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum IngestMode {
    #[default]
    Repo,
    Local,
}

impl IngestMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Repo => "repo",
            Self::Local => "local",
        }
    }

    pub fn copyright_safe(self) -> bool {
        matches!(self, Self::Repo)
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "repo" | "safe" | "copyright-safe" | "copyright_safe" | "compressed" => {
                Some(Self::Repo)
            }
            "local" | "full" | "raw" | "chat" => Some(Self::Local),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Vendor {
    CiscoIos,
    FurukawaFitelnet,
    Yamaha,
    NecIx,
    Generic,
}

impl Vendor {
    pub fn as_brand(self) -> &'static str {
        match self {
            Self::CiscoIos => "cisco_ios",
            Self::FurukawaFitelnet => "furukawa_fitelnet",
            Self::Yamaha => "yamaha",
            Self::NecIx => "nec_ix",
            Self::Generic => "generic",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::CiscoIos => "Cisco IOS / IOS-XE",
            Self::FurukawaFitelnet => "Furukawa Fitelnet",
            Self::Yamaha => "Yamaha RTX",
            Self::NecIx => "NEC UNIVERGE IX",
            Self::Generic => "Generic",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        let normalized = value
            .trim()
            .to_ascii_lowercase()
            .replace([' ', '-', '/'], "_");
        match normalized.as_str() {
            "cisco" | "cisco_ios" | "cisco_xe" | "cisco_ios_xe" | "ios" | "ios_xe" | "catalyst" => {
                Some(Self::CiscoIos)
            }
            "fitelnet" | "furukawa" | "furukawa_fitelnet" | "f220" | "fx201" | "fx310" => {
                Some(Self::FurukawaFitelnet)
            }
            "yamaha" | "yamaha_rtx" | "rtx" | "rtx1210" | "rtx1300" | "rtx830" => {
                Some(Self::Yamaha)
            }
            "nec" | "nec_ix" | "univerge_ix" | "ix" | "ix2000" | "ix3000" | "ix2107" | "ix2215"
            | "ix2235" | "ix2310" | "ix3315" | "ix2207" | "ix2106" | "ix2105" | "ix2015"
            | "ix3110" | "ix3215" | "ix3010" => Some(Self::NecIx),
            "generic" | "common" | "vendor_neutral" => Some(Self::Generic),
            _ => None,
        }
    }

    pub fn infer_from_text(text: &str) -> Self {
        let lower = text.to_ascii_lowercase();
        let head: String = lower.chars().take(4000).collect();

        let score_vendor = |strong: &[&str], weak: &[&str]| -> usize {
            let mut score = 0usize;
            for kw in strong {
                if head.contains(kw) {
                    score += 10;
                }
                if lower.contains(kw) {
                    score += 4;
                }
            }
            for kw in weak {
                if lower.contains(kw) {
                    score += 1;
                }
            }
            score
        };

        let fitelnet_hits = score_vendor(
            &["fitelnet", "furukawa", "f220", "f221", "fx201", "fx310"],
            &["gigaethernet", "channel-group"],
        );
        let yamaha_hits = score_vendor(
            &[
                "yamaha",
                "ヤマハルーター",
                "rtx1210",
                "rtx1220",
                "rtx1300",
                "rtx830",
                "rtx840",
                "rtx3510",
                "vrx",
                "nvr510",
            ],
            &[
                "rtx",
                "lan1",
                "ip route default gateway",
                "ip lan1 address",
                "nat descriptor",
                "show config",
                "show status lan",
            ],
        );
        let cisco_hits = score_vendor(
            &["cisco", "ios-xe", "ios xe", "catalyst"],
            &[
                "switchport",
                "show running-config",
                "show ip interface brief",
                "configure terminal",
                "no shutdown",
            ],
        );
        let nec_ix_hits = score_vendor(
            &[
                "univerge ix",
                "ix2000",
                "ix3000",
                "ix2107",
                "ix2215",
                "ix2235",
                "ix2310",
                "ix3315",
                "ix2207",
                "ix2106",
                "ix3110",
                "netmeister",
            ],
            &[
                "svintr-config",
                "enable-config",
                "gigaethernet0.0",
                "proxy-arp",
            ],
        );
        let best = [
            (Self::FurukawaFitelnet, fitelnet_hits),
            (Self::Yamaha, yamaha_hits),
            (Self::NecIx, nec_ix_hits),
            (Self::CiscoIos, cisco_hits),
        ]
        .into_iter()
        .max_by_key(|(_, score)| *score);
        match best {
            Some((vendor, score)) if score > 0 => vendor,
            _ => Self::Generic,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceFormat {
    Pdf,
    Html,
    Markdown,
    PlainText,
}

impl SourceFormat {
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.trim_start_matches('.').to_ascii_lowercase().as_str() {
            "pdf" => Some(Self::Pdf),
            "html" | "htm" => Some(Self::Html),
            "md" | "markdown" => Some(Self::Markdown),
            "txt" | "text" | "log" => Some(Self::PlainText),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Html => "html",
            Self::Markdown => "markdown",
            Self::PlainText => "text",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConstraintKind {
    ConflictsWith,
    Requires,
    NonFunctionalWhen,
    ParamRange,
    ParamPattern,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ValidationSeverity {
    #[default]
    Error,
    Warning,
}

/// Structured constraint rule embedded in vendor IR documents and consumed by
/// both local LLMs and the deterministic Rust validator.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IrConstraint {
    pub id: String,
    pub kind: ConstraintKind,
    #[serde(default)]
    pub severity: ValidationSeverity,
    /// Regex or literal command pattern that triggers this constraint rule.
    pub when: String,
    /// Target pattern (for `conflicts_with` / `requires` / `non_functional_when` / `param_pattern`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// Numeric bounds for `param_range` (applied to capture group 1 of `when`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<i64>,
    /// Optional model/OS regex scope where this constraint applies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope_model: Option<String>,
    /// Concise concept-level rationale (no copied manual sentences in `repo` mode).
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IrParameter {
    pub name: String,
    #[serde(rename = "type", default = "default_param_type")]
    pub param_type: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub example: Option<String>,
}

fn default_param_type() -> String {
    "string".to_owned()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IrCommand {
    pub name: String,
    #[serde(default)]
    pub mode: String,
    pub template: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concept: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parameters: Vec<IrParameter>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum IrDocType {
    OpenconfigIndex,
    #[default]
    VendorIr,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IrFrontmatter {
    pub schema: String,
    pub doc_type: IrDocType,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub brand: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub os_version: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub target_model: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub domain: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub category: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub command_type: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub openconfig_paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub yang_modules: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_index: Option<String>,
    /// Vendor key (`cisco_ios`, `furukawa_fitelnet`, `yamaha`, `nec_ix`, `generic`) -> relative paths.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub children: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub ingest_mode: IngestMode,
    #[serde(default)]
    pub copyright_safe: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source_sha256: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parameters: Vec<IrParameter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub constraints: Vec<IrConstraint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IrDocument {
    pub frontmatter: IrFrontmatter,
    pub title: String,
    pub concepts: Vec<String>,
    pub commands: Vec<IrCommand>,
    /// Full body text retained only in `IngestMode::Local` (empty in `Repo` mode).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detailed_body: String,
    /// Relative path inside output root (e.g. `openconfig/vlan/vendor/cisco_ios.md`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub relative_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationIssue {
    pub rule_id: String,
    pub severity: ValidationSeverity,
    pub kind: ConstraintKind,
    pub brand: String,
    pub source_path: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_number: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationReport {
    pub valid: bool,
    pub vendor: String,
    pub rules_evaluated: usize,
    pub errors: usize,
    pub warnings: usize,
    pub issues: Vec<ValidationIssue>,
}

impl ValidationReport {
    pub fn format_markdown(&self) -> String {
        if self.issues.is_empty() {
            return format!(
                "IR制約バリデーション: 問題なし（ベンダー: {}, 評価ルール数: {}）",
                self.vendor, self.rules_evaluated
            );
        }
        let mut out = format!(
            "IR制約バリデーション結果（ベンダー: {}, エラー: {}, 警告: {}, 評価ルール数: {}）\n",
            self.vendor, self.errors, self.warnings, self.rules_evaluated
        );
        for issue in &self.issues {
            let icon = match issue.severity {
                ValidationSeverity::Error => "[ERROR]",
                ValidationSeverity::Warning => "[WARN]",
            };
            let loc = issue
                .line_number
                .map(|n| format!(" (L{n})"))
                .unwrap_or_default();
            out.push_str(&format!(
                "- {icon} `{}`{loc}: {}\n",
                issue.rule_id, issue.message
            ));
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LintSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LintIssue {
    pub severity: LintSeverity,
    pub path: String,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LintReport {
    pub ok: bool,
    pub files_checked: usize,
    pub errors: usize,
    pub warnings: usize,
    pub issues: Vec<LintIssue>,
}

/// Optional Stage-2 enrichment hook for local LLM assistance (OpenConfig path
/// inference and constraint structuring). Callers pass `None` when offline or
/// when no model is loaded; Stage-1 deterministic parsing still completes cleanly.
pub trait IrEnricher: Send + Sync {
    fn enrich(&self, draft: &mut IrDocument, raw_excerpt: &str) -> CoreResult<()>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedSection {
    pub title: String,
    pub start_page: usize,
    pub end_page: usize,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedDocument {
    pub format: SourceFormat,
    pub source_name: String,
    pub source_sha256: String,
    pub title: String,
    pub pages: usize,
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<ExtractedSection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngestSummary {
    pub source_name: String,
    pub format: SourceFormat,
    pub mode: IngestMode,
    pub vendor: String,
    pub domain: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub domains: Vec<String>,
    pub openconfig_paths: Vec<String>,
    pub command_count: usize,
    pub constraint_count: usize,
    pub written_files: Vec<String>,
    pub index_updated: Option<String>,
}
