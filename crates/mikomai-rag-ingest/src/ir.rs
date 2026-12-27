//! IR generation, compression (`repo` copyright-safe vs `local` full-detail),
//! deterministic constraint extraction, and Markdown+YAML frontmatter serde.

use crate::openconfig;
use crate::types::{
    ConstraintKind, ExtractedDocument, IngestMode, IrCommand, IrConstraint, IrDocType, IrDocument,
    IrFrontmatter, IrParameter, ValidationSeverity, Vendor, IR_SCHEMA_VERSION,
};
use regex::Regex;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Convert an extracted document into a structured `IrDocument`.
pub fn build_ir_document(
    extracted: &ExtractedDocument,
    vendor_override: Option<Vendor>,
    domain_override: Option<&str>,
    mode: IngestMode,
) -> IrDocument {
    let vendor = vendor_override.unwrap_or_else(|| Vendor::infer_from_text(&extracted.text));
    let mut classification = openconfig::classify_text(&extracted.text, &extracted.title);
    if let Some(dom) = domain_override.filter(|d| !d.trim().is_empty()) {
        if let Some(entry) = openconfig::find_domain(dom) {
            classification.domain = entry.id.clone();
            classification.openconfig_paths = vec![entry.root_path.clone()];
            classification.yang_modules = entry
                .modules
                .iter()
                .take(5)
                .map(|m| m.yang_file.clone())
                .collect();
        } else {
            classification.domain = dom.trim().to_ascii_lowercase();
        }
    }

    let commands = extract_commands(&extracted.text, vendor, mode);
    let parameters = extract_parameters(&extracted.text, &commands);
    let constraints = extract_constraints(&extracted.text, &classification.domain, vendor);
    let concepts = build_concepts(&extracted.title, &classification.domain, &commands, &constraints, mode);
    let keywords = collect_keywords(&extracted.title, &classification.domain, vendor, &commands);

    let slug = slugify(&extracted.source_name);
    let doc_id = format!("{}-{}-{}", classification.domain, vendor.as_brand(), slug);
    let parent_index = format!("openconfig/{}/INDEX.md", classification.domain);
    let relative_path = format!(
        "openconfig/{}/vendor/{}_{}.md",
        classification.domain,
        vendor.as_brand(),
        slug
    );

    let detailed_body = if mode == IngestMode::Local {
        extracted.text.clone()
    } else {
        String::new()
    };

    let os_version = infer_os_version(&extracted.text, vendor);
    let target_model = infer_target_model(&extracted.text, vendor);
    let category = match classification.domain.as_str() {
        "interfaces" | "vlan" | "local-routing" | "ospf" | "bgp" | "nat" | "acl" | "qos"
        | "system" | "lacp" | "stp" | "relay-agent" | "security" => "configuration",
        "lldp" | "platform" | "telemetry" | "probes" | "oam" => "operational",
        _ => "reference",
    }
    .to_owned();

    IrDocument {
        frontmatter: IrFrontmatter {
            schema: IR_SCHEMA_VERSION.to_owned(),
            doc_type: IrDocType::VendorIr,
            id: doc_id,
            brand: vendor.as_brand().to_owned(),
            os_version,
            target_model,
            domain: classification.domain,
            category,
            command_type: if commands.is_empty() {
                "reference".to_owned()
            } else {
                "configure".to_owned()
            },
            openconfig_paths: classification.openconfig_paths,
            yang_modules: classification.yang_modules,
            parent_index: Some(parent_index),
            children: BTreeMap::new(),
            ingest_mode: mode,
            copyright_safe: mode.copyright_safe(),
            source_sha256: extracted.source_sha256.clone(),
            keywords,
            parameters,
            constraints,
        },
        title: if mode == IngestMode::Repo {
            format!(
                "{} {} IR",
                vendor.display_name(),
                slug.replace(['_', '-'], " ")
            )
        } else {
            extracted.title.clone()
        },
        concepts,
        commands,
        detailed_body,
        relative_path,
    }
}

/// Serialize an `IrDocument` into Markdown with YAML frontmatter and explicit
/// `[OpenConfig: ...]` / `[TreeLink: ...]` markers retained by `PortableRag`.
pub fn render_ir_markdown(doc: &IrDocument) -> Result<String, String> {
    let yaml = serde_yaml::to_string(&doc.frontmatter)
        .map_err(|e| format!("Failed to serialize IR frontmatter: {e}"))?;
    let mut out = String::new();
    out.push_str("---\n");
    out.push_str(yaml.trim_end());
    out.push_str("\n---\n\n");

    // Machine- and LLM-readable context markers preserved inside rag_chunk.text.
    out.push_str(&format!(
        "[Schema: {} | DocType: {} | Brand: {} | Domain: {} | Mode: {}]\n",
        doc.frontmatter.schema,
        match doc.frontmatter.doc_type {
            IrDocType::OpenconfigIndex => "openconfig_index",
            IrDocType::VendorIr => "vendor_ir",
        },
        if doc.frontmatter.brand.is_empty() {
            "vendor_neutral"
        } else {
            &doc.frontmatter.brand
        },
        doc.frontmatter.domain,
        doc.frontmatter.ingest_mode.as_str(),
    ));
    if !doc.frontmatter.openconfig_paths.is_empty() {
        out.push_str(&format!(
            "[OpenConfig: {}]\n",
            doc.frontmatter.openconfig_paths.join(", ")
        ));
    }
    if let Some(parent) = &doc.frontmatter.parent_index {
        out.push_str(&format!("[ParentIndex: {parent}]\n"));
    }
    for (brand, links) in &doc.frontmatter.children {
        for link in links {
            out.push_str(&format!("[TreeLink: brand={brand} path={link}]\n"));
        }
    }
    out.push('\n');
    out.push_str(&format!("# {}\n\n", doc.title));

    if !doc.concepts.is_empty() {
        out.push_str("## 共通概念\n");
        for concept in &doc.concepts {
            out.push_str(&format!("- {concept}\n"));
        }
        out.push('\n');
    }

    if !doc.frontmatter.parameters.is_empty() {
        out.push_str("## パラメータ制約\n");
        for p in &doc.frontmatter.parameters {
            let mut details = vec![format!("type={}", p.param_type)];
            if p.required {
                details.push("required".into());
            }
            if let (Some(min), Some(max)) = (p.min, p.max) {
                details.push(format!("range={min}..{max}"));
            }
            if let Some(pat) = &p.pattern {
                details.push(format!("pattern=`{pat}`"));
            }
            if let Some(ex) = &p.example {
                details.push(format!("example=`{ex}`"));
            }
            out.push_str(&format!("- `{}`: {}\n", p.name, details.join(", ")));
        }
        out.push('\n');
    }

    if !doc.frontmatter.constraints.is_empty() {
        out.push_str("## 制約ルール (IR Validation)\n");
        for c in &doc.frontmatter.constraints {
            let kind_str = match c.kind {
                ConstraintKind::ConflictsWith => "conflicts_with",
                ConstraintKind::Requires => "requires",
                ConstraintKind::NonFunctionalWhen => "non_functional_when",
                ConstraintKind::ParamRange => "param_range",
                ConstraintKind::ParamPattern => "param_pattern",
            };
            let sev = match c.severity {
                ValidationSeverity::Error => "error",
                ValidationSeverity::Warning => "warning",
            };
            let target = c
                .target
                .as_deref()
                .map(|t| format!(" -> `{t}`"))
                .unwrap_or_default();
            out.push_str(&format!(
                "- [{sev}] `{}` ({kind_str}): when `{}`{target} — {}\n",
                c.id, c.when, c.reason
            ));
        }
        out.push('\n');
    }

    if !doc.commands.is_empty() {
        out.push_str("## コマンドテンプレート\n");
        for cmd in &doc.commands {
            out.push_str(&format!("### {}\n", cmd.name));
            if !cmd.mode.is_empty() {
                out.push_str(&format!("- mode: `{}`\n", cmd.mode));
            }
            if let Some(concept) = &cmd.concept {
                out.push_str(&format!("- concept: {concept}\n"));
            }
            out.push_str("```config\n");
            out.push_str(cmd.template.trim());
            out.push_str("\n```\n\n");
        }
    }

    if !doc.frontmatter.children.is_empty() {
        out.push_str("## ベンダー別IRリンク\n");
        for (brand, links) in &doc.frontmatter.children {
            out.push_str(&format!("- **{brand}**:\n"));
            for link in links {
                out.push_str(&format!("  - `{link}`\n"));
            }
        }
        out.push('\n');
    }

    // In Local mode (user chat ingestion), retain the full extracted content.
    if !doc.detailed_body.trim().is_empty() {
        out.push_str("## 取り込み詳細（ローカル利用）\n");
        out.push_str(doc.detailed_body.trim());
        out.push('\n');
    }

    Ok(out)
}

/// Parse frontmatter and body from an IR Markdown file.
pub fn parse_ir_markdown(raw: &str, relative_path: &str) -> Result<IrDocument, String> {
    let normalized = raw.replace("\r\n", "\n");
    let rest = normalized
        .strip_prefix("---\n")
        .ok_or_else(|| format!("{relative_path}: missing YAML frontmatter"))?;
    let end = rest
        .find("\n---\n")
        .ok_or_else(|| format!("{relative_path}: unterminated YAML frontmatter"))?;
    let fm: IrFrontmatter = serde_yaml::from_str(&rest[..end])
        .map_err(|e| format!("{relative_path}: invalid IR frontmatter YAML ({e})"))?;
    let body = &rest[end + 5..];
    let title = body
        .lines()
        .find_map(|l| l.trim().strip_prefix("# ").map(str::trim))
        .unwrap_or(relative_path)
        .to_owned();
    Ok(IrDocument {
        frontmatter: fm,
        title,
        concepts: Vec::new(),
        commands: Vec::new(),
        detailed_body: String::new(),
        relative_path: relative_path.to_owned(),
    })
}

/// Recursively load all valid `mikomai-ir-v1` Markdown documents from `dir`.
pub fn load_ir_documents_from_dir(dir: &Path) -> Vec<IrDocument> {
    let mut files = Vec::new();
    collect_md_files(dir, &mut files);
    files.sort();
    let mut docs = Vec::new();
    for file in files {
        let Ok(raw) = fs::read_to_string(&file) else {
            continue;
        };
        if !raw.contains("mikomai-ir-v1") {
            continue;
        }
        let rel = file
            .strip_prefix(dir)
            .unwrap_or(&file)
            .to_string_lossy()
            .replace('\\', "/");
        if let Ok(doc) = parse_ir_markdown(&raw, &rel) {
            if doc.frontmatter.schema == IR_SCHEMA_VERSION {
                docs.push(doc);
            }
        }
    }
    docs
}

fn collect_md_files(path: &Path, out: &mut Vec<std::path::PathBuf>) {
    if path.is_file() {
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("md")) {
            out.push(path.to_path_buf());
        }
        return;
    }
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };
    for entry in entries.flatten() {
        collect_md_files(&entry.path(), out);
    }
}

/// Extract command blocks from fenced Markdown code blocks or CLI-like lines.
fn extract_commands(text: &str, vendor: Vendor, mode: IngestMode) -> Vec<IrCommand> {
    let mut commands = Vec::new();
    let mut in_fence = false;
    let mut buf = Vec::new();
    let mut current_heading = String::new();

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') && !in_fence {
            current_heading = trimmed.trim_start_matches('#').trim().to_owned();
            continue;
        }
        if trimmed.starts_with("```") {
            if in_fence {
                let block = buf.join("\n").trim().to_owned();
                buf.clear();
                if !block.is_empty() && looks_like_network_command(&block, vendor) {
                    let template = if mode == IngestMode::Repo {
                        anonymize_command_literals(&block)
                    } else {
                        block
                    };
                    let name = command_label(&template, &current_heading, commands.len() + 1);
                    commands.push(IrCommand {
                        name,
                        mode: infer_cli_mode(&template, vendor),
                        template,
                        concept: None,
                        parameters: Vec::new(),
                    });
                }
            }
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            buf.push(line.to_owned());
        }
    }

    // Also detect inline CLI command lines when no code fences exist (common in PDFs).
    if commands.is_empty() {
        let re_cli = Regex::new(
            r"(?i)^(?:[a-z0-9._-]+(?:\([^)]+\))?[#>]\s*)?(?:interface|switchport|vlan(?:-id)?|channel-group|ip\s+(?:address|route|nat|helper-address|lan\d+|wan\d+)|ipv6\s+|no\s+shutdown|shutdown|hostname|router\s+(?:ospf|bgp)|show\s+|access-list|permit|deny|ntp\s+|snmp|spanning-tree|logging|syslog|copy\s+running-config|save|write\s+memory|description|mtu|encapsulation|tunnel\s+|bfd\s+|lldp\s+|crypto\s+|ipsec\s+)",
        )
        .unwrap();
        let mut current = Vec::new();
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                if !current.is_empty() {
                    let block = current.join("\n");
                    current.clear();
                    let template = if mode == IngestMode::Repo {
                        anonymize_command_literals(&block)
                    } else {
                        block
                    };
                    let name = command_label(&template, "", commands.len() + 1);
                    commands.push(IrCommand {
                        name,
                        mode: infer_cli_mode(&template, vendor),
                        template,
                        concept: None,
                        parameters: Vec::new(),
                    });
                }
                continue;
            }
            if re_cli.is_match(trimmed) && trimmed.chars().count() <= 140 {
                // Strip leading prompt marker like `Router(config)#`
                let re_prompt = Regex::new(r"^[A-Za-z0-9._-]+(?:\([^)]+\))?[#>]\s*").unwrap();
                let cleaned = re_prompt.replace(trimmed, "").trim().to_owned();
                if !cleaned.is_empty() {
                    current.push(cleaned);
                }
            } else if !current.is_empty() {
                let block = current.join("\n");
                current.clear();
                let template = if mode == IngestMode::Repo {
                    anonymize_command_literals(&block)
                } else {
                    block
                };
                let name = command_label(&template, "", commands.len() + 1);
                commands.push(IrCommand {
                    name,
                    mode: infer_cli_mode(&template, vendor),
                    template,
                    concept: None,
                    parameters: Vec::new(),
                });
            }
        }
        if !current.is_empty() {
            let block = current.join("\n");
            let template = if mode == IngestMode::Repo {
                anonymize_command_literals(&block)
            } else {
                block
            };
            let name = command_label(&template, "", commands.len() + 1);
            commands.push(IrCommand {
                name,
                mode: infer_cli_mode(&template, vendor),
                template,
                concept: None,
                parameters: Vec::new(),
            });
        }
    }

    commands.truncate(40);
    commands
}

fn looks_like_network_command(block: &str, _vendor: Vendor) -> bool {
    let lower = block.to_ascii_lowercase();
    [
        "interface",
        "ip ",
        "ipv6 ",
        "vlan",
        "switchport",
        "channel-group",
        "hostname",
        "show ",
        "router ",
        "access-list",
        "nat ",
        "ntp ",
        "snmp",
        "spanning-tree",
        "shutdown",
        "mtu",
        "logging",
        "syslog",
        "save",
        "copy ",
        "tunnel",
        "lldp",
        "bfd",
        "ipsec",
        "description",
        "dhcp",
        "qos",
        "policy",
        "route-map",
        "prefix-list",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
}

/// Replace concrete example IP addresses in Repo mode with typed placeholders
/// while preserving command grammar keywords and existing `{{...}}` placeholders.
fn anonymize_command_literals(block: &str) -> String {
    let re_ip = Regex::new(r"\b(?:\d{1,3}\.){3}\d{1,3}\b").unwrap();
    let mut counter = 0usize;
    let out = re_ip.replace_all(block, |caps: &regex::Captures<'_>| {
        let val = &caps[0];
        if val.starts_with("255.") || val == "0.0.0.0" {
            "{{subnet_mask}}".to_owned()
        } else {
            counter += 1;
            if counter == 1 {
                "{{ip_address}}".to_owned()
            } else {
                format!("{{{{ip_address_{counter}}}}}")
            }
        }
    });
    out.into_owned()
}

fn command_label(template: &str, heading: &str, idx: usize) -> String {
    if !heading.is_empty() && heading.chars().count() <= 48 {
        return heading.to_owned();
    }
    let first = template.lines().next().unwrap_or("").trim();
    if !first.is_empty() && first.chars().count() <= 48 {
        first.to_owned()
    } else {
        format!("command_{idx}")
    }
}

fn infer_cli_mode(template: &str, vendor: Vendor) -> String {
    let lower = template.to_ascii_lowercase();
    if lower.starts_with("show ") {
        return "exec".into();
    }
    match vendor {
        Vendor::Yamaha => "admin_config".into(),
        Vendor::CiscoIos | Vendor::FurukawaFitelnet => {
            if lower.contains("interface ") {
                "config-if".into()
            } else if lower.contains("router ") {
                "config-router".into()
            } else {
                "config".into()
            }
        }
        Vendor::Generic => "config".into(),
    }
}

fn extract_parameters(text: &str, commands: &[IrCommand]) -> Vec<IrParameter> {
    let mut params = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let re_placeholder = Regex::new(r"\{\{([a-zA-Z0-9_]+)\}\}").unwrap();
    for cmd in commands {
        for cap in re_placeholder.captures_iter(&cmd.template) {
            let name = cap[1].to_owned();
            if !seen.insert(name.clone()) {
                continue;
            }
            let (param_type, min, max, pattern) = infer_parameter_spec(&name);
            params.push(IrParameter {
                name,
                param_type,
                required: true,
                min,
                max,
                pattern,
                example: None,
            });
        }
    }
    // Also pick up explicit VLAN / MTU range hints from raw text.
    if text.to_ascii_lowercase().contains("vlan") && seen.insert("vlan_id".into()) {
        params.push(IrParameter {
            name: "vlan_id".into(),
            param_type: "int".into(),
            required: false,
            min: Some(1),
            max: Some(4094),
            pattern: None,
            example: None,
        });
    }
    params
}

fn infer_parameter_spec(name: &str) -> (String, Option<i64>, Option<i64>, Option<String>) {
    match name {
        "vlan_id" | "access_vlan" | "native_vlan" => ("int".into(), Some(1), Some(4094), None),
        "mtu" => ("int".into(), Some(68), Some(9216), None),
        "asn" | "as_number" => ("int".into(), Some(1), Some(4294967295), None),
        "channel_group_num" => ("int".into(), Some(1), Some(4096), None),
        "interface_num" => (
            "string".into(),
            None,
            None,
            Some(r"^\d+/\d+(?:/\d+)?$".into()),
        ),
        n if n.starts_with("ip_address") => (
            "ipv4".into(),
            None,
            None,
            Some(r"^(?:\d{1,3}\.){3}\d{1,3}$".into()),
        ),
        "subnet_mask" => (
            "ipv4_mask".into(),
            None,
            None,
            Some(r"^(?:\d{1,3}\.){3}\d{1,3}$".into()),
        ),
        _ => ("string".into(), None, None, None),
    }
}

/// Deterministic extraction of Japanese and English compatibility/prerequisite/
/// non-functional constraints from manual prose.
pub fn extract_constraints(text: &str, domain: &str, vendor: Vendor) -> Vec<IrConstraint> {
    let mut constraints = Vec::new();
    let mut counter = 0usize;

    let re_backtick = Regex::new(r"`([^`]{2,80})`").unwrap();
    let conflict_markers = [
        "併用できません",
        "併用不可",
        "同時に設定できません",
        "同時設定不可",
        "排他",
        "競合します",
        "cannot be configured with",
        "mutually exclusive with",
        "incompatible with",
    ];
    let require_markers = [
        "事前に",
        "前提として",
        "有効である必要があります",
        "設定されている必要があります",
        "必須です",
        "requires ",
        "must be configured before",
        "prerequisite",
    ];
    let nonfunc_markers = [
        "機能しません",
        "動作しません",
        "使用できません",
        "利用できません",
        "サポートされません",
        "非対応",
        "does not work",
        "not supported",
        "has no effect",
    ];

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.len() > 260 {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        let tokens: Vec<String> = re_backtick
            .captures_iter(trimmed)
            .map(|c| c[1].trim().to_owned())
            .collect();

        if conflict_markers.iter().any(|m| lower.contains(m)) && !tokens.is_empty() {
            counter += 1;
            let when = regex::escape(&tokens[0]);
            let target = tokens.get(1).map(|t| regex::escape(t));
            constraints.push(IrConstraint {
                id: format!("{domain}-{}-conflict-{counter}", vendor.as_brand()),
                kind: ConstraintKind::ConflictsWith,
                severity: ValidationSeverity::Error,
                when,
                target,
                min: None,
                max: None,
                scope_model: None,
                reason: format!("Extracted conflict constraint in domain '{domain}'"),
            });
        } else if require_markers.iter().any(|m| lower.contains(m)) && !tokens.is_empty() {
            counter += 1;
            let when = regex::escape(&tokens[0]);
            let target = tokens.get(1).map(|t| regex::escape(t));
            constraints.push(IrConstraint {
                id: format!("{domain}-{}-require-{counter}", vendor.as_brand()),
                kind: ConstraintKind::Requires,
                severity: ValidationSeverity::Warning,
                when,
                target,
                min: None,
                max: None,
                scope_model: None,
                reason: format!("Extracted prerequisite constraint in domain '{domain}'"),
            });
        } else if nonfunc_markers.iter().any(|m| lower.contains(m)) && !tokens.is_empty() {
            counter += 1;
            let when = regex::escape(&tokens[0]);
            let target = tokens.get(1).map(|t| regex::escape(t));
            constraints.push(IrConstraint {
                id: format!("{domain}-{}-nonfunc-{counter}", vendor.as_brand()),
                kind: ConstraintKind::NonFunctionalWhen,
                severity: ValidationSeverity::Warning,
                when,
                target,
                min: None,
                max: None,
                scope_model: None,
                reason: format!("Extracted non-functional condition in domain '{domain}'"),
            });
        }

        if constraints.len() >= 20 {
            break;
        }
    }

    constraints
}

fn build_concepts(
    title: &str,
    domain: &str,
    commands: &[IrCommand],
    constraints: &[IrConstraint],
    mode: IngestMode,
) -> Vec<String> {
    let mut concepts = Vec::new();
    if let Some(entry) = openconfig::find_domain(domain) {
        concepts.push(format!("OpenConfig領域: {} ({})", entry.title, entry.root_path));
    }
    if mode == IngestMode::Local {
        concepts.push(format!("ソースタイトル: {title}"));
    }
    concepts.push(format!(
        "抽出コマンドテンプレート数: {}, 制約ルール数: {}",
        commands.len(),
        constraints.len()
    ));
    concepts
}

fn collect_keywords(
    title: &str,
    domain: &str,
    vendor: Vendor,
    commands: &[IrCommand],
) -> Vec<String> {
    let mut kw = vec![domain.to_owned(), vendor.as_brand().to_owned()];
    if let Some(entry) = openconfig::find_domain(domain) {
        for k in entry.keywords.iter().take(6) {
            if !kw.contains(k) {
                kw.push(k.clone());
            }
        }
    }
    for token in title.split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_') {
        let lower = token.to_ascii_lowercase();
        if lower.len() >= 3 && kw.len() < 16 && !kw.contains(&lower) {
            kw.push(lower);
        }
    }
    for cmd in commands.iter().take(4) {
        if let Some(first) = cmd.template.split_whitespace().next() {
            let lower = first.to_ascii_lowercase();
            if lower.len() >= 2 && kw.len() < 20 && !kw.contains(&lower) {
                kw.push(lower);
            }
        }
    }
    kw
}

fn infer_os_version(text: &str, vendor: Vendor) -> String {
    let lower = text.to_ascii_lowercase();
    match vendor {
        Vendor::CiscoIos => {
            if lower.contains("ios-xe") || lower.contains("ios xe") {
                "IOS-XE".into()
            } else {
                "IOS".into()
            }
        }
        Vendor::FurukawaFitelnet => "FX-Series".into(),
        Vendor::Yamaha => {
            if lower.contains("rev.15") {
                "Rev.15".into()
            } else {
                "RTX".into()
            }
        }
        Vendor::Generic => String::new(),
    }
}

fn infer_target_model(text: &str, vendor: Vendor) -> String {
    let lower = text.to_ascii_lowercase();
    match vendor {
        Vendor::FurukawaFitelnet => {
            let mut models = Vec::new();
            for (pat, label) in [("f220", "F220"), ("fx201", "FX201"), ("fx310", "FX310"), ("f200", "F200")] {
                if lower.contains(pat) {
                    models.push(label);
                }
            }
            if models.is_empty() {
                "F220 FX201 FX310".into()
            } else {
                models.join(" ")
            }
        }
        Vendor::Yamaha => {
            let mut models = Vec::new();
            for (pat, label) in [("rtx1300", "RTX1300"), ("rtx1220", "RTX1220"), ("rtx1210", "RTX1210"), ("rtx830", "RTX830")] {
                if lower.contains(pat) {
                    models.push(label);
                }
            }
            if models.is_empty() {
                "RTX1210 RTX1300".into()
            } else {
                models.join(" ")
            }
        }
        Vendor::CiscoIos => {
            if lower.contains("9300") {
                "Catalyst 9300".into()
            } else {
                "IOS/IOS-XE".into()
            }
        }
        Vendor::Generic => String::new(),
    }
}

pub fn slugify(name: &str) -> String {
    let stem = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(name);
    let mut out = String::new();
    let mut prev_sep = false;
    for ch in stem.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_sep = false;
        } else if !prev_sep && !out.is_empty() {
            out.push('_');
            prev_sep = true;
        }
    }
    let trimmed = out.trim_matches('_').to_owned();
    if trimmed.is_empty() {
        "document".to_owned()
    } else {
        trimmed.chars().take(48).collect()
    }
}
