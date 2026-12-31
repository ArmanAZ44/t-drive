use parking_lot::Mutex;
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use crate::error::{CoreError, CoreResult};
use crate::model::{
    ErrorLogEntry, FileChunk, FsNode, INBOX_FOLDER_NAME, INBOX_NODE_ID, NodeKind, NodeOrigin,
    ROOT_NODE_ID, TransferKind, TransferRecord, TransferStatus, VolumeUsage,
};
use crate::secret::restrict_file_permissions;
use crate::tag::CaptionTag;
use crate::validation::{sanitize_foreign_filename, validate_component_name};

const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS schema_meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS nodes (
    id           TEXT PRIMARY KEY,
    parent_id    TEXT,
    name         TEXT NOT NULL,
    name_lower   TEXT NOT NULL,
    kind         TEXT NOT NULL,
    origin       TEXT NOT NULL,
    size         INTEGER NOT NULL DEFAULT 0,
    remote_size  INTEGER NOT NULL DEFAULT 0,
    created_at   INTEGER NOT NULL,
    modified_at  INTEGER NOT NULL,
    encrypted    INTEGER NOT NULL DEFAULT 0,
    sha256       TEXT,
    message_id   INTEGER,
    chunk_count  INTEGER NOT NULL DEFAULT 0,
    chunk_size   INTEGER NOT NULL DEFAULT 0,
    mime_type    TEXT,
    cached_bytes INTEGER NOT NULL DEFAULT 0,
    dirty        INTEGER NOT NULL DEFAULT 0,
    FOREIGN KEY(parent_id) REFERENCES nodes(id) ON DELETE CASCADE
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_nodes_sibling_ci
    ON nodes(COALESCE(parent_id, ''), name_lower);
CREATE INDEX IF NOT EXISTS idx_nodes_parent ON nodes(parent_id);
CREATE INDEX IF NOT EXISTS idx_nodes_message_id ON nodes(message_id);

CREATE TABLE IF NOT EXISTS chunks (
    node_id      TEXT NOT NULL,
    chunk_index  INTEGER NOT NULL,
    total_chunks INTEGER NOT NULL,
    message_id   INTEGER NOT NULL,
    offset       INTEGER NOT NULL,
    length       INTEGER NOT NULL,
    sha256       TEXT,
    PRIMARY KEY (node_id, chunk_index),
    FOREIGN KEY(node_id) REFERENCES nodes(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS cache_entries (
    cache_key    TEXT PRIMARY KEY,
    node_id      TEXT NOT NULL,
    size_bytes   INTEGER NOT NULL,
    last_access  INTEGER NOT NULL,
    pinned       INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_cache_lru ON cache_entries(pinned, last_access);

CREATE TABLE IF NOT EXISTS transfers (
    id               TEXT PRIMARY KEY,
    account_id       TEXT NOT NULL,
    node_id          TEXT,
    virtual_path     TEXT NOT NULL,
    kind             TEXT NOT NULL,
    status           TEXT NOT NULL,
    bytes_done       INTEGER NOT NULL DEFAULT 0,
    bytes_total      INTEGER NOT NULL DEFAULT 0,
    speed_bps        INTEGER NOT NULL DEFAULT 0,
    attempts         INTEGER NOT NULL DEFAULT 0,
    max_attempts     INTEGER NOT NULL DEFAULT 5,
    spool_path       TEXT,
    target_parent_id TEXT,
    target_name      TEXT,
    retry_at         INTEGER,
    last_error       TEXT,
    created_at       INTEGER NOT NULL,
    updated_at       INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_transfers_status ON transfers(status, updated_at);

CREATE TABLE IF NOT EXISTS error_log (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id TEXT NOT NULL,
    timestamp  INTEGER NOT NULL,
    operation  TEXT NOT NULL,
    path       TEXT,
    code       TEXT NOT NULL,
    message    TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sync_state (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
"#;

/// Input record produced when scanning Telegram Saved Messages during index rebuild.
#[derive(Debug, Clone)]
pub struct ScannedRemoteMessage {
    pub message_id: i32,
    pub date_unix: i64,
    pub text_or_caption: String,
    pub has_media: bool,
    pub media_name: Option<String>,
    pub media_size: u64,
    pub mime_type: Option<String>,
}

/// Thread-safe SQLite (WAL) metadata index scoped to a single account.
#[derive(Clone)]
pub struct MetadataIndex {
    conn: Arc<Mutex<Connection>>,
}

impl MetadataIndex {
    pub fn open(path: &Path) -> CoreResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        let _ = restrict_file_permissions(path);
        let idx = Self::init_conn(conn)?;
        Ok(idx)
    }

    pub fn open_in_memory() -> CoreResult<Self> {
        let conn = Connection::open_in_memory()?;
        Self::init_conn(conn)
    }

    fn init_conn(conn: Connection) -> CoreResult<Self> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;
        conn.execute_batch(SCHEMA_SQL)?;
        conn.execute(
            "INSERT OR IGNORE INTO schema_meta (key, value) VALUES ('version', '1')",
            [],
        )?;

        let idx = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        idx.ensure_builtin_dirs()?;
        Ok(idx)
    }

    fn ensure_builtin_dirs(&self) -> CoreResult<()> {
        let now = chrono::Utc::now().timestamp();
        let conn = self.conn.lock();
        conn.execute(
            "INSERT OR IGNORE INTO nodes
             (id, parent_id, name, name_lower, kind, origin, size, remote_size, created_at, modified_at)
             VALUES (?1, NULL, '/', '', 'directory', 'virtual', 0, 0, ?2, ?2)",
            params![ROOT_NODE_ID, now],
        )?;
        conn.execute(
            "INSERT OR IGNORE INTO nodes
             (id, parent_id, name, name_lower, kind, origin, size, remote_size, created_at, modified_at)
             VALUES (?1, ?2, ?3, ?4, 'directory', 'virtual', 0, 0, ?5, ?5)",
            params![
                INBOX_NODE_ID,
                ROOT_NODE_ID,
                INBOX_FOLDER_NAME,
                INBOX_FOLDER_NAME.to_ascii_lowercase(),
                now
            ],
        )?;
        Ok(())
    }

    pub fn get_node(&self, id: &str) -> CoreResult<Option<FsNode>> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT id, parent_id, name, kind, origin, size, remote_size, created_at, modified_at,
                    encrypted, sha256, message_id, chunk_count, chunk_size, mime_type, cached_bytes, dirty
             FROM nodes WHERE id = ?1",
            params![id],
            row_to_node,
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn get_child(&self, parent_id: &str, name: &str) -> CoreResult<Option<FsNode>> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT id, parent_id, name, kind, origin, size, remote_size, created_at, modified_at,
                    encrypted, sha256, message_id, chunk_count, chunk_size, mime_type, cached_bytes, dirty
             FROM nodes WHERE parent_id = ?1 AND name_lower = ?2",
            params![parent_id, name.to_lowercase()],
            row_to_node,
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn resolve_path(&self, normalized_path: &str) -> CoreResult<Option<FsNode>> {
        if normalized_path == "/" || normalized_path.is_empty() {
            return self.get_node(ROOT_NODE_ID);
        }
        let mut current = ROOT_NODE_ID.to_string();
        for seg in normalized_path.trim_matches('/').split('/') {
            if seg.is_empty() {
                continue;
            }
            match self.get_child(&current, seg)? {
                Some(node) => current = node.id,
                None => return Ok(None),
            }
        }
        self.get_node(&current)
    }

    pub fn path_for_node(&self, node_id: &str) -> CoreResult<String> {
        if node_id == ROOT_NODE_ID {
            return Ok("/".to_string());
        }
        let mut segments = Vec::new();
        let mut cur = Some(node_id.to_string());
        while let Some(id) = cur {
            if id == ROOT_NODE_ID {
                break;
            }
            let node = self
                .get_node(&id)?
                .ok_or_else(|| CoreError::NotFound(format!("node {id}")))?;
            segments.push(node.name);
            cur = node.parent_id;
        }
        segments.reverse();
        Ok(format!("/{}", segments.join("/")))
    }

    pub fn list_children(&self, parent_id: &str) -> CoreResult<Vec<FsNode>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, parent_id, name, kind, origin, size, remote_size, created_at, modified_at,
                    encrypted, sha256, message_id, chunk_count, chunk_size, mime_type, cached_bytes, dirty
             FROM nodes
             WHERE parent_id = ?1
             ORDER BY CASE kind WHEN 'directory' THEN 0 ELSE 1 END, name_lower ASC",
        )?;
        let rows = stmt.query_map(params![parent_id], row_to_node)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn upsert_node(&self, node: &FsNode) -> CoreResult<()> {
        if node.origin != NodeOrigin::Virtual && node.id != ROOT_NODE_ID {
            validate_component_name(&node.name)?;
        }
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO nodes (
                id, parent_id, name, name_lower, kind, origin, size, remote_size,
                created_at, modified_at, encrypted, sha256, message_id, chunk_count,
                chunk_size, mime_type, cached_bytes, dirty
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)
            ON CONFLICT(id) DO UPDATE SET
                parent_id = excluded.parent_id,
                name = excluded.name,
                name_lower = excluded.name_lower,
                kind = excluded.kind,
                origin = excluded.origin,
                size = excluded.size,
                remote_size = excluded.remote_size,
                modified_at = excluded.modified_at,
                encrypted = excluded.encrypted,
                sha256 = excluded.sha256,
                message_id = excluded.message_id,
                chunk_count = excluded.chunk_count,
                chunk_size = excluded.chunk_size,
                mime_type = excluded.mime_type,
                cached_bytes = excluded.cached_bytes,
                dirty = excluded.dirty",
            params![
                node.id,
                node.parent_id,
                node.name,
                node.name.to_lowercase(),
                kind_to_str(node.kind),
                origin_to_str(node.origin),
                node.size as i64,
                node.remote_size as i64,
                node.created_at,
                node.modified_at,
                i32::from(node.encrypted),
                node.sha256,
                node.message_id,
                node.chunk_count as i64,
                node.chunk_size as i64,
                node.mime_type,
                node.cached_bytes as i64,
                i32::from(node.dirty),
            ],
        )?;
        Ok(())
    }

    pub fn replace_chunks(&self, node_id: &str, chunks: &[FileChunk]) -> CoreResult<()> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM chunks WHERE node_id = ?1", params![node_id])?;
        for ch in chunks {
            tx.execute(
                "INSERT INTO chunks (node_id, chunk_index, total_chunks, message_id, offset, length, sha256)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    ch.node_id,
                    ch.chunk_index as i64,
                    ch.total_chunks as i64,
                    ch.message_id,
                    ch.offset as i64,
                    ch.length as i64,
                    ch.sha256,
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn get_chunks(&self, node_id: &str) -> CoreResult<Vec<FileChunk>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT node_id, chunk_index, total_chunks, message_id, offset, length, sha256
             FROM chunks WHERE node_id = ?1 ORDER BY chunk_index ASC",
        )?;
        let rows = stmt.query_map(params![node_id], |row| {
            Ok(FileChunk {
                node_id: row.get(0)?,
                chunk_index: row.get::<_, i64>(1)? as u32,
                total_chunks: row.get::<_, i64>(2)? as u32,
                message_id: row.get(3)?,
                offset: row.get::<_, i64>(4)? as u64,
                length: row.get::<_, i64>(5)? as u64,
                sha256: row.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Atomically commit an overwritten file version and return all *old* T-Drive-owned
    /// Telegram message IDs that are now safe to delete.
    pub fn commit_overwrite(
        &self,
        new_node: &FsNode,
        new_chunks: &[FileChunk],
    ) -> CoreResult<Vec<i32>> {
        if new_node.origin != NodeOrigin::Managed {
            return Err(CoreError::ForeignReadOnly);
        }
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;

        let old_origin: Option<String> = tx
            .query_row(
                "SELECT origin FROM nodes WHERE id = ?1",
                params![new_node.id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(o) = old_origin.as_deref()
            && o != "managed"
        {
            return Err(CoreError::ForeignReadOnly);
        }

        let mut old_msg_ids = Vec::new();
        let old_primary: Option<i32> = tx
            .query_row(
                "SELECT message_id FROM nodes WHERE id = ?1",
                params![new_node.id],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        if let Some(id) = old_primary {
            old_msg_ids.push(id);
        }
        {
            let mut stmt = tx.prepare("SELECT message_id FROM chunks WHERE node_id = ?1")?;
            let ids = stmt.query_map(params![new_node.id], |r| r.get::<_, i32>(0))?;
            for id in ids {
                old_msg_ids.push(id?);
            }
        }

        tx.execute(
            "INSERT INTO nodes (
                id, parent_id, name, name_lower, kind, origin, size, remote_size,
                created_at, modified_at, encrypted, sha256, message_id, chunk_count,
                chunk_size, mime_type, cached_bytes, dirty
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)
            ON CONFLICT(id) DO UPDATE SET
                parent_id = excluded.parent_id,
                name = excluded.name,
                name_lower = excluded.name_lower,
                size = excluded.size,
                remote_size = excluded.remote_size,
                modified_at = excluded.modified_at,
                encrypted = excluded.encrypted,
                sha256 = excluded.sha256,
                message_id = excluded.message_id,
                chunk_count = excluded.chunk_count,
                chunk_size = excluded.chunk_size,
                mime_type = excluded.mime_type,
                cached_bytes = excluded.cached_bytes,
                dirty = excluded.dirty",
            params![
                new_node.id,
                new_node.parent_id,
                new_node.name,
                new_node.name.to_lowercase(),
                kind_to_str(new_node.kind),
                origin_to_str(new_node.origin),
                new_node.size as i64,
                new_node.remote_size as i64,
                new_node.created_at,
                new_node.modified_at,
                i32::from(new_node.encrypted),
                new_node.sha256,
                new_node.message_id,
                new_node.chunk_count as i64,
                new_node.chunk_size as i64,
                new_node.mime_type,
                new_node.cached_bytes as i64,
                i32::from(new_node.dirty),
            ],
        )?;

        tx.execute(
            "DELETE FROM chunks WHERE node_id = ?1",
            params![new_node.id],
        )?;
        for ch in new_chunks {
            tx.execute(
                "INSERT INTO chunks (node_id, chunk_index, total_chunks, message_id, offset, length, sha256)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    ch.node_id,
                    ch.chunk_index as i64,
                    ch.total_chunks as i64,
                    ch.message_id,
                    ch.offset as i64,
                    ch.length as i64,
                    ch.sha256,
                ],
            )?;
        }

        let mut new_ids: HashSet<i32> = new_chunks.iter().map(|c| c.message_id).collect();
        if let Some(m) = new_node.message_id {
            new_ids.insert(m);
        }
        old_msg_ids.retain(|id| !new_ids.contains(id));
        old_msg_ids.sort_unstable();
        old_msg_ids.dedup();

        tx.commit()?;
        Ok(old_msg_ids)
    }

    pub fn rename_or_move(
        &self,
        node_id: &str,
        new_parent_id: &str,
        new_name: &str,
        modified_at: i64,
    ) -> CoreResult<()> {
        validate_component_name(new_name)?;
        let node = self
            .get_node(node_id)?
            .ok_or_else(|| CoreError::NotFound(format!("node {node_id}")))?;
        if node.origin != NodeOrigin::Managed {
            return Err(CoreError::ForeignReadOnly);
        }
        if new_parent_id == INBOX_NODE_ID {
            return Err(CoreError::ForeignReadOnly);
        }
        let conn = self.conn.lock();
        let conflict: Option<String> = conn
            .query_row(
                "SELECT id FROM nodes WHERE parent_id = ?1 AND name_lower = ?2 AND id != ?3",
                params![new_parent_id, new_name.to_lowercase(), node_id],
                |r| r.get(0),
            )
            .optional()?;
        if conflict.is_some() {
            return Err(CoreError::AlreadyExists(new_name.to_string()));
        }
        conn.execute(
            "UPDATE nodes SET parent_id = ?1, name = ?2, name_lower = ?3, modified_at = ?4
             WHERE id = ?5",
            params![
                new_parent_id,
                new_name,
                new_name.to_lowercase(),
                modified_at,
                node_id
            ],
        )?;
        Ok(())
    }

    /// Delete a node and return Telegram message IDs associated with it.
    /// Foreign Inbox nodes are rejected unless `allow_foreign_delete` is true.
    pub fn delete_node(&self, node_id: &str, allow_foreign_delete: bool) -> CoreResult<Vec<i32>> {
        let node = self
            .get_node(node_id)?
            .ok_or_else(|| CoreError::NotFound(format!("node {node_id}")))?;
        if node.origin == NodeOrigin::Virtual {
            return Err(CoreError::Validation(
                "built-in virtual folders cannot be deleted".into(),
            ));
        }
        if node.origin == NodeOrigin::ForeignInbox && !allow_foreign_delete {
            return Err(CoreError::ForeignReadOnly);
        }
        if node.kind == NodeKind::Directory && !self.list_children(node_id)?.is_empty() {
            return Err(CoreError::NotEmpty(node.name));
        }

        let mut msg_ids = Vec::new();
        if let Some(m) = node.message_id {
            msg_ids.push(m);
        }
        for ch in self.get_chunks(node_id)? {
            msg_ids.push(ch.message_id);
        }
        msg_ids.sort_unstable();
        msg_ids.dedup();

        let conn = self.conn.lock();
        conn.execute("DELETE FROM nodes WHERE id = ?1", params![node_id])?;
        Ok(msg_ids)
    }

    pub fn update_cached_bytes(&self, node_id: &str, cached_bytes: u64) -> CoreResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE nodes SET cached_bytes = ?1 WHERE id = ?2",
            params![cached_bytes as i64, node_id],
        )?;
        Ok(())
    }

    pub fn delete_by_message_id(&self, message_id: i32) -> CoreResult<Option<String>> {
        let conn = self.conn.lock();
        let node_id: Option<String> = conn
            .query_row(
                "SELECT id FROM nodes WHERE message_id = ?1",
                params![message_id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(ref id) = node_id {
            conn.execute("DELETE FROM nodes WHERE id = ?1", params![id])?;
        }
        Ok(node_id)
    }

    /// Rebuild the SQLite index from a full scan of Saved Messages.
    ///
    /// Tagged `tdrive:v1:` messages reconstruct folders, single files, and chunked files.
    /// Untagged media messages are surfaced read-only under `/Inbox`.
    /// Optional `name_decryptor` decrypts encrypted filenames when the vault is unlocked.
    pub fn rebuild_from_messages<F>(
        &self,
        messages: &[ScannedRemoteMessage],
        name_decryptor: F,
    ) -> CoreResult<(usize, usize)>
    where
        F: Fn(&str, &str) -> Option<String>,
    {
        let mut dirs: Vec<(String, String, String, i64, i32)> = Vec::new();
        let mut files: Vec<(FsNode, Vec<FileChunk>)> = Vec::new();
        struct ManifestRecord {
            parent_id: String,
            name: String,
            size: u64,
            modified_at: i64,
            encrypted: bool,
            total_chunks: u32,
            chunk_size: u64,
            sha256: Option<String>,
            msg_id: i32,
        }
        let mut manifests: HashMap<String, ManifestRecord> = HashMap::new();
        let mut chunks_by_id: HashMap<String, Vec<FileChunk>> = HashMap::new();
        let mut inbox_items: Vec<FsNode> = Vec::new();
        let mut used_inbox_names: HashSet<String> = HashSet::new();

        for msg in messages {
            if let Some(parsed) = CaptionTag::decode(&msg.text_or_caption) {
                let Ok(tag) = parsed else {
                    continue;
                };
                match tag {
                    CaptionTag::Dir {
                        id,
                        parent_id,
                        name,
                        encrypted_name,
                        modified_at,
                    } => {
                        let resolved_name =
                            resolve_tag_name(&id, name, encrypted_name, &name_decryptor);
                        dirs.push((id, parent_id, resolved_name, modified_at, msg.message_id));
                    }
                    CaptionTag::File {
                        id,
                        parent_id,
                        name,
                        encrypted_name,
                        size,
                        modified_at,
                        encrypted,
                        sha256,
                    } => {
                        let resolved_name =
                            resolve_tag_name(&id, name, encrypted_name, &name_decryptor);
                        let remote_size = if msg.media_size > 0 {
                            msg.media_size
                        } else {
                            size
                        };
                        files.push((
                            FsNode {
                                id,
                                parent_id: Some(parent_id),
                                name: sanitize_foreign_filename(&resolved_name, msg.message_id),
                                kind: NodeKind::File,
                                origin: NodeOrigin::Managed,
                                size,
                                remote_size,
                                created_at: msg.date_unix,
                                modified_at,
                                encrypted: encrypted != 0,
                                sha256,
                                message_id: Some(msg.message_id),
                                chunk_count: 0,
                                chunk_size: 0,
                                mime_type: msg.mime_type.clone(),
                                cached_bytes: 0,
                                dirty: false,
                            },
                            Vec::new(),
                        ));
                    }
                    CaptionTag::Chunk {
                        id,
                        index,
                        total_chunks,
                        offset,
                        length,
                        sha256,
                    } => {
                        chunks_by_id.entry(id.clone()).or_default().push(FileChunk {
                            node_id: id,
                            chunk_index: index,
                            total_chunks,
                            message_id: msg.message_id,
                            offset,
                            length,
                            sha256,
                        });
                    }
                    CaptionTag::Manifest {
                        id,
                        parent_id,
                        name,
                        encrypted_name,
                        size,
                        modified_at,
                        encrypted,
                        total_chunks,
                        chunk_size,
                        sha256,
                    } => {
                        let resolved_name =
                            resolve_tag_name(&id, name, encrypted_name, &name_decryptor);
                        manifests.insert(
                            id,
                            ManifestRecord {
                                parent_id,
                                name: resolved_name,
                                size,
                                modified_at,
                                encrypted: encrypted != 0,
                                total_chunks,
                                chunk_size,
                                sha256,
                                msg_id: msg.message_id,
                            },
                        );
                    }
                    CaptionTag::CryptoConfig { .. } => {}
                }
            } else if msg.has_media {
                let raw_name = msg
                    .media_name
                    .clone()
                    .unwrap_or_else(|| format!("msg_{}.bin", msg.message_id));
                let mut candidate = sanitize_foreign_filename(&raw_name, msg.message_id);
                if used_inbox_names.contains(&candidate.to_lowercase()) {
                    let (stem, ext) = match candidate.rsplit_once('.') {
                        Some((s, e)) => (s.to_string(), format!(".{e}")),
                        None => (candidate.clone(), String::new()),
                    };
                    candidate = format!("{stem}_{}{ext}", msg.message_id);
                }
                used_inbox_names.insert(candidate.to_lowercase());
                inbox_items.push(FsNode {
                    id: format!("inbox-msg-{}", msg.message_id),
                    parent_id: Some(INBOX_NODE_ID.into()),
                    name: candidate,
                    kind: NodeKind::File,
                    origin: NodeOrigin::ForeignInbox,
                    size: msg.media_size,
                    remote_size: msg.media_size,
                    created_at: msg.date_unix,
                    modified_at: msg.date_unix,
                    encrypted: false,
                    sha256: None,
                    message_id: Some(msg.message_id),
                    chunk_count: 0,
                    chunk_size: 0,
                    mime_type: msg.mime_type.clone(),
                    cached_bytes: 0,
                    dirty: false,
                });
            }
        }

        for (id, rec) in manifests {
            let mut ch = chunks_by_id.remove(&id).unwrap_or_default();
            ch.sort_by_key(|c| c.chunk_index);
            let remote_size: u64 = ch.iter().map(|c| c.length).sum();
            files.push((
                FsNode {
                    id,
                    parent_id: Some(rec.parent_id),
                    name: sanitize_foreign_filename(&rec.name, rec.msg_id),
                    kind: NodeKind::File,
                    origin: NodeOrigin::Managed,
                    size: rec.size,
                    remote_size: if remote_size > 0 {
                        remote_size
                    } else {
                        rec.size
                    },
                    created_at: rec.modified_at,
                    modified_at: rec.modified_at,
                    encrypted: rec.encrypted,
                    sha256: rec.sha256,
                    message_id: Some(rec.msg_id),
                    chunk_count: rec.total_chunks,
                    chunk_size: rec.chunk_size,
                    mime_type: None,
                    cached_bytes: 0,
                    dirty: false,
                },
                ch,
            ));
        }

        let managed_count = dirs.len() + files.len();
        let inbox_count = inbox_items.len();

        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM chunks", [])?;
        tx.execute("DELETE FROM nodes WHERE origin != 'virtual'", [])?;

        // Track valid dir IDs so orphaned children fall back to root rather than failing FK.
        let mut known_dirs: HashSet<String> = HashSet::new();
        known_dirs.insert(ROOT_NODE_ID.into());
        known_dirs.insert(INBOX_NODE_ID.into());
        for (id, ..) in &dirs {
            known_dirs.insert(id.clone());
        }

        // Insert directories in two passes (or with parent fallback to root) with deduped names.
        let mut used_names: HashMap<(String, String), usize> = HashMap::new();
        for (id, parent_id, name, modified_at, msg_id) in dirs {
            let valid_parent = if known_dirs.contains(&parent_id) {
                parent_id
            } else {
                ROOT_NODE_ID.into()
            };
            let final_name = dedupe_sibling_name(
                &mut used_names,
                &valid_parent,
                &sanitize_foreign_filename(&name, msg_id),
                msg_id,
            );
            tx.execute(
                "INSERT OR REPLACE INTO nodes (
                    id, parent_id, name, name_lower, kind, origin, size, remote_size,
                    created_at, modified_at, message_id
                ) VALUES (?1, ?2, ?3, ?4, 'directory', 'managed', 0, 0, ?5, ?5, ?6)",
                params![
                    id,
                    valid_parent,
                    final_name,
                    final_name.to_lowercase(),
                    modified_at,
                    msg_id
                ],
            )?;
        }

        // Insert directories above first, then files & chunks.
        for (mut node, ch) in files {
            let parent = node
                .parent_id
                .clone()
                .filter(|p| known_dirs.contains(p))
                .unwrap_or_else(|| ROOT_NODE_ID.into());
            let final_name = dedupe_sibling_name(
                &mut used_names,
                &parent,
                &node.name,
                node.message_id.unwrap_or(0),
            );
            node.parent_id = Some(parent);
            node.name = final_name;
            tx.execute(
                "INSERT OR REPLACE INTO nodes (
                    id, parent_id, name, name_lower, kind, origin, size, remote_size,
                    created_at, modified_at, encrypted, sha256, message_id, chunk_count,
                    chunk_size, mime_type, cached_bytes, dirty
                ) VALUES (?1, ?2, ?3, ?4, 'file', 'managed', ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, 0, 0)",
                params![
                    node.id,
                    node.parent_id,
                    node.name,
                    node.name.to_lowercase(),
                    node.size as i64,
                    node.remote_size as i64,
                    node.created_at,
                    node.modified_at,
                    i32::from(node.encrypted),
                    node.sha256,
                    node.message_id,
                    node.chunk_count as i64,
                    node.chunk_size as i64,
                    node.mime_type,
                ],
            )?;
            for c in ch {
                tx.execute(
                    "INSERT OR REPLACE INTO chunks
                     (node_id, chunk_index, total_chunks, message_id, offset, length, sha256)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        c.node_id,
                        c.chunk_index as i64,
                        c.total_chunks as i64,
                        c.message_id,
                        c.offset as i64,
                        c.length as i64,
                        c.sha256,
                    ],
                )?;
            }
        }

        for node in inbox_items {
            tx.execute(
                "INSERT OR REPLACE INTO nodes (
                    id, parent_id, name, name_lower, kind, origin, size, remote_size,
                    created_at, modified_at, encrypted, sha256, message_id, chunk_count,
                    chunk_size, mime_type, cached_bytes, dirty
                ) VALUES (?1, ?2, ?3, ?4, 'file', 'foreign_inbox', ?5, ?6, ?7, ?8, 0, NULL, ?9, 0, 0, ?10, 0, 0)",
                params![
                    node.id,
                    node.parent_id,
                    node.name,
                    node.name.to_lowercase(),
                    node.size as i64,
                    node.remote_size as i64,
                    node.created_at,
                    node.modified_at,
                    node.message_id,
                    node.mime_type,
                ],
            )?;
        }

        tx.commit()?;
        Ok((managed_count, inbox_count))
    }

    // ---- Cache metadata helpers ----

    pub fn touch_cache_entry(
        &self,
        cache_key: &str,
        node_id: &str,
        size_bytes: u64,
        pinned: bool,
    ) -> CoreResult<()> {
        let now = chrono::Utc::now().timestamp_millis();
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO cache_entries (cache_key, node_id, size_bytes, last_access, pinned)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(cache_key) DO UPDATE SET
                 size_bytes = excluded.size_bytes,
                 last_access = excluded.last_access,
                 pinned = MAX(cache_entries.pinned, excluded.pinned)",
            params![
                cache_key,
                node_id,
                size_bytes as i64,
                now,
                i32::from(pinned)
            ],
        )?;
        Ok(())
    }

    pub fn remove_cache_entry(&self, cache_key: &str) -> CoreResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "DELETE FROM cache_entries WHERE cache_key = ?1",
            params![cache_key],
        )?;
        Ok(())
    }

    pub fn total_cache_bytes(&self) -> CoreResult<u64> {
        let conn = self.conn.lock();
        let sum: i64 = conn.query_row(
            "SELECT COALESCE(SUM(size_bytes), 0) FROM cache_entries",
            [],
            |r| r.get(0),
        )?;
        Ok(sum.max(0) as u64)
    }

    pub fn list_evictable_cache_entries(&self) -> CoreResult<Vec<(String, String, u64)>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT cache_key, node_id, size_bytes FROM cache_entries
             WHERE pinned = 0 ORDER BY last_access ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)? as u64,
            ))
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn clear_cache_entries(&self) -> CoreResult<()> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM cache_entries", [])?;
        conn.execute("UPDATE nodes SET cached_bytes = 0", [])?;
        Ok(())
    }

    // ---- Sync state ----

    pub fn get_sync_value(&self, key: &str) -> CoreResult<Option<String>> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT value FROM sync_state WHERE key = ?1",
            params![key],
            |r| r.get(0),
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn set_sync_value(&self, key: &str, value: &str) -> CoreResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO sync_state (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    // ---- Transfer persistence ----

    pub fn upsert_transfer(&self, tr: &TransferRecord) -> CoreResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO transfers (
                id, account_id, node_id, virtual_path, kind, status,
                bytes_done, bytes_total, speed_bps, attempts, max_attempts,
                spool_path, target_parent_id, target_name, retry_at, last_error,
                created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)
            ON CONFLICT(id) DO UPDATE SET
                node_id = excluded.node_id,
                status = excluded.status,
                bytes_done = excluded.bytes_done,
                bytes_total = excluded.bytes_total,
                speed_bps = excluded.speed_bps,
                attempts = excluded.attempts,
                spool_path = excluded.spool_path,
                retry_at = excluded.retry_at,
                last_error = excluded.last_error,
                updated_at = excluded.updated_at",
            params![
                tr.id,
                tr.account_id,
                tr.node_id,
                tr.virtual_path,
                transfer_kind_to_str(tr.kind),
                tr.status.as_db_str(),
                tr.bytes_done as i64,
                tr.bytes_total as i64,
                tr.speed_bps as i64,
                tr.attempts as i64,
                tr.max_attempts as i64,
                tr.spool_path,
                tr.target_parent_id,
                tr.target_name,
                tr.retry_at,
                tr.last_error,
                tr.created_at,
                tr.updated_at,
            ],
        )?;
        Ok(())
    }

    pub fn list_transfers(&self) -> CoreResult<Vec<TransferRecord>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, account_id, node_id, virtual_path, kind, status,
                    bytes_done, bytes_total, speed_bps, attempts, max_attempts,
                    spool_path, target_parent_id, target_name, retry_at, last_error,
                    created_at, updated_at
             FROM transfers ORDER BY updated_at DESC LIMIT 500",
        )?;
        let rows = stmt.query_map([], row_to_transfer)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Reset any transfers that were left `running` during an abrupt crash back to `paused`
    /// so they can be resumed cleanly on startup.
    pub fn recover_interrupted_transfers(&self) -> CoreResult<usize> {
        let now = chrono::Utc::now().timestamp();
        let conn = self.conn.lock();
        let count = conn.execute(
            "UPDATE transfers SET status = 'paused', speed_bps = 0, updated_at = ?1
             WHERE status = 'running'",
            params![now],
        )?;
        Ok(count)
    }

    pub fn count_unfinished_uploads(&self) -> CoreResult<u64> {
        let conn = self.conn.lock();
        let n: i64 = conn.query_row(
            "SELECT COUNT(*) FROM transfers
             WHERE kind IN ('upload', 'overwrite')
               AND status IN ('pending', 'running', 'paused', 'waiting_flood', 'retrying')",
            [],
            |r| r.get(0),
        )?;
        Ok(n.max(0) as u64)
    }

    // ---- Error log ----

    pub fn record_error(
        &self,
        account_id: &str,
        operation: &str,
        path: Option<&str>,
        code: &str,
        message: &str,
    ) -> CoreResult<()> {
        let now = chrono::Utc::now().timestamp();
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO error_log (account_id, timestamp, operation, path, code, message)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![account_id, now, operation, path, code, message],
        )?;
        // Keep bounded ring buffer of 500 entries per DB.
        conn.execute(
            "DELETE FROM error_log WHERE id NOT IN (
                 SELECT id FROM error_log ORDER BY id DESC LIMIT 500
             )",
            [],
        )?;
        Ok(())
    }

    pub fn list_errors(&self, limit: usize) -> CoreResult<Vec<ErrorLogEntry>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, account_id, timestamp, operation, path, code, message
             FROM error_log ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |r| {
            Ok(ErrorLogEntry {
                id: r.get(0)?,
                account_id: r.get(1)?,
                timestamp: r.get(2)?,
                operation: r.get(3)?,
                path: r.get(4)?,
                code: r.get(5)?,
                message: r.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn clear_errors(&self) -> CoreResult<()> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM error_log", [])?;
        Ok(())
    }

    pub fn compute_usage(&self, cache_max_bytes: u64) -> CoreResult<VolumeUsage> {
        let conn = self.conn.lock();
        let (file_count, total_logical_bytes, total_remote_bytes): (i64, i64, i64) = conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(size), 0), COALESCE(SUM(remote_size), 0)
                 FROM nodes WHERE kind = 'file' AND origin = 'managed'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
        let folder_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM nodes WHERE kind = 'directory' AND origin = 'managed'",
            [],
            |r| r.get(0),
        )?;
        let inbox_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM nodes WHERE origin = 'foreign_inbox'",
            [],
            |r| r.get(0),
        )?;
        let cache_used_bytes: i64 = conn.query_row(
            "SELECT COALESCE(SUM(size_bytes), 0) FROM cache_entries",
            [],
            |r| r.get(0),
        )?;
        let active_transfers: i64 = conn.query_row(
            "SELECT COUNT(*) FROM transfers
             WHERE status IN ('pending', 'running', 'paused', 'waiting_flood', 'retrying')",
            [],
            |r| r.get(0),
        )?;
        let unfinished_uploads: i64 = conn.query_row(
            "SELECT COUNT(*) FROM transfers
             WHERE kind IN ('upload', 'overwrite')
               AND status IN ('pending', 'running', 'paused', 'waiting_flood', 'retrying')",
            [],
            |r| r.get(0),
        )?;
        let error_count: i64 =
            conn.query_row("SELECT COUNT(*) FROM error_log", [], |r| r.get(0))?;

        Ok(VolumeUsage {
            file_count: file_count.max(0) as u64,
            folder_count: folder_count.max(0) as u64,
            inbox_count: inbox_count.max(0) as u64,
            total_logical_bytes: total_logical_bytes.max(0) as u64,
            total_remote_bytes: total_remote_bytes.max(0) as u64,
            cache_used_bytes: cache_used_bytes.max(0) as u64,
            cache_max_bytes,
            active_transfers: active_transfers.max(0) as u64,
            unfinished_uploads: unfinished_uploads.max(0) as u64,
            error_count: error_count.max(0) as u64,
        })
    }
}

fn resolve_tag_name<F>(
    node_id: &str,
    plain: Option<String>,
    encrypted: Option<String>,
    decryptor: &F,
) -> String
where
    F: Fn(&str, &str) -> Option<String>,
{
    if let Some(n) = plain {
        return n;
    }
    if let Some(en) = encrypted
        && let Some(dec) = decryptor(node_id, &en)
    {
        return dec;
    }
    format!("locked_{}", &node_id[..node_id.len().min(8)])
}

fn dedupe_sibling_name(
    used: &mut HashMap<(String, String), usize>,
    parent_id: &str,
    name: &str,
    msg_id: i32,
) -> String {
    let key = (parent_id.to_string(), name.to_lowercase());
    let entry = used.entry(key).or_insert(0);
    *entry += 1;
    if *entry == 1 {
        name.to_string()
    } else {
        match name.rsplit_once('.') {
            Some((stem, ext)) => format!("{stem}_{msg_id}.{ext}"),
            None => format!("{name}_{msg_id}"),
        }
    }
}

fn kind_to_str(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Directory => "directory",
        NodeKind::File => "file",
    }
}

fn origin_to_str(origin: NodeOrigin) -> &'static str {
    match origin {
        NodeOrigin::Virtual => "virtual",
        NodeOrigin::Managed => "managed",
        NodeOrigin::ForeignInbox => "foreign_inbox",
    }
}

fn transfer_kind_to_str(kind: TransferKind) -> &'static str {
    match kind {
        TransferKind::Upload => "upload",
        TransferKind::Download => "download",
        TransferKind::Overwrite => "overwrite",
        TransferKind::Delete => "delete",
    }
}

fn row_to_node(row: &rusqlite::Row<'_>) -> rusqlite::Result<FsNode> {
    let kind_s: String = row.get(3)?;
    let origin_s: String = row.get(4)?;
    Ok(FsNode {
        id: row.get(0)?,
        parent_id: row.get(1)?,
        name: row.get(2)?,
        kind: if kind_s == "directory" {
            NodeKind::Directory
        } else {
            NodeKind::File
        },
        origin: match origin_s.as_str() {
            "virtual" => NodeOrigin::Virtual,
            "foreign_inbox" => NodeOrigin::ForeignInbox,
            _ => NodeOrigin::Managed,
        },
        size: row.get::<_, i64>(5)?.max(0) as u64,
        remote_size: row.get::<_, i64>(6)?.max(0) as u64,
        created_at: row.get(7)?,
        modified_at: row.get(8)?,
        encrypted: row.get::<_, i32>(9)? != 0,
        sha256: row.get(10)?,
        message_id: row.get(11)?,
        chunk_count: row.get::<_, i64>(12)?.max(0) as u32,
        chunk_size: row.get::<_, i64>(13)?.max(0) as u64,
        mime_type: row.get(14)?,
        cached_bytes: row.get::<_, i64>(15)?.max(0) as u64,
        dirty: row.get::<_, i32>(16)? != 0,
    })
}

fn row_to_transfer(row: &rusqlite::Row<'_>) -> rusqlite::Result<TransferRecord> {
    let kind_s: String = row.get(4)?;
    let status_s: String = row.get(5)?;
    let retry_at: Option<i64> = row.get(14)?;
    Ok(TransferRecord {
        id: row.get(0)?,
        account_id: row.get(1)?,
        node_id: row.get(2)?,
        virtual_path: row.get(3)?,
        kind: match kind_s.as_str() {
            "download" => TransferKind::Download,
            "overwrite" => TransferKind::Overwrite,
            "delete" => TransferKind::Delete,
            _ => TransferKind::Upload,
        },
        status: match status_s.as_str() {
            "running" => TransferStatus::Running,
            "paused" => TransferStatus::Paused,
            "waiting_flood" => TransferStatus::WaitingFlood {
                retry_at: retry_at.unwrap_or(0),
            },
            "retrying" => TransferStatus::Retrying,
            "completed" => TransferStatus::Completed,
            "failed" => TransferStatus::Failed,
            "cancelled" => TransferStatus::Cancelled,
            _ => TransferStatus::Pending,
        },
        bytes_done: row.get::<_, i64>(6)?.max(0) as u64,
        bytes_total: row.get::<_, i64>(7)?.max(0) as u64,
        speed_bps: row.get::<_, i64>(8)?.max(0) as u64,
        attempts: row.get::<_, i64>(9)?.max(0) as u32,
        max_attempts: row.get::<_, i64>(10)?.max(1) as u32,
        spool_path: row.get(11)?,
        target_parent_id: row.get(12)?,
        target_name: row.get(13)?,
        retry_at,
        last_error: row.get(15)?,
        created_at: row.get(16)?,
        updated_at: row.get(17)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rebuild_and_inbox_safety() {
        let idx = MetadataIndex::open_in_memory().unwrap();
        let messages = vec![
            ScannedRemoteMessage {
                message_id: 1,
                date_unix: 100,
                text_or_caption: CaptionTag::Dir {
                    id: "d1".into(),
                    parent_id: ROOT_NODE_ID.into(),
                    name: Some("Work".into()),
                    encrypted_name: None,
                    modified_at: 100,
                }
                .encode()
                .unwrap(),
                has_media: false,
                media_name: None,
                media_size: 0,
                mime_type: None,
            },
            ScannedRemoteMessage {
                message_id: 2,
                date_unix: 101,
                text_or_caption: CaptionTag::File {
                    id: "f1".into(),
                    parent_id: "d1".into(),
                    name: Some("plan.txt".into()),
                    encrypted_name: None,
                    size: 42,
                    modified_at: 101,
                    encrypted: 0,
                    sha256: Some("abc".into()),
                }
                .encode()
                .unwrap(),
                has_media: true,
                media_name: Some("plan.txt".into()),
                media_size: 42,
                mime_type: Some("text/plain".into()),
            },
            ScannedRemoteMessage {
                message_id: 3,
                date_unix: 102,
                text_or_caption: "saved PDF from friend".into(),
                has_media: true,
                media_name: Some("invoice.pdf".into()),
                media_size: 999,
                mime_type: Some("application/pdf".into()),
            },
        ];

        let (managed, inbox) = idx.rebuild_from_messages(&messages, |_, _| None).unwrap();
        assert_eq!(managed, 2);
        assert_eq!(inbox, 1);

        let file = idx.resolve_path("/Work/plan.txt").unwrap().unwrap();
        assert_eq!(file.message_id, Some(2));
        assert_eq!(file.origin, NodeOrigin::Managed);

        let foreign = idx.resolve_path("/Inbox/invoice.pdf").unwrap().unwrap();
        assert_eq!(foreign.origin, NodeOrigin::ForeignInbox);
        assert!(idx.delete_node(&foreign.id, false).is_err());
        assert!(
            idx.rename_or_move(&foreign.id, ROOT_NODE_ID, "x.pdf", 200)
                .is_err()
        );
    }

    #[test]
    fn commit_overwrite_returns_old_message_ids_only() {
        let idx = MetadataIndex::open_in_memory().unwrap();
        let v1 = FsNode {
            id: "f1".into(),
            parent_id: Some(ROOT_NODE_ID.into()),
            name: "data.bin".into(),
            kind: NodeKind::File,
            origin: NodeOrigin::Managed,
            size: 10,
            remote_size: 10,
            created_at: 1,
            modified_at: 1,
            encrypted: false,
            sha256: None,
            message_id: Some(10),
            chunk_count: 0,
            chunk_size: 0,
            mime_type: None,
            cached_bytes: 0,
            dirty: false,
        };
        idx.upsert_node(&v1).unwrap();
        let mut v2 = v1.clone();
        v2.message_id = Some(20);
        v2.size = 25;
        let old = idx.commit_overwrite(&v2, &[]).unwrap();
        assert_eq!(old, vec![10]);
        assert_eq!(idx.get_node("f1").unwrap().unwrap().message_id, Some(20));
    }
}
