use super::domain;
use super::mutations::load_definitions;

/// Detects explicit natural-language requests to create/pause/resume/delete/update a
/// scheduled task from chat and produces a typed proposal for user approval.
pub(crate) fn maybe_propose_from_chat(
    service: &crate::MikomaiService,
    message: &str,
    devices: &[crate::chat_input::RegisteredDevice],
) -> Option<domain::TaskProposal> {
    let trimmed = message.trim();
    let lower = trimmed.to_ascii_lowercase();
    let task_keyword = trimmed.contains("定期")
        || trimmed.contains("タスク")
        || trimmed.contains("スケジュール")
        || trimmed.contains("予約")
        || lower.contains("schedule");
    if !task_keyword {
        return None;
    }

    let action_intent = trimmed.contains("作成")
        || trimmed.contains("登録")
        || trimmed.contains("起票")
        || trimmed.contains("追加")
        || trimmed.contains("設定")
        || trimmed.contains("実行して")
        || trimmed.contains("確認して")
        || trimmed.contains("停止")
        || trimmed.contains("一時停止")
        || trimmed.contains("再開")
        || trimmed.contains("削除")
        || trimmed.contains("変更")
        || trimmed.contains("更新");
    if !action_intent {
        return None;
    }

    // Never turn pure "what is / how to" questions into task proposals.
    if trimmed.contains("教えて") || trimmed.contains("とは") || trimmed.contains("方法") {
        return None;
    }

    let existing = load_definitions(service).unwrap_or_default();
    let matched_task = existing.iter().find(|t| trimmed.contains(&t.name));

    if trimmed.contains("削除") {
        let task = matched_task?;
        return Some(domain::TaskProposal {
            proposal_id: uuid::Uuid::new_v4(),
            action: domain::TaskProposalAction::Delete,
            task_id: Some(task.id),
            name: task.name.clone(),
            ir: None,
            summary: format!(
                "タスク「{}」を削除し、スケジュールと履歴を消去します。",
                task.name
            ),
        });
    }
    if trimmed.contains("停止") || trimmed.contains("一時停止") {
        let task = matched_task?;
        return Some(domain::TaskProposal {
            proposal_id: uuid::Uuid::new_v4(),
            action: domain::TaskProposalAction::Pause,
            task_id: Some(task.id),
            name: task.name.clone(),
            ir: None,
            summary: format!("タスク「{}」を一時停止します。", task.name),
        });
    }
    if trimmed.contains("再開") {
        let task = matched_task?;
        return Some(domain::TaskProposal {
            proposal_id: uuid::Uuid::new_v4(),
            action: domain::TaskProposalAction::Resume,
            task_id: Some(task.id),
            name: task.name.clone(),
            ir: None,
            summary: format!("タスク「{}」を再開します。", task.name),
        });
    }

    // Build create or update proposal from deterministic parsing of schedule + command/tool.
    let schedule = parse_schedule_from_text(trimmed);
    let device = devices
        .iter()
        .find(|d| trimmed.contains(&d.hostname) || (!d.ip.is_empty() && trimmed.contains(&d.ip)))
        .map(|d| d.hostname.clone());

    let step = if let Some(show_cmd) = extract_show_command(trimmed) {
        let mut s = domain::TaskStep::empty("step-1", domain::TaskTool::NetworkShow);
        s.device = device.clone();
        s.command = Some(show_cmd);
        s
    } else if lower.contains("ping") {
        let host = extract_host_after(trimmed, "ping").unwrap_or_else(|| "1.1.1.1".into());
        let mut s = domain::TaskStep::empty("step-1", domain::TaskTool::SelfNetworkPing);
        s.host = Some(host);
        s.count = Some(4);
        s
    } else if lower.contains("cpu") || trimmed.contains("CPU") {
        let mut s = domain::TaskStep::empty("step-1", domain::TaskTool::GetState);
        s.device = device.clone();
        s.resource = Some("cpu".into());
        s
    } else if lower.contains("arp") || lower.contains("mac") {
        let mut s = domain::TaskStep::empty("step-1", domain::TaskTool::GetState);
        s.device = device.clone();
        s.resource = Some("arp".into());
        s
    } else if trimmed.contains("ルート") || lower.contains("route") {
        let mut s = domain::TaskStep::empty(
            "step-1",
            if device.is_some() {
                domain::TaskTool::FetchRouting
            } else {
                domain::TaskTool::SelfNetworkRoute
            },
        );
        s.device = device.clone();
        s.scope = if device.is_some() {
            None
        } else {
            Some("default".into())
        };
        s
    } else if trimmed.contains("コンフィグ") || lower.contains("config") {
        let mut s = domain::TaskStep::empty("step-1", domain::TaskTool::FetchConfig);
        s.device = device.clone();
        s
    } else {
        return None;
    };

    if step.validate().is_err() {
        return None;
    }

    let notify_enabled = trimmed.contains("通知") || trimmed.contains("アラート");
    let steps = vec![step.clone()];
    let (extractors, answer_template) =
        match crate::llm_runtime::generate_task_parse_ir_for(service, trimmed, &steps, &[], None) {
            Some(gen) => (gen.extractors, gen.answer_template),
            None => (Vec::new(), None),
        };
    let ir = domain::ExecutionIr {
        version: 1,
        schedule: schedule.clone(),
        steps,
        success_rules: vec![domain::SuccessRule::NoError],
        semantic_criterion: None,
        extractors,
        answer_template,
        notification: domain::NotificationPolicy {
            enabled: notify_enabled,
            on_failure: true,
            on_condition_match: false,
            message: String::new(),
        },
    };
    ir.validate().ok()?;

    let action = if matched_task.is_some() && (trimmed.contains("変更") || trimmed.contains("更新"))
    {
        domain::TaskProposalAction::Update
    } else {
        domain::TaskProposalAction::Create
    };
    let target_label = step
        .device
        .as_deref()
        .or(step.host.as_deref())
        .unwrap_or("localhost");
    let cmd_label = step.display_command();
    let name = matched_task.map(|t| t.name.clone()).unwrap_or_else(|| {
        if cmd_label.contains(target_label) {
            cmd_label
        } else {
            format!("{target_label} {cmd_label}")
        }
    });
    let summary = format!(
        "{}タスク「{}」を提案します。内容を確認して承認してください。",
        if action == domain::TaskProposalAction::Update {
            "更新"
        } else {
            "新規"
        },
        name
    );

    Some(domain::TaskProposal {
        proposal_id: uuid::Uuid::new_v4(),
        action,
        task_id: matched_task.map(|t| t.id),
        name,
        ir: Some(ir),
        summary,
    })
}

fn parse_schedule_from_text(text: &str) -> domain::TaskSchedule {
    domain::parse_schedule_strict(text)
        .unwrap_or(domain::TaskSchedule::Interval { every_seconds: 300 })
}

fn extract_show_command(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let start = lower.find("show ")?;
    let tail = &text[start..];
    let stop_at = tail
        .find(['を', 'が', 'に', 'で', 'と', '、', '。', '\n', '`'])
        .unwrap_or(tail.len());
    let cmd = tail[..stop_at].trim().to_string();
    domain::is_read_only_show_command(&cmd).then_some(cmd)
}

fn extract_host_after(text: &str, keyword: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let idx = lower.find(keyword)? + keyword.len();
    let tail = text[idx..].trim_start();
    let token: String = tail
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || "._-:%".contains(*c))
        .collect();
    (!token.is_empty()).then_some(token)
}
