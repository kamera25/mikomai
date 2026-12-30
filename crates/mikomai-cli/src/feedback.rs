use mikomai_app::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const FEEDBACK_LOG_FILE_NAME: &str = "feedback-logs.jsonl";
pub const LAST_TASK_FILE_NAME: &str = "cli-last-task.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgentProgressSnapshot {
    pub detail: String,
    pub next_action: String,
    pub phase: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProbeResultSnapshot {
    pub command: Option<String>,
    pub output: String,
    pub succeeded: bool,
    pub tool: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LastTaskRecord {
    #[serde(default)]
    pub agent_goal: Option<String>,
    #[serde(default)]
    pub agent_progress: Vec<AgentProgressSnapshot>,
    pub assistant_response: String,
    pub message_id: String,
    #[serde(default)]
    pub probe_results: Vec<ProbeResultSnapshot>,
    pub task_id: String,
    pub timestamp: String,
    #[serde(default)]
    pub user_attachments: Vec<String>,
    pub user_prompt: String,
}

/// JSONL schema compatible with macOS `MessageFeedbackLogEntry`.
/// Fields are kept in alphabetical order to match Swift's `.sortedKeys`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FeedbackLogEntry {
    pub agent_goal: Option<String>,
    pub agent_progress: Vec<AgentProgressSnapshot>,
    pub assistant_response: String,
    pub comment: Option<String>,
    pub id: String,
    pub message_id: String,
    pub probe_results: Vec<ProbeResultSnapshot>,
    pub rating: String,
    pub session_id: Option<String>,
    pub session_title: Option<String>,
    pub status: String,
    pub task_id: Option<String>,
    pub timestamp: String,
    pub user_attachments: Vec<String>,
    pub user_prompt: Option<String>,
}

pub fn now_iso8601() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

pub fn default_app_data_dir() -> Option<PathBuf> {
    if let Some(graph_db_path) = std::env::var_os("MIKOMAI_GRAPH_DB_PATH") {
        let path = PathBuf::from(graph_db_path);
        return Some(
            path.parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from(".")),
        );
    }
    let home = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("LOCALAPPDATA"))
            .or_else(|| std::env::var_os("USERPROFILE"))
    } else {
        std::env::var_os("HOME")
    }?;
    let root = PathBuf::from(home);
    Some(if cfg!(target_os = "windows") {
        root.join("Mikomai")
    } else {
        root.join("Library/Application Support/Mikomai")
    })
}

pub fn feedback_log_path() -> AppResult<PathBuf> {
    if let Some(explicit) = std::env::var_os("MIKOMAI_FEEDBACK_LOG_PATH") {
        return Ok(PathBuf::from(explicit));
    }
    default_app_data_dir()
        .map(|dir| dir.join(FEEDBACK_LOG_FILE_NAME))
        .ok_or_else(|| AppError::internal("Unable to determine feedback log path"))
}

pub fn last_task_path() -> AppResult<PathBuf> {
    if let Some(explicit) = std::env::var_os("MIKOMAI_LAST_TASK_PATH") {
        return Ok(PathBuf::from(explicit));
    }
    default_app_data_dir()
        .map(|dir| dir.join(LAST_TASK_FILE_NAME))
        .ok_or_else(|| AppError::internal("Unable to determine last task path"))
}

pub fn save_last_task(path: &Path, record: &LastTaskRecord) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| AppError::internal(format!("Failed to create directory: {e}")))?;
        }
    }
    let json = serde_json::to_string_pretty(record)
        .map_err(|e| AppError::internal(format!("Failed to serialize last task: {e}")))?;
    let tmp_path = path.with_extension(format!("tmp-{}", uuid::Uuid::new_v4()));
    std::fs::write(&tmp_path, json.as_bytes())
        .map_err(|e| AppError::internal(format!("Failed to write last task temp file: {e}")))?;
    if let Err(err) = std::fs::rename(&tmp_path, path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(AppError::internal(format!(
            "Failed to replace last task file: {err}"
        )));
    }
    Ok(())
}

pub fn load_last_task(path: &Path) -> AppResult<LastTaskRecord> {
    let content = match std::fs::read_to_string(path) {
        Ok(content) => content,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Err(AppError::not_found(
                "直前に実行した課題の記録が見つかりません。先に chat を実行してください。",
            ));
        }
        Err(err) => {
            return Err(AppError::internal(format!(
                "Failed to read last task file: {err}"
            )));
        }
    };
    serde_json::from_str(&content)
        .map_err(|e| AppError::internal(format!("Failed to parse last task file: {e}")))
}

pub fn append_feedback_entry(path: &Path, entry: &FeedbackLogEntry) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| AppError::internal(format!("Failed to create directory: {e}")))?;
        }
    }
    let line = serde_json::to_string(entry)
        .map_err(|e| AppError::internal(format!("Failed to serialize feedback entry: {e}")))?;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| AppError::internal(format!("Failed to open feedback log: {e}")))?;
    writeln!(file, "{line}")
        .map_err(|e| AppError::internal(format!("Failed to append feedback log: {e}")))?;
    Ok(())
}

pub fn make_bad_entry(record: &LastTaskRecord, comment: Option<&str>) -> FeedbackLogEntry {
    let normalized_comment = comment
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    FeedbackLogEntry {
        agent_goal: record.agent_goal.clone(),
        agent_progress: record.agent_progress.clone(),
        assistant_response: record.assistant_response.clone(),
        comment: normalized_comment,
        id: uuid::Uuid::new_v4().to_string().to_uppercase(),
        message_id: record.message_id.clone(),
        probe_results: record.probe_results.clone(),
        rating: "bad".to_owned(),
        session_id: None,
        session_title: Some("CLI".to_owned()),
        status: "pending".to_owned(),
        task_id: Some(record.task_id.clone()),
        timestamp: now_iso8601(),
        user_attachments: record.user_attachments.clone(),
        user_prompt: Some(record.user_prompt.clone()),
    }
}

pub fn record_bad_from_last_task(
    last_task: &Path,
    feedback_log: &Path,
    comment: Option<&str>,
) -> AppResult<FeedbackLogEntry> {
    let record = load_last_task(last_task)?;
    let entry = make_bad_entry(&record, comment);
    append_feedback_entry(feedback_log, &entry)?;
    Ok(entry)
}

pub fn format_bad_output(
    entry: &FeedbackLogEntry,
    log_path: &Path,
    json: bool,
) -> AppResult<String> {
    if json {
        return serde_json::to_string(&serde_json::json!({
            "ok": true,
            "data": entry,
            "log_path": log_path,
        }))
        .map_err(|e| AppError::internal(e.to_string()));
    }
    let mut lines = vec![
        "Badとしてフィードバックを記録しました。".to_owned(),
        format!("task_id: {}", entry.task_id.as_deref().unwrap_or("(none)")),
        format!("prompt: {}", entry.user_prompt.as_deref().unwrap_or("")),
    ];
    if let Some(comment) = entry.comment.as_deref() {
        lines.push(format!("comment: {comment}"));
    }
    lines.push(format!("log: {}", log_path.display()));
    Ok(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "mikomai-cli-feedback-{label}-{}",
            uuid::Uuid::new_v4()
        ))
    }

    #[test]
    fn saves_last_task_and_appends_bad_feedback_entry() {
        let dir = temp_dir("append");
        let last_task = dir.join(LAST_TASK_FILE_NAME);
        let log_path = dir.join(FEEDBACK_LOG_FILE_NAME);
        let record = LastTaskRecord {
            agent_goal: Some("F220のVLAN設定方法を教えて".into()),
            agent_progress: vec![AgentProgressSnapshot {
                phase: "search".into(),
                next_action: "answer".into(),
                detail: "found vlan doc".into(),
            }],
            assistant_response: "間違った回答".into(),
            message_id: uuid::Uuid::new_v4().to_string().to_uppercase(),
            probe_results: vec![ProbeResultSnapshot {
                tool: "get_state".into(),
                command: Some("show vlan".into()),
                output: "vlan 1".into(),
                succeeded: true,
            }],
            task_id: "task-123".into(),
            timestamp: now_iso8601(),
            user_attachments: vec!["config.txt".into()],
            user_prompt: "F220のVLAN設定方法を教えて".into(),
        };
        save_last_task(&last_task, &record).unwrap();

        let entry =
            record_bad_from_last_task(&last_task, &log_path, Some("  VLAN番号が違う  ")).unwrap();
        assert_eq!(entry.rating, "bad");
        assert_eq!(entry.status, "pending");
        assert_eq!(entry.task_id.as_deref(), Some("task-123"));
        assert_eq!(entry.comment.as_deref(), Some("VLAN番号が違う"));
        assert_eq!(entry.session_title.as_deref(), Some("CLI"));
        assert_eq!(
            entry.user_prompt.as_deref(),
            Some("F220のVLAN設定方法を教えて")
        );
        assert_eq!(entry.assistant_response, "間違った回答");
        assert_eq!(entry.user_attachments, vec!["config.txt".to_owned()]);
        assert_eq!(entry.probe_results.len(), 1);
        assert_eq!(entry.agent_progress.len(), 1);

        let lines: Vec<_> = std::fs::read_to_string(&log_path)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0]["rating"], "bad");
        assert_eq!(lines[0]["task_id"], "task-123");
        assert_eq!(lines[0]["message_id"], record.message_id);
        assert_eq!(lines[0]["status"], "pending");
        assert_eq!(lines[0]["comment"], "VLAN番号が違う");
        assert!(
            chrono::DateTime::parse_from_rfc3339(lines[0]["timestamp"].as_str().unwrap()).is_ok()
        );

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn empty_comment_becomes_null_and_missing_last_task_errors() {
        let dir = temp_dir("missing");
        let last_task = dir.join(LAST_TASK_FILE_NAME);
        let log_path = dir.join(FEEDBACK_LOG_FILE_NAME);

        let err = record_bad_from_last_task(&last_task, &log_path, None).unwrap_err();
        assert!(err.user_message.contains("直前に実行した課題"));

        let record = LastTaskRecord {
            agent_goal: None,
            agent_progress: vec![],
            assistant_response: "応答".into(),
            message_id: uuid::Uuid::new_v4().to_string().to_uppercase(),
            probe_results: vec![],
            task_id: "task-empty".into(),
            timestamp: now_iso8601(),
            user_attachments: vec![],
            user_prompt: "質問".into(),
        };
        save_last_task(&last_task, &record).unwrap();
        let entry = record_bad_from_last_task(&last_task, &log_path, Some("   ")).unwrap();
        assert_eq!(entry.comment, None);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn appends_multiple_entries_as_jsonl() {
        let dir = temp_dir("multiple");
        let last_task = dir.join(LAST_TASK_FILE_NAME);
        let log_path = dir.join(FEEDBACK_LOG_FILE_NAME);
        let record = LastTaskRecord {
            agent_goal: None,
            agent_progress: vec![],
            assistant_response: "応答".into(),
            message_id: uuid::Uuid::new_v4().to_string().to_uppercase(),
            probe_results: vec![],
            task_id: "task-multi".into(),
            timestamp: now_iso8601(),
            user_attachments: vec![],
            user_prompt: "質問".into(),
        };
        save_last_task(&last_task, &record).unwrap();
        record_bad_from_last_task(&last_task, &log_path, Some("1回目")).unwrap();
        record_bad_from_last_task(&last_task, &log_path, Some("2回目")).unwrap();

        let text = std::fs::read_to_string(&log_path).unwrap();
        assert_eq!(text.lines().count(), 2);

        let _ = std::fs::remove_dir_all(dir);
    }
}
