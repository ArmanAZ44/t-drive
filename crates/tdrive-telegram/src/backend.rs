use async_trait::async_trait;
use std::path::Path;
use std::sync::Arc;

use crate::error::TelegramResult;
use crate::types::{LoginChallenge, RemoteMessage, SignInOutcome, SyncUpdate, TelegramUser};

pub type ProgressCallback = Arc<dyn Fn(u64, u64) + Send + Sync>;

/// Abstract MTProto Saved Messages backend so the filesystem, sync engine,
/// CLI, and UI tests run identically against either `GrammersTelegramBackend`
/// or `MockTelegramBackend`.
#[async_trait]
pub trait TelegramBackend: Send + Sync {
    async fn is_authorized(&self) -> TelegramResult<bool>;

    async fn request_login_code(
        &self,
        phone: &str,
        api_hash: &str,
    ) -> TelegramResult<LoginChallenge>;

    async fn sign_in(
        &self,
        challenge: &LoginChallenge,
        code: &str,
    ) -> TelegramResult<SignInOutcome>;

    async fn check_password(&self, password: &str) -> TelegramResult<TelegramUser>;

    async fn sign_out(&self) -> TelegramResult<()>;

    async fn get_me(&self) -> TelegramResult<TelegramUser>;

    /// Scan all messages currently in Saved Messages (for index rebuild and Inbox discovery).
    async fn list_saved_messages(&self) -> TelegramResult<Vec<RemoteMessage>>;

    /// Fetch specific messages by ID (for upload verification and expired file ref refresh).
    async fn get_messages_by_ids(&self, message_ids: &[i32]) -> TelegramResult<Vec<RemoteMessage>>;

    /// Send a plain text message to Saved Messages (folder marker, manifest, crypto header).
    async fn send_text_message(&self, text: &str) -> TelegramResult<RemoteMessage>;

    /// Upload bytes as a document to Saved Messages with the given caption tag.
    async fn upload_document(
        &self,
        file_name: &str,
        caption: &str,
        data: Vec<u8>,
        progress: Option<ProgressCallback>,
    ) -> TelegramResult<RemoteMessage>;

    /// Upload a file slice directly from disk (supports streaming multi-GB chunks).
    async fn upload_document_file(
        &self,
        file_name: &str,
        caption: &str,
        local_path: &Path,
        offset: u64,
        length: u64,
        progress: Option<ProgressCallback>,
    ) -> TelegramResult<RemoteMessage>;

    /// Edit text or caption of a T-Drive-owned message (rename/move).
    async fn edit_message_text(&self, message_id: i32, new_text: &str) -> TelegramResult<()>;

    /// Delete messages by ID from Saved Messages.
    async fn delete_messages(&self, message_ids: &[i32]) -> TelegramResult<()>;

    /// Download an arbitrary byte range `[offset, offset + len)` from a media message.
    /// Implementations should transparently refresh expired file references once.
    async fn download_range(
        &self,
        message_id: i32,
        offset: u64,
        len: u64,
    ) -> TelegramResult<Vec<u8>>;

    /// Poll for changes made on other Telegram devices since `since_msg_id`.
    async fn poll_updates(&self, since_msg_id: i32) -> TelegramResult<Vec<SyncUpdate>>;

    /// Persist session state and gracefully close network connections.
    async fn disconnect(&self) -> TelegramResult<()>;
}
