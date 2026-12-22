// Session history and edit command contracts.
#[derive(uniffi::Record)]
pub struct SessionProgressRecord {
    pub id: String,
    pub phase: String,
    pub next_action: String,
    pub detail: String,
}
impl From<SessionProgressRecord> for mikomai_app::sessions::SessionProgressRecord {
    fn from(v: SessionProgressRecord) -> Self {
        Self {
            id: v.id,
            phase: v.phase,
            next_action: v.next_action,
            detail: v.detail,
        }
    }
}
impl From<mikomai_app::sessions::SessionProgressRecord> for SessionProgressRecord {
    fn from(v: mikomai_app::sessions::SessionProgressRecord) -> Self {
        Self {
            id: v.id,
            phase: v.phase,
            next_action: v.next_action,
            detail: v.detail,
        }
    }
}
#[derive(uniffi::Record)]
pub struct SessionToolRecord {
    pub id: String,
    pub tool: String,
    pub output: String,
    pub succeeded: bool,
    pub command: String,
    pub session_id: Option<String>,
    pub message_id: Option<String>,
    pub is_historical: Option<bool>,
}
impl From<SessionToolRecord> for mikomai_app::sessions::SessionToolRecord {
    fn from(v: SessionToolRecord) -> Self {
        Self {
            id: v.id,
            tool: v.tool,
            output: v.output,
            succeeded: v.succeeded,
            command: v.command,
            session_id: v.session_id,
            message_id: v.message_id,
            is_historical: v.is_historical,
        }
    }
}
impl From<mikomai_app::sessions::SessionToolRecord> for SessionToolRecord {
    fn from(v: mikomai_app::sessions::SessionToolRecord) -> Self {
        Self {
            id: v.id,
            tool: v.tool,
            output: v.output,
            succeeded: v.succeeded,
            command: v.command,
            session_id: v.session_id,
            message_id: v.message_id,
            is_historical: v.is_historical,
        }
    }
}
#[derive(uniffi::Record)]
pub struct SessionMessageRecord {
    pub id: String,
    pub role: ChatRole,
    pub text: String,
    pub agent_goal: Option<String>,
    pub agent_progress: Option<Vec<SessionProgressRecord>>,
    pub attachments: Vec<String>,
    pub probe_results: Option<Vec<SessionToolRecord>>,
}
impl From<SessionMessageRecord> for mikomai_app::sessions::SessionMessageRecord {
    fn from(v: SessionMessageRecord) -> Self {
        Self {
            id: v.id,
            role: v.role.into(),
            text: v.text,
            agent_goal: v.agent_goal,
            agent_progress: v
                .agent_progress
                .map(|items| items.into_iter().map(Into::into).collect()),
            attachments: v.attachments,
            probe_results: v
                .probe_results
                .map(|items| items.into_iter().map(Into::into).collect()),
        }
    }
}
impl From<mikomai_app::sessions::SessionMessageRecord> for SessionMessageRecord {
    fn from(v: mikomai_app::sessions::SessionMessageRecord) -> Self {
        Self {
            id: v.id,
            role: v.role.into(),
            text: v.text,
            agent_goal: v.agent_goal,
            agent_progress: v
                .agent_progress
                .map(|items| items.into_iter().map(Into::into).collect()),
            attachments: v.attachments,
            probe_results: v
                .probe_results
                .map(|items| items.into_iter().map(Into::into).collect()),
        }
    }
}
#[derive(uniffi::Record)]
pub struct SessionRecord {
    pub id: String,
    pub title: String,
    pub messages: Vec<SessionMessageRecord>,
    pub updated_at: f64,
}
impl From<SessionRecord> for mikomai_app::sessions::SessionRecord {
    fn from(v: SessionRecord) -> Self {
        Self {
            id: v.id,
            title: v.title,
            messages: v.messages.into_iter().map(Into::into).collect(),
            updated_at: v.updated_at,
        }
    }
}
impl From<mikomai_app::sessions::SessionRecord> for SessionRecord {
    fn from(v: mikomai_app::sessions::SessionRecord) -> Self {
        Self {
            id: v.id,
            title: v.title,
            messages: v.messages.into_iter().map(Into::into).collect(),
            updated_at: v.updated_at,
        }
    }
}
#[derive(uniffi::Record)]
pub struct SessionStateRecord {
    pub sessions: Vec<SessionRecord>,
    pub active_session_id: Option<String>,
}
impl From<SessionStateRecord> for mikomai_app::sessions::SessionStateRecord {
    fn from(v: SessionStateRecord) -> Self {
        Self {
            sessions: v.sessions.into_iter().map(Into::into).collect(),
            active_session_id: v.active_session_id,
        }
    }
}
impl From<mikomai_app::sessions::SessionStateRecord> for SessionStateRecord {
    fn from(v: mikomai_app::sessions::SessionStateRecord) -> Self {
        Self {
            sessions: v.sessions.into_iter().map(Into::into).collect(),
            active_session_id: v.active_session_id,
        }
    }
}
#[derive(uniffi::Enum)]
pub enum SessionEdit {
    Normalize,
    Create { title: String },
    Select { id: String },
    Delete { id: String },
    Rename { id: String, title: String },
}
impl From<SessionEdit> for mikomai_app::sessions::SessionEdit {
    fn from(v: SessionEdit) -> Self {
        match v {
            SessionEdit::Normalize => Self::Normalize,
            SessionEdit::Create { title } => Self::Create { title },
            SessionEdit::Select { id } => Self::Select { id },
            SessionEdit::Delete { id } => Self::Delete { id },
            SessionEdit::Rename { id, title } => Self::Rename { id, title },
        }
    }
}
