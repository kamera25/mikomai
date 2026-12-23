use super::types::{
    DeterministicEvaluation, ExecutionIr, RunOutcome, StepRunRecord, SuccessRule,
};
use crate::nev::{ChoiceOption, ChoiceQuestion};
use chrono::{DateTime, Utc};

/// Evaluates deterministic IR rules against collected step outputs.
/// If any step errored or a rule fails, returns `Failed`.
/// If `semantic_criterion` is present and deterministic rules did not fail,
/// returns `NeedsNev` so the runtime can call `DecisionPort`.
pub fn evaluate_deterministic(ir: &ExecutionIr, steps: &[StepRunRecord]) -> DeterministicEvaluation {
    if let Some(failed) = steps.iter().find(|s| s.error.is_some()) {
        return DeterministicEvaluation::Decided {
            outcome: RunOutcome::Failed,
            condition_matched: false,
            reason: format!(
                "ステップ '{}' でエラーが発生しました: {}",
                failed.step_id,
                failed.error.as_deref().unwrap_or("")
            ),
        };
    }

    let combined_output = || {
        steps
            .iter()
            .map(|s| s.output.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    };

    for rule in &ir.success_rules {
        match rule {
            SuccessRule::NoError => {
                // Already verified above.
            }
            SuccessRule::Contains {
                step_id,
                pattern,
                case_sensitive,
            } => {
                let text = match step_id {
                    Some(id) => steps
                        .iter()
                        .find(|s| &s.step_id == id)
                        .map(|s| s.output.clone())
                        .unwrap_or_default(),
                    None => combined_output(),
                };
                let found = if *case_sensitive {
                    text.contains(pattern.as_str())
                } else {
                    text.to_lowercase().contains(&pattern.to_lowercase())
                };
                if !found {
                    return DeterministicEvaluation::Decided {
                        outcome: RunOutcome::Failed,
                        condition_matched: false,
                        reason: format!("出力に必須文字列 '{}' が含まれていません", pattern),
                    };
                }
            }
            SuccessRule::NotContains {
                step_id,
                pattern,
                case_sensitive,
            } => {
                let text = match step_id {
                    Some(id) => steps
                        .iter()
                        .find(|s| &s.step_id == id)
                        .map(|s| s.output.clone())
                        .unwrap_or_default(),
                    None => combined_output(),
                };
                let found = if *case_sensitive {
                    text.contains(pattern.as_str())
                } else {
                    text.to_lowercase().contains(&pattern.to_lowercase())
                };
                if found {
                    return DeterministicEvaluation::Decided {
                        outcome: RunOutcome::Failed,
                        condition_matched: false,
                        reason: format!("出力に禁止文字列 '{}' が含まれています", pattern),
                    };
                }
            }
            SuccessRule::NumericCompare {
                step_id,
                field,
                operator,
                right,
            } => {
                let Some(step) = steps.iter().find(|s| &s.step_id == step_id) else {
                    return DeterministicEvaluation::NeedsNev {
                        reason: format!("ステップ '{}' の出力が見つかりません", step_id),
                    };
                };
                let Some(value) = extract_numeric_field(&step.output, field) else {
                    return DeterministicEvaluation::NeedsNev {
                        reason: format!(
                            "ステップ '{}' の出力から数値フィールド '{}' を抽出できませんでした",
                            step_id, field
                        ),
                    };
                };
                if !operator.evaluate(value, *right) {
                    return DeterministicEvaluation::Decided {
                        outcome: RunOutcome::Failed,
                        condition_matched: false,
                        reason: format!(
                            "{}.{} ({:.2}) が条件 ({:?} {:.2}) を満たしませんでした",
                            step_id, field, value, operator, right
                        ),
                    };
                }
            }
        }
    }

    if ir
        .semantic_criterion
        .as_deref()
        .map(str::trim)
        .is_some_and(|s| !s.is_empty())
    {
        return DeterministicEvaluation::NeedsNev {
            reason: "自然言語の判定基準が指定されています".into(),
        };
    }

    DeterministicEvaluation::Decided {
        outcome: RunOutcome::Succeeded,
        condition_matched: !ir.success_rules.is_empty(),
        reason: if ir.success_rules.is_empty() {
            "全ステップがエラーなく完了しました".into()
        } else {
            "すべての決定論的成功条件を満たしました".into()
        },
    }
}

fn extract_numeric_field(output: &str, field: &str) -> Option<f64> {
    if let Ok(json) = serde_json::from_str::<serde_json::Value>(output) {
        if let Some(num) = json.get(field).and_then(serde_json::Value::as_f64) {
            return num.is_finite().then_some(num);
        }
    }
    output.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

pub fn parse_rfc3339_utc(value: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(value)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now())
}

pub fn nev_task_threshold() -> f32 {
    std::env::var("MIKOMAI_NEV_TASK_MIN")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v > 0.0 && *v <= 1.0)
        .unwrap_or(0.70)
}

/// Builds a bounded 3-option Nev question for fallback task outcome classification.
pub fn task_judgment_question(
    criterion: &str,
    steps: &[StepRunRecord],
) -> ChoiceQuestion {
    let mut context = String::new();
    context.push_str("Criterion:\n");
    context.push_str(criterion);
    context.push_str("\n\nStep outputs:\n");
    for step in steps {
        context.push_str(&format!(
            "[{}] {} ({}):\n",
            step.step_id,
            step.tool.wire_name(),
            step.command
        ));
        if let Some(err) = &step.error {
            context.push_str("ERROR: ");
            context.push_str(err);
            context.push('\n');
        }
        let snippet: String = step.output.chars().take(1200).collect();
        context.push_str(&snippet);
        context.push_str("\n\n");
    }
    ChoiceQuestion {
        task: "scheduled_task_judgment",
        instructions: "Determine whether the scheduled task execution satisfies the criterion based strictly on the provided outputs.",
        context,
        options: vec![
            ChoiceOption {
                key: "A",
                label: "succeeded",
                description: "The outputs clearly satisfy the criterion with no failure indicators.",
            },
            ChoiceOption {
                key: "B",
                label: "failed",
                description: "The outputs clearly violate the criterion or show a failure/abnormal state.",
            },
            ChoiceOption {
                key: "C",
                label: "indeterminate",
                description: "The outputs are insufficient or ambiguous to decide reliably.",
            },
        ],
    }
}
