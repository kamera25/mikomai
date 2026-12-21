//! Validated read-only scheduled task programs, evaluation rules, and persisted definitions.
use crate::nev::{ChoiceOption, ChoiceQuestion};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use uuid::Uuid;

pub const ALLOWED_GET_STATE_RESOURCES: &[&str] = &[
    "config",
    "routes",
    "arp",
    "ndp",
    "interfaces",
    "lldp",
    "mac_table",
    "mac_entry",
    "system",
    "bgp",
    "ospf",
    "ospf_neighbor",
    "cpu",
    "isis",
    "bfd",
    "vrrp",
    "lacp",
    "tunnel",
    "routing_policy",
];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WatchStatus {
    Enabled,
    Paused,
    Completed,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TaskTool {
    NetworkShow,
    GetState,
    FetchConfig,
    FetchRouting,
    FetchArp,
    SelfNetworkPing,
    SelfNetworkTraceroute,
    SelfNetworkRoute,
    SelfNetworkNdp,
    NetworkGetIpInfo,
    NetworkListSerialPorts,
}

impl TaskTool {
    pub fn wire_name(self) -> &'static str {
        match self {
            Self::NetworkShow => "network_show",
            Self::GetState => "get_state",
            Self::FetchConfig => "fetch_config",
            Self::FetchRouting => "fetch_routing",
            Self::FetchArp => "fetch_arp",
            Self::SelfNetworkPing => "self_network_ping",
            Self::SelfNetworkTraceroute => "self_network_traceroute",
            Self::SelfNetworkRoute => "self_network_route",
            Self::SelfNetworkNdp => "self_network_ndp",
            Self::NetworkGetIpInfo => "network_get_ip_info",
            Self::NetworkListSerialPorts => "network_list_serial_ports",
        }
    }

    pub fn is_host_tool(self) -> bool {
        matches!(
            self,
            Self::SelfNetworkPing
                | Self::SelfNetworkTraceroute
                | Self::SelfNetworkRoute
                | Self::SelfNetworkNdp
                | Self::NetworkGetIpInfo
                | Self::NetworkListSerialPorts
        )
    }

    pub fn requires_device(self) -> bool {
        !self.is_host_tool()
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ComparisonOperator {
    Eq,
    Ne,
    Gt,
    Gte,
    Lt,
    Lte,
}

impl ComparisonOperator {
    pub fn evaluate(self, left: f64, right: f64) -> bool {
        match self {
            Self::Eq => left == right,
            Self::Ne => left != right,
            Self::Gt => left > right,
            Self::Gte => left >= right,
            Self::Lt => left < right,
            Self::Lte => left <= right,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TaskSchedule {
    Interval {
        every_seconds: u64,
    },
    Daily {
        hour: u8,
        minute: u8,
    },
    Weekly {
        /// 0 = Sunday ..= 6 = Saturday (local timezone).
        weekdays: Vec<u8>,
        hour: u8,
        minute: u8,
    },
    Once {
        run_at: DateTime<Utc>,
    },
}

impl TaskSchedule {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            Self::Interval { every_seconds } => {
                if *every_seconds == 0 {
                    return Err("schedule interval must be greater than zero".into());
                }
                Ok(())
            }
            Self::Daily { hour, minute } => {
                if *hour > 23 || *minute > 59 {
                    return Err("daily schedule requires hour 0..=23 and minute 0..=59".into());
                }
                Ok(())
            }
            Self::Weekly {
                weekdays,
                hour,
                minute,
            } => {
                if *hour > 23 || *minute > 59 {
                    return Err("weekly schedule requires hour 0..=23 and minute 0..=59".into());
                }
                if weekdays.is_empty() || weekdays.iter().any(|d| *d > 6) {
                    return Err("weekly schedule requires weekdays in 0..=6 (Sun..=Sat)".into());
                }
                Ok(())
            }
            Self::Once { .. } => Ok(()),
        }
    }

    pub fn is_one_shot(&self) -> bool {
        matches!(self, Self::Once { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TaskStep {
    pub id: String,
    pub tool: TaskTool,
    #[serde(default)]
    pub device: Option<String>,
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub resource: Option<String>,
    #[serde(default)]
    pub host: Option<String>,
    #[serde(default)]
    pub destination: Option<String>,
    #[serde(default)]
    pub scope: Option<String>,
    #[serde(default)]
    pub count: Option<u32>,
    #[serde(default)]
    pub size: Option<u32>,
    #[serde(default)]
    pub df: Option<bool>,
}

impl TaskStep {
    pub fn validate(&self) -> Result<(), String> {
        if self.id.trim().is_empty() {
            return Err("Each step requires a non-empty id".into());
        }
        if self.tool.requires_device()
            && self
                .device
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .is_empty()
        {
            return Err(format!("step '{}' requires a device", self.id));
        }
        match self.tool {
            TaskTool::NetworkShow => {
                let cmd = self
                    .command
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| format!("step '{}' requires a show command", self.id))?;
                if !is_read_only_show_command(cmd) {
                    return Err(format!(
                        "step '{}' command is not permitted (read-only show commands only)",
                        self.id
                    ));
                }
            }
            TaskTool::GetState => {
                let resource = self
                    .resource
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| format!("step '{}' requires a resource", self.id))?;
                if !ALLOWED_GET_STATE_RESOURCES.contains(&resource) {
                    return Err(format!(
                        "step '{}' uses unsupported get_state resource '{}'",
                        self.id, resource
                    ));
                }
            }
            TaskTool::SelfNetworkPing | TaskTool::SelfNetworkTraceroute => {
                let host = self
                    .host
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| format!("step '{}' requires a host", self.id))?;
                if host.starts_with('-')
                    || !host
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || "._:%-".contains(c))
                {
                    return Err(format!("step '{}' has an invalid host", self.id));
                }
            }
            TaskTool::SelfNetworkRoute => {
                let scope = self.scope.as_deref().unwrap_or("default");
                if !["default", "destination", "table"].contains(&scope) {
                    return Err(format!("step '{}' has an invalid route scope", self.id));
                }
            }
            TaskTool::FetchConfig
            | TaskTool::FetchRouting
            | TaskTool::FetchArp
            | TaskTool::SelfNetworkNdp
            | TaskTool::NetworkGetIpInfo
            | TaskTool::NetworkListSerialPorts => {}
        }
        Ok(())
    }

    pub fn display_command(&self) -> String {
        match self.tool {
            TaskTool::NetworkShow => self.command.clone().unwrap_or_default(),
            TaskTool::GetState => {
                format!("get_state ({})", self.resource.as_deref().unwrap_or(""))
            }
            TaskTool::FetchConfig => "fetch_config".into(),
            TaskTool::FetchRouting => "fetch_routing".into(),
            TaskTool::FetchArp => "fetch_arp".into(),
            TaskTool::SelfNetworkPing => {
                format!("ping {}", self.host.as_deref().unwrap_or(""))
            }
            TaskTool::SelfNetworkTraceroute => {
                format!("traceroute {}", self.host.as_deref().unwrap_or(""))
            }
            TaskTool::SelfNetworkRoute => {
                let scope = self.scope.as_deref().unwrap_or("default");
                if let Some(dest) = self.destination.as_deref().filter(|s| !s.is_empty()) {
                    format!("route ({scope}: {dest})")
                } else {
                    format!("route ({scope})")
                }
            }
            TaskTool::SelfNetworkNdp => "ndp".into(),
            TaskTool::NetworkGetIpInfo => "network_get_ip_info".into(),
            TaskTool::NetworkListSerialPorts => "network_list_serial_ports".into(),
        }
    }
}

/// Guards against config-changing or destructive commands in scheduled tasks.
pub fn is_read_only_show_command(command: &str) -> bool {
    let trimmed = command.trim();
    if trimmed.is_empty() || trimmed.contains('\n') || trimmed.contains('\r') || trimmed.contains(';') {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    let allowed_prefix = lower.starts_with("show ")
        || lower == "show"
        || lower.starts_with("sh ")
        || lower.starts_with("display ")
        || lower.starts_with("ping ")
        || lower.starts_with("traceroute ");
    if !allowed_prefix {
        return false;
    }
    let forbidden = [
        "conf ",
        "configure",
        "reload",
        "reboot",
        "erase",
        "delete",
        "format",
        "copy ",
        "write ",
        "clear ",
        "debug ",
        "shutdown",
        "no ",
    ];
    !forbidden.iter().any(|word| lower.contains(word))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SuccessRule {
    NoError,
    Contains {
        step_id: Option<String>,
        pattern: String,
        #[serde(default)]
        case_sensitive: bool,
    },
    NotContains {
        step_id: Option<String>,
        pattern: String,
        #[serde(default)]
        case_sensitive: bool,
    },
    NumericCompare {
        step_id: String,
        field: String,
        operator: ComparisonOperator,
        right: f64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NotificationPolicy {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub on_failure: bool,
    #[serde(default)]
    pub on_condition_match: bool,
    #[serde(default)]
    pub message: String,
}

fn default_true() -> bool {
    true
}

impl Default for NotificationPolicy {
    fn default() -> Self {
        Self {
            enabled: false,
            on_failure: true,
            on_condition_match: false,
            message: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExecutionIr {
    pub version: u8,
    pub schedule: TaskSchedule,
    pub steps: Vec<TaskStep>,
    #[serde(default)]
    pub success_rules: Vec<SuccessRule>,
    #[serde(default)]
    pub semantic_criterion: Option<String>,
    #[serde(default)]
    pub notification: NotificationPolicy,
}

impl ExecutionIr {
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err("Only Execution IR version 1 is supported".into());
        }
        self.schedule.validate()?;
        if self.steps.is_empty() {
            return Err("Task IR requires at least one step".into());
        }
        let mut step_ids = HashSet::new();
        for step in &self.steps {
            step.validate()?;
            if !step_ids.insert(step.id.clone()) {
                return Err(format!("Duplicate step id '{}'", step.id));
            }
        }
        for rule in &self.success_rules {
            match rule {
                SuccessRule::NoError => {}
                SuccessRule::Contains {
                    step_id, pattern, ..
                }
                | SuccessRule::NotContains {
                    step_id, pattern, ..
                } => {
                    if pattern.is_empty() {
                        return Err("text rule pattern cannot be empty".into());
                    }
                    if let Some(id) = step_id {
                        if !step_ids.contains(id) {
                            return Err(format!("rule references unknown step id '{id}'"));
                        }
                    }
                }
                SuccessRule::NumericCompare {
                    step_id,
                    field,
                    right,
                    ..
                } => {
                    if !step_ids.contains(step_id) {
                        return Err(format!("rule references unknown step id '{step_id}'"));
                    }
                    if field.trim().is_empty() {
                        return Err("numeric_compare rule requires a field name".into());
                    }
                    if !right.is_finite() {
                        return Err("numeric_compare threshold must be finite".into());
                    }
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RunOutcome {
    Succeeded,
    Failed,
    Indeterminate,
    Cancelled,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JudgmentSource {
    Deterministic,
    Nev,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepRunRecord {
    pub step_id: String,
    pub tool: TaskTool,
    pub target: String,
    pub command: String,
    pub output: String,
    pub error: Option<String>,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchNotification {
    pub watch_id: Uuid,
    pub message: String,
    pub emitted_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchRunRecord {
    pub run_id: Uuid,
    pub started_at: DateTime<Utc>,
    pub completed_at: DateTime<Utc>,
    pub outcome: RunOutcome,
    pub judgment_source: JudgmentSource,
    pub confidence: Option<f32>,
    pub judgment_reason: String,
    #[serde(default)]
    pub steps: Vec<StepRunRecord>,
    #[serde(default)]
    pub notifications: Vec<WatchNotification>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchDefinition {
    pub id: Uuid,
    pub name: String,
    pub status: WatchStatus,
    pub ir: ExecutionIr,
    pub created_at: DateTime<Utc>,
    pub last_run_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
    #[serde(default)]
    pub unread_notifications: u32,
    #[serde(default)]
    pub history: Vec<WatchRunRecord>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateWatchRequest {
    pub name: String,
    pub ir: ExecutionIr,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateWatchRequest {
    pub name: String,
    pub ir: ExecutionIr,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TaskProposalAction {
    Create,
    Update,
    Pause,
    Resume,
    Delete,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskProposal {
    pub proposal_id: Uuid,
    pub action: TaskProposalAction,
    pub task_id: Option<Uuid>,
    pub name: String,
    pub ir: Option<ExecutionIr>,
    pub summary: String,
}

/// Deterministic evaluation outcome before any Nev fallback.
#[derive(Debug, Clone, PartialEq)]
pub enum DeterministicEvaluation {
    Decided {
        outcome: RunOutcome,
        condition_matched: bool,
        reason: String,
    },
    NeedsNev {
        reason: String,
    },
}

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

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_ir() -> ExecutionIr {
        ExecutionIr {
            version: 1,
            schedule: TaskSchedule::Interval { every_seconds: 60 },
            steps: vec![TaskStep {
                id: "s1".into(),
                tool: TaskTool::NetworkShow,
                device: Some("router-a".into()),
                command: Some("show interfaces".into()),
                resource: None,
                host: None,
                destination: None,
                scope: None,
                count: None,
                size: None,
                df: None,
            }],
            success_rules: vec![SuccessRule::Contains {
                step_id: Some("s1".into()),
                pattern: "up".into(),
                case_sensitive: false,
            }],
            semantic_criterion: None,
            notification: NotificationPolicy::default(),
        }
    }

    #[test]
    fn rejects_config_commands_and_accepts_read_only_show() {
        assert!(is_read_only_show_command("show ip route"));
        assert!(is_read_only_show_command("show interfaces GigabitEthernet0/1"));
        assert!(is_read_only_show_command("display interface brief"));
        assert!(!is_read_only_show_command("configure terminal"));
        assert!(!is_read_only_show_command("show run; reload"));
        assert!(!is_read_only_show_command("write memory"));
        assert!(!is_read_only_show_command("erase startup-config"));
    }

    #[test]
    fn validates_ir_and_evaluates_deterministic_rules() {
        let ir = sample_ir();
        assert!(ir.validate().is_ok());

        let ok_step = StepRunRecord {
            step_id: "s1".into(),
            tool: TaskTool::NetworkShow,
            target: "router-a".into(),
            command: "show interfaces".into(),
            output: "Gi0/1 is UP".into(),
            error: None,
            duration_ms: 120,
        };
        assert!(matches!(
            evaluate_deterministic(&ir, &[ok_step.clone()]),
            DeterministicEvaluation::Decided {
                outcome: RunOutcome::Succeeded,
                condition_matched: true,
                ..
            }
        ));

        let mut fail_step = ok_step;
        fail_step.output = "Gi0/1 is administratively down".into();
        assert!(matches!(
            evaluate_deterministic(&ir, &[fail_step]),
            DeterministicEvaluation::Decided {
                outcome: RunOutcome::Failed,
                ..
            }
        ));
    }

    #[test]
    fn numeric_rule_falls_back_to_nev_when_unparseable() {
        let mut ir = sample_ir();
        ir.steps[0].tool = TaskTool::GetState;
        ir.steps[0].command = None;
        ir.steps[0].resource = Some("cpu".into());
        ir.success_rules = vec![SuccessRule::NumericCompare {
            step_id: "s1".into(),
            field: "usage".into(),
            operator: ComparisonOperator::Lt,
            right: 80.0,
        }];
        let bad = StepRunRecord {
            step_id: "s1".into(),
            tool: TaskTool::GetState,
            target: "router-a".into(),
            command: "get_state (cpu)".into(),
            output: "CPU load normal".into(),
            error: None,
            duration_ms: 50,
        };
        assert!(matches!(
            evaluate_deterministic(&ir, &[bad]),
            DeterministicEvaluation::NeedsNev { .. }
        ));
    }

    #[test]
    fn validates_schedule_variants() {
        assert!(TaskSchedule::Interval { every_seconds: 0 }.validate().is_err());
        assert!(TaskSchedule::Interval { every_seconds: 300 }.validate().is_ok());
        assert!(TaskSchedule::Daily { hour: 9, minute: 30 }.validate().is_ok());
        assert!(TaskSchedule::Daily { hour: 24, minute: 0 }.validate().is_err());
        assert!(TaskSchedule::Weekly { weekdays: vec![1, 5], hour: 8, minute: 0 }.validate().is_ok());
        assert!(TaskSchedule::Weekly { weekdays: vec![], hour: 8, minute: 0 }.validate().is_err());
        assert!(TaskSchedule::Weekly { weekdays: vec![7], hour: 8, minute: 0 }.validate().is_err());
        assert!(TaskSchedule::Once { run_at: Utc::now() }.validate().is_ok());
    }
}
