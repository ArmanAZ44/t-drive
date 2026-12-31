use parking_lot::RwLock;
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::Arc;
use tdrive_core::{
    CaptionTag, CoreError, EncryptionEngine, FILE_HEADER_LEN, FileChunk, FileEncryptionHeader,
    FsNode, INBOX_NODE_ID, LruDiskCache, MetadataIndex, NodeKind, NodeOrigin, ROOT_NODE_ID,
    TransferKind, TransferManager, VaultHeader, ensure_disk_space, is_alternate_data_stream,
    is_explorer_metadata_probe, normalize_virtual_path, split_virtual_path,
    validate_component_name,
};
use tdrive_telegram::{SyncUpdate, TelegramBackend, TelegramError};
use uuid::Uuid;

use crate::error::{FsError, FsResult};

// Win32 file attribute bitflags used to hint Explorer, Windows Search, and Defender
// not to mass-download remote cloud placeholders.
pub const FILE_ATTR_READONLY: u32 = 0x0000_0001;
pub const FILE_ATTR_DIRECTORY: u32 = 0x0000_0010;
pub const FILE_ATTR_ARCHIVE: u32 = 0x0000_0020;
pub const FILE_ATTR_NORMAL: u32 = 0x0000_0080;
pub const FILE_ATTR_OFFLINE: u32 = 0x0000_1000;
pub const FILE_ATTR_NOT_CONTENT_INDEXED: u32 = 0x0000_2000;

/// Free-space safety reserve before writing upload staging spools.
const STAGING_DISK_RESERVE_BYTES: u64 = 128 * 1024 * 1024;
/// Default max length for Telegram range downloads per call (1 MiB).
const MAX_SINGLE_DOWNLOAD_RANGE: u64 = 1024 * 1024;

#[derive(Debug, Clone)]
pub struct VfsConfig {
    pub account_id: String,
    pub volume_label: String,
    pub staging_dir: std::path::PathBuf,
    /// Single-file upload threshold before transparent chunking (2 GiB free / 4 GiB Premium).
    pub chunk_threshold_bytes: u64,
    /// Allow deleting foreign `/Inbox` messages (defaults to false for safety).
    pub allow_inbox_delete: bool,
    pub disk_reserve_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct NodeAttributes {
    pub node: FsNode,
    pub win_attributes: u32,
}

/// Platform-independent virtual filesystem backed by Telegram Saved Messages,
/// SQLite WAL metadata index, bounded LRU disk cache, and optional E2EE (`TDE1`).
pub struct VirtualFs<B: TelegramBackend + ?Sized> {
    cfg: RwLock<VfsConfig>,
    backend: Arc<B>,
    index: MetadataIndex,
    cache: LruDiskCache,
    transfers: TransferManager,
    crypto: RwLock<Option<Arc<EncryptionEngine>>>,
    vault_header: RwLock<Option<VaultHeader>>,
}

impl<B: TelegramBackend + ?Sized> VirtualFs<B> {
    pub fn new(
        cfg: VfsConfig,
        backend: Arc<B>,
        index: MetadataIndex,
        cache: LruDiskCache,
        transfers: TransferManager,
    ) -> FsResult<Self> {
        std::fs::create_dir_all(&cfg.staging_dir)?;
        let _ = crate::spool::sweep_orphan_spools(&cfg.staging_dir);
        Ok(Self {
            cfg: RwLock::new(cfg),
            backend,
            index,
            cache,
            transfers,
            crypto: RwLock::new(None),
            vault_header: RwLock::new(None),
        })
    }

    pub fn backend(&self) -> &Arc<B> {
        &self.backend
    }

    pub fn index(&self) -> &MetadataIndex {
        &self.index
    }

    pub fn cache(&self) -> &LruDiskCache {
        &self.cache
    }

    pub fn transfers(&self) -> &TransferManager {
        &self.transfers
    }

    pub fn volume_label(&self) -> String {
        self.cfg.read().volume_label.clone()
    }

    pub fn set_volume_label(&self, label: impl Into<String>) {
        self.cfg.write().volume_label = label.into();
    }

    pub fn set_allow_inbox_delete(&self, allow: bool) {
        self.cfg.write().allow_inbox_delete = allow;
    }

    pub fn is_vault_unlocked(&self) -> bool {
        self.crypto.read().is_some()
    }

    /// Returns true if this drive has encryption configured or unlocked so temporary
    /// write spools must be encrypted with an ephemeral in-memory key.
    pub fn is_encrypted_mode(&self) -> bool {
        self.vault_header.read().is_some() || self.crypto.read().is_some()
    }

    pub fn staging_dir(&self) -> std::path::PathBuf {
        self.cfg.read().staging_dir.clone()
    }

    pub fn disk_reserve_bytes(&self) -> u64 {
        self.cfg.read().disk_reserve_bytes
    }

    pub fn vault_header(&self) -> Option<VaultHeader> {
        self.vault_header.read().clone()
    }

    pub fn set_vault_header(&self, header: Option<VaultHeader>) {
        *self.vault_header.write() = header;
    }

    /// Initialize end-to-end client-side encryption (Argon2id + XChaCha20-Poly1305)
    /// and upload the vault header to Saved Messages for cross-device unlocking.
    pub async fn init_encryption(
        &self,
        passphrase: &str,
        encrypt_filenames: bool,
    ) -> FsResult<VaultHeader> {
        let (header, engine) = EncryptionEngine::create_vault(passphrase, encrypt_filenames)?;
        let header_json = serde_json::to_string(&header).map_err(CoreError::Json)?;
        let tag = CaptionTag::CryptoConfig { header_json }.encode()?;
        let _ = self.backend.send_text_message(&tag).await?;
        *self.vault_header.write() = Some(header.clone());
        *self.crypto.write() = Some(Arc::new(engine));
        Ok(header)
    }

    pub fn init_encryption_engine(&self, header: VaultHeader, engine: EncryptionEngine) {
        *self.vault_header.write() = Some(header);
        *self.crypto.write() = Some(Arc::new(engine));
    }

    pub fn unlock_vault(&self, passphrase: &str) -> FsResult<()> {
        let header = self
            .vault_header
            .read()
            .clone()
            .ok_or_else(|| FsError::Other("encryption header is not configured".into()))?;
        let engine = EncryptionEngine::unlock_vault(&header, passphrase)?;
        *self.crypto.write() = Some(Arc::new(engine));
        Ok(())
    }

    pub fn lock_vault(&self) {
        *self.crypto.write() = None;
    }

    /// Compute NTFS attributes for Explorer / Windows Search / AV safety.
    ///
    /// Uncached remote files carry `FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_NOT_CONTENT_INDEXED`
    /// so Windows Explorer thumbnails, Search indexing, and scanners avoid mass downloads.
    pub fn win_attributes(node: &FsNode) -> u32 {
        match node.kind {
            NodeKind::Directory => {
                let mut attrs = FILE_ATTR_DIRECTORY | FILE_ATTR_NOT_CONTENT_INDEXED;
                if node.origin == NodeOrigin::Virtual && node.id == INBOX_NODE_ID {
                    attrs |= FILE_ATTR_READONLY;
                }
                attrs
            }
            NodeKind::File => {
                let mut attrs = FILE_ATTR_ARCHIVE | FILE_ATTR_NOT_CONTENT_INDEXED;
                if node.origin == NodeOrigin::ForeignInbox {
                    attrs |= FILE_ATTR_READONLY;
                }
                if node.size > 0 && node.cached_bytes < node.remote_size {
                    attrs |= FILE_ATTR_OFFLINE;
                }
                attrs
            }
        }
    }

    pub fn stat(&self, raw_path: &str) -> FsResult<NodeAttributes> {
        if is_alternate_data_stream(raw_path) {
            return Err(FsError::NotFound(raw_path.to_string()));
        }
        let path = normalize_virtual_path(raw_path)?;
        if let Some((_, name)) = split_virtual_path(&path)
            && is_explorer_metadata_probe(&name)
            && self.index.resolve_path(&path)?.is_none()
        {
            return Err(FsError::NotFound(path));
        }
        let node = self
            .index
            .resolve_path(&path)?
            .ok_or_else(|| FsError::NotFound(path))?;
        Ok(NodeAttributes {
            win_attributes: Self::win_attributes(&node),
            node,
        })
    }

    pub fn list_dir(&self, raw_path: &str) -> FsResult<Vec<NodeAttributes>> {
        let path = normalize_virtual_path(raw_path)?;
        let node = self
            .index
            .resolve_path(&path)?
            .ok_or_else(|| FsError::NotFound(path.clone()))?;
        if node.kind != NodeKind::Directory {
            return Err(FsError::NotDirectory(path));
        }
        let children = self.index.list_children(&node.id)?;
        Ok(children
            .into_iter()
            .map(|n| NodeAttributes {
                win_attributes: Self::win_attributes(&n),
                node: n,
            })
            .collect())
    }

    pub async fn mkdir(&self, raw_path: &str) -> FsResult<FsNode> {
        let path = normalize_virtual_path(raw_path)?;
        let (parent_path, name) =
            split_virtual_path(&path).ok_or_else(|| FsError::AlreadyExists("/".into()))?;
        validate_component_name(&name)?;
        if self.index.resolve_path(&path)?.is_some() {
            return Err(FsError::AlreadyExists(path));
        }
        let parent = self
            .index
            .resolve_path(&parent_path)?
            .ok_or_else(|| FsError::NotFound(parent_path))?;
        if parent.kind != NodeKind::Directory {
            return Err(FsError::NotDirectory(parent.name));
        }
        if parent.id == INBOX_NODE_ID || parent.origin == NodeOrigin::ForeignInbox {
            return Err(FsError::AccessDenied(
                "cannot create folders inside the read-only Inbox".into(),
            ));
        }

        let id = Uuid::new_v4().to_string();
        let now = chrono::Utc::now().timestamp();
        let (plain_name, enc_name) = self.encode_tag_name(&id, &name)?;
        let tag = CaptionTag::Dir {
            id: id.clone(),
            parent_id: parent.id.clone(),
            name: plain_name,
            encrypted_name: enc_name,
            modified_at: now,
        }
        .encode()?;

        let msg = self.backend.send_text_message(&tag).await?;
        let node = FsNode {
            id,
            parent_id: Some(parent.id),
            name,
            kind: NodeKind::Directory,
            origin: NodeOrigin::Managed,
            size: 0,
            remote_size: 0,
            created_at: now,
            modified_at: now,
            encrypted: self
                .crypto
                .read()
                .as_ref()
                .is_some_and(|e| e.encrypt_filenames),
            sha256: None,
            message_id: Some(msg.message_id),
            chunk_count: 0,
            chunk_size: 0,
            mime_type: None,
            cached_bytes: 0,
            dirty: false,
        };
        self.index.upsert_node(&node)?;
        Ok(node)
    }

    /// Write/upload an in-memory slice to `raw_path` using the streaming spool pipeline
    /// (`upload_document_file`). Prefer [`Self::put_file`] for large files on disk so
    /// the caller does not allocate a buffer for the whole file either.
    pub async fn put_bytes(&self, raw_path: &str, data: &[u8]) -> FsResult<FsNode> {
        let mut cursor = std::io::Cursor::new(data);
        self.upload_from_reader(raw_path, data.len() as u64, &mut cursor)
            .await
    }

    /// Stream a local file from disk into Telegram Saved Messages without loading
    /// the whole file into memory (constant ~64 KiB buffer for hashing, encryption,
    /// chunking, and `upload_document_file`).
    pub async fn put_file(&self, raw_path: &str, local_path: &Path) -> FsResult<FsNode> {
        let meta = std::fs::metadata(local_path)?;
        let file = std::fs::File::open(local_path)?;
        let mut reader = std::io::BufReader::with_capacity(64 * 1024, file);
        self.upload_from_reader(raw_path, meta.len(), &mut reader)
            .await
    }

    /// Stream arbitrary bytes from any `Read` source (such as [`crate::WriteSpoolReader`])
    /// into Telegram Saved Messages with constant RAM overhead.
    pub async fn put_reader<R: Read>(
        &self,
        raw_path: &str,
        plaintext_size: u64,
        reader: &mut R,
    ) -> FsResult<FsNode> {
        self.upload_from_reader(raw_path, plaintext_size, reader)
            .await
    }

    async fn upload_from_reader<R: Read>(
        &self,
        raw_path: &str,
        plaintext_size: u64,
        reader: &mut R,
    ) -> FsResult<FsNode> {
        if self.is_encrypted_mode() && self.crypto.read().is_none() {
            return Err(FsError::AccessDenied("encrypted vault is locked".into()));
        }
        let path = normalize_virtual_path(raw_path)?;
        let (parent_path, name) =
            split_virtual_path(&path).ok_or_else(|| FsError::IsDirectory("/".into()))?;
        validate_component_name(&name)?;
        if is_explorer_metadata_probe(&name) {
            return Err(FsError::AccessDenied(format!(
                "Explorer metadata file '{name}' is ignored"
            )));
        }

        let parent = self
            .index
            .resolve_path(&parent_path)?
            .ok_or_else(|| FsError::NotFound(parent_path))?;
        if parent.kind != NodeKind::Directory {
            return Err(FsError::NotDirectory(parent.name));
        }
        if parent.id == INBOX_NODE_ID || parent.origin == NodeOrigin::ForeignInbox {
            return Err(FsError::AccessDenied(
                "cannot upload files into the read-only Inbox".into(),
            ));
        }

        let existing = self.index.get_child(&parent.id, &name)?;
        if let Some(ref ex) = existing {
            if ex.kind == NodeKind::Directory {
                return Err(FsError::IsDirectory(path));
            }
            if ex.origin != NodeOrigin::Managed {
                return Err(FsError::AccessDenied(
                    "cannot overwrite foreign Inbox item".into(),
                ));
            }
        }

        let is_overwrite = existing.is_some();
        let node_id = existing
            .as_ref()
            .map_or_else(|| Uuid::new_v4().to_string(), |e| e.id.clone());
        let created_at = existing
            .as_ref()
            .map_or_else(|| chrono::Utc::now().timestamp(), |e| e.created_at);
        let now = chrono::Utc::now().timestamp();

        let (account_id, staging_dir, chunk_threshold, reserve_bytes) = {
            let c = self.cfg.read();
            (
                c.account_id.clone(),
                c.staging_dir.clone(),
                c.chunk_threshold_bytes.max(1024),
                c.disk_reserve_bytes,
            )
        };

        let transfer = self.transfers.enqueue(
            if is_overwrite {
                TransferKind::Overwrite
            } else {
                TransferKind::Upload
            },
            &path,
            plaintext_size,
            Some(node_id.clone()),
            None,
            Some(parent.id.clone()),
            Some(name.clone()),
        )?;
        let _ = self.transfers.mark_running(&transfer.id);

        let crypto_opt = self.crypto.read().clone();
        let expected_wire_size = if crypto_opt.is_some() {
            EncryptionEngine::encrypted_size(plaintext_size, tdrive_core::DEFAULT_BLOCK_SIZE)
        } else {
            plaintext_size
        };

        // Check free disk space BEFORE writing the streaming upload spool.
        if let Err(e) = ensure_disk_space(&staging_dir, expected_wire_size, reserve_bytes) {
            let _ = self
                .transfers
                .mark_failed(&transfer.id, "DISK_FULL", &e.to_string());
            return Err(e.into());
        }

        let spool_path = staging_dir.join(format!("{}.part", transfer.id));
        let spool_res: FsResult<(String, u64, bool)> = (|| {
            let out_file = std::fs::File::create(&spool_path)?;
            let mut writer = std::io::BufWriter::with_capacity(64 * 1024, out_file);
            let (hash, encrypted) = if let Some(ref engine) = crypto_opt {
                let h = engine.encrypt_reader_to_writer(
                    &node_id,
                    plaintext_size,
                    reader,
                    &mut writer,
                )?;
                (h, true)
            } else {
                let h = copy_and_sha256(reader, &mut writer)?;
                (h, false)
            };
            writer.flush()?;
            drop(writer);
            let actual_wire_size = std::fs::metadata(&spool_path)?.len();
            Ok((hash, actual_wire_size, encrypted))
        })();

        let (plaintext_hash, wire_size, is_encrypted) = match spool_res {
            Ok(vals) => vals,
            Err(e) => {
                let _ = std::fs::remove_file(&spool_path);
                let _ = self
                    .transfers
                    .mark_failed(&transfer.id, "IO_ERROR", &e.to_string());
                return Err(e);
            }
        };

        let upload_res = self
            .upload_and_verify_from_spool(
                &node_id,
                &parent.id,
                &name,
                plaintext_size,
                &spool_path,
                wire_size,
                &plaintext_hash,
                is_encrypted,
                created_at,
                now,
                chunk_threshold,
                &transfer.id,
            )
            .await;

        match upload_res {
            Ok((new_node, chunks, old_msg_ids)) => {
                // Warm local cache from the spool only for modest sizes to avoid RAM spikes.
                const MAX_WARM_CACHE_BYTES: u64 = 16 * 1024 * 1024;
                if wire_size <= MAX_WARM_CACHE_BYTES && wire_size <= self.cache.max_bytes() {
                    if chunks.is_empty() {
                        if let Ok(bytes) = std::fs::read(&spool_path) {
                            let _ =
                                self.cache
                                    .put(&cache_key_whole(&node_id), &node_id, &bytes, false);
                        }
                    } else if let Ok(mut f) = std::fs::File::open(&spool_path) {
                        for ch in &chunks {
                            if ch.length <= MAX_WARM_CACHE_BYTES
                                && f.seek(SeekFrom::Start(ch.offset)).is_ok()
                            {
                                let mut buf = vec![0u8; ch.length as usize];
                                if f.read_exact(&mut buf).is_ok() {
                                    let _ = self.cache.put(
                                        &cache_key_chunk(&node_id, ch.chunk_index),
                                        &node_id,
                                        &buf,
                                        false,
                                    );
                                }
                            }
                        }
                    }
                }
                let _ = std::fs::remove_file(&spool_path);
                let _ = self
                    .transfers
                    .mark_completed(&transfer.id, Some(new_node.id.clone()));

                // Safe overwrite: delete old T-Drive-owned messages ONLY after SQLite commit!
                if !old_msg_ids.is_empty()
                    && let Err(e) = self.backend.delete_messages(&old_msg_ids).await
                {
                    let _ = self.index.record_error(
                        &account_id,
                        "cleanup_old_version",
                        Some(&path),
                        e.code(),
                        &e.to_string(),
                    );
                }
                Ok(new_node)
            }
            Err(err) => {
                let _ = std::fs::remove_file(&spool_path);
                match &err {
                    FsError::Telegram(TelegramError::FloodWait { seconds }) => {
                        let _ = self.transfers.mark_flood_wait(&transfer.id, *seconds);
                    }
                    other => {
                        let code = match other {
                            FsError::Telegram(t) => t.code(),
                            _ => "UPLOAD_ERROR",
                        };
                        let _ = self
                            .transfers
                            .mark_failed(&transfer.id, code, &other.to_string());
                    }
                }
                Err(err)
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn upload_and_verify_from_spool(
        &self,
        node_id: &str,
        parent_id: &str,
        name: &str,
        plaintext_size: u64,
        spool_path: &Path,
        remote_size: u64,
        plaintext_hash: &str,
        is_encrypted: bool,
        created_at: i64,
        modified_at: i64,
        chunk_threshold: u64,
        transfer_id: &str,
    ) -> FsResult<(FsNode, Vec<FileChunk>, Vec<i32>)> {
        let (plain_name, enc_name) = self.encode_tag_name(node_id, name)?;
        let doc_filename = if is_encrypted && enc_name.is_some() {
            format!("{node_id}.tde")
        } else {
            name.to_string()
        };

        if remote_size <= chunk_threshold {
            let caption = CaptionTag::File {
                id: node_id.to_string(),
                parent_id: parent_id.to_string(),
                name: plain_name,
                encrypted_name: enc_name,
                size: plaintext_size,
                modified_at,
                encrypted: u8::from(is_encrypted),
                sha256: Some(plaintext_hash.to_string()),
            }
            .encode()?;

            let transfers = self.transfers.clone();
            let tid = transfer_id.to_string();
            let progress = Arc::new(move |done: u64, total: u64| {
                let _ = transfers.update_progress(&tid, done, total);
            });
            let uploaded = self
                .backend
                .upload_document_file(
                    &doc_filename,
                    &caption,
                    spool_path,
                    0,
                    remote_size,
                    Some(progress),
                )
                .await?;

            // Verification step: re-fetch message metadata and confirm byte length.
            let verified = self
                .backend
                .get_messages_by_ids(&[uploaded.message_id])
                .await?;
            let Some(vmsg) = verified.into_iter().next() else {
                return Err(TelegramError::VerifyMismatch {
                    expected: remote_size,
                    actual: 0,
                }
                .into());
            };
            if vmsg.media_size != remote_size {
                let _ = self.backend.delete_messages(&[uploaded.message_id]).await;
                return Err(TelegramError::VerifyMismatch {
                    expected: remote_size,
                    actual: vmsg.media_size,
                }
                .into());
            }

            let cached_bytes =
                if remote_size <= 16 * 1024 * 1024 && remote_size <= self.cache.max_bytes() {
                    remote_size
                } else {
                    0
                };
            let new_node = FsNode {
                id: node_id.to_string(),
                parent_id: Some(parent_id.to_string()),
                name: name.to_string(),
                kind: NodeKind::File,
                origin: NodeOrigin::Managed,
                size: plaintext_size,
                remote_size,
                created_at,
                modified_at,
                encrypted: is_encrypted,
                sha256: Some(plaintext_hash.to_string()),
                message_id: Some(uploaded.message_id),
                chunk_count: 0,
                chunk_size: 0,
                mime_type: uploaded.mime_type,
                cached_bytes,
                dirty: false,
            };
            let old_ids = self.index.commit_overwrite(&new_node, &[])?;
            Ok((new_node, Vec::new(), old_ids))
        } else {
            // Transparent streaming chunking above account limit (or configured threshold).
            let total_chunks = remote_size.div_ceil(chunk_threshold) as u32;
            let mut uploaded_chunks = Vec::with_capacity(total_chunks as usize);
            let mut uploaded_msg_ids = Vec::with_capacity(total_chunks as usize + 1);
            let mut offset = 0u64;

            for idx in 0..total_chunks {
                let length = (remote_size - offset).min(chunk_threshold);
                let chunk_hash = sha256_file_slice(spool_path, offset, length)?;
                let caption = CaptionTag::Chunk {
                    id: node_id.to_string(),
                    index: idx,
                    total_chunks,
                    offset,
                    length,
                    sha256: Some(chunk_hash.clone()),
                }
                .encode()?;
                let chunk_name = format!("{doc_filename}.part{idx:04}");
                let transfers = self.transfers.clone();
                let tid = transfer_id.to_string();
                let base_offset = offset;
                let progress = Arc::new(move |done: u64, _total: u64| {
                    let _ = transfers.update_progress(&tid, base_offset + done, remote_size);
                });
                let res = self
                    .backend
                    .upload_document_file(
                        &chunk_name,
                        &caption,
                        spool_path,
                        offset,
                        length,
                        Some(progress),
                    )
                    .await;
                let msg = match res {
                    Ok(m) => m,
                    Err(e) => {
                        let _ = self.backend.delete_messages(&uploaded_msg_ids).await;
                        return Err(e.into());
                    }
                };
                uploaded_msg_ids.push(msg.message_id);
                uploaded_chunks.push(FileChunk {
                    node_id: node_id.to_string(),
                    chunk_index: idx,
                    total_chunks,
                    message_id: msg.message_id,
                    offset,
                    length,
                    sha256: Some(chunk_hash),
                });
                offset += length;
                let _ = self
                    .transfers
                    .update_progress(transfer_id, offset, remote_size);
            }

            // Verify every uploaded chunk message exists with exact byte length.
            let check_ids: Vec<i32> = uploaded_chunks.iter().map(|c| c.message_id).collect();
            let verified = self.backend.get_messages_by_ids(&check_ids).await?;
            if verified.len() != uploaded_chunks.len() {
                let _ = self.backend.delete_messages(&uploaded_msg_ids).await;
                return Err(TelegramError::VerifyMismatch {
                    expected: remote_size,
                    actual: verified.iter().map(|m| m.media_size).sum(),
                }
                .into());
            }
            for ch in &uploaded_chunks {
                let actual = verified
                    .iter()
                    .find(|m| m.message_id == ch.message_id)
                    .map_or(0, |m| m.media_size);
                if actual != ch.length {
                    let _ = self.backend.delete_messages(&uploaded_msg_ids).await;
                    return Err(TelegramError::VerifyMismatch {
                        expected: ch.length,
                        actual,
                    }
                    .into());
                }
            }

            let manifest_tag = CaptionTag::Manifest {
                id: node_id.to_string(),
                parent_id: parent_id.to_string(),
                name: plain_name,
                encrypted_name: enc_name,
                size: plaintext_size,
                modified_at,
                encrypted: u8::from(is_encrypted),
                total_chunks,
                chunk_size: chunk_threshold,
                sha256: Some(plaintext_hash.to_string()),
            }
            .encode()?;
            let manifest_msg = self.backend.send_text_message(&manifest_tag).await?;
            uploaded_msg_ids.push(manifest_msg.message_id);

            let new_node = FsNode {
                id: node_id.to_string(),
                parent_id: Some(parent_id.to_string()),
                name: name.to_string(),
                kind: NodeKind::File,
                origin: NodeOrigin::Managed,
                size: plaintext_size,
                remote_size,
                created_at,
                modified_at,
                encrypted: is_encrypted,
                sha256: Some(plaintext_hash.to_string()),
                message_id: Some(manifest_msg.message_id),
                chunk_count: total_chunks,
                chunk_size: chunk_threshold,
                mime_type: None,
                cached_bytes: 0,
                dirty: false,
            };
            let old_ids = self.index.commit_overwrite(&new_node, &uploaded_chunks)?;
            Ok((new_node, uploaded_chunks, old_ids))
        }
    }

    /// Streaming range read `[offset, offset + len)` supporting:
    /// - LRU disk cache hits
    /// - Multi-chunk boundary reads
    /// - O(1) authenticated range decryption for `TDE1` encrypted files
    /// - Explorer probe & ADS rejection (zero network downloads)
    pub async fn read_range(&self, raw_path: &str, offset: u64, len: usize) -> FsResult<Vec<u8>> {
        if is_alternate_data_stream(raw_path) {
            return Err(FsError::NotFound(raw_path.to_string()));
        }
        let path = normalize_virtual_path(raw_path)?;
        if let Some((_, name)) = split_virtual_path(&path)
            && is_explorer_metadata_probe(&name)
            && self.index.resolve_path(&path)?.is_none()
        {
            return Err(FsError::NotFound(path));
        }

        let node = self
            .index
            .resolve_path(&path)?
            .ok_or_else(|| FsError::NotFound(path.clone()))?;
        if node.kind == NodeKind::Directory {
            return Err(FsError::IsDirectory(path));
        }
        if len == 0 || offset >= node.size {
            return Ok(Vec::new());
        }
        let read_len = (node.size - offset).min(len as u64);

        if node.encrypted {
            let engine = self.crypto.read().clone().ok_or(CoreError::VaultLocked)?;
            let header_bytes = self
                .read_remote_stream_range(&node, 0, FILE_HEADER_LEN as u64)
                .await?;
            let header = FileEncryptionHeader::decode(&header_bytes)?;
            let Some((first_block, _last_block, ct_range)) =
                EncryptionEngine::ciphertext_range_for_plaintext(&header, offset, read_len)
            else {
                return Ok(Vec::new());
            };
            let ct_slice = self
                .read_remote_stream_range(&node, ct_range.start, ct_range.end - ct_range.start)
                .await?;
            let pt = engine.decrypt_blocks(
                &node.id,
                &header,
                first_block,
                &ct_slice,
                offset,
                read_len,
            )?;
            Ok(pt)
        } else {
            self.read_remote_stream_range(&node, offset, read_len).await
        }
    }

    /// Read an arbitrary range from the raw (possibly chunked/encrypted) remote byte stream.
    async fn read_remote_stream_range(
        &self,
        node: &FsNode,
        offset: u64,
        len: u64,
    ) -> FsResult<Vec<u8>> {
        if len == 0 {
            return Ok(Vec::new());
        }
        if node.chunk_count == 0 {
            let key = cache_key_whole(&node.id);
            if let Some(hit) = self.cache.get_range(&key, &node.id, offset, len as usize)? {
                return Ok(hit);
            }
            let msg_id = node
                .message_id
                .ok_or_else(|| FsError::NotFound(format!("node {} has no message_id", node.id)))?;
            let mut out = self.download_range_with_retry(msg_id, offset, len).await?;
            // Cache small whole files automatically on initial read for snappy reuse.
            if offset == 0 && len >= node.remote_size && node.remote_size <= self.cache.max_bytes()
            {
                let _ = self.cache.put(&key, &node.id, &out, false);
            } else if out.len() as u64 > len {
                out.truncate(len as usize);
            }
            Ok(out)
        } else {
            let chunks = self.index.get_chunks(&node.id)?;
            let end = offset.saturating_add(len).min(node.remote_size);
            let mut out = Vec::with_capacity((end - offset) as usize);
            for ch in chunks {
                let ch_end = ch.offset + ch.length;
                if ch_end <= offset || ch.offset >= end {
                    continue;
                }
                let local_start = offset.saturating_sub(ch.offset);
                let local_end = end.min(ch_end) - ch.offset;
                let need = local_end - local_start;
                let key = cache_key_chunk(&node.id, ch.chunk_index);
                let piece = if let Some(hit) =
                    self.cache
                        .get_range(&key, &node.id, local_start, need as usize)?
                {
                    hit
                } else {
                    let fetched = self
                        .download_range_with_retry(ch.message_id, local_start, need)
                        .await?;
                    if local_start == 0 && need >= ch.length && ch.length <= self.cache.max_bytes()
                    {
                        let _ = self.cache.put(&key, &node.id, &fetched, false);
                    }
                    fetched
                };
                out.extend_from_slice(&piece);
            }
            Ok(out)
        }
    }

    async fn download_range_with_retry(
        &self,
        message_id: i32,
        offset: u64,
        len: u64,
    ) -> FsResult<Vec<u8>> {
        let mut out = Vec::with_capacity(len as usize);
        let mut cursor = offset;
        let mut remaining = len;
        while remaining > 0 {
            let step = remaining.min(MAX_SINGLE_DOWNLOAD_RANGE);
            let mut tries = 0;
            let chunk = loop {
                match self.backend.download_range(message_id, cursor, step).await {
                    Ok(bytes) => break bytes,
                    Err(TelegramError::FileReferenceExpired) if tries < 1 => {
                        tries += 1;
                        let _ = self.backend.get_messages_by_ids(&[message_id]).await?;
                    }
                    Err(e) => return Err(e.into()),
                }
            };
            if chunk.is_empty() {
                break;
            }
            let got = chunk.len() as u64;
            out.extend_from_slice(&chunk);
            cursor += got;
            remaining = remaining.saturating_sub(got);
            if got < step {
                break;
            }
        }
        Ok(out)
    }

    pub async fn read_all(&self, raw_path: &str) -> FsResult<Vec<u8>> {
        let attr = self.stat(raw_path)?;
        if attr.node.kind == NodeKind::Directory {
            return Err(FsError::IsDirectory(raw_path.to_string()));
        }
        self.read_range(raw_path, 0, attr.node.size as usize).await
    }

    pub async fn get_file(&self, raw_path: &str, dest_path: &Path) -> FsResult<u64> {
        let data = self.read_all(raw_path).await?;
        ensure_disk_space(dest_path, data.len() as u64, 0)?;
        let mut f = std::fs::File::create(dest_path)?;
        f.write_all(&data)?;
        Ok(data.len() as u64)
    }

    pub async fn rename(
        &self,
        raw_old: &str,
        raw_new: &str,
        replace_if_exists: bool,
    ) -> FsResult<()> {
        let old_path = normalize_virtual_path(raw_old)?;
        let new_path = normalize_virtual_path(raw_new)?;
        let (new_parent_path, new_name) = split_virtual_path(&new_path)
            .ok_or_else(|| FsError::AccessDenied("cannot rename root".into()))?;
        validate_component_name(&new_name)?;

        let node = self
            .index
            .resolve_path(&old_path)?
            .ok_or_else(|| FsError::NotFound(old_path.clone()))?;
        if node.origin != NodeOrigin::Managed {
            return Err(FsError::AccessDenied(
                "cannot rename or move foreign Inbox items".into(),
            ));
        }
        let new_parent = self
            .index
            .resolve_path(&new_parent_path)?
            .ok_or_else(|| FsError::NotFound(new_parent_path))?;
        if new_parent.id == INBOX_NODE_ID || new_parent.origin == NodeOrigin::ForeignInbox {
            return Err(FsError::AccessDenied(
                "cannot move items into the read-only Inbox".into(),
            ));
        }

        if let Some(target) = self.index.get_child(&new_parent.id, &new_name)?
            && target.id != node.id
        {
            if !replace_if_exists || target.origin != NodeOrigin::Managed {
                return Err(FsError::AlreadyExists(new_path));
            }
            self.delete(&new_path, false).await?;
        }

        let now = chrono::Utc::now().timestamp();
        let (plain_name, enc_name) = self.encode_tag_name(&node.id, &new_name)?;
        if let Some(msg_id) = node.message_id {
            let new_tag = match node.kind {
                NodeKind::Directory => CaptionTag::Dir {
                    id: node.id.clone(),
                    parent_id: new_parent.id.clone(),
                    name: plain_name,
                    encrypted_name: enc_name,
                    modified_at: now,
                },
                NodeKind::File if node.chunk_count > 0 => CaptionTag::Manifest {
                    id: node.id.clone(),
                    parent_id: new_parent.id.clone(),
                    name: plain_name,
                    encrypted_name: enc_name,
                    size: node.size,
                    modified_at: now,
                    encrypted: u8::from(node.encrypted),
                    total_chunks: node.chunk_count,
                    chunk_size: node.chunk_size,
                    sha256: node.sha256.clone(),
                },
                NodeKind::File => CaptionTag::File {
                    id: node.id.clone(),
                    parent_id: new_parent.id.clone(),
                    name: plain_name,
                    encrypted_name: enc_name,
                    size: node.size,
                    modified_at: now,
                    encrypted: u8::from(node.encrypted),
                    sha256: node.sha256.clone(),
                },
            }
            .encode()?;
            self.backend.edit_message_text(msg_id, &new_tag).await?;
        }

        self.index
            .rename_or_move(&node.id, &new_parent.id, &new_name, now)?;
        Ok(())
    }

    pub async fn delete(&self, raw_path: &str, explicit_foreign_confirm: bool) -> FsResult<()> {
        let path = normalize_virtual_path(raw_path)?;
        let node = self
            .index
            .resolve_path(&path)?
            .ok_or_else(|| FsError::NotFound(path.clone()))?;
        let allow_foreign = explicit_foreign_confirm && self.cfg.read().allow_inbox_delete;
        if node.origin == NodeOrigin::ForeignInbox && !allow_foreign {
            return Err(FsError::AccessDenied(
                "foreign Inbox items cannot be deleted without explicit confirmation".into(),
            ));
        }
        let msg_ids = self.index.delete_node(&node.id, allow_foreign)?;
        let _ = self.cache.remove(&cache_key_whole(&node.id), &node.id);
        for i in 0..node.chunk_count {
            let _ = self.cache.remove(&cache_key_chunk(&node.id, i), &node.id);
        }
        if !msg_ids.is_empty() {
            self.backend.delete_messages(&msg_ids).await?;
        }
        Ok(())
    }

    /// Rebuild the entire SQLite metadata index from Telegram Saved Messages captions.
    pub async fn rebuild_index(&self) -> FsResult<(usize, usize)> {
        let msgs = self.backend.list_saved_messages().await?;
        let mut max_id = 0i32;
        for m in &msgs {
            if m.message_id > max_id {
                max_id = m.message_id;
            }
            if let Some(Ok(CaptionTag::CryptoConfig { header_json })) =
                CaptionTag::decode(&m.text_or_caption)
                && let Ok(header) = serde_json::from_str::<VaultHeader>(&header_json)
            {
                *self.vault_header.write() = Some(header);
            }
        }
        let scanned: Vec<_> = msgs.iter().map(|m| m.to_scanned()).collect();
        let crypto = self.crypto.read().clone();
        let res = self.index.rebuild_from_messages(&scanned, |node_id, enc| {
            crypto
                .as_ref()
                .and_then(|e| e.decrypt_name(node_id, enc).ok())
        })?;
        self.index
            .set_sync_value("last_message_id", &max_id.to_string())?;
        Ok(res)
    }

    /// Poll incremental updates made on other Telegram devices and merge them into SQLite.
    pub async fn sync_once(&self) -> FsResult<usize> {
        let last_id: i32 = self
            .index
            .get_sync_value("last_message_id")?
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let updates = self.backend.poll_updates(last_id).await?;
        let mut applied = 0usize;
        let mut new_max_id = last_id;
        let mut needs_rebuild = false;

        for upd in updates {
            match upd {
                SyncUpdate::NewOrEdited(msg) => {
                    if msg.message_id > new_max_id {
                        new_max_id = msg.message_id;
                    }
                    // Any new or edited message from another device triggers a lightweight rebuild
                    // so folder references, chunk manifests, and encrypted names stay consistent.
                    needs_rebuild = true;
                    applied += 1;
                }
                SyncUpdate::Deleted(ids) => {
                    for id in ids {
                        if let Ok(Some(node_id)) = self.index.delete_by_message_id(id) {
                            let _ = self.cache.remove(&cache_key_whole(&node_id), &node_id);
                            applied += 1;
                        }
                    }
                }
            }
        }

        if needs_rebuild {
            let _ = self.rebuild_index().await?;
        } else if new_max_id > last_id {
            self.index
                .set_sync_value("last_message_id", &new_max_id.to_string())?;
        }
        Ok(applied)
    }

    fn encode_tag_name(
        &self,
        node_id: &str,
        name: &str,
    ) -> FsResult<(Option<String>, Option<String>)> {
        if let Some(ref engine) = *self.crypto.read()
            && engine.encrypt_filenames
        {
            return Ok((None, Some(engine.encrypt_name(node_id, name)?)));
        }
        Ok((Some(name.to_string()), None))
    }

    /// Default free-disk-space reserve required before allocating staging spools.
    pub fn default_staging_reserve() -> u64 {
        STAGING_DISK_RESERVE_BYTES
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    hex::encode(digest)
}

fn copy_and_sha256<R: Read, W: Write>(reader: &mut R, writer: &mut W) -> FsResult<String> {
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        writer.write_all(&buf[..n])?;
    }
    Ok(hex::encode(hasher.finalize()))
}

fn sha256_file_slice(path: &Path, offset: u64, length: u64) -> FsResult<String> {
    let mut f = std::fs::File::open(path)?;
    f.seek(SeekFrom::Start(offset))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut remaining = length;
    while remaining > 0 {
        let to_read = (buf.len() as u64).min(remaining) as usize;
        let n = f.read(&mut buf[..to_read])?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        remaining -= n as u64;
    }
    Ok(hex::encode(hasher.finalize()))
}

fn cache_key_whole(node_id: &str) -> String {
    format!("node_{node_id}")
}

fn cache_key_chunk(node_id: &str, idx: u32) -> String {
    format!("node_{node_id}_c{idx}")
}

/// Ensure root directory always exists in queries.
pub fn is_root_path(path: &str) -> bool {
    path == "/" || path.is_empty() || path == ROOT_NODE_ID
}

#[cfg(test)]
mod tests {
    use super::*;
    use tdrive_telegram::MockTelegramBackend;

    fn make_vfs(
        chunk_threshold: u64,
    ) -> (
        tempfile::TempDir,
        Arc<MockTelegramBackend>,
        VirtualFs<MockTelegramBackend>,
    ) {
        let dir = tempfile::tempdir().unwrap();
        let backend = Arc::new(MockTelegramBackend::authorized_default());
        let index = MetadataIndex::open(&dir.path().join("index.sqlite")).unwrap();
        let cache = LruDiskCache::new(dir.path().join("cache"), 10 * 1024 * 1024, index.clone())
            .unwrap()
            .with_reserve_bytes(0);
        let transfers = TransferManager::new("acc-test".into(), index.clone());
        let vfs = VirtualFs::new(
            VfsConfig {
                account_id: "acc-test".into(),
                volume_label: "Personal".into(),
                staging_dir: dir.path().join("staging"),
                chunk_threshold_bytes: chunk_threshold,
                allow_inbox_delete: false,
                disk_reserve_bytes: 0,
            },
            Arc::clone(&backend),
            index,
            cache,
            transfers,
        )
        .unwrap();
        (dir, backend, vfs)
    }

    #[tokio::test]
    async fn full_crud_overwrite_verify_delete_old_and_rebuild() {
        let (_dir, backend, vfs) = make_vfs(1024 * 1024);

        // Seed foreign Saved Messages item (must appear in /Inbox and be protected)
        backend.seed_foreign_media("old_photo.jpg", "vacation", b"jpeg-bytes".to_vec());
        let (_, inbox_count) = vfs.rebuild_index().await.unwrap();
        assert_eq!(inbox_count, 1);
        assert!(vfs.delete("/Inbox/old_photo.jpg", false).await.is_err());
        assert!(vfs.delete("/Inbox/old_photo.jpg", true).await.is_err());

        // Mkdir + upload + overwrite
        vfs.mkdir("/Docs").await.unwrap();
        let n1 = vfs
            .put_bytes("/Docs/report.txt", b"hello v1")
            .await
            .unwrap();
        let msg_v1 = n1.message_id.unwrap();
        let n2 = vfs
            .put_bytes("/Docs/report.txt", b"hello version 2!")
            .await
            .unwrap();
        let msg_v2 = n2.message_id.unwrap();
        assert_ne!(msg_v1, msg_v2);
        assert!(!backend.message_exists(msg_v1));
        assert!(backend.message_exists(msg_v2));
        assert_eq!(
            vfs.read_all("/Docs/report.txt").await.unwrap(),
            b"hello version 2!"
        );

        // Rename & move
        vfs.rename("/Docs/report.txt", "/Docs/final.txt", false)
            .await
            .unwrap();
        assert!(vfs.stat("/Docs/report.txt").is_err());
        assert_eq!(
            vfs.read_all("/Docs/final.txt").await.unwrap(),
            b"hello version 2!"
        );

        // Rebuild index from Telegram captions alone
        let (managed, inbox) = vfs.rebuild_index().await.unwrap();
        assert_eq!(managed, 2);
        assert_eq!(inbox, 1);
        assert_eq!(
            vfs.read_all("/Docs/final.txt").await.unwrap(),
            b"hello version 2!"
        );

        // Explorer probes must not hit backend or create files
        assert!(vfs.stat("/Docs/desktop.ini").is_err());
        assert!(vfs.stat("/Docs/final.txt:Zone.Identifier").is_err());
    }

    #[tokio::test]
    async fn chunking_and_encrypted_range_reads_work_together() {
        let (_dir, _backend, vfs) = make_vfs(2048);
        let (hdr, eng) =
            EncryptionEngine::create_vault_with_params("vault-pass", true, 4096, 1, 1).unwrap();
        vfs.init_encryption_engine(hdr, eng);

        let payload: Vec<u8> = (0..10_000u32).map(|i| (i % 253) as u8).collect();
        let node = vfs.put_bytes("/secret.bin", &payload).await.unwrap();
        assert!(node.encrypted);
        assert!(node.chunk_count >= 4);

        let slice = vfs.read_range("/secret.bin", 3500, 2200).await.unwrap();
        assert_eq!(slice, &payload[3500..5700]);
        assert_eq!(vfs.read_all("/secret.bin").await.unwrap(), payload);

        // Rebuild index while locked vs unlocked
        vfs.lock_vault();
        assert!(vfs.read_range("/secret.bin", 0, 10).await.is_err());
        vfs.unlock_vault("vault-pass").unwrap();
        assert_eq!(
            vfs.read_range("/secret.bin", 100, 50).await.unwrap(),
            &payload[100..150]
        );
    }

    #[tokio::test]
    async fn sync_picks_up_other_device_changes_and_handles_file_ref_expired() {
        let (_dir, backend, vfs) = make_vfs(1024 * 1024);
        let tag = CaptionTag::File {
            id: "ext-1".into(),
            parent_id: ROOT_NODE_ID.into(),
            name: Some("from_phone.txt".into()),
            encrypted_name: None,
            size: 11,
            modified_at: 1_700_000_000,
            encrypted: 0,
            sha256: None,
        }
        .encode()
        .unwrap();
        backend.simulate_remote_device_message(
            &tag,
            Some("from_phone.txt"),
            b"hello phone".to_vec(),
        );
        let applied = vfs.sync_once().await.unwrap();
        assert!(applied >= 1);

        // Inject one expired file reference; VFS must refresh and succeed transparently.
        backend.inject_file_ref_expired(1);
        let got = vfs.read_all("/from_phone.txt").await.unwrap();
        assert_eq!(got, b"hello phone");
    }

    #[tokio::test]
    async fn put_file_streams_via_upload_document_file_with_encryption() {
        let (dir, backend, vfs) = make_vfs(2048);
        let (hdr, eng) =
            EncryptionEngine::create_vault_with_params("stream-pw", true, 4096, 1, 1).unwrap();
        vfs.init_encryption_engine(hdr, eng);

        let src_path = dir.path().join("source_stream.bin");
        let payload: Vec<u8> = (0..150_000u32).map(|i| ((i * 31) % 251) as u8).collect();
        std::fs::write(&src_path, &payload).unwrap();

        let node = vfs.put_file("/streamed.bin", &src_path).await.unwrap();
        assert!(node.encrypted);
        assert!(node.chunk_count >= 70);
        assert_eq!(backend.upload_file_calls(), node.chunk_count as u64);
        assert_eq!(
            vfs.read_range("/streamed.bin", 70_000, 12_345)
                .await
                .unwrap(),
            &payload[70_000..82_345]
        );
    }

    #[tokio::test]
    async fn encrypted_write_spool_streams_via_put_reader_and_guards_locked_vault() {
        let (_dir, backend, vfs) = make_vfs(4096);
        let (hdr, eng) =
            EncryptionEngine::create_vault_with_params("spool-vault-pw", true, 4096, 1, 1).unwrap();
        vfs.init_encryption_engine(hdr, eng);
        assert!(vfs.is_encrypted_mode());

        // Write random-offset data across a 64 KiB block boundary into an encrypted WriteSpool.
        let mut spool =
            crate::spool::WriteSpool::open(&vfs.staging_dir(), vfs.is_encrypted_mode(), 1024)
                .unwrap();
        let secret_marker = b"SUPER_SECRET_WIN_FSP_SPOOL_PAYLOAD";
        spool.write_at(0, b"HEAD").unwrap();
        spool.write_at(65_520, secret_marker).unwrap();
        spool.flush_io().unwrap();

        // Raw spool file on disk must never contain plaintext.
        let raw_spool = std::fs::read(spool.path()).unwrap();
        assert!(
            !raw_spool
                .windows(secret_marker.len())
                .any(|w| w == secret_marker)
        );

        let size = spool.logical_len();
        let mut reader = spool.reader();
        let node = vfs
            .put_reader("/spooled.bin", size, &mut reader)
            .await
            .unwrap();
        drop(reader);
        drop(spool);

        assert!(node.encrypted);
        assert_eq!(backend.upload_file_calls(), node.chunk_count as u64);
        assert_eq!(
            vfs.read_range("/spooled.bin", 65_520, secret_marker.len())
                .await
                .unwrap(),
            secret_marker
        );

        // Once locked, writes must be rejected instead of writing plaintext.
        vfs.lock_vault();
        assert!(vfs.is_encrypted_mode());
        let err = vfs
            .put_bytes("/should_fail.txt", b"plain")
            .await
            .unwrap_err();
        assert!(matches!(err, FsError::AccessDenied(_)));
    }
}
