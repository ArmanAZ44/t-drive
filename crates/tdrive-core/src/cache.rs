use std::path::{Path, PathBuf};

use crate::disk::ensure_disk_space;
use crate::error::CoreResult;
use crate::index::MetadataIndex;
use crate::secret::{restrict_dir_permissions, restrict_file_permissions};

/// Reserve 128 MiB of free disk space before caching new files/blocks.
const FREE_SPACE_RESERVE_BYTES: u64 = 128 * 1024 * 1024;

/// Bounded LRU disk cache storing downloaded remote blobs and blocks.
#[derive(Clone)]
pub struct LruDiskCache {
    dir: PathBuf,
    max_bytes: u64,
    index: MetadataIndex,
    reserve_bytes: u64,
}

impl LruDiskCache {
    pub fn new(dir: PathBuf, max_bytes: u64, index: MetadataIndex) -> CoreResult<Self> {
        std::fs::create_dir_all(&dir)?;
        restrict_dir_permissions(&dir)?;
        Ok(Self {
            dir,
            max_bytes,
            index,
            reserve_bytes: FREE_SPACE_RESERVE_BYTES,
        })
    }

    pub fn with_reserve_bytes(mut self, reserve_bytes: u64) -> Self {
        self.reserve_bytes = reserve_bytes;
        self
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn max_bytes(&self) -> u64 {
        self.max_bytes
    }

    pub fn set_max_bytes(&mut self, max_bytes: u64) {
        self.max_bytes = max_bytes;
    }

    pub fn key_path(&self, cache_key: &str) -> PathBuf {
        // Use a safe deterministic hex/alnum filename to avoid path traversal.
        let safe: String = cache_key
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        self.dir.join(format!("{safe}.cache"))
    }

    pub fn get(&self, cache_key: &str, node_id: &str) -> CoreResult<Option<Vec<u8>>> {
        let path = self.key_path(cache_key);
        if !path.exists() {
            let _ = self.index.remove_cache_entry(cache_key);
            return Ok(None);
        }
        let data = std::fs::read(&path)?;
        self.index
            .touch_cache_entry(cache_key, node_id, data.len() as u64, false)?;
        Ok(Some(data))
    }

    pub fn get_range(
        &self,
        cache_key: &str,
        node_id: &str,
        offset: u64,
        len: usize,
    ) -> CoreResult<Option<Vec<u8>>> {
        use std::io::{Read, Seek, SeekFrom};
        let path = self.key_path(cache_key);
        if !path.exists() {
            return Ok(None);
        }
        let mut f = std::fs::File::open(&path)?;
        let file_len = f.metadata()?.len();
        if offset >= file_len {
            self.index
                .touch_cache_entry(cache_key, node_id, file_len, false)?;
            return Ok(Some(Vec::new()));
        }
        let to_read = (file_len - offset).min(len as u64) as usize;
        f.seek(SeekFrom::Start(offset))?;
        let mut buf = vec![0u8; to_read];
        f.read_exact(&mut buf)?;
        self.index
            .touch_cache_entry(cache_key, node_id, file_len, false)?;
        Ok(Some(buf))
    }

    pub fn put(&self, cache_key: &str, node_id: &str, data: &[u8], pinned: bool) -> CoreResult<()> {
        let size = data.len() as u64;
        if self.max_bytes > 0 && size > self.max_bytes && !pinned {
            return Ok(());
        }
        self.evict_to_fit(size)?;
        ensure_disk_space(&self.dir, size, self.reserve_bytes)?;

        let path = self.key_path(cache_key);
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, data)?;
        restrict_file_permissions(&tmp)?;
        std::fs::rename(&tmp, &path)?;
        restrict_file_permissions(&path)?;
        self.index
            .touch_cache_entry(cache_key, node_id, size, pinned)?;
        let _ = self.index.update_cached_bytes(node_id, size);
        Ok(())
    }

    pub fn remove(&self, cache_key: &str, node_id: &str) -> CoreResult<()> {
        let path = self.key_path(cache_key);
        if path.exists() {
            std::fs::remove_file(&path)?;
        }
        self.index.remove_cache_entry(cache_key)?;
        let _ = self.index.update_cached_bytes(node_id, 0);
        Ok(())
    }

    pub fn evict_to_fit(&self, incoming_bytes: u64) -> CoreResult<u64> {
        if self.max_bytes == 0 {
            return Ok(0);
        }
        let mut used = self.index.total_cache_bytes()?;
        if used.saturating_add(incoming_bytes) <= self.max_bytes {
            return Ok(0);
        }
        let mut freed = 0u64;
        for (key, node_id, entry_size) in self.index.list_evictable_cache_entries()? {
            if used.saturating_add(incoming_bytes) <= self.max_bytes {
                break;
            }
            let path = self.key_path(&key);
            if path.exists() {
                let _ = std::fs::remove_file(&path);
            }
            self.index.remove_cache_entry(&key)?;
            let _ = self.index.update_cached_bytes(&node_id, 0);
            used = used.saturating_sub(entry_size);
            freed = freed.saturating_add(entry_size);
        }
        Ok(freed)
    }

    pub fn clear(&self) -> CoreResult<()> {
        if self.dir.exists() {
            for entry in std::fs::read_dir(&self.dir)? {
                let entry = entry?;
                if entry.file_type()?.is_file() {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
        self.index.clear_cache_entries()?;
        Ok(())
    }

    pub fn used_bytes(&self) -> CoreResult<u64> {
        self.index.total_cache_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{FsNode, NodeKind, NodeOrigin, ROOT_NODE_ID};

    fn insert_dummy_node(idx: &MetadataIndex, id: &str) {
        idx.upsert_node(&FsNode {
            id: id.into(),
            parent_id: Some(ROOT_NODE_ID.into()),
            name: format!("{id}.bin"),
            kind: NodeKind::File,
            origin: NodeOrigin::Managed,
            size: 100,
            remote_size: 100,
            created_at: 1,
            modified_at: 1,
            encrypted: false,
            sha256: None,
            message_id: Some(1),
            chunk_count: 0,
            chunk_size: 0,
            mime_type: None,
            cached_bytes: 0,
            dirty: false,
        })
        .unwrap();
    }

    #[test]
    fn lru_evicts_oldest_entries_when_over_budget() {
        let dir = tempfile::tempdir().unwrap();
        let idx = MetadataIndex::open_in_memory().unwrap();
        insert_dummy_node(&idx, "n1");
        insert_dummy_node(&idx, "n2");
        insert_dummy_node(&idx, "n3");

        let cache = LruDiskCache::new(dir.path().to_path_buf(), 120, idx.clone())
            .unwrap()
            .with_reserve_bytes(0);

        cache.put("k1", "n1", &[1u8; 50], false).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        cache.put("k2", "n2", &[2u8; 50], false).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        // Touch k1 so k2 becomes least-recently-used.
        assert_eq!(cache.get("k1", "n1").unwrap().unwrap().len(), 50);
        std::thread::sleep(std::time::Duration::from_millis(5));
        cache.put("k3", "n3", &[3u8; 50], false).unwrap();

        assert!(cache.get("k2", "n2").unwrap().is_none());
        assert!(cache.get("k1", "n1").unwrap().is_some());
        assert!(cache.get("k3", "n3").unwrap().is_some());
        assert!(cache.used_bytes().unwrap() <= 120);
    }
}
