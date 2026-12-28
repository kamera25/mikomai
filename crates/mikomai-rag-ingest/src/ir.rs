//! IR generation, compression (`repo` copyright-safe vs `local` full-detail),
//! deterministic constraint extraction, and Markdown+YAML frontmatter serde.

use crate::openconfig;
use crate::types::{
    ConstraintKind, ExtractedDocument, ExtractedSection, IngestMode, IrCommand, IrConstraint,
    IrDocType, IrDocument, IrFrontmatter, IrParameter, ValidationSeverity, Vendor,
    IR_SCHEMA_VERSION,
};
use mikomai_core::error::{CoreError, CoreResult};
use regex::Regex;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

/// Maximum commands extracted from a single section/document (prevents runaway
/// extraction while avoiding the old 80-command truncation on large manuals).
const MAX_COMMANDS_PER_SECTION: usize = 500;

/// Target maximum commands per generated IR Markdown file, tuned for lightweight
/// local LLMs such as Gemma 4 E4B (~2-3.5 KB / ~700-1,000 tokens per file).
const MAX_COMMANDS_PER_IR_DOC: usize = 25;

/// Convert an extracted document into one or more OpenConfig-domain `IrDocument`s.
/// When the document carries multi-chapter `sections` (e.g. a PDF command reference
/// with outline bookmarks) and no explicit `domain_override` is given, chapters are
/// grouped by their classified OpenConfig domain. Domains exceeding
/// `MAX_COMMANDS_PER_IR_DOC` are further split by sub-chapter and chunked so each
/// IR file stays concise for Gemma 4 E4B context budgets without dropping commands.
pub fn build_ir_documents(
    extracted: &ExtractedDocument,
    vendor_override: Option<Vendor>,
    domain_override: Option<&str>,
    mode: IngestMode,
) -> Vec<IrDocument> {
    if domain_override.is_some_and(|d| !d.trim().is_empty()) || extracted.sections.len() < 3 {
        return vec![build_ir_document(
            extracted,
            vendor_override,
            domain_override,
            mode,
        )];
    }

    let vendor = vendor_override.unwrap_or_else(|| Vendor::infer_from_text(&extracted.text));
    let os_version = infer_os_version(&extracted.text, vendor);
    let target_model = infer_target_model(&extracted.text, vendor);
    let slug = slugify(&extracted.source_name);

    let mut grouped: BTreeMap<String, Vec<&ExtractedSection>> = BTreeMap::new();
    for sec in &extracted.sections {
        if is_non_command_chapter(&sec.title) || sec.text.trim().is_empty() {
            continue;
        }
        let sample: String = sec.text.chars().take(6000).collect();
        let cls = openconfig::classify_text(&sample, &sec.title);
        grouped.entry(cls.domain).or_default().push(sec);
    }

    if grouped.is_empty() {
        return vec![build_ir_document(
            extracted,
            vendor_override,
            domain_override,
            mode,
        )];
    }

    let mut docs = Vec::new();
    for (domain, secs) in grouped {
        let entry = openconfig::find_domain(&domain);
        let openconfig_paths = match entry {
            Some(e) => vec![e.root_path.clone()],
            None => vec![format!("/{domain}")],
        };
        let yang_modules = match entry {
            Some(e) => e
                .modules
                .iter()
                .take(5)
                .map(|m| m.yang_file.clone())
                .collect(),
            None => Vec::new(),
        };
        let category = infer_category(&domain).to_owned();
        let domain_label = entry.map(|e| e.title.as_str()).unwrap_or(&domain);

        // Extract per-section command sets first so we never silently truncate a domain.
        let mut sec_items: Vec<(&ExtractedSection, Vec<IrCommand>)> =
            Vec::with_capacity(secs.len());
        let mut total_cmds = 0usize;
        for sec in &secs {
            let body = format!(
                "### {} (p.{}-{})\n{}",
                sec.title, sec.start_page, sec.end_page, sec.text
            );
            let cmds = extract_commands(&body, vendor, mode);
            total_cmds += cmds.len();
            sec_items.push((sec, cmds));
        }

        // Small domains stay in a single concise file.
        if total_cmds <= MAX_COMMANDS_PER_IR_DOC
            || sec_items.len() == 1 && total_cmds <= MAX_COMMANDS_PER_IR_DOC
        {
            let combined_body = secs
                .iter()
                .map(|s| {
                    format!(
                        "### {} (p.{}-{})\n{}",
                        s.title, s.start_page, s.end_page, s.text
                    )
                })
                .collect::<Vec<_>>()
                .join("\n\n");
            let chapter_summary = secs
                .iter()
                .map(|s| format!("{} (p.{}-{})", s.title, s.start_page, s.end_page))
                .collect::<Vec<_>>()
                .join(", ");
            let commands: Vec<IrCommand> = sec_items.into_iter().flat_map(|(_, c)| c).collect();
            let parameters = extract_parameters(&combined_body, &commands);
            let constraints = extract_constraints(&combined_body, &domain, vendor);
            let domain_title = format!(
                "{} {} ({})",
                vendor.display_name(),
                domain_label,
                slug.replace(['_', '-'], " ")
            );
            let mut concepts =
                build_concepts(&domain_title, &domain, &commands, &constraints, mode);
            if mode == IngestMode::Local {
                concepts.push(format!("収録章: {}", truncate_chars(&chapter_summary, 140)));
            }
            let keywords = collect_keywords(&domain_title, &domain, vendor, &commands);
            let doc_id = format!("{}-{}-{}", domain, vendor.as_brand(), slug);
            let relative_path = format!(
                "openconfig/{domain}/vendor/{}_{}.md",
                vendor.as_brand(),
                slug
            );
            docs.push(IrDocument {
                frontmatter: IrFrontmatter {
                    schema: IR_SCHEMA_VERSION.to_owned(),
                    doc_type: IrDocType::VendorIr,
                    id: doc_id,
                    brand: vendor.as_brand().to_owned(),
                    os_version: os_version.clone(),
                    target_model: target_model.clone(),
                    domain: domain.clone(),
                    category,
                    command_type: if commands.is_empty() {
                        "reference".to_owned()
                    } else {
                        "configure".to_owned()
                    },
                    openconfig_paths,
                    yang_modules,
                    parent_index: Some(format!("openconfig/{domain}/INDEX.md")),
                    children: BTreeMap::new(),
                    ingest_mode: mode,
                    copyright_safe: mode.copyright_safe(),
                    source_sha256: extracted.source_sha256.clone(),
                    keywords,
                    parameters,
                    constraints,
                },
                title: domain_title,
                concepts,
                commands,
                detailed_body: if mode == IngestMode::Local {
                    combined_body
                } else {
                    String::new()
                },
                relative_path,
            });
            continue;
        }

        // Large domains: emit one concise file per sub-chapter (chunked to
        // MAX_COMMANDS_PER_IR_DOC commands each for Gemma 4 E4B context efficiency).
        let mut used_slugs: HashSet<String> = HashSet::new();
        let mut sec_idx = 0usize;
        for (sec, commands) in sec_items {
            if commands.is_empty() {
                continue;
            }
            sec_idx += 1;
            let raw_sec_slug = subchapter_slug(&sec.title, sec_idx);
            let sec_slug = if used_slugs.insert(raw_sec_slug.clone()) {
                raw_sec_slug
            } else {
                let unique = format!("{raw_sec_slug}_{sec_idx}");
                used_slugs.insert(unique.clone());
                unique
            };

            let body = format!(
                "### {} (p.{}-{})\n{}",
                sec.title, sec.start_page, sec.end_page, sec.text
            );
            let all_constraints = extract_constraints(&body, &domain, vendor);
            let chunks: Vec<&[IrCommand]> = commands.chunks(MAX_COMMANDS_PER_IR_DOC).collect();
            let part_count = chunks.len();

            for (part_idx, chunk_cmds) in chunks.into_iter().enumerate() {
                let cmd_vec = chunk_cmds.to_vec();
                let part_suffix = if part_count > 1 {
                    format!("_p{:02}", part_idx + 1)
                } else {
                    String::new()
                };
                let part_label = if part_count > 1 {
                    format!(" [{}/{}]", part_idx + 1, part_count)
                } else {
                    String::new()
                };
                let doc_title = format!(
                    "{} {} / {}{} ({})",
                    vendor.display_name(),
                    domain_label,
                    sec.title.trim(),
                    part_label,
                    slug.replace(['_', '-'], " ")
                );
                let chunk_constraints = if part_idx == 0 {
                    all_constraints.clone()
                } else {
                    Vec::new()
                };
                let parameters = extract_parameters(&body, &cmd_vec);
                let mut concepts =
                    build_concepts(&doc_title, &domain, &cmd_vec, &chunk_constraints, mode);
                concepts.push(format!("章: {}{part_label}", sec.title.trim()));
                let keywords = collect_keywords(&doc_title, &domain, vendor, &cmd_vec);
                let file_stem =
                    format!("{}_{}_{}{}", vendor.as_brand(), slug, sec_slug, part_suffix);
                let doc_id = format!(
                    "{}-{}-{}-{}{}",
                    domain,
                    vendor.as_brand(),
                    slug,
                    sec_slug,
                    part_suffix
                );
                let relative_path = format!("openconfig/{domain}/vendor/{file_stem}.md");

                docs.push(IrDocument {
                    frontmatter: IrFrontmatter {
                        schema: IR_SCHEMA_VERSION.to_owned(),
                        doc_type: IrDocType::VendorIr,
                        id: doc_id,
                        brand: vendor.as_brand().to_owned(),
                        os_version: os_version.clone(),
                        target_model: target_model.clone(),
                        domain: domain.clone(),
                        category: category.clone(),
                        command_type: "configure".to_owned(),
                        openconfig_paths: openconfig_paths.clone(),
                        yang_modules: yang_modules.clone(),
                        parent_index: Some(format!("openconfig/{domain}/INDEX.md")),
                        children: BTreeMap::new(),
                        ingest_mode: mode,
                        copyright_safe: mode.copyright_safe(),
                        source_sha256: extracted.source_sha256.clone(),
                        keywords,
                        parameters,
                        constraints: chunk_constraints,
                    },
                    title: doc_title,
                    concepts,
                    commands: cmd_vec,
                    detailed_body: if mode == IngestMode::Local {
                        body.clone()
                    } else {
                        String::new()
                    },
                    relative_path,
                });
            }
        }
    }

    docs
}

fn subchapter_slug(title: &str, idx: usize) -> String {
    let lower = title.trim().to_ascii_lowercase();
    let mapped = [
        ("オペレーションモード", "op_mode"),
        ("グローバルコンフィグ", "global_config"),
        ("インタフェース", "interface"),
        ("インターフェース", "interface"),
        ("端末認証", "dot1x_auth"),
        ("mac認証", "mac_auth"),
        ("web認証", "web_auth"),
        ("ブリッジ", "bridge"),
        ("マルチキャスト", "multicast"),
        ("トンネル", "tunnel"),
        ("パケットフィルタ", "packet_filter"),
        ("パケトフィルタ", "packet_filter"),
        ("urlフィルタ", "url_filter"),
        ("macフィルタ", "mac_filter"),
        ("ダイナミックvpn", "dynamic_vpn"),
        ("ダイナミックqos", "dynamic_qos"),
        ("ポリシーマップ", "policy_map"),
        ("クラスマップ", "class_map"),
        ("冗長構成", "vrrp"),
        ("ネットワークモニタ", "net_monitor"),
        ("スケジューラ", "scheduler"),
        ("アクションリスト", "action_list"),
        ("ループ検出", "loop_detect"),
        ("ルートマップ", "route_map"),
        ("ipv4プレフィックスリスト", "ipv4_prefix_list"),
        ("ipv6プレフィックスリスト", "ipv6_prefix_list"),
        ("ipv4アクセスリスト", "ipv4_acl"),
        ("ipv6アクセスリスト", "ipv6_acl"),
        ("macアクセスリスト", "mac_acl"),
        ("プロキシdns", "proxy_dns"),
        ("dnsリゾルバ", "dns_resolver"),
        ("ダイナミックdns", "ddns"),
        ("urlリダイレクト", "url_redirect"),
        ("urlオフロード", "url_offload"),
        ("アプリケーション解析", "app_analysis"),
        ("オプションソフトウェア", "opt_software"),
        ("ブートモニタ", "boot_monitor"),
        ("ブートコンフィグ", "boot_config"),
        ("テクニカルサポート", "tech_support"),
        ("syslog", "syslog"),
        ("ロギング", "logging"),
        ("アドレス通知", "addr_notify"),
        ("コンフィグレーションチェック", "config_check"),
        ("ソフトウェア更新", "sw_update"),
        ("リンクマネージャ", "link_manager"),
        ("usbメモリ", "usb_memory"),
        ("usb-wan", "usb_wan"),
        ("radius", "radius"),
    ];
    for (pat, slug) in mapped {
        if lower.contains(pat) {
            return slug.to_owned();
        }
    }
    let ascii = slugify(title);
    if ascii != "document" && !ascii.is_empty() {
        ascii.chars().take(28).collect()
    } else {
        format!("ch{idx:02}")
    }
}

fn is_non_command_chapter(title: &str) -> bool {
    let trimmed = title.trim();
    let lower = trimmed.to_ascii_lowercase();
    [
        "目次",
        "はじめに",
        "序文",
        "索引",
        "本書の構成",
        "コマンドリファレンスの見方",
        "付録",
        "table of contents",
        "preface",
        "index",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
}

fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_owned()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(3)).collect();
        out.push_str("...");
        out
    }
}

fn infer_category(domain: &str) -> &'static str {
    match domain {
        "interfaces" | "vlan" | "local-routing" | "ospf" | "bgp" | "nat" | "acl" | "qos"
        | "system" | "lacp" | "stp" | "relay-agent" | "security" | "bfd" | "policy"
        | "policy-forwarding" | "network-instance" | "multicast" => "configuration",
        "lldp" | "platform" | "telemetry" | "probes" | "oam" | "sampling" => "operational",
        _ => "reference",
    }
}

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
    let concepts = build_concepts(
        &extracted.title,
        &classification.domain,
        &commands,
        &constraints,
        mode,
    );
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
pub fn render_ir_markdown(doc: &IrDocument) -> CoreResult<String> {
    let yaml = serde_yaml::to_string(&doc.frontmatter)
        .map_err(|e| CoreError::internal(format!("Failed to serialize IR frontmatter: {e}")))?;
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
pub fn parse_ir_markdown(raw: &str, relative_path: &str) -> CoreResult<IrDocument> {
    let normalized = raw.replace("\r\n", "\n");
    let rest = normalized.strip_prefix("---\n").ok_or_else(|| {
        CoreError::invalid_input(format!("{relative_path}: missing YAML frontmatter"))
    })?;
    let end = rest.find("\n---\n").ok_or_else(|| {
        CoreError::invalid_input(format!("{relative_path}: unterminated YAML frontmatter"))
    })?;
    let fm: IrFrontmatter = serde_yaml::from_str(&rest[..end]).map_err(|e| {
        CoreError::internal(format!(
            "{relative_path}: invalid IR frontmatter YAML ({e})"
        ))
    })?;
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
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("md"))
        {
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

    // Next, extract structured command syntax blocks following explicit manual
    // syntax markers such as `【入力形式】` (FITELnet) or `[書式]` (Yamaha).
    if commands.is_empty() {
        commands = extract_formatted_manual_commands(text, vendor, mode);
    }

    // Fallback: detect inline CLI command lines when neither fences nor manual
    // syntax markers exist.
    if commands.is_empty() {
        let re_cli = Regex::new(
            r"(?i)^(?:[a-z0-9._-]+(?:\([^)]+\))?[#>]\s*)?(?:no\s+)?(?:interface|switchport|vlan(?:-id)?|channel-group|ip\s+(?:address|route|nat|helper-address|access-list|filter|lan\d+|wan\d+|pp\d+|tunnel\d+|keepalive|stealth|forward|proxy-arp|vrf)|ipv6\s+(?:address|route|filter|lan\d+|pp\d+|tunnel\d+|ospf|prefix|nd|dhcp)|shutdown|hostname|router\s+(?:ospf|bgp|rip)|ospf\s+|bgp\s+|bfd\s+|nat\s+descriptor|tunnel\s+|ipsec\s+|crypto\s+|dhcp\s+|dns\s+|show\s+|access-list|route-map|prefix-list|policy-map|class-map|vrf\s+|vrrp\s+|bridge\s+|pp\s+(?:select|auth|bind|always-on)|ethernet\s+filter|queue\s+|qos\s+|permit\s+|deny\s+|ntp\s+|sntp\s+|snmp|spanning-tree|logging\s+|syslog\s+|schedule\s+|administrator\s+|copy\s+running-config|save|write\s+memory|description\s+|mtu\s+|encapsulation\s+|lldp\s+|ping\s+|traceroute\s+)",
        )
        .unwrap();
        let re_prompt = Regex::new(r"^[A-Za-z0-9._-]+(?:\([^)]+\))?[#>]\s*").unwrap();
        let mut seen_templates: HashSet<String> = HashSet::new();
        let mut current = Vec::new();
        let mut push_block = |buf: &mut Vec<String>, cmds: &mut Vec<IrCommand>| {
            if buf.is_empty() {
                return;
            }
            let block = buf.join("\n");
            buf.clear();
            let template = if mode == IngestMode::Repo {
                anonymize_command_literals(&block)
            } else {
                block
            };
            let dedup_key = template
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            if dedup_key.is_empty() || !seen_templates.insert(dedup_key) {
                return;
            }
            let name = command_label(&template, "", cmds.len() + 1);
            cmds.push(IrCommand {
                name,
                mode: infer_cli_mode(&template, vendor),
                template,
                concept: None,
                parameters: Vec::new(),
            });
        };

        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                push_block(&mut current, &mut commands);
                continue;
            }
            if re_cli.is_match(trimmed)
                && trimmed.chars().count() <= 140
                && looks_like_cli_command_line(trimmed)
            {
                let cleaned = re_prompt.replace(trimmed, "").trim().to_owned();
                if !cleaned.is_empty() {
                    current.push(cleaned);
                }
            } else {
                push_block(&mut current, &mut commands);
            }
            if commands.len() >= MAX_COMMANDS_PER_SECTION {
                break;
            }
        }
        push_block(&mut current, &mut commands);
    }

    commands.truncate(MAX_COMMANDS_PER_SECTION);
    commands
}

/// Extract command syntax definitions immediately following manual markers like
/// `【入力形式】` (FITELnet), `[書式]` (Yamaha), or `入力形式` (NEC IX).
fn extract_formatted_manual_commands(
    text: &str,
    vendor: Vendor,
    mode: IngestMode,
) -> Vec<IrCommand> {
    let mut commands = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0usize;

    while i < lines.len() {
        let trimmed = lines[i].trim();
        let is_syntax_marker = trimmed == "【入力形式】"
            || trimmed == "[書式]"
            || trimmed == "入力形式"
            || trimmed.starts_with("【入力形式】")
            || trimmed.starts_with("[書式]");
        if !is_syntax_marker {
            i += 1;
            continue;
        }

        // Capture up to 6 command syntax lines until the next section marker or prose.
        let mut block_lines: Vec<String> = Vec::new();
        let mut j = i + 1;
        while j < lines.len() && block_lines.len() < 6 {
            let candidate = lines[j].trim();
            if candidate.is_empty()
                || candidate.starts_with('【')
                || candidate.starts_with('[')
                || candidate.starts_with('■')
                || candidate.starts_with("###")
                || candidate.starts_with("第")
                || matches!(
                    candidate,
                    "パラメータ"
                        | "説明"
                        | "デフォルト値"
                        | "実行モード"
                        | "ユーザ権限"
                        | "入力例"
                        | "ノート"
                )
            {
                break;
            }
            if candidate.chars().count() <= 160 && looks_like_cli_command_line(candidate) {
                block_lines.push(candidate.to_owned());
                j += 1;
            } else {
                break;
            }
        }

        if !block_lines.is_empty() {
            let raw_block = block_lines.join("\n");
            let template = if mode == IngestMode::Repo {
                anonymize_command_literals(&raw_block)
            } else {
                raw_block
            };
            let dedup_key = template
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            if !dedup_key.is_empty() && seen.insert(dedup_key) {
                let name = command_label(&template, "", commands.len() + 1);
                commands.push(IrCommand {
                    name,
                    mode: infer_cli_mode(&template, vendor),
                    template,
                    concept: None,
                    parameters: Vec::new(),
                });
                if commands.len() >= MAX_COMMANDS_PER_SECTION {
                    break;
                }
            }
        }
        i = j.max(i + 1);
    }

    commands
}

/// Filter out Japanese prose sentences that happen to start with a keyword like
/// `NTP パケットを送信する...` or `IPv6 アドレス形式` while still allowing
/// Japanese parameter placeholders inside `<...>` or `[...]`.
fn looks_like_cli_command_line(line: &str) -> bool {
    if line.contains('。')
        || line.contains('、')
        || line.ends_with("ます")
        || line.ends_with("です")
        || line.ends_with("ください")
    {
        return false;
    }
    // Strip angle-bracket / square-bracket placeholders before checking Japanese prose ratio.
    let mut outside = String::with_capacity(line.len());
    let mut angle_depth = 0usize;
    let mut square_depth = 0usize;
    for ch in line.chars() {
        match ch {
            '<' => angle_depth += 1,
            '>' => angle_depth = angle_depth.saturating_sub(1),
            '[' => square_depth += 1,
            ']' => square_depth = square_depth.saturating_sub(1),
            _ if angle_depth == 0 && square_depth == 0 => outside.push(ch),
            _ => {}
        }
    }
    let jp_outside = outside
        .chars()
        .filter(|c| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}'))
        .count();
    let ascii_outside = outside
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .count();
    // Reject if there are significant Japanese characters outside placeholders.
    jp_outside == 0 && ascii_outside >= 3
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
        Vendor::CiscoIos | Vendor::FurukawaFitelnet | Vendor::NecIx => {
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
    let re_ascii_cmd =
        Regex::new(r"\b([a-z][a-z0-9_-]{2,}(?:\s+[a-z][a-z0-9_-]{1,}){0,2})\b").unwrap();
    let mut seen_when: HashSet<String> = HashSet::new();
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
        let mut tokens: Vec<String> = re_backtick
            .captures_iter(trimmed)
            .map(|c| c[1].trim().to_owned())
            .collect();
        if tokens.is_empty() {
            tokens = re_ascii_cmd
                .captures_iter(trimmed)
                .map(|c| c[1].trim().to_owned())
                .filter(|t| is_command_like_constraint_token(t))
                .take(2)
                .collect();
        }
        if tokens.is_empty() {
            continue;
        }
        let dedup_key = format!(
            "{}::{}",
            tokens[0],
            tokens.get(1).map(String::as_str).unwrap_or("")
        );
        if !seen_when.insert(dedup_key) {
            continue;
        }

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

fn is_command_like_constraint_token(token: &str) -> bool {
    let lower = token.to_ascii_lowercase();
    if lower.len() < 3
        || matches!(
            lower.as_str(),
            "the"
                | "and"
                | "for"
                | "with"
                | "not"
                | "from"
                | "this"
                | "that"
                | "when"
                | "note"
                | "default"
                | "true"
                | "false"
                | "none"
                | "null"
                | "error"
                | "warning"
        )
    {
        return false;
    }
    [
        "ip",
        "ipv6",
        "interface",
        "switchport",
        "vlan",
        "nat",
        "ospf",
        "bgp",
        "bfd",
        "tunnel",
        "ipsec",
        "ike",
        "crypto",
        "dhcp",
        "dns",
        "ntp",
        "sntp",
        "snmp",
        "syslog",
        "logging",
        "vrf",
        "vrrp",
        "qos",
        "queue",
        "route",
        "filter",
        "access-list",
        "channel-group",
        "bridge",
        "pppoe",
        "l2tp",
        "pptp",
        "radius",
        "ssh",
        "http",
        "https",
        "lldp",
        "lacp",
        "stp",
        "sflow",
        "twamp",
        "sla",
        "rip",
        "multicast",
        "igmp",
        "pim",
        "policy",
    ]
    .iter()
    .any(|kw| {
        lower == *kw || lower.starts_with(&format!("{kw} ")) || lower.starts_with(&format!("{kw}-"))
    })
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
        concepts.push(format!(
            "OpenConfig領域: {} ({})",
            entry.title, entry.root_path
        ));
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
        Vendor::NecIx => {
            if lower.contains("10.11") {
                "Ver.10.11".into()
            } else if let Some(cap) = Regex::new(r"(?i)version\s+(\d+\.\d+)")
                .ok()
                .and_then(|re| re.captures(&lower))
            {
                format!("Ver.{}", &cap[1])
            } else {
                "IX-Series".into()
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
            for (pat, label) in [
                ("f220", "F220"),
                ("f221", "F221"),
                ("fx201", "FX201"),
                ("fx310", "FX310"),
                ("f200", "F200"),
            ] {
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
            for (pat, label) in [
                ("rtx3510", "RTX3510"),
                ("rtx1300", "RTX1300"),
                ("rtx1220", "RTX1220"),
                ("rtx1210", "RTX1210"),
                ("rtx840", "RTX840"),
                ("rtx830", "RTX830"),
                ("vrx", "vRX"),
            ] {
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
        Vendor::NecIx => {
            let mut models = Vec::new();
            for (pat, label) in [
                ("ix2000", "IX2000"),
                ("ix3000", "IX3000"),
                ("ix2107", "IX2107"),
                ("ix2215", "IX2215"),
                ("ix2235", "IX2235"),
                ("ix2310", "IX2310"),
                ("ix3315", "IX3315"),
            ] {
                if lower.contains(pat) {
                    models.push(label);
                }
            }
            if models.is_empty() {
                "IX2000 IX3000".into()
            } else {
                models.join(" ")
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
