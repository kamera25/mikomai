// Chat request, role, history, attachment, and device metadata contracts.
#[derive(uniffi::Enum)]
pub enum ChatRole {
    User,
    Assistant,
}
#[derive(uniffi::Record)]
pub struct HistoryEntry {
    pub role: ChatRole,
    pub text: String,
}
#[derive(uniffi::Enum)]
pub enum ChatAttachment {
    Text {
        name: String,
        text: String,
    },
    Image {
        name: String,
        mime_type: String,
        data: Vec<u8>,
    },
    File {
        name: String,
        mime_type: String,
        data: Vec<u8>,
    },
}
#[derive(uniffi::Record)]
pub struct RegisteredDevice {
    pub id: String,
    pub hostname: String,
    pub ip: String,
    pub device_type: String,
}
#[derive(uniffi::Record)]
pub struct ChatRequest {
    pub version: u32,
    pub message: String,
    pub history: Vec<HistoryEntry>,
    pub documents_dir: String,
    pub knowledge_dir: String,
    pub attachments: Vec<ChatAttachment>,
    pub devices: Vec<RegisteredDevice>,
    pub agent: bool,
}
impl From<ChatRequest> for mikomai_app::chat_input::ChatRequest {
    fn from(request: ChatRequest) -> Self {
        use mikomai_app::chat_input as input;
        Self {
            version: request.version,
            message: request.message,
            history: request
                .history
                .into_iter()
                .map(|h| input::HistoryEntry {
                    role: match h.role {
                        ChatRole::User => input::ChatRole::User,
                        ChatRole::Assistant => input::ChatRole::Assistant,
                    },
                    text: h.text,
                })
                .collect(),
            documents_dir: request.documents_dir,
            knowledge_dir: request.knowledge_dir,
            attachments: request
                .attachments
                .into_iter()
                .map(|a| match a {
                    ChatAttachment::Text { name, text } => {
                        input::ChatAttachment::Text { name, text }
                    }
                    ChatAttachment::Image {
                        name,
                        mime_type,
                        data,
                    } => input::ChatAttachment::Image {
                        name,
                        mime_type,
                        data,
                    },
                    ChatAttachment::File {
                        name,
                        mime_type,
                        data,
                    } => input::ChatAttachment::File {
                        name,
                        mime_type,
                        data,
                    },
                })
                .collect(),
            devices: request
                .devices
                .into_iter()
                .map(|d| input::RegisteredDevice {
                    id: d.id,
                    hostname: d.hostname,
                    ip: d.ip,
                    device_type: d.device_type,
                })
                .collect(),
            agent: request.agent,
        }
    }
}


impl From<mikomai_app::chat_input::ChatRole> for ChatRole {
    fn from(v: mikomai_app::chat_input::ChatRole) -> Self {
        match v {
            mikomai_app::chat_input::ChatRole::User => Self::User,
            mikomai_app::chat_input::ChatRole::Assistant => Self::Assistant,
        }
    }
}
impl From<ChatRole> for mikomai_app::chat_input::ChatRole {
    fn from(v: ChatRole) -> Self {
        match v {
            ChatRole::User => Self::User,
            ChatRole::Assistant => Self::Assistant,
        }
    }
}
