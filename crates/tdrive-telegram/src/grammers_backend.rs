use async_trait::async_trait;
use grammers_client::client::{LoginToken, PasswordToken, SignInError};
use grammers_client::media::Media;
use grammers_client::message::{InputMessage, Message};
use grammers_client::{Client, InvocationError};
use grammers_mtsender::{ConnectionParams, SenderPool};
use grammers_session::types::PeerId;
use parking_lot::Mutex;
use std::io::SeekFrom;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tdrive_core::{ProxyConfig, mask_phone};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::backend::{ProgressCallback, TelegramBackend};
use crate::error::{TelegramError, TelegramResult};
use crate::proxy::build_proxy_url;
use crate::session_store::DpapiSession;
use crate::types::{LoginChallenge, RemoteMessage, SignInOutcome, SyncUpdate, TelegramUser};

/// Telegram download chunk alignment (512 KiB max allowed chunk size; 4 KiB minimum).
const TG_MIN_CHUNK: i32 = 4 * 1024;
const TG_MAX_CHUNK: i32 = 512 * 1024;

/// Production MTProto backend powered by `grammers-client` 0.12.0 (from Codeberg).
///
/// Requires the user's own `api_id` and `api_hash` — T-Drive contains zero built-in API secrets.
pub struct GrammersTelegramBackend {
    client: Client,
    session: Arc<DpapiSession>,
    pool_handle: grammers_mtsender::SenderPoolHandle,
    runner_task: Mutex<Option<JoinHandle<()>>>,
    pending_login: tokio::sync::Mutex<Option<(String, LoginToken)>>,
    pending_password: Mutex<Option<PasswordToken>>,
}

impl GrammersTelegramBackend {
    pub async fn connect(
        session_path: PathBuf,
        api_id: i32,
        proxy: &ProxyConfig,
    ) -> TelegramResult<Self> {
        let session = Arc::new(
            DpapiSession::load_or_create(session_path)
                .map_err(|e| TelegramError::Backend(e.to_string()))?,
        );
        let params = ConnectionParams {
            proxy_url: build_proxy_url(proxy).map_err(TelegramError::Proxy)?,
            ..Default::default()
        };

        let SenderPool {
            runner,
            handle,
            updates: _updates,
        } = SenderPool::with_configuration(Arc::clone(&session), api_id, params);

        let thin_handle = handle.thin.clone();
        let client = Client::new(handle);
        let runner_task = tokio::spawn(async move {
            runner.run().await;
        });

        Ok(Self {
            client,
            session,
            pool_handle: thin_handle,
            runner_task: Mutex::new(Some(runner_task)),
            pending_login: tokio::sync::Mutex::new(None),
            pending_password: Mutex::new(None),
        })
    }

    fn saved_messages_peer() -> grammers_session::types::PeerRef {
        PeerId::self_user().to_ambient_ref()
    }

    fn map_invocation_error(err: InvocationError) -> TelegramError {
        match &err {
            InvocationError::Rpc(rpc) => {
                if rpc.code == 420 {
                    return TelegramError::FloodWait {
                        seconds: rpc.value.unwrap_or(30) as u64,
                    };
                }
                match rpc.name.as_str() {
                    "FILE_REFERENCE_EXPIRED"
                    | "FILE_REFERENCE_INVALID"
                    | "FILE_REFERENCE_EMPTY" => TelegramError::FileReferenceExpired,
                    "PHONE_CODE_INVALID" => TelegramError::InvalidCode,
                    "PHONE_CODE_EXPIRED" => TelegramError::CodeExpired,
                    "PASSWORD_HASH_INVALID" => TelegramError::InvalidPassword,
                    "PHONE_NUMBER_INVALID" => TelegramError::PhoneNumberInvalid,
                    "API_ID_INVALID" | "API_ID_PUBLISHED_FLOOD" => {
                        TelegramError::ApiCredentialsInvalid
                    }
                    "AUTH_KEY_UNREGISTERED" | "SESSION_REVOKED" | "USER_DEACTIVATED" => {
                        TelegramError::Unauthorized
                    }
                    _ => TelegramError::Backend(format!("Telegram RPC {}: {}", rpc.code, rpc.name)),
                }
            }
            InvocationError::Io(io_err) => TelegramError::Network(io_err.to_string()),
            other => TelegramError::Backend(other.to_string()),
        }
    }

    fn message_to_remote(msg: &Message) -> RemoteMessage {
        let (has_media, media_name, media_size, mime_type) = match msg.media() {
            Some(Media::Document(doc)) => (
                true,
                doc.name().map(str::to_string),
                doc.size().unwrap_or(0) as u64,
                doc.mime_type().map(str::to_string),
            ),
            Some(Media::Photo(photo)) => (
                true,
                Some(format!("photo_{}.jpg", msg.id())),
                photo.size().unwrap_or(0) as u64,
                Some("image/jpeg".into()),
            ),
            Some(_) => (true, Some(format!("media_{}.bin", msg.id())), 0, None),
            None => (false, None, 0, None),
        };
        RemoteMessage {
            message_id: msg.id(),
            date_unix: msg.date().as_second(),
            text_or_caption: msg.text().to_string(),
            has_media,
            media_name,
            media_size,
            mime_type,
        }
    }

    async fn fetch_raw_message(&self, message_id: i32) -> TelegramResult<Message> {
        let msgs = self
            .client
            .get_messages_by_id(Self::saved_messages_peer(), &[message_id])
            .await
            .map_err(Self::map_invocation_error)?;
        msgs.into_iter()
            .flatten()
            .next()
            .ok_or_else(|| TelegramError::NotFound(format!("message {message_id}")))
    }
}

#[async_trait]
impl TelegramBackend for GrammersTelegramBackend {
    async fn is_authorized(&self) -> TelegramResult<bool> {
        self.client
            .is_authorized()
            .await
            .map_err(Self::map_invocation_error)
    }

    async fn request_login_code(
        &self,
        phone: &str,
        api_hash: &str,
    ) -> TelegramResult<LoginChallenge> {
        let token = self
            .client
            .request_login_code(phone, api_hash)
            .await
            .map_err(Self::map_invocation_error)?;
        let id = Uuid::new_v4().to_string();
        *self.pending_login.lock().await = Some((id.clone(), token));
        *self.pending_password.lock() = None;
        Ok(LoginChallenge {
            id,
            phone_masked: mask_phone(phone),
        })
    }

    async fn sign_in(
        &self,
        challenge: &LoginChallenge,
        code: &str,
    ) -> TelegramResult<SignInOutcome> {
        let mut guard = self.pending_login.lock().await;
        let Some((cid, token)) = guard.as_ref() else {
            return Err(TelegramError::CodeExpired);
        };
        if cid != &challenge.id {
            return Err(TelegramError::CodeExpired);
        }
        match self.client.sign_in(token, code.trim()).await {
            Ok(user) => {
                *guard = None;
                *self.pending_password.lock() = None;
                let _ = self.session.persist();
                Ok(SignInOutcome::Authorized(grammers_user_to_dto(&user)))
            }
            Err(SignInError::PasswordRequired(pw_tok)) => {
                let hint = pw_tok.hint().map(str::to_string);
                *self.pending_password.lock() = Some(pw_tok);
                Ok(SignInOutcome::PasswordRequired { hint })
            }
            Err(SignInError::InvalidCode) => Err(TelegramError::InvalidCode),
            Err(SignInError::SignUpRequired) => Err(TelegramError::SignUpRequired),
            Err(SignInError::InvalidPassword(tok)) => {
                *self.pending_password.lock() = Some(tok);
                Err(TelegramError::InvalidPassword)
            }
            Err(SignInError::Other(err)) => Err(Self::map_invocation_error(err)),
        }
    }

    async fn check_password(&self, password: &str) -> TelegramResult<TelegramUser> {
        let pw_token = self
            .pending_password
            .lock()
            .take()
            .ok_or(TelegramError::Unauthorized)?;
        match self
            .client
            .check_password(pw_token, password.as_bytes())
            .await
        {
            Ok(user) => {
                *self.pending_login.lock().await = None;
                let _ = self.session.persist();
                Ok(grammers_user_to_dto(&user))
            }
            Err(SignInError::InvalidPassword(tok)) => {
                *self.pending_password.lock() = Some(tok);
                Err(TelegramError::InvalidPassword)
            }
            Err(SignInError::PasswordRequired(tok)) => {
                let hint = tok.hint().map(str::to_string);
                *self.pending_password.lock() = Some(tok);
                Err(TelegramError::PasswordRequired { hint })
            }
            Err(SignInError::Other(err)) => Err(Self::map_invocation_error(err)),
            Err(other) => Err(TelegramError::Backend(other.to_string())),
        }
    }

    async fn sign_out(&self) -> TelegramResult<()> {
        let _ = self.client.sign_out().await;
        self.session.clear_in_memory();
        Ok(())
    }

    async fn get_me(&self) -> TelegramResult<TelegramUser> {
        let user = self
            .client
            .get_me()
            .await
            .map_err(Self::map_invocation_error)?;
        Ok(grammers_user_to_dto(&user))
    }

    async fn list_saved_messages(&self) -> TelegramResult<Vec<RemoteMessage>> {
        let mut iter = self.client.iter_messages(Self::saved_messages_peer());
        let mut out = Vec::new();
        while let Some(msg) = iter.next().await.map_err(Self::map_invocation_error)? {
            out.push(Self::message_to_remote(&msg));
        }
        out.reverse();
        Ok(out)
    }

    async fn get_messages_by_ids(&self, message_ids: &[i32]) -> TelegramResult<Vec<RemoteMessage>> {
        if message_ids.is_empty() {
            return Ok(Vec::new());
        }
        let msgs = self
            .client
            .get_messages_by_id(Self::saved_messages_peer(), message_ids)
            .await
            .map_err(Self::map_invocation_error)?;
        Ok(msgs
            .into_iter()
            .flatten()
            .map(|m| Self::message_to_remote(&m))
            .collect())
    }

    async fn send_text_message(&self, text: &str) -> TelegramResult<RemoteMessage> {
        let msg = self
            .client
            .send_message(Self::saved_messages_peer(), InputMessage::new().text(text))
            .await
            .map_err(Self::map_invocation_error)?;
        Ok(Self::message_to_remote(&msg))
    }

    async fn upload_document(
        &self,
        file_name: &str,
        caption: &str,
        data: Vec<u8>,
        progress: Option<ProgressCallback>,
    ) -> TelegramResult<RemoteMessage> {
        let total = data.len();
        if let Some(cb) = &progress {
            cb(0, total as u64);
        }
        let mut cursor = std::io::Cursor::new(data);
        let uploaded = self
            .client
            .upload_stream(&mut cursor, total, file_name.to_string())
            .await
            .map_err(|e| TelegramError::Network(format!("upload failed: {e}")))?;
        let input = InputMessage::new().text(caption).document(uploaded);
        let msg = self
            .client
            .send_message(Self::saved_messages_peer(), input)
            .await
            .map_err(Self::map_invocation_error)?;
        if let Some(cb) = &progress {
            cb(total as u64, total as u64);
        }
        Ok(Self::message_to_remote(&msg))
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
        if let Some(cb) = &progress {
            cb(0, length);
        }
        let mut file = tokio::fs::File::open(local_path)
            .await
            .map_err(|e| TelegramError::Backend(format!("open spool failed: {e}")))?;
        file.seek(SeekFrom::Start(offset))
            .await
            .map_err(|e| TelegramError::Backend(format!("seek spool failed: {e}")))?;
        let slice = file.take(length);
        let mut reader = ProgressReader {
            inner: slice,
            sent: 0,
            total: length,
            progress: progress.clone(),
        };
        let uploaded = self
            .client
            .upload_stream(&mut reader, length as usize, file_name.to_string())
            .await
            .map_err(|e| TelegramError::Network(format!("stream upload failed: {e}")))?;
        let input = InputMessage::new().text(caption).document(uploaded);
        let msg = self
            .client
            .send_message(Self::saved_messages_peer(), input)
            .await
            .map_err(Self::map_invocation_error)?;
        if let Some(cb) = &progress {
            cb(length, length);
        }
        Ok(Self::message_to_remote(&msg))
    }

    async fn edit_message_text(&self, message_id: i32, new_text: &str) -> TelegramResult<()> {
        self.client
            .edit_message(
                Self::saved_messages_peer(),
                message_id,
                InputMessage::new().text(new_text),
            )
            .await
            .map_err(Self::map_invocation_error)
    }

    async fn delete_messages(&self, message_ids: &[i32]) -> TelegramResult<()> {
        if message_ids.is_empty() {
            return Ok(());
        }
        self.client
            .delete_messages(Self::saved_messages_peer(), message_ids)
            .await
            .map_err(Self::map_invocation_error)?;
        Ok(())
    }

    async fn download_range(
        &self,
        message_id: i32,
        offset: u64,
        len: u64,
    ) -> TelegramResult<Vec<u8>> {
        if len == 0 {
            return Ok(Vec::new());
        }
        // Retry once transparently on FILE_REFERENCE_EXPIRED by refetching the message.
        for attempt in 0..2 {
            let msg = self.fetch_raw_message(message_id).await?;
            let media = msg.media().ok_or_else(|| {
                TelegramError::NotFound(format!("message {message_id} has no media"))
            })?;
            let total_size = match &media {
                Media::Document(d) => d.size().unwrap_or(0) as u64,
                Media::Photo(p) => p.size().unwrap_or(0) as u64,
                _ => 0,
            };
            if total_size > 0 && offset >= total_size {
                return Ok(Vec::new());
            }

            let aligned_offset = (offset / TG_MIN_CHUNK as u64) * TG_MIN_CHUNK as u64;
            let skip_in_first = (offset - aligned_offset) as usize;
            let target_end = if total_size > 0 {
                offset.saturating_add(len).min(total_size)
            } else {
                offset.saturating_add(len)
            };
            let needed_from_aligned = (target_end - aligned_offset) as usize;
            let chunk_size = if needed_from_aligned <= 64 * 1024 {
                64 * 1024
            } else {
                TG_MAX_CHUNK
            };
            let skip_chunks = (aligned_offset / TG_MIN_CHUNK as u64) as i32;

            let mut iter = self
                .client
                .iter_download(&media)
                .chunk_size(TG_MIN_CHUNK)
                .skip_chunks(skip_chunks)
                .chunk_size(chunk_size);

            let mut collected = Vec::with_capacity(needed_from_aligned);
            let mut expired = false;
            while collected.len() < needed_from_aligned {
                match iter.next().await {
                    Ok(Some(chunk)) => collected.extend_from_slice(&chunk),
                    Ok(None) => break,
                    Err(e) => {
                        let mapped = Self::map_invocation_error(e);
                        if matches!(mapped, TelegramError::FileReferenceExpired) && attempt == 0 {
                            expired = true;
                            break;
                        }
                        return Err(mapped);
                    }
                }
            }
            if expired {
                continue;
            }
            if skip_in_first >= collected.len() {
                return Ok(Vec::new());
            }
            let slice_end = (skip_in_first + (target_end - offset) as usize).min(collected.len());
            return Ok(collected[skip_in_first..slice_end].to_vec());
        }
        Err(TelegramError::FileReferenceExpired)
    }

    async fn poll_updates(&self, since_msg_id: i32) -> TelegramResult<Vec<SyncUpdate>> {
        let mut iter = self.client.iter_messages(Self::saved_messages_peer());
        let mut updates = Vec::new();
        while let Some(msg) = iter.next().await.map_err(Self::map_invocation_error)? {
            if msg.id() <= since_msg_id {
                break;
            }
            updates.push(SyncUpdate::NewOrEdited(Self::message_to_remote(&msg)));
        }
        updates.reverse();
        Ok(updates)
    }

    async fn disconnect(&self) -> TelegramResult<()> {
        let _ = self.session.persist();
        let _ = self.pool_handle.quit();
        let task = self.runner_task.lock().take();
        if let Some(task) = task {
            let _ = tokio::time::timeout(std::time::Duration::from_secs(3), task).await;
        }
        Ok(())
    }
}

fn grammers_user_to_dto(user: &grammers_client::peer::User) -> TelegramUser {
    let is_premium = match &user.raw {
        grammers_tl_types::enums::User::User(u) => u.premium,
        grammers_tl_types::enums::User::Empty(_) => false,
    };
    TelegramUser {
        id: user.id().bare_id().unwrap_or(0),
        first_name: user.first_name().unwrap_or("").to_string(),
        last_name: user.last_name().map(str::to_string),
        username: user.username().map(str::to_string),
        phone: user.phone().map(str::to_string),
        is_premium,
    }
}

struct ProgressReader<R> {
    inner: R,
    sent: u64,
    total: u64,
    progress: Option<ProgressCallback>,
}

impl<R: tokio::io::AsyncRead + Unpin> tokio::io::AsyncRead for ProgressReader<R> {
    fn poll_read(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        let before = buf.filled().len();
        let poll = std::pin::Pin::new(&mut self.inner).poll_read(cx, buf);
        if let std::task::Poll::Ready(Ok(())) = &poll {
            let delta = (buf.filled().len() - before) as u64;
            if delta > 0 {
                self.sent = self.sent.saturating_add(delta).min(self.total);
                if let Some(cb) = &self.progress {
                    cb(self.sent, self.total);
                }
            }
        }
        poll
    }
}
