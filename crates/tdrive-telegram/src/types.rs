use serde::{Deserialize, Serialize};
use tdrive_core::ScannedRemoteMessage;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelegramUser {
    pub id: i64,
    pub first_name: String,
    pub last_name: Option<String>,
    pub username: Option<String>,
    pub phone: Option<String>,
    pub is_premium: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginChallenge {
    pub id: String,
    pub phone_masked: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SignInOutcome {
    Authorized(TelegramUser),
    PasswordRequired { hint: Option<String> },
}

#[derive(Debug, Clone)]
pub struct RemoteMessage {
    pub message_id: i32,
    pub date_unix: i64,
    pub text_or_caption: String,
    pub has_media: bool,
    pub media_name: Option<String>,
    pub media_size: u64,
    pub mime_type: Option<String>,
}

impl RemoteMessage {
    pub fn to_scanned(&self) -> ScannedRemoteMessage {
        ScannedRemoteMessage {
            message_id: self.message_id,
            date_unix: self.date_unix,
            text_or_caption: self.text_or_caption.clone(),
            has_media: self.has_media,
            media_name: self.media_name.clone(),
            media_size: self.media_size,
            mime_type: self.mime_type.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum SyncUpdate {
    NewOrEdited(RemoteMessage),
    Deleted(Vec<i32>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyTestResult {
    pub ok: bool,
    pub latency_ms: u64,
    pub target: String,
    pub message: String,
}
