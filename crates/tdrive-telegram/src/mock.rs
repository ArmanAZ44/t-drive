use async_trait::async_trait;
use parking_lot::Mutex;
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Arc;
use tdrive_core::mask_phone;
use uuid::Uuid;

use crate::backend::{ProgressCallback, TelegramBackend};
use crate::error::{TelegramError, TelegramResult};
use crate::types::{LoginChallenge, RemoteMessage, SignInOutcome, SyncUpdate, TelegramUser};

#[derive(Debug, Clone)]
struct StoredMsg {
    meta: RemoteMessage,
    bytes: Vec<u8>,
}

#[derive(Debug)]
struct MockState {
    authorized: bool,
    user: TelegramUser,
    expected_code: String,
    required_password: Option<String>,
    password_hint: Option<String>,
    pending_challenge: Option<String>,
    awaiting_password: bool,
    next_id: i32,
    messages: BTreeMap<i32, StoredMsg>,
    deleted_ids: Vec<i32>,
    offline: bool,
    flood_wait_remaining: u64,
    file_ref_expired_failures: u32,
    connected: bool,
    upload_file_calls: u64,
}

/// Complete in-memory Saved Messages mock with fault injection for deterministic tests.
#[derive(Clone)]
pub struct MockTelegramBackend {
    state: Arc<Mutex<MockState>>,
}

impl MockTelegramBackend {
    pub fn new(user: TelegramUser, authorized: bool) -> Self {
        Self {
            state: Arc::new(Mutex::new(MockState {
                authorized,
                user,
                expected_code: "12345".into(),
                required_password: None,
                password_hint: None,
                pending_challenge: None,
                awaiting_password: false,
                next_id: 1,
                messages: BTreeMap::new(),
                deleted_ids: Vec::new(),
                offline: false,
                flood_wait_remaining: 0,
                file_ref_expired_failures: 0,
                connected: true,
                upload_file_calls: 0,
            })),
        }
    }

    pub fn authorized_default() -> Self {
        Self::new(
            TelegramUser {
                id: 42_000_001,
                first_name: "Demo".into(),
                last_name: Some("User".into()),
                username: Some("demo_tdrive".into()),
                phone: Some("+989120000001".into()),
                is_premium: false,
            },
            true,
        )
    }

    pub fn with_auth_flow(
        self,
        code: impl Into<String>,
        password: Option<String>,
        hint: Option<String>,
    ) -> Self {
        {
            let mut s = self.state.lock();
            s.expected_code = code.into();
            s.required_password = password;
            s.password_hint = hint;
            s.authorized = false;
        }
        self
    }

    /// Seed an untagged foreign message into Saved Messages to exercise the read-only `/Inbox` folder.
    pub fn seed_foreign_media(&self, file_name: &str, caption: &str, bytes: Vec<u8>) -> i32 {
        let mut s = self.state.lock();
        let id = s.next_id;
        s.next_id += 1;
        let meta = RemoteMessage {
            message_id: id,
            date_unix: chrono_now(),
            text_or_caption: caption.to_string(),
            has_media: true,
            media_name: Some(file_name.to_string()),
            media_size: bytes.len() as u64,
            mime_type: Some("application/octet-stream".into()),
        };
        s.messages.insert(id, StoredMsg { meta, bytes });
        id
    }

    /// Simulate another device creating a message in Saved Messages.
    pub fn simulate_remote_device_message(
        &self,
        text_or_caption: &str,
        file_name: Option<&str>,
        bytes: Vec<u8>,
    ) -> i32 {
        let mut s = self.state.lock();
        let id = s.next_id;
        s.next_id += 1;
        let has_media = !bytes.is_empty() || file_name.is_some();
        let meta = RemoteMessage {
            message_id: id,
            date_unix: chrono_now(),
            text_or_caption: text_or_caption.to_string(),
            has_media,
            media_name: file_name.map(str::to_string),
            media_size: bytes.len() as u64,
            mime_type: has_media.then(|| "application/octet-stream".into()),
        };
        s.messages.insert(id, StoredMsg { meta, bytes });
        id
    }

    pub fn inject_flood_wait(&self, seconds: u64) {
        self.state.lock().flood_wait_remaining = seconds;
    }

    pub fn inject_file_ref_expired(&self, fail_count: u32) {
        self.state.lock().file_ref_expired_failures = fail_count;
    }

    pub fn set_offline(&self, offline: bool) {
        self.state.lock().offline = offline;
    }

    pub fn message_exists(&self, message_id: i32) -> bool {
        self.state.lock().messages.contains_key(&message_id)
    }

    pub fn message_count(&self) -> usize {
        self.state.lock().messages.len()
    }

    pub fn upload_file_calls(&self) -> u64 {
        self.state.lock().upload_file_calls
    }

    fn check_health(s: &mut MockState) -> TelegramResult<()> {
        if s.offline {
            return Err(TelegramError::Network("simulated network loss".into()));
        }
        if s.flood_wait_remaining > 0 {
            let secs = s.flood_wait_remaining;
            s.flood_wait_remaining = 0;
            return Err(TelegramError::FloodWait { seconds: secs });
        }
        Ok(())
    }

    fn check_auth(s: &mut MockState) -> TelegramResult<()> {
        Self::check_health(s)?;
        if !s.authorized {
            return Err(TelegramError::Unauthorized);
        }
        Ok(())
    }
}

#[async_trait]
impl TelegramBackend for MockTelegramBackend {
    async fn is_authorized(&self) -> TelegramResult<bool> {
        let mut s = self.state.lock();
        Self::check_health(&mut s)?;
        Ok(s.authorized)
    }

    async fn request_login_code(
        &self,
        phone: &str,
        api_hash: &str,
    ) -> TelegramResult<LoginChallenge> {
        let mut s = self.state.lock();
        Self::check_health(&mut s)?;
        if api_hash.len() != 32 {
            return Err(TelegramError::ApiCredentialsInvalid);
        }
        let cid = Uuid::new_v4().to_string();
        s.pending_challenge = Some(cid.clone());
        s.awaiting_password = false;
        Ok(LoginChallenge {
            id: cid,
            phone_masked: mask_phone(phone),
        })
    }

    async fn sign_in(
        &self,
        challenge: &LoginChallenge,
        code: &str,
    ) -> TelegramResult<SignInOutcome> {
        let mut s = self.state.lock();
        Self::check_health(&mut s)?;
        if s.pending_challenge.as_deref() != Some(challenge.id.as_str()) {
            return Err(TelegramError::CodeExpired);
        }
        if code.trim() != s.expected_code {
            return Err(TelegramError::InvalidCode);
        }
        if s.required_password.is_some() {
            s.awaiting_password = true;
            return Ok(SignInOutcome::PasswordRequired {
                hint: s.password_hint.clone(),
            });
        }
        s.authorized = true;
        s.pending_challenge = None;
        Ok(SignInOutcome::Authorized(s.user.clone()))
    }

    async fn check_password(&self, password: &str) -> TelegramResult<TelegramUser> {
        let mut s = self.state.lock();
        Self::check_health(&mut s)?;
        if !s.awaiting_password {
            return Err(TelegramError::Unauthorized);
        }
        if s.required_password.as_deref() != Some(password) {
            return Err(TelegramError::InvalidPassword);
        }
        s.authorized = true;
        s.awaiting_password = false;
        s.pending_challenge = None;
        Ok(s.user.clone())
    }

    async fn sign_out(&self) -> TelegramResult<()> {
        let mut s = self.state.lock();
        s.authorized = false;
        s.awaiting_password = false;
        s.pending_challenge = None;
        Ok(())
    }

    async fn get_me(&self) -> TelegramResult<TelegramUser> {
        let mut s = self.state.lock();
        Self::check_auth(&mut s)?;
        Ok(s.user.clone())
    }

    async fn list_saved_messages(&self) -> TelegramResult<Vec<RemoteMessage>> {
        let mut s = self.state.lock();
        Self::check_auth(&mut s)?;
        Ok(s.messages.values().map(|m| m.meta.clone()).collect())
    }

    async fn get_messages_by_ids(&self, message_ids: &[i32]) -> TelegramResult<Vec<RemoteMessage>> {
        let mut s = self.state.lock();
        Self::check_auth(&mut s)?;
        Ok(message_ids
            .iter()
            .filter_map(|id| s.messages.get(id).map(|m| m.meta.clone()))
            .collect())
    }

    async fn send_text_message(&self, text: &str) -> TelegramResult<RemoteMessage> {
        let mut s = self.state.lock();
        Self::check_auth(&mut s)?;
        let id = s.next_id;
        s.next_id += 1;
        let meta = RemoteMessage {
            message_id: id,
            date_unix: chrono_now(),
            text_or_caption: text.to_string(),
            has_media: false,
            media_name: None,
            media_size: 0,
            mime_type: None,
        };
        s.messages.insert(
            id,
            StoredMsg {
                meta: meta.clone(),
                bytes: Vec::new(),
            },
        );
        Ok(meta)
    }

    async fn upload_document(
        &self,
        file_name: &str,
        caption: &str,
        data: Vec<u8>,
        progress: Option<ProgressCallback>,
    ) -> TelegramResult<RemoteMessage> {
        let total = data.len() as u64;
        if let Some(cb) = &progress {
            cb(0, total);
        }
        let mut s = self.state.lock();
        Self::check_auth(&mut s)?;
        let id = s.next_id;
        s.next_id += 1;
        let meta = RemoteMessage {
            message_id: id,
            date_unix: chrono_now(),
            text_or_caption: caption.to_string(),
            has_media: true,
            media_name: Some(file_name.to_string()),
            media_size: total,
            mime_type: Some("application/octet-stream".into()),
        };
        s.messages.insert(
            id,
            StoredMsg {
                meta: meta.clone(),
                bytes: data,
            },
        );
        drop(s);
        if let Some(cb) = &progress {
            cb(total, total);
        }
        Ok(meta)
    }

    async fn upload_document_file(
        &self,
        file_name: &str,
        caption: &str,
        local_path: &Path,
        offset: u64,
        length: u64,
        progress: Option<ProgressCallback>,
    ) -> TelegramResult<RemoteMessage> {
        self.state.lock().upload_file_calls += 1;
        let mut file = std::fs::File::open(local_path)
            .map_err(|e| TelegramError::Backend(format!("failed to open upload spool: {e}")))?;
        file.seek(SeekFrom::Start(offset))
            .map_err(|e| TelegramError::Backend(format!("failed to seek upload spool: {e}")))?;
        let mut buf = vec![0u8; length as usize];
        file.read_exact(&mut buf)
            .map_err(|e| TelegramError::Backend(format!("failed to read upload spool: {e}")))?;
        self.upload_document(file_name, caption, buf, progress)
            .await
    }

    async fn edit_message_text(&self, message_id: i32, new_text: &str) -> TelegramResult<()> {
        let mut s = self.state.lock();
        Self::check_auth(&mut s)?;
        let entry = s
            .messages
            .get_mut(&message_id)
            .ok_or_else(|| TelegramError::NotFound(format!("message {message_id}")))?;
        entry.meta.text_or_caption = new_text.to_string();
        Ok(())
    }

    async fn delete_messages(&self, message_ids: &[i32]) -> TelegramResult<()> {
        let mut s = self.state.lock();
        Self::check_auth(&mut s)?;
        for id in message_ids {
            if s.messages.remove(id).is_some() {
                s.deleted_ids.push(*id);
            }
        }
        Ok(())
    }

    async fn download_range(
        &self,
        message_id: i32,
        offset: u64,
        len: u64,
    ) -> TelegramResult<Vec<u8>> {
        let mut s = self.state.lock();
        Self::check_auth(&mut s)?;
        if s.file_ref_expired_failures > 0 {
            s.file_ref_expired_failures -= 1;
            // Real backend refreshes automatically once; mock surfaces it when testing retry.
            return Err(TelegramError::FileReferenceExpired);
        }
        let msg = s
            .messages
            .get(&message_id)
            .ok_or_else(|| TelegramError::NotFound(format!("message {message_id}")))?;
        if offset >= msg.bytes.len() as u64 {
            return Ok(Vec::new());
        }
        let start = offset as usize;
        let end = (offset.saturating_add(len)).min(msg.bytes.len() as u64) as usize;
        Ok(msg.bytes[start..end].to_vec())
    }

    async fn poll_updates(&self, since_msg_id: i32) -> TelegramResult<Vec<SyncUpdate>> {
        let mut s = self.state.lock();
        Self::check_auth(&mut s)?;
        let mut updates = Vec::new();
        for (_, msg) in s.messages.range((since_msg_id + 1)..) {
            updates.push(SyncUpdate::NewOrEdited(msg.meta.clone()));
        }
        if !s.deleted_ids.is_empty() {
            let drained = std::mem::take(&mut s.deleted_ids);
            updates.push(SyncUpdate::Deleted(drained));
        }
        Ok(updates)
    }

    async fn disconnect(&self) -> TelegramResult<()> {
        self.state.lock().connected = false;
        Ok(())
    }
}

fn chrono_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn mock_auth_and_2fa_flow() {
        let backend = MockTelegramBackend::authorized_default().with_auth_flow(
            "99887",
            Some("my2fa".into()),
            Some("fav".into()),
        );
        assert!(!backend.is_authorized().await.unwrap());
        let ch = backend
            .request_login_code("+989120001122", "0123456789abcdef0123456789abcdef")
            .await
            .unwrap();
        assert!(backend.sign_in(&ch, "00000").await.is_err());
        match backend.sign_in(&ch, "99887").await.unwrap() {
            SignInOutcome::PasswordRequired { hint } => assert_eq!(hint.as_deref(), Some("fav")),
            _ => panic!("expected 2FA"),
        }
        assert!(backend.check_password("wrong").await.is_err());
        let user = backend.check_password("my2fa").await.unwrap();
        assert_eq!(user.id, 42_000_001);
        assert!(backend.is_authorized().await.unwrap());
    }

    #[tokio::test]
    async fn mock_range_and_fault_injection() {
        let backend = MockTelegramBackend::authorized_default();
        let msg = backend
            .upload_document("test.bin", "cap", b"0123456789".to_vec(), None)
            .await
            .unwrap();
        assert_eq!(
            backend.download_range(msg.message_id, 3, 4).await.unwrap(),
            b"3456"
        );
        backend.inject_flood_wait(12);
        assert!(matches!(
            backend.download_range(msg.message_id, 0, 2).await,
            Err(TelegramError::FloodWait { seconds: 12 })
        ));
        backend.inject_file_ref_expired(1);
        assert!(matches!(
            backend.download_range(msg.message_id, 0, 2).await,
            Err(TelegramError::FileReferenceExpired)
        ));
        assert_eq!(
            backend.download_range(msg.message_id, 0, 2).await.unwrap(),
            b"01"
        );
    }
}
