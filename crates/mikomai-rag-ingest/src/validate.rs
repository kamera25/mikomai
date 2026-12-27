//! Deterministic IR-based validator for vendor configuration proposals.
//! Evaluates `conflicts_with`, `requires`, `non_functional_when`, `param_range`,
//! and `param_pattern` rules parsed from `mikomai-ir-v1` documents.

use crate::ir::load_ir_documents_from_dir;
use crate::types::{
    ConstraintKind, IrConstraint, IrDocument, ValidationIssue, ValidationReport,
    ValidationSeverity, Vendor,
};
use regex::Regex;
use std::path::Path;

/// Validate a proposed vendor configuration snippet against all IR rules loaded
/// from one or more directories (e.g. `nw-docs/openconfig` and `knowledge_dir/ingested`).
pub fn validate_config_against_dirs(
    config_text: &str,
    vendor: Vendor,
    model: Option<&str>,
    ir_dirs: &[&Path],
) -> ValidationReport {
    let mut docs = Vec::new();
    for dir in ir_dirs {
        if dir.is_dir() {
            docs.extend(load_ir_documents_from_dir(dir));
        }
    }
    validate_config_with_docs(config_text, vendor, model, &docs)
}

pub fn validate_config_with_docs(
    config_text: &str,
    vendor: Vendor,
    model: Option<&str>,
    docs: &[IrDocument],
) -> ValidationReport {
    let target_brand = vendor.as_brand();
    let mut issues = Vec::new();
    let mut rules_evaluated = 0usize;

    let lines: Vec<(usize, &str)> = config_text
        .lines()
        .enumerate()
        .map(|(i, l)| (i + 1, l.trim()))
        .filter(|(_, l)| !l.is_empty() && !l.starts_with('!') && !l.starts_with('#'))
        .collect();

    for doc in docs {
        let doc_brand = doc.frontmatter.brand.as_str();
        if !doc_brand.is_empty() && doc_brand != "generic" && doc_brand != target_brand {
            continue;
        }
        for rule in &doc.frontmatter.constraints {
            if !scope_matches(rule, model) {
                continue;
            }
            rules_evaluated += 1;
            evaluate_rule(
                rule,
                doc_brand,
                &doc.relative_path,
                config_text,
                &lines,
                model,
                &mut issues,
            );
        }
    }

    let errors = issues
        .iter()
        .filter(|i| i.severity == ValidationSeverity::Error)
        .count();
    let warnings = issues
        .iter()
        .filter(|i| i.severity == ValidationSeverity::Warning)
        .count();

    ValidationReport {
        valid: errors == 0,
        vendor: target_brand.to_owned(),
        rules_evaluated,
        errors,
        warnings,
        issues,
    }
}

fn scope_matches(rule: &IrConstraint, model: Option<&str>) -> bool {
    let Some(scope) = rule.scope_model.as_deref().filter(|s| !s.trim().is_empty()) else {
        return true;
    };
    let Some(actual) = model.filter(|m| !m.trim().is_empty()) else {
        return true;
    };
    Regex::new(&format!("(?i){scope}"))
        .map(|re| re.is_match(actual))
        .unwrap_or_else(|_| actual.to_ascii_lowercase().contains(&scope.to_ascii_lowercase()))
}

fn evaluate_rule(
    rule: &IrConstraint,
    brand: &str,
    source_path: &str,
    full_config: &str,
    lines: &[(usize, &str)],
    model: Option<&str>,
    issues: &mut Vec<ValidationIssue>,
) {
    let Ok(when_re) = Regex::new(&format!("(?im){}", rule.when)) else {
        return;
    };
    let first_match = lines.iter().find(|(_, l)| when_re.is_match(l)).copied();
    let Some((line_no, line_text)) = first_match else {
        return;
    };

    match rule.kind {
        ConstraintKind::ConflictsWith => {
            if let Some(target_pat) = rule.target.as_deref() {
                if let Ok(target_re) = Regex::new(&format!("(?im){target_pat}")) {
                    let conflict = lines
                        .iter()
                        .find(|(n, l)| target_re.is_match(l) && (*n != line_no || target_pat != rule.when));
                    if let Some((conflict_line, _)) = conflict {
                        issues.push(ValidationIssue {
                            rule_id: rule.id.clone(),
                            severity: rule.severity,
                            kind: rule.kind,
                            brand: brand.to_owned(),
                            source_path: source_path.to_owned(),
                            message: format!(
                                "{} (L{line_no} と L{conflict_line} が競合)",
                                rule.reason
                            ),
                            line_number: Some(line_no),
                            line_text: Some(line_text.to_owned()),
                        });
                    }
                }
            }
        }
        ConstraintKind::Requires => {
            if let Some(target_pat) = rule.target.as_deref() {
                if let Ok(target_re) = Regex::new(&format!("(?im){target_pat}")) {
                    if !target_re.is_match(full_config) {
                        issues.push(ValidationIssue {
                            rule_id: rule.id.clone(),
                            severity: rule.severity,
                            kind: rule.kind,
                            brand: brand.to_owned(),
                            source_path: source_path.to_owned(),
                            message: format!(
                                "{} (前提パターン `{target_pat}` が不足)",
                                rule.reason
                            ),
                            line_number: Some(line_no),
                            line_text: Some(line_text.to_owned()),
                        });
                    }
                }
            }
        }
        ConstraintKind::NonFunctionalWhen => {
            let triggered = match rule.target.as_deref() {
                Some(target_pat) if !target_pat.trim().is_empty() => {
                    Regex::new(&format!("(?im){target_pat}"))
                        .map(|re| {
                            re.is_match(full_config)
                                || model.is_some_and(|m| re.is_match(m))
                        })
                        .unwrap_or(false)
                }
                _ => true,
            };
            if triggered {
                issues.push(ValidationIssue {
                    rule_id: rule.id.clone(),
                    severity: rule.severity,
                    kind: rule.kind,
                    brand: brand.to_owned(),
                    source_path: source_path.to_owned(),
                    message: rule.reason.clone(),
                    line_number: Some(line_no),
                    line_text: Some(line_text.to_owned()),
                });
            }
        }
        ConstraintKind::ParamRange => {
            for &(num, text) in lines {
                if let Some(caps) = when_re.captures(text) {
                    if let Some(raw_val) = caps.get(1).map(|m| m.as_str()) {
                        if let Ok(val) = raw_val.parse::<i64>() {
                            let below = rule.min.is_some_and(|min| val < min);
                            let above = rule.max.is_some_and(|max| val > max);
                            if below || above {
                                issues.push(ValidationIssue {
                                    rule_id: rule.id.clone(),
                                    severity: rule.severity,
                                    kind: rule.kind,
                                    brand: brand.to_owned(),
                                    source_path: source_path.to_owned(),
                                    message: format!(
                                        "{} (値 {val} が許可範囲 {:?}..={:?} 外)",
                                        rule.reason, rule.min, rule.max
                                    ),
                                    line_number: Some(num),
                                    line_text: Some(text.to_owned()),
                                });
                            }
                        }
                    }
                }
            }
        }
        ConstraintKind::ParamPattern => {
            let Some(pattern) = rule.target.as_deref() else {
                return;
            };
            let Ok(pat_re) = Regex::new(pattern) else {
                return;
            };
            for &(num, text) in lines {
                if let Some(caps) = when_re.captures(text) {
                    if let Some(raw_val) = caps.get(1).map(|m| m.as_str()) {
                        if !pat_re.is_match(raw_val) {
                            issues.push(ValidationIssue {
                                rule_id: rule.id.clone(),
                                severity: rule.severity,
                                kind: rule.kind,
                                brand: brand.to_owned(),
                                source_path: source_path.to_owned(),
                                message: format!(
                                    "{} (値 `{raw_val}` が形式 `{pattern}` に不一致)",
                                    rule.reason
                                ),
                                line_number: Some(num),
                                line_text: Some(text.to_owned()),
                            });
                        }
                    }
                }
            }
        }
    }
}
