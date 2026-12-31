use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::Arc;
use tdrive_core::{
    AccountConfig, AccountId, AccountStatus, AccountStore, LruDiskCache, MetadataIndex,
    TransferManager, VolumeUsage,
};
use tdrive_telegram::{GrammersTelegramBackend, TelegramBackend};
use tokio::sync::oneshot;

use crate::error::FsResult;
use crate::vfs::{VfsConfig, VirtualFs};

/// Isolated runtime state for a single Telegram account/drive.
///
/// One account failing (network outage, FLOOD_WAIT, proxy error, or panic)
/// never affects other accounts managed by [`MultiAccountManager`].
pub struct AccountRuntime {
    pub config: AccountConfig,
    pub vfs: Arc<VirtualFs<dyn TelegramBackend>>,
    sync_stop: Mutex<Option<oneshot::Sender<()>>>,
    #[cfg(windows)]
    mount_handle: Mutex<Option<crate::winfsp_adapter::WinFspMountHandle>>,
}

impl AccountRuntime {
    pub fn start_sync_loop(self: &Arc<Self>, interval_secs: u64) {
        let mut guard = self.sync_stop.lock();
        if guard.is_some() {
            return;
        }
        let (tx, mut rx) = oneshot::channel();
        *guard = Some(tx);
        let weak = Arc::downgrade(self);
        tokio::spawn(async move {
            let mut ticker =
                tokio::time::interval(std::time::Duration::from_secs(interval_secs.max(10)));
            loop {
                tokio::select! {
                    _ = ticker.tick() => {
                        let Some(rt) = weak.upgrade() else {
                            break;
                        };
                        if let Err(err) = rt.vfs.sync_once().await {
                            let _ = rt.vfs.index().record_error(
                                &rt.config.id,
                                "sync",
                                None,
                                "SYNC_ERROR",
                                &err.to_string(),
                            );
                        }
                    }
                    _ = &mut rx => break,
                }
            }
        });
    }

    pub fn stop_sync_loop(&self) {
        if let Some(tx) = self.sync_stop.lock().take() {
            let _ = tx.send(());
        }
    }

    pub fn usage(&self) -> FsResult<VolumeUsage> {
        Ok(self
            .vfs
            .index()
            .compute_usage(self.config.cache_max_bytes)?)
    }

    #[cfg(windows)]
    pub fn mount_winfsp(&self, drive_letter: &str) -> FsResult<()> {
        let handle = crate::winfsp_adapter::mount_vfs(
            drive_letter,
            &self.config.display_name,
            Arc::clone(&self.vfs),
        )?;
        *self.mount_handle.lock() = Some(handle);
        Ok(())
    }

    #[cfg(windows)]
    pub fn unmount_winfsp(&self) {
        if let Some(mut h) = self.mount_handle.lock().take() {
            h.unmount();
        }
    }

    #[cfg(not(windows))]
    pub fn mount_winfsp(&self, _drive_letter: &str) -> FsResult<()> {
        Err(crate::error::FsError::WinFspUnavailable(
            "WinFsp mounting is only supported on Windows 10/11 x64.".into(),
        ))
    }

    #[cfg(not(windows))]
    pub fn unmount_winfsp(&self) {}
}

/// Blanket adapter allowing `Arc<VirtualFs<dyn TelegramBackend>>` with concrete backends.
struct DynBackendAdapter<B: TelegramBackend>(Arc<B>);

#[async_trait::async_trait]
impl<B: TelegramBackend + 'static> TelegramBackend for DynBackendAdapter<B> {
    async fn is_authorized(&self) -> tdrive_telegram::TelegramResult<bool> {
        self.0.is_authorized().await
    }
    async fn request_login_code(
        &self,
        phone: &str,
        api_hash: &str,
    ) -> tdrive_telegram::TelegramResult<tdrive_telegram::LoginChallenge> {
        self.0.request_login_code(phone, api_hash).await
    }
    async fn sign_in(
        &self,
        challenge: &tdrive_telegram::LoginChallenge,
        code: &str,
    ) -> tdrive_telegram::TelegramResult<tdrive_telegram::SignInOutcome> {
        self.0.sign_in(challenge, code).await
    }
    async fn check_password(
        &self,
        password: &str,
    ) -> tdrive_telegram::TelegramResult<tdrive_telegram::TelegramUser> {
        self.0.check_password(password).await
    }
    async fn sign_out(&self) -> tdrive_telegram::TelegramResult<()> {
        self.0.sign_out().await
    }
    async fn get_me(&self) -> tdrive_telegram::TelegramResult<tdrive_telegram::TelegramUser> {
        self.0.get_me().await
    }
    async fn list_saved_messages(
        &self,
    ) -> tdrive_telegram::TelegramResult<Vec<tdrive_telegram::RemoteMessage>> {
        self.0.list_saved_messages().await
    }
    async fn get_messages_by_ids(
        &self,
        ids: &[i32],
    ) -> tdrive_telegram::TelegramResult<Vec<tdrive_telegram::RemoteMessage>> {
        self.0.get_messages_by_ids(ids).await
    }
    async fn send_text_message(
        &self,
        text: &str,
    ) -> tdrive_telegram::TelegramResult<tdrive_telegram::RemoteMessage> {
        self.0.send_text_message(text).await
    }
    async fn upload_document(
        &self,
        file_name: &str,
        caption: &str,
        data: Vec<u8>,
        progress: Option<tdrive_telegram::ProgressCallback>,
    ) -> tdrive_telegram::TelegramResult<tdrive_telegram::RemoteMessage> {
        self.0
            .upload_document(file_name, caption, data, progress)
            .await
    }
    async fn upload_document_file(
        &self,
        file_name: &str,
        caption: &str,
        local_path: &std::path::Path,
        offset: u64,
        length: u64,
        progress: Option<tdrive_telegram::ProgressCallback>,
    ) -> tdrive_telegram::TelegramResult<tdrive_telegram::RemoteMessage> {
        self.0
            .upload_document_file(file_name, caption, local_path, offset, length, progress)
            .await
    }
    async fn edit_message_text(
        &self,
        message_id: i32,
        new_text: &str,
    ) -> tdrive_telegram::TelegramResult<()> {
        self.0.edit_message_text(message_id, new_text).await
    }
    async fn delete_messages(&self, message_ids: &[i32]) -> tdrive_telegram::TelegramResult<()> {
        self.0.delete_messages(message_ids).await
    }
    async fn download_range(
        &self,
        message_id: i32,
        offset: u64,
        len: u64,
    ) -> tdrive_telegram::TelegramResult<Vec<u8>> {
        self.0.download_range(message_id, offset, len).await
    }
    async fn poll_updates(
        &self,
        since_msg_id: i32,
    ) -> tdrive_telegram::TelegramResult<Vec<tdrive_telegram::SyncUpdate>> {
        self.0.poll_updates(since_msg_id).await
    }
    async fn disconnect(&self) -> tdrive_telegram::TelegramResult<()> {
        self.0.disconnect().await
    }
}

/// Manages multiple isolated account runtimes simultaneously.
pub struct MultiAccountManager {
    store: AccountStore,
    runtimes: Mutex<HashMap<AccountId, Arc<AccountRuntime>>>,
}

impl MultiAccountManager {
    pub fn new(store: AccountStore) -> Self {
        Self {
            store,
            runtimes: Mutex::new(HashMap::new()),
        }
    }

    pub fn store(&self) -> &AccountStore {
        &self.store
    }

    pub async fn connect_account(&self, account_id: &str) -> FsResult<Arc<AccountRuntime>> {
        if let Some(existing) = self.runtimes.lock().get(account_id).cloned() {
            return Ok(existing);
        }
        let cfg = self.store.get_account(account_id)?;
        let session_path = self.store.paths().account_session_file(account_id);
        let backend =
            GrammersTelegramBackend::connect(session_path, cfg.api_id, &cfg.proxy).await?;
        let dyn_backend: Arc<dyn TelegramBackend> = Arc::new(DynBackendAdapter(Arc::new(backend)));
        self.register_runtime(cfg, dyn_backend)
    }

    pub fn connect_with_backend<B: TelegramBackend + 'static>(
        &self,
        cfg: AccountConfig,
        backend: Arc<B>,
    ) -> FsResult<Arc<AccountRuntime>> {
        let dyn_backend: Arc<dyn TelegramBackend> = Arc::new(DynBackendAdapter(backend));
        self.register_runtime(cfg, dyn_backend)
    }

    fn register_runtime(
        &self,
        cfg: AccountConfig,
        backend: Arc<dyn TelegramBackend>,
    ) -> FsResult<Arc<AccountRuntime>> {
        self.store.paths().ensure_account_dirs(&cfg.id)?;
        let index = MetadataIndex::open(&self.store.paths().account_index_db(&cfg.id))?;
        let cache = LruDiskCache::new(
            std::path::PathBuf::from(&cfg.cache_dir),
            cfg.cache_max_bytes,
            index.clone(),
        )?;
        let transfers = TransferManager::new(cfg.id.clone(), index.clone());
        let vfs = Arc::new(VirtualFs::new(
            VfsConfig {
                account_id: cfg.id.clone(),
                volume_label: cfg.display_name.clone(),
                staging_dir: self.store.paths().account_staging_dir(&cfg.id),
                chunk_threshold_bytes: cfg.upload_limit_bytes(),
                allow_inbox_delete: cfg.allow_inbox_delete,
                disk_reserve_bytes: VirtualFs::<dyn TelegramBackend>::default_staging_reserve(),
            },
            backend,
            index,
            cache,
            transfers,
        )?);
        if let Some(ref hj) = cfg.encryption.header_json
            && let Ok(hdr) = serde_json::from_str(hj)
        {
            vfs.set_vault_header(Some(hdr));
        }

        let rt = Arc::new(AccountRuntime {
            config: cfg.clone(),
            vfs,
            sync_stop: Mutex::new(None),
            #[cfg(windows)]
            mount_handle: Mutex::new(None),
        });
        self.runtimes.lock().insert(cfg.id, Arc::clone(&rt));
        Ok(rt)
    }

    pub fn get_runtime(&self, account_id: &str) -> Option<Arc<AccountRuntime>> {
        self.runtimes.lock().get(account_id).cloned()
    }

    pub async fn disconnect_account(&self, account_id: &str) {
        let rt = self.runtimes.lock().remove(account_id);
        if let Some(r) = rt {
            r.stop_sync_loop();
            r.unmount_winfsp();
            let _ = r.vfs.backend().disconnect().await;
            let _ = self.store.update_account(account_id, |a| {
                a.status = AccountStatus::Disconnected;
                Ok(())
            });
        }
    }

    pub async fn disconnect_all(&self) {
        let ids: Vec<String> = self.runtimes.lock().keys().cloned().collect();
        for id in ids {
            self.disconnect_account(&id).await;
        }
    }
}
