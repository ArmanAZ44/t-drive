use chacha20poly1305::{
    Key, XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit, Payload},
};
use rand::Rng;
use std::collections::BTreeMap;
use std::fmt;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use tdrive_core::{CoreError, ensure_disk_space, restrict_file_permissions};
use uuid::Uuid;
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::error::FsResult;

/// Fixed 64 KiB block granularity for both plaintext and encrypted write spools.
/// Keeps peak RAM usage constant regardless of file size (including multi-GiB files).
pub const SPOOL_BLOCK_SIZE: usize = 64 * 1024;
const SPOOL_NONCE_LEN: usize = 24;
const SPOOL_TAG_LEN: usize = 16;
const SPOOL_ID_LEN: usize = 16;
const ENCRYPTED_SLOT_LEN: usize = SPOOL_NONCE_LEN + SPOOL_BLOCK_SIZE + SPOOL_TAG_LEN;

/// Ephemeral, memory-only 256-bit key protecting temp spools for encrypted drives.
/// Never persisted to disk and zeroized automatically on drop; if the process crashes
/// or power is lost, any leftover `.espool` file is mathematically unrecoverable noise.
#[derive(Zeroize, ZeroizeOnDrop)]
struct EphemeralSpoolKey([u8; 32]);

impl fmt::Debug for EphemeralSpoolKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("EphemeralSpoolKey([REDACTED])")
    }
}

enum SpoolCrypto {
    Plain,
    Encrypted {
        cipher: Box<XChaCha20Poly1305>,
        _key: EphemeralSpoolKey,
        spool_id: [u8; SPOOL_ID_LEN],
    },
}

/// Remove orphaned `.spool`, `.espool`, and `.part` temporary files left behind
/// in `staging_dir` after an unclean exit or crash.
pub fn sweep_orphan_spools(staging_dir: &Path) -> std::io::Result<usize> {
    if !staging_dir.exists() {
        return Ok(0);
    }
    let mut removed = 0usize;
    for entry in std::fs::read_dir(staging_dir)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_temp = matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("spool" | "espool" | "part")
        );
        if is_temp && std::fs::remove_file(&path).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

/// Sparse, block-indexed temporary-file write spool supporting:
/// - Random-offset writes and reads with constant ~64 KiB RAM overhead
/// - Truncate, extend (zero-filled sparse holes), and overwrite without allocating holes on disk
/// - Volatile XChaCha20-Poly1305 ephemeral encryption on encrypted drives (zero plaintext on disk,
///   even if the process crashes mid-write)
/// - Upfront free-disk-space verification before allocating new physical blocks
pub struct WriteSpool {
    file: File,
    path: PathBuf,
    spool_dir: PathBuf,
    reserve_bytes: u64,
    crypto: SpoolCrypto,
    logical_len: u64,
    dirty: bool,
    /// Maps `logical_block_index -> compact_slot_index` in the backing file.
    /// Absent indices represent zero-filled sparse holes consuming 0 bytes on disk.
    slots: BTreeMap<u64, u64>,
    free_slots: Vec<u64>,
    next_slot: u64,
}

impl WriteSpool {
    /// Open a new write spool inside `staging_dir`.
    /// When `encrypted` is `true`, every 64 KiB block is encrypted with a fresh random
    /// `XNonce` under an in-memory-only ephemeral key before hitting disk.
    pub fn open(staging_dir: &Path, encrypted: bool, reserve_bytes: u64) -> FsResult<Self> {
        std::fs::create_dir_all(staging_dir)?;
        let ext = if encrypted { "espool" } else { "spool" };
        let path = staging_dir.join(format!("write-{}.{ext}", Uuid::new_v4()));

        let mut opts = OpenOptions::new();
        opts.read(true).write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            // FILE_ATTRIBUTE_TEMPORARY hints NTFS to keep hot blocks in cache without forced flush.
            opts.custom_flags(0x0000_0100);
        }
        let file = opts.open(&path)?;
        let _ = restrict_file_permissions(&path);

        let crypto = if encrypted {
            let mut key_bytes = [0u8; 32];
            let mut spool_id = [0u8; SPOOL_ID_LEN];
            let mut rng = rand::rng();
            rng.fill_bytes(&mut key_bytes);
            rng.fill_bytes(&mut spool_id);
            let cipher = Box::new(XChaCha20Poly1305::new(&Key::from(key_bytes)));
            let key = EphemeralSpoolKey(key_bytes);
            key_bytes.zeroize();
            SpoolCrypto::Encrypted {
                cipher,
                _key: key,
                spool_id,
            }
        } else {
            SpoolCrypto::Plain
        };

        Ok(Self {
            file,
            path,
            spool_dir: staging_dir.to_path_buf(),
            reserve_bytes,
            crypto,
            logical_len: 0,
            dirty: false,
            slots: BTreeMap::new(),
            free_slots: Vec::new(),
            next_slot: 0,
        })
    }

    pub fn is_encrypted(&self) -> bool {
        matches!(self.crypto, SpoolCrypto::Encrypted { .. })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn logical_len(&self) -> u64 {
        self.logical_len
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn mark_clean(&mut self) {
        self.dirty = false;
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Physical bytes allocated by compact block slots in the backing temp file.
    pub fn physical_size_bytes(&self) -> FsResult<u64> {
        Ok(self.file.metadata()?.len())
    }

    pub fn allocated_block_count(&self) -> usize {
        self.slots.len()
    }

    fn slot_len(&self) -> u64 {
        match self.crypto {
            SpoolCrypto::Plain => SPOOL_BLOCK_SIZE as u64,
            SpoolCrypto::Encrypted { .. } => ENCRYPTED_SLOT_LEN as u64,
        }
    }

    fn block_aad(spool_id: &[u8; SPOOL_ID_LEN], block_idx: u64) -> [u8; SPOOL_ID_LEN + 8] {
        let mut aad = [0u8; SPOOL_ID_LEN + 8];
        aad[..SPOOL_ID_LEN].copy_from_slice(spool_id);
        aad[SPOOL_ID_LEN..].copy_from_slice(&block_idx.to_le_bytes());
        aad
    }

    fn read_block(&mut self, block_idx: u64, out: &mut [u8; SPOOL_BLOCK_SIZE]) -> FsResult<()> {
        let Some(&slot_idx) = self.slots.get(&block_idx) else {
            out.fill(0);
            return Ok(());
        };
        let slot_offset = slot_idx
            .checked_mul(self.slot_len())
            .ok_or_else(|| CoreError::Io(std::io::Error::other("spool offset overflow")))?;
        self.file.seek(SeekFrom::Start(slot_offset))?;

        match &self.crypto {
            SpoolCrypto::Plain => {
                self.file.read_exact(out)?;
            }
            SpoolCrypto::Encrypted {
                cipher, spool_id, ..
            } => {
                let mut raw = vec![0u8; ENCRYPTED_SLOT_LEN];
                self.file.read_exact(&mut raw)?;
                let mut nonce_arr = [0u8; SPOOL_NONCE_LEN];
                nonce_arr.copy_from_slice(&raw[..SPOOL_NONCE_LEN]);
                let aad = Self::block_aad(spool_id, block_idx);
                let mut plaintext = cipher
                    .decrypt(
                        &XNonce::from(nonce_arr),
                        Payload {
                            msg: &raw[SPOOL_NONCE_LEN..],
                            aad: &aad,
                        },
                    )
                    .map_err(|_| {
                        CoreError::Crypto(
                            "encrypted write spool block authentication failed".into(),
                        )
                    })?;
                if plaintext.len() != SPOOL_BLOCK_SIZE {
                    plaintext.zeroize();
                    return Err(CoreError::Crypto("unexpected spool block length".into()).into());
                }
                out.copy_from_slice(&plaintext);
                plaintext.zeroize();
            }
        }
        Ok(())
    }

    fn write_block(&mut self, block_idx: u64, data: &[u8; SPOOL_BLOCK_SIZE]) -> FsResult<()> {
        let slot_idx = if let Some(&existing) = self.slots.get(&block_idx) {
            existing
        } else if let Some(reused) = self.free_slots.pop() {
            reused
        } else {
            let s = self.next_slot;
            self.next_slot += 1;
            s
        };

        let slot_offset = slot_idx
            .checked_mul(self.slot_len())
            .ok_or_else(|| CoreError::Io(std::io::Error::other("spool offset overflow")))?;
        self.file.seek(SeekFrom::Start(slot_offset))?;

        match &self.crypto {
            SpoolCrypto::Plain => {
                self.file.write_all(data)?;
            }
            SpoolCrypto::Encrypted {
                cipher, spool_id, ..
            } => {
                let mut nonce_arr = [0u8; SPOOL_NONCE_LEN];
                rand::rng().fill_bytes(&mut nonce_arr);
                let aad = Self::block_aad(spool_id, block_idx);
                let ct = cipher
                    .encrypt(
                        &XNonce::from(nonce_arr),
                        Payload {
                            msg: data.as_slice(),
                            aad: &aad,
                        },
                    )
                    .map_err(|_| CoreError::Crypto("failed to encrypt spool block".into()))?;
                debug_assert_eq!(SPOOL_NONCE_LEN + ct.len(), ENCRYPTED_SLOT_LEN);
                self.file.write_all(&nonce_arr)?;
                self.file.write_all(&ct)?;
            }
        }

        self.slots.insert(block_idx, slot_idx);
        Ok(())
    }

    /// Write `data` at arbitrary byte `offset` (supporting random-offset writes,
    /// partial blocks, multi-block spans, and sparse holes beyond `logical_len`).
    ///
    /// Checks free disk space upfront for all newly allocated physical blocks so
    /// a `DiskFull` error leaves the spool unchanged.
    pub fn write_at(&mut self, offset: u64, data: &[u8]) -> FsResult<usize> {
        if data.is_empty() {
            return Ok(0);
        }
        let end = offset
            .checked_add(data.len() as u64)
            .ok_or_else(|| CoreError::Io(std::io::Error::other("write offset overflow")))?;

        let first_block = offset / SPOOL_BLOCK_SIZE as u64;
        let last_block = (end - 1) / SPOOL_BLOCK_SIZE as u64;

        // Count strictly new slots that cannot be satisfied from `free_slots`.
        let mut needed_new_slots = 0u64;
        for blk in first_block..=last_block {
            if !self.slots.contains_key(&blk) {
                needed_new_slots += 1;
            }
        }
        let grow_slots = needed_new_slots.saturating_sub(self.free_slots.len() as u64);
        if grow_slots > 0 {
            let needed_bytes = grow_slots.saturating_mul(self.slot_len());
            ensure_disk_space(&self.spool_dir, needed_bytes, self.reserve_bytes)?;
        }

        let mut remaining = data;
        let mut cur_offset = offset;
        let mut block_buf = [0u8; SPOOL_BLOCK_SIZE];
        while !remaining.is_empty() {
            let blk = cur_offset / SPOOL_BLOCK_SIZE as u64;
            let in_blk = (cur_offset % SPOOL_BLOCK_SIZE as u64) as usize;
            let take = (SPOOL_BLOCK_SIZE - in_blk).min(remaining.len());

            if take == SPOOL_BLOCK_SIZE {
                block_buf.copy_from_slice(&remaining[..take]);
            } else {
                self.read_block(blk, &mut block_buf)?;
                block_buf[in_blk..in_blk + take].copy_from_slice(&remaining[..take]);
            }

            self.write_block(blk, &block_buf)?;
            cur_offset += take as u64;
            remaining = &remaining[take..];
        }
        block_buf.zeroize();

        if end > self.logical_len {
            self.logical_len = end;
        }
        self.dirty = true;
        Ok(data.len())
    }

    /// Read up to `out.len()` bytes starting at `offset`, returning bytes read.
    /// Sparse holes read back as zeros without allocating disk space.
    pub fn read_at(&mut self, offset: u64, out: &mut [u8]) -> FsResult<usize> {
        if out.is_empty() || offset >= self.logical_len {
            return Ok(0);
        }
        let max_len = (self.logical_len - offset).min(out.len() as u64) as usize;
        let mut total = 0usize;
        let mut cur_offset = offset;
        let mut block_buf = [0u8; SPOOL_BLOCK_SIZE];

        while total < max_len {
            let blk = cur_offset / SPOOL_BLOCK_SIZE as u64;
            let in_blk = (cur_offset % SPOOL_BLOCK_SIZE as u64) as usize;
            let take = (SPOOL_BLOCK_SIZE - in_blk).min(max_len - total);
            self.read_block(blk, &mut block_buf)?;
            out[total..total + take].copy_from_slice(&block_buf[in_blk..in_blk + take]);
            cur_offset += take as u64;
            total += take;
        }
        block_buf.zeroize();
        Ok(total)
    }

    /// Truncate or extend the spool to `new_size`.
    /// Shrinking drops blocks past `new_size` and zeros the tail of any partial
    /// boundary block so old data can never reappear on subsequent extension.
    pub fn set_len(&mut self, new_size: u64) -> FsResult<()> {
        if new_size == 0 {
            self.slots.clear();
            self.free_slots.clear();
            self.next_slot = 0;
            self.file.set_len(0)?;
            self.logical_len = 0;
            self.dirty = true;
            return Ok(());
        }

        if new_size < self.logical_len {
            let last_kept_block = (new_size - 1) / SPOOL_BLOCK_SIZE as u64;
            let to_remove: Vec<u64> = self
                .slots
                .range((last_kept_block + 1)..)
                .map(|(&blk, _)| blk)
                .collect();
            for blk in to_remove {
                if let Some(slot) = self.slots.remove(&blk) {
                    self.free_slots.push(slot);
                }
            }

            let tail_off = (new_size % SPOOL_BLOCK_SIZE as u64) as usize;
            if tail_off != 0 && self.slots.contains_key(&last_kept_block) {
                let mut block_buf = [0u8; SPOOL_BLOCK_SIZE];
                self.read_block(last_kept_block, &mut block_buf)?;
                block_buf[tail_off..].fill(0);
                self.write_block(last_kept_block, &block_buf)?;
                block_buf.zeroize();
            }
        }

        self.logical_len = new_size;
        self.dirty = true;
        Ok(())
    }

    /// Clear all existing contents for file overwrite without deleting the handle.
    pub fn overwrite(&mut self) -> FsResult<()> {
        self.set_len(0)
    }

    /// Ensure buffered writes are flushed to the OS page cache.
    pub fn flush_io(&mut self) -> FsResult<()> {
        self.file.flush()?;
        Ok(())
    }

    /// Return a sequential streaming `Read` view over `0..logical_len`, holding
    /// at most one 64 KiB decrypted block in RAM at a time.
    pub fn reader(&mut self) -> WriteSpoolReader<'_> {
        WriteSpoolReader {
            spool: self,
            pos: 0,
            cached_block: None,
            buf: [0u8; SPOOL_BLOCK_SIZE],
        }
    }
}

impl Drop for WriteSpool {
    fn drop(&mut self) {
        // Attempt to truncate & remove the backing temp file on drop.
        let _ = self.file.set_len(0);
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Constant-RAM streaming reader over a [`WriteSpool`].
pub struct WriteSpoolReader<'a> {
    spool: &'a mut WriteSpool,
    pos: u64,
    cached_block: Option<u64>,
    buf: [u8; SPOOL_BLOCK_SIZE],
}

impl<'a> Drop for WriteSpoolReader<'a> {
    fn drop(&mut self) {
        self.buf.zeroize();
    }
}

impl<'a> Read for WriteSpoolReader<'a> {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if out.is_empty() || self.pos >= self.spool.logical_len {
            return Ok(0);
        }
        let max_len = (self.spool.logical_len - self.pos).min(out.len() as u64) as usize;
        let mut written = 0usize;
        while written < max_len {
            let blk = self.pos / SPOOL_BLOCK_SIZE as u64;
            let in_blk = (self.pos % SPOOL_BLOCK_SIZE as u64) as usize;
            if self.cached_block != Some(blk) {
                self.spool
                    .read_block(blk, &mut self.buf)
                    .map_err(|e| std::io::Error::other(e.to_string()))?;
                self.cached_block = Some(blk);
            }
            let take = (SPOOL_BLOCK_SIZE - in_blk).min(max_len - written);
            out[written..written + take].copy_from_slice(&self.buf[in_blk..in_blk + take]);
            self.pos += take as u64;
            written += take;
        }
        Ok(written)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_writes_truncate_extend_and_overwrite_plain_and_encrypted() {
        for encrypted in [false, true] {
            let tmp = tempfile::tempdir().unwrap();
            let mut spool = WriteSpool::open(tmp.path(), encrypted, 1024).unwrap();
            assert_eq!(spool.is_encrypted(), encrypted);
            assert_eq!(
                spool.path().extension().and_then(|e| e.to_str()),
                Some(if encrypted { "espool" } else { "spool" })
            );

            // Write across a 64 KiB boundary starting mid-block.
            let mut payload = vec![0u8; SPOOL_BLOCK_SIZE + 1000];
            for (i, b) in payload.iter_mut().enumerate() {
                *b = ((i * 31) & 0xFF) as u8;
            }
            spool.write_at(100, &payload).unwrap();
            assert_eq!(spool.logical_len(), 100 + payload.len() as u64);

            // Leading hole is zero-filled.
            let mut head = vec![0xAA; 100];
            assert_eq!(spool.read_at(0, &mut head).unwrap(), 100);
            assert!(head.iter().all(|&b| b == 0));

            // Random overwrite inside the middle of the block.
            spool.write_at(500, b"PATCH").unwrap();
            let mut patch = [0u8; 5];
            spool.read_at(500, &mut patch).unwrap();
            assert_eq!(&patch, b"PATCH");

            // Truncate mid-block and re-extend: truncated data MUST NOT reappear.
            spool.set_len(502).unwrap();
            assert_eq!(spool.logical_len(), 502);
            spool.set_len(600).unwrap();
            let mut check = [0xFFu8; 10];
            spool.read_at(500, &mut check).unwrap();
            assert_eq!(&check[..2], b"PA");
            assert!(check[2..].iter().all(|&b| b == 0));

            // Overwrite clears logical and physical sizes completely.
            spool.overwrite().unwrap();
            assert_eq!(spool.logical_len(), 0);
            assert_eq!(spool.physical_size_bytes().unwrap(), 0);
            spool.write_at(0, b"fresh").unwrap();
            let mut stream_out = Vec::new();
            spool.reader().read_to_end(&mut stream_out).unwrap();
            assert_eq!(stream_out, b"fresh");

            let path = spool.path().to_path_buf();
            drop(spool);
            assert!(!path.exists(), "spool temp file must be removed on drop");
        }
    }

    #[test]
    fn encrypted_spool_never_writes_plaintext_and_sweep_cleans_orphans() {
        let tmp = tempfile::tempdir().unwrap();
        let secret = b"TOP_SECRET_PLAINTEXT_MARKER_9876543210";

        let mut spool = WriteSpool::open(tmp.path(), true, 1024).unwrap();
        spool.write_at(0, secret).unwrap();
        spool.flush_io().unwrap();

        let raw_on_disk = std::fs::read(spool.path()).unwrap();
        assert!(!raw_on_disk.is_empty());
        assert!(
            !raw_on_disk.windows(secret.len()).any(|w| w == secret),
            "plaintext leaked into encrypted spool file on disk!"
        );

        // Simulate a crash leaving an orphan encrypted spool copy behind.
        let orphan_path = tmp.path().join("crashed-orphan.espool");
        std::fs::copy(spool.path(), &orphan_path).unwrap();
        let part_orphan = tmp.path().join("crashed-upload.part");
        std::fs::write(&part_orphan, b"partial").unwrap();
        let plain_orphan = tmp.path().join("crashed-plain.spool");
        std::fs::write(&plain_orphan, b"old").unwrap();

        // Confirm dropping the live spool removes it, while orphan sweep removes crash leftovers.
        let live_path = spool.path().to_path_buf();
        drop(spool);
        assert!(!live_path.exists());

        let removed = sweep_orphan_spools(tmp.path()).unwrap();
        assert_eq!(removed, 3);
        assert!(!orphan_path.exists());
        assert!(!part_orphan.exists());
        assert!(!plain_orphan.exists());
    }

    #[test]
    fn multi_gb_sparse_file_uses_minimal_disk_and_constant_ram() {
        // 3 GiB virtual size (exceeds Telegram's 2 GiB free limit) with sparse writes.
        let three_gib: u64 = 3 * 1024 * 1024 * 1024;
        let offset_1g: u64 = 1024 * 1024 * 1024 + 123;
        let offset_2_5g: u64 = (2 * 1024 + 512) * 1024 * 1024 - 50;
        let offset_tail: u64 = three_gib - 4096;

        for encrypted in [false, true] {
            let tmp = tempfile::tempdir().unwrap();
            let mut spool = WriteSpool::open(tmp.path(), encrypted, 1024).unwrap();

            spool.set_len(three_gib).unwrap();
            spool.write_at(0, b"HEAD-3G").unwrap();
            spool.write_at(offset_1g, b"AT-1G-MARKER").unwrap();
            // Spans across a 64 KiB boundary past 2.5 GiB.
            let cross = b"CROSS-BOUNDARY-PAST-2.5G-0123456789ABCDEF0123456789ABCDEF0123456789";
            spool.write_at(offset_2_5g, cross).unwrap();
            spool.write_at(offset_tail, b"TAIL-3G").unwrap();

            assert_eq!(spool.logical_len(), three_gib);
            // Physical backing file must stay tiny (< 1 MiB for a 3 GiB sparse file!).
            let phys = spool.physical_size_bytes().unwrap();
            assert!(
                phys < 1024 * 1024,
                "expected compact sparse spool (< 1 MiB), got {phys} bytes"
            );

            // Verify every written slice and sparse holes around them.
            let mut buf = [0u8; 67];
            spool.read_at(0, &mut buf[..7]).unwrap();
            assert_eq!(&buf[..7], b"HEAD-3G");

            spool.read_at(offset_1g, &mut buf[..12]).unwrap();
            assert_eq!(&buf[..12], b"AT-1G-MARKER");

            spool.read_at(offset_2_5g, &mut buf).unwrap();
            assert_eq!(&buf, cross);

            let mut hole = [0xEEu8; 4096];
            spool.read_at(512 * 1024 * 1024, &mut hole).unwrap();
            assert!(hole.iter().all(|&b| b == 0));

            spool.read_at(offset_tail, &mut buf[..7]).unwrap();
            assert_eq!(&buf[..7], b"TAIL-3G");

            // Confirm no plaintext marker leaked on disk when encrypted.
            if encrypted {
                let raw = std::fs::read(spool.path()).unwrap();
                assert!(!raw.windows(12).any(|w| w == b"AT-1G-MARKER"));
            }

            // Truncating past 2 GiB drops tail blocks cleanly.
            spool.set_len(2 * 1024 * 1024 * 1024).unwrap();
            assert_eq!(spool.logical_len(), 2 * 1024 * 1024 * 1024);
            let mut eof_buf = [0u8; 16];
            assert_eq!(spool.read_at(offset_tail, &mut eof_buf).unwrap(), 0);
        }
    }

    #[test]
    fn disk_space_check_rejects_write_when_reserve_exceeds_free() {
        let tmp = tempfile::tempdir().unwrap();
        let mut spool = WriteSpool::open(tmp.path(), true, u64::MAX / 2).unwrap();
        let err = spool.write_at(0, b"cannot fit").unwrap_err();
        assert!(
            matches!(err, crate::FsError::Core(CoreError::DiskFull { .. })),
            "expected DiskFull, got {err:?}"
        );
        assert_eq!(spool.logical_len(), 0);
        assert_eq!(spool.allocated_block_count(), 0);
    }

    #[test]
    fn encrypted_spool_detects_tampered_ciphertext_on_disk() {
        let tmp = tempfile::tempdir().unwrap();
        let mut spool = WriteSpool::open(tmp.path(), true, 1024).unwrap();
        spool.write_at(0, b"integrity protected data").unwrap();
        spool.flush_io().unwrap();

        // Flip a byte inside the encrypted slot on disk.
        let mut raw = std::fs::read(spool.path()).unwrap();
        let last = raw.len() - 1;
        raw[last] ^= 0x55;
        std::fs::write(spool.path(), &raw).unwrap();

        let mut out = [0u8; 24];
        assert!(spool.read_at(0, &mut out).is_err());
    }
}
