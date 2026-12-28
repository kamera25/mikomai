//! IR schema, OpenConfig tree-link, and copyright-safety linter.

use crate::ir::parse_ir_markdown;
use crate::openconfig;
use crate::types::{IrDocType, LintIssue, LintReport, LintSeverity, IR_SCHEMA_VERSION};
use mikomai_core::error::{CoreError, CoreResult};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Maximum prose line length (Unicode chars) allowed in copyright-safe `repo` mode
/// outside code fences, metadata markers, and structured bullet definitions.
const MAX_REPO_PROSE_CHARS: usize = 160;
/// Minimum contiguous character shingle length used for verbatim overlap checks.
const OVERLAP_SHINGLE_CHARS: usize = 45;

pub fn lint_directory(
    dir: &Path,
    enforce_copyright_safe: bool,
    raw_sources: &[&Path],
) -> CoreResult<LintReport> {
    if !dir.exists() {
        return Err(CoreError::internal(format!(
            "IR directory does not exist: {}",
            dir.display()
        )));
    }
    let mut files = Vec::new();
    collect_markdown(dir, &mut files)?;
    files.sort();

    let source_shingles = build_source_shingles(raw_sources)?;
    let mut issues = Vec::new();
    let mut checked = 0usize;

    for file in &files {
        let raw = fs::read_to_string(file)
            .map_err(|e| CoreError::internal(format!("Failed to read {}: {e}", file.display())))?;
        let rel = file
            .strip_prefix(dir)
            .unwrap_or(file)
            .to_string_lossy()
            .replace('\\', "/");
        if !raw.starts_with("---\n") || !raw.contains(IR_SCHEMA_VERSION) {
            continue;
        }
        checked += 1;

        let doc = match parse_ir_markdown(&raw, &rel) {
            Ok(d) => d,
            Err(err) => {
                issues.push(LintIssue {
                    severity: LintSeverity::Error,
                    path: rel,
                    code: "ir_frontmatter_invalid".into(),
                    message: err.to_string(),
                });
                continue;
            }
        };

        if doc.frontmatter.openconfig_paths.is_empty() {
            issues.push(LintIssue {
                severity: LintSeverity::Error,
                path: rel.clone(),
                code: "missing_openconfig_paths".into(),
                message: "openconfig_paths must contain at least one path".into(),
            });
        }
        for path in &doc.frontmatter.openconfig_paths {
            if !path.starts_with('/') {
                issues.push(LintIssue {
                    severity: LintSeverity::Error,
                    path: rel.clone(),
                    code: "invalid_openconfig_path".into(),
                    message: format!("OpenConfig path must start with '/': {path}"),
                });
            }
        }
        if !doc.frontmatter.domain.is_empty()
            && openconfig::find_domain(&doc.frontmatter.domain).is_none()
        {
            issues.push(LintIssue {
                severity: LintSeverity::Warning,
                path: rel.clone(),
                code: "unknown_openconfig_domain".into(),
                message: format!(
                    "Domain '{}' is not in the OpenConfig catalog",
                    doc.frontmatter.domain
                ),
            });
        }
        if doc.frontmatter.doc_type == IrDocType::VendorIr && doc.frontmatter.brand.is_empty() {
            issues.push(LintIssue {
                severity: LintSeverity::Error,
                path: rel.clone(),
                code: "missing_brand".into(),
                message: "vendor_ir document must specify brand".into(),
            });
        }

        // Check tree links resolve relative to index file.
        for (brand, links) in &doc.frontmatter.children {
            for link in links {
                let target = openconfig::resolve_child_path(file, link);
                if !target.exists() {
                    issues.push(LintIssue {
                        severity: LintSeverity::Error,
                        path: rel.clone(),
                        code: "broken_tree_link".into(),
                        message: format!("TreeLink for '{brand}' does not exist: {link}"),
                    });
                }
            }
        }

        // Validate constraint regexes compile cleanly.
        for rule in &doc.frontmatter.constraints {
            if regex::Regex::new(&rule.when).is_err() {
                issues.push(LintIssue {
                    severity: LintSeverity::Error,
                    path: rel.clone(),
                    code: "invalid_constraint_regex".into(),
                    message: format!("Rule '{}' has invalid 'when' regex: {}", rule.id, rule.when),
                });
            }
            if let Some(target) = &rule.target {
                if regex::Regex::new(target).is_err() {
                    issues.push(LintIssue {
                        severity: LintSeverity::Error,
                        path: rel.clone(),
                        code: "invalid_constraint_target_regex".into(),
                        message: format!("Rule '{}' has invalid 'target' regex: {target}", rule.id),
                    });
                }
            }
        }

        // Copyright-safety checks for Repo mode.
        if enforce_copyright_safe || doc.frontmatter.copyright_safe {
            check_copyright_safety(&raw, &rel, &source_shingles, &mut issues);
        }
    }

    let errors = issues
        .iter()
        .filter(|i| i.severity == LintSeverity::Error)
        .count();
    let warnings = issues
        .iter()
        .filter(|i| i.severity == LintSeverity::Warning)
        .count();

    Ok(LintReport {
        ok: errors == 0,
        files_checked: checked,
        errors,
        warnings,
        issues,
    })
}

fn check_copyright_safety(
    raw: &str,
    rel: &str,
    source_shingles: &HashSet<String>,
    issues: &mut Vec<LintIssue>,
) {
    let body = raw
        .strip_prefix("---\n")
        .and_then(|rest| rest.find("\n---\n").map(|end| &rest[end + 5..]))
        .unwrap_or(raw);

    let mut in_fence = false;
    for (idx, line) in body.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence
            || trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with('[')
            || trimmed.starts_with('|')
            || trimmed.starts_with("- [")
            || trimmed.starts_with("- `")
            || trimmed.starts_with("- **")
            || trimmed.starts_with("  - `")
        {
            continue;
        }
        let char_len = trimmed.chars().count();
        if char_len > MAX_REPO_PROSE_CHARS {
            issues.push(LintIssue {
                severity: LintSeverity::Error,
                path: rel.to_owned(),
                code: "copyright_prose_too_long".into(),
                message: format!(
                    "L{}: prose line has {char_len} chars (max {MAX_REPO_PROSE_CHARS} in copyright-safe repo mode); compress into structured IR",
                    idx + 1
                ),
            });
        }
        if !source_shingles.is_empty() && char_len >= OVERLAP_SHINGLE_CHARS {
            let normalized = compact_text(trimmed);
            let chars: Vec<char> = normalized.chars().collect();
            for win in chars.windows(OVERLAP_SHINGLE_CHARS) {
                let s: String = win.iter().collect();
                if source_shingles.contains(&s) {
                    issues.push(LintIssue {
                        severity: LintSeverity::Error,
                        path: rel.to_owned(),
                        code: "copyright_verbatim_overlap".into(),
                        message: format!(
                            "L{}: verbatim {OVERLAP_SHINGLE_CHARS}-char overlap detected with raw source reference",
                            idx + 1
                        ),
                    });
                    break;
                }
            }
        }
    }
}

fn build_source_shingles(raw_sources: &[&Path]) -> CoreResult<HashSet<String>> {
    let mut shingles = HashSet::new();
    for source in raw_sources {
        let extracted = crate::extract::extract_file(source)?;
        let normalized = compact_text(&extracted.text);
        let chars: Vec<char> = normalized.chars().collect();
        if chars.len() >= OVERLAP_SHINGLE_CHARS {
            for win in chars.windows(OVERLAP_SHINGLE_CHARS) {
                shingles.insert(win.iter().collect());
            }
        }
    }
    Ok(shingles)
}

fn compact_text(input: &str) -> String {
    input
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn collect_markdown(path: &Path, out: &mut Vec<PathBuf>) -> CoreResult<()> {
    if path.is_file() {
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("md"))
        {
            out.push(path.to_path_buf());
        }
        return Ok(());
    }
    for entry in fs::read_dir(path)
        .map_err(|e| CoreError::internal(format!("Failed to read {}: {e}", path.display())))?
    {
        collect_markdown(
            &entry
                .map_err(|e| CoreError::internal(e.to_string()))?
                .path(),
            out,
        )?;
    }
    Ok(())
}
