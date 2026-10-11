//! Typed conversation history and its editing policy.
use crate::error::{AppError, ErrorCode};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionProgressRecord {
    pub id: String,
    pub phase: String,
    pub next_action: String,
    pub detail: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionToolRecord {
    pub id: String,
    pub tool: String,
    pub output: String,
    pub succeeded: bool,
    pub command: String,
    #[serde(rename = "sessionID")]
    pub session_id: Option<String>,
    #[serde(rename = "messageID")]
    pub message_id: Option<String>,
    pub is_historical: Option<bool>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionMessageRecord {
    pub id: String,
    pub role: crate::chat_input::ChatRole,
    pub text: String,
    pub agent_goal: Option<String>,
    pub agent_progress: Option<Vec<SessionProgressRecord>>,
    #[serde(default)]
    pub attachments: Vec<String>,
    pub probe_results: Option<Vec<SessionToolRecord>>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionRecord {
    pub id: String,
    pub title: String,
    pub messages: Vec<SessionMessageRecord>,
    pub updated_at: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionStateRecord {
    pub sessions: Vec<SessionRecord>,
    #[serde(rename = "activeSessionID")]
    pub active_session_id: Option<String>,
}
#[derive(Clone, Debug)]
pub enum SessionEdit {
    Normalize,
    Create { title: String },
    Select { id: String },
    Delete { id: String },
    Rename { id: String, title: String },
}
impl SessionStateRecord {
    pub fn edit(mut self, edit: SessionEdit, now: f64) -> Self {
        let exists = |id: &Option<String>, sessions: &[SessionRecord]| {
            id.as_ref().is_some_and(|id| {
                sessions
                    .iter()
                    .any(|s| crate::connections::same_id(&s.id, id))
            })
        };
        if !exists(&self.active_session_id, &self.sessions) {
            self.active_session_id = self.sessions.first().map(|s| s.id.clone());
        }
        let create = |state: &mut Self, title: String| {
            let id = uuid::Uuid::new_v4().to_string().to_uppercase();
            state.active_session_id = Some(id.clone());
            state.sessions.insert(
                0,
                SessionRecord {
                    id,
                    title,
                    messages: vec![],
                    updated_at: now,
                },
            );
        };
        match edit {
            SessionEdit::Normalize => {}
            SessionEdit::Create { title } => create(&mut self, title),
            SessionEdit::Select { id } => {
                if exists(&Some(id.clone()), &self.sessions) {
                    self.active_session_id = Some(id);
                }
            }
            SessionEdit::Delete { id } => {
                self.sessions
                    .retain(|s| !crate::connections::same_id(&s.id, &id));
                if !exists(&self.active_session_id, &self.sessions) {
                    self.active_session_id = self.sessions.first().map(|s| s.id.clone());
                }
                if self.sessions.is_empty() {
                    create(&mut self, "新しい会話".into());
                }
            }
            SessionEdit::Rename { id, title } => {
                let title = title.trim();
                if !title.is_empty() {
                    if let Some(s) = self
                        .sessions
                        .iter_mut()
                        .find(|s| crate::connections::same_id(&s.id, &id))
                    {
                        s.title = title.into();
                    }
                }
            }
        }
        self
    }
    pub fn validate(&self) -> Result<(), AppError> {
        let invalid = |message| AppError::new(ErrorCode::InvalidInput, false, message);
        let uuid = |id: &str| {
            uuid::Uuid::parse_str(id).map_err(|_| invalid("session record ID must be UUID"))
        };
        let mut ids = std::collections::HashSet::new();
        for session in &self.sessions {
            if !ids.insert(uuid(&session.id)?) {
                return Err(invalid("duplicate session ID"));
            }
            if !session.updated_at.is_finite() {
                return Err(invalid("invalid session timestamp"));
            }
            let mut messages = std::collections::HashSet::new();
            for message in &session.messages {
                if !messages.insert(uuid(&message.id)?) {
                    return Err(invalid("duplicate message ID"));
                }
                for p in message.agent_progress.iter().flatten() {
                    uuid(&p.id)?;
                }
                for t in message.probe_results.iter().flatten() {
                    uuid(&t.id)?;
                    if let Some(id) = &t.session_id {
                        uuid(id)?;
                    }
                    if let Some(id) = &t.message_id {
                        uuid(id)?;
                    }
                }
            }
        }
        if let Some(id) = &self.active_session_id {
            if !ids.contains(&uuid(id)?) {
                return Err(invalid("active session is missing"));
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn editing_preserves_content_and_replaces_last_session() {
        let id = uuid::Uuid::new_v4().to_string();
        let state = SessionStateRecord {
            sessions: vec![SessionRecord {
                id: id.clone(),
                title: "old".into(),
                messages: vec![SessionMessageRecord {
                    id: uuid::Uuid::new_v4().to_string(),
                    role: crate::chat_input::ChatRole::User,
                    text: "日本語の質問".into(),
                    agent_goal: None,
                    agent_progress: None,
                    attachments: vec!["note.md".into()],
                    probe_results: None,
                }],
                updated_at: 123.0,
            }],
            active_session_id: Some(id.clone()),
        };
        state.validate().unwrap();
        let renamed = state.clone().edit(
            SessionEdit::Rename {
                id: id.to_uppercase(),
                title: "  title  ".into(),
            },
            124.0,
        );
        assert_eq!(renamed.sessions[0].messages, state.sessions[0].messages);
        assert_eq!(renamed.sessions[0].title, "title");
        let deleted = renamed.edit(SessionEdit::Delete { id }, 125.0);
        assert_eq!(deleted.sessions.len(), 1);
        assert_eq!(
            deleted.active_session_id,
            Some(deleted.sessions[0].id.clone())
        );
        assert_eq!(deleted.sessions[0].updated_at, 125.0);
        deleted.validate().unwrap();
    }
    #[test]
    fn invalid_identity_cannot_be_saved() {
        let invalid = SessionStateRecord {
            sessions: vec![],
            active_session_id: Some(uuid::Uuid::new_v4().to_string()),
        };
        let engine = crate::api::test_engine();
        assert_eq!(
            engine
                .submit(crate::api::Command::SaveSessions { state: invalid })
                .unwrap_err()
                .code,
            ErrorCode::InvalidInput
        );
    }
}
