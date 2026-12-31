use argon2::{Algorithm, Argon2, Params, Version};
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use chacha20poly1305::{
    Key, XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit, Payload},
};
use rand::Rng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::ops::Range;
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::error::{CoreError, CoreResult};

pub const ENCRYPTED_MAGIC: &[u8; 4] = b"TDE1";
pub const ENCRYPTED_FORMAT_VERSION: u16 = 1;
pub const DEFAULT_BLOCK_SIZE: u32 = 64 * 1024;
pub const AEAD_TAG_LEN: usize = 16;
pub const FILE_HEADER_LEN: usize = 64;
pub const FILE_SALT_LEN: usize = 24;
pub const MASTER_KEY_LEN: usize = 32;

/// OWASP-recommended interactive Argon2id parameters (64 MiB, 3 iterations, 1 lane).
pub const DEFAULT_ARGON2_MEM_KIB: u32 = 64 * 1024;
pub const DEFAULT_ARGON2_ITERS: u32 = 3;
pub const DEFAULT_ARGON2_PAR: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultHeader {
    pub version: u16,
    pub mem_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
    pub salt_b64: String,
    pub wrap_nonce_b64: String,
    pub wrapped_master_key_b64: String,
    pub encrypt_filenames: bool,
}

#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct MasterKey([u8; MASTER_KEY_LEN]);

impl std::fmt::Debug for MasterKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MasterKey([REDACTED])")
    }
}

impl MasterKey {
    pub fn from_bytes(bytes: [u8; MASTER_KEY_LEN]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; MASTER_KEY_LEN] {
        &self.0
    }
}

#[derive(Debug, Clone)]
pub struct FileEncryptionHeader {
    pub block_size: u32,
    pub plaintext_size: u64,
    pub file_salt: [u8; FILE_SALT_LEN],
}

impl FileEncryptionHeader {
    pub fn encode(&self) -> [u8; FILE_HEADER_LEN] {
        let mut buf = [0u8; FILE_HEADER_LEN];
        buf[0..4].copy_from_slice(ENCRYPTED_MAGIC);
        buf[4..6].copy_from_slice(&ENCRYPTED_FORMAT_VERSION.to_le_bytes());
        buf[6..10].copy_from_slice(&self.block_size.to_le_bytes());
        buf[10..18].copy_from_slice(&self.plaintext_size.to_le_bytes());
        buf[18..42].copy_from_slice(&self.file_salt);
        buf
    }

    pub fn decode(bytes: &[u8]) -> CoreResult<Self> {
        if bytes.len() < FILE_HEADER_LEN {
            return Err(CoreError::Crypto("encrypted header is truncated".into()));
        }
        if &bytes[0..4] != ENCRYPTED_MAGIC {
            return Err(CoreError::Crypto("invalid encrypted file magic".into()));
        }
        let version = u16::from_le_bytes([bytes[4], bytes[5]]);
        if version != ENCRYPTED_FORMAT_VERSION {
            return Err(CoreError::Crypto(format!(
                "unsupported encrypted file version: {version}"
            )));
        }
        let block_size = u32::from_le_bytes([bytes[6], bytes[7], bytes[8], bytes[9]]);
        if block_size == 0 || block_size > 16 * 1024 * 1024 {
            return Err(CoreError::Crypto("invalid encrypted block size".into()));
        }
        let plaintext_size = u64::from_le_bytes(bytes[10..18].try_into().unwrap());
        let mut file_salt = [0u8; FILE_SALT_LEN];
        file_salt.copy_from_slice(&bytes[18..42]);
        Ok(Self {
            block_size,
            plaintext_size,
            file_salt,
        })
    }
}

/// Optional client-side encryption engine (Argon2id + XChaCha20-Poly1305)
/// supporting O(1) authenticated random-access range reads.
pub struct EncryptionEngine {
    master_key: MasterKey,
    pub encrypt_filenames: bool,
}

impl std::fmt::Debug for EncryptionEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EncryptionEngine")
            .field("master_key", &"[REDACTED]")
            .field("encrypt_filenames", &self.encrypt_filenames)
            .finish()
    }
}

impl EncryptionEngine {
    pub fn new(master_key: MasterKey, encrypt_filenames: bool) -> Self {
        Self {
            master_key,
            encrypt_filenames,
        }
    }

    /// Initialize a new vault using strong OWASP Argon2id defaults.
    pub fn create_vault(
        passphrase: &str,
        encrypt_filenames: bool,
    ) -> CoreResult<(VaultHeader, Self)> {
        Self::create_vault_with_params(
            passphrase,
            encrypt_filenames,
            DEFAULT_ARGON2_MEM_KIB,
            DEFAULT_ARGON2_ITERS,
            DEFAULT_ARGON2_PAR,
        )
    }

    pub fn create_vault_with_params(
        passphrase: &str,
        encrypt_filenames: bool,
        mem_kib: u32,
        iterations: u32,
        parallelism: u32,
    ) -> CoreResult<(VaultHeader, Self)> {
        if passphrase.is_empty() {
            return Err(CoreError::Crypto(
                "encryption passphrase cannot be empty".into(),
            ));
        }
        let mut salt = [0u8; 16];
        let mut wrap_nonce = [0u8; 24];
        let mut master_key_bytes = [0u8; MASTER_KEY_LEN];
        let mut rng = rand::rng();
        rng.fill_bytes(&mut salt);
        rng.fill_bytes(&mut wrap_nonce);
        rng.fill_bytes(&mut master_key_bytes);

        let mut kek = derive_kek(passphrase, &salt, mem_kib, iterations, parallelism)?;
        let cipher = XChaCha20Poly1305::new(&Key::from(kek));
        let wrapped = cipher
            .encrypt(
                &XNonce::from(wrap_nonce),
                Payload {
                    msg: &master_key_bytes,
                    aad: b"tdrive-v1-master-key",
                },
            )
            .map_err(|_| CoreError::Crypto("failed to wrap master key".into()))?;
        kek.zeroize();

        let header = VaultHeader {
            version: ENCRYPTED_FORMAT_VERSION,
            mem_kib,
            iterations,
            parallelism,
            salt_b64: STANDARD.encode(salt),
            wrap_nonce_b64: STANDARD.encode(wrap_nonce),
            wrapped_master_key_b64: STANDARD.encode(wrapped),
            encrypt_filenames,
        };
        let mk = MasterKey(master_key_bytes);
        master_key_bytes.zeroize();
        Ok((header, Self::new(mk, encrypt_filenames)))
    }

    /// Unlock an existing vault with the user's passphrase.
    pub fn unlock_vault(header: &VaultHeader, passphrase: &str) -> CoreResult<Self> {
        let salt = STANDARD
            .decode(&header.salt_b64)
            .map_err(|e| CoreError::Crypto(format!("invalid salt base64: {e}")))?;
        let wrap_nonce = STANDARD
            .decode(&header.wrap_nonce_b64)
            .map_err(|e| CoreError::Crypto(format!("invalid nonce base64: {e}")))?;
        let wrapped = STANDARD
            .decode(&header.wrapped_master_key_b64)
            .map_err(|e| CoreError::Crypto(format!("invalid wrapped key base64: {e}")))?;
        if wrap_nonce.len() != 24 {
            return Err(CoreError::Crypto("invalid wrap nonce length".into()));
        }

        let mut wrap_nonce_arr = [0u8; 24];
        wrap_nonce_arr.copy_from_slice(&wrap_nonce);

        let mut kek = derive_kek(
            passphrase,
            &salt,
            header.mem_kib,
            header.iterations,
            header.parallelism,
        )?;
        let cipher = XChaCha20Poly1305::new(&Key::from(kek));
        let mut mk_bytes = cipher
            .decrypt(
                &XNonce::from(wrap_nonce_arr),
                Payload {
                    msg: &wrapped,
                    aad: b"tdrive-v1-master-key",
                },
            )
            .map_err(|_| CoreError::Crypto("incorrect encryption passphrase".into()))?;
        kek.zeroize();

        if mk_bytes.len() != MASTER_KEY_LEN {
            mk_bytes.zeroize();
            return Err(CoreError::Crypto(
                "invalid unwrapped master key length".into(),
            ));
        }
        let mut arr = [0u8; MASTER_KEY_LEN];
        arr.copy_from_slice(&mk_bytes);
        mk_bytes.zeroize();
        Ok(Self::new(MasterKey(arr), header.encrypt_filenames))
    }

    pub fn master_key_bytes(&self) -> &[u8; MASTER_KEY_LEN] {
        self.master_key.as_bytes()
    }

    /// Compute the exact remote ciphertext byte length for a plaintext length.
    pub fn encrypted_size(plaintext_size: u64, block_size: u32) -> u64 {
        let bs = block_size as u64;
        if plaintext_size == 0 {
            return FILE_HEADER_LEN as u64;
        }
        let blocks = plaintext_size.div_ceil(bs);
        FILE_HEADER_LEN as u64 + plaintext_size + blocks * AEAD_TAG_LEN as u64
    }

    /// Encrypt a plaintext buffer for `file_id` into `TDE1` format.
    pub fn encrypt_bytes(&self, file_id: &str, plaintext: &[u8]) -> CoreResult<Vec<u8>> {
        self.encrypt_bytes_with_block_size(file_id, plaintext, DEFAULT_BLOCK_SIZE)
    }

    pub fn encrypt_bytes_with_block_size(
        &self,
        file_id: &str,
        plaintext: &[u8],
        block_size: u32,
    ) -> CoreResult<Vec<u8>> {
        let mut file_salt = [0u8; FILE_SALT_LEN];
        rand::rng().fill_bytes(&mut file_salt);
        let header = FileEncryptionHeader {
            block_size,
            plaintext_size: plaintext.len() as u64,
            file_salt,
        };
        let mut file_key = derive_file_key(&self.master_key, file_id, &file_salt);
        let cipher = XChaCha20Poly1305::new(&Key::from(file_key));
        file_key.zeroize();

        let cap = Self::encrypted_size(plaintext.len() as u64, block_size) as usize;
        let mut out = Vec::with_capacity(cap);
        out.extend_from_slice(&header.encode());

        if !plaintext.is_empty() {
            let bs = block_size as usize;
            let total_blocks = plaintext.len().div_ceil(bs);
            for (idx, chunk) in plaintext.chunks(bs).enumerate() {
                let is_last = idx + 1 == total_blocks;
                let nonce = block_nonce(&file_salt, idx as u64);
                let aad = block_aad(file_id, idx as u64, is_last, chunk.len() as u32);
                let ct = cipher
                    .encrypt(
                        &XNonce::from(nonce),
                        Payload {
                            msg: chunk,
                            aad: &aad,
                        },
                    )
                    .map_err(|_| CoreError::Crypto("block encryption failed".into()))?;
                out.extend_from_slice(&ct);
            }
        }
        Ok(out)
    }

    /// Stream plaintext from `reader` into `TDE1` ciphertext written to `writer`
    /// using constant memory (`~block_size`), returning the lowercase hex SHA-256
    /// of the plaintext.
    pub fn encrypt_reader_to_writer<R: std::io::Read, W: std::io::Write>(
        &self,
        file_id: &str,
        plaintext_size: u64,
        reader: &mut R,
        writer: &mut W,
    ) -> CoreResult<String> {
        self.encrypt_reader_to_writer_with_block_size(
            file_id,
            plaintext_size,
            DEFAULT_BLOCK_SIZE,
            reader,
            writer,
        )
    }

    pub fn encrypt_reader_to_writer_with_block_size<R: std::io::Read, W: std::io::Write>(
        &self,
        file_id: &str,
        plaintext_size: u64,
        block_size: u32,
        reader: &mut R,
        writer: &mut W,
    ) -> CoreResult<String> {
        let mut file_salt = [0u8; FILE_SALT_LEN];
        rand::rng().fill_bytes(&mut file_salt);
        let header = FileEncryptionHeader {
            block_size,
            plaintext_size,
            file_salt,
        };
        let mut file_key = derive_file_key(&self.master_key, file_id, &file_salt);
        let cipher = XChaCha20Poly1305::new(&Key::from(file_key));
        file_key.zeroize();

        writer
            .write_all(&header.encode())
            .map_err(|e| CoreError::Crypto(format!("failed to write encrypted header: {e}")))?;

        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; block_size as usize];
        let mut total_read = 0u64;
        let mut block_idx = 0u64;
        let total_blocks = if plaintext_size == 0 {
            0
        } else {
            plaintext_size.div_ceil(block_size as u64)
        };

        loop {
            let mut filled = 0usize;
            while filled < buf.len() {
                let n = reader
                    .read(&mut buf[filled..])
                    .map_err(|e| CoreError::Crypto(format!("failed reading plaintext: {e}")))?;
                if n == 0 {
                    break;
                }
                filled += n;
            }
            if filled == 0 {
                break;
            }
            let chunk = &buf[..filled];
            hasher.update(chunk);
            total_read += filled as u64;
            let is_last = block_idx + 1 >= total_blocks && total_read >= plaintext_size;
            let nonce = block_nonce(&file_salt, block_idx);
            let aad = block_aad(file_id, block_idx, is_last, filled as u32);
            let ct = cipher
                .encrypt(
                    &XNonce::from(nonce),
                    Payload {
                        msg: chunk,
                        aad: &aad,
                    },
                )
                .map_err(|_| CoreError::Crypto("streaming block encryption failed".into()))?;
            writer
                .write_all(&ct)
                .map_err(|e| CoreError::Crypto(format!("failed writing ciphertext: {e}")))?;
            block_idx += 1;
        }
        buf.zeroize();
        if total_read != plaintext_size {
            return Err(CoreError::Crypto(format!(
                "plaintext size changed during encryption (expected {plaintext_size}, read {total_read})"
            )));
        }
        Ok(hex::encode(hasher.finalize()))
    }

    /// Map a plaintext byte range `[offset, offset + len)` to the minimal ciphertext byte
    /// range required to decrypt and authenticate those bytes.
    pub fn ciphertext_range_for_plaintext(
        header: &FileEncryptionHeader,
        offset: u64,
        len: u64,
    ) -> Option<(u64, u64, Range<u64>)> {
        if len == 0 || offset >= header.plaintext_size {
            return None;
        }
        let end = offset.saturating_add(len).min(header.plaintext_size);
        let bs = header.block_size as u64;
        let ct_block_len = bs + AEAD_TAG_LEN as u64;
        let first_block = offset / bs;
        let last_block = (end - 1) / bs;

        let ct_start = FILE_HEADER_LEN as u64 + first_block * ct_block_len;
        let total_ct_len = Self::encrypted_size(header.plaintext_size, header.block_size);
        let ct_end = (FILE_HEADER_LEN as u64 + (last_block + 1) * ct_block_len).min(total_ct_len);
        Some((first_block, last_block, ct_start..ct_end))
    }

    /// Decrypt an arbitrary plaintext range using only the header and the corresponding
    /// ciphertext block slice returned by [`Self::ciphertext_range_for_plaintext`].
    pub fn decrypt_blocks(
        &self,
        file_id: &str,
        header: &FileEncryptionHeader,
        first_block: u64,
        ciphertext_slice: &[u8],
        plaintext_offset: u64,
        plaintext_len: u64,
    ) -> CoreResult<Vec<u8>> {
        if plaintext_len == 0 || plaintext_offset >= header.plaintext_size {
            return Ok(Vec::new());
        }
        let target_end = plaintext_offset
            .saturating_add(plaintext_len)
            .min(header.plaintext_size);
        let bs = header.block_size as u64;
        let total_blocks = header.plaintext_size.div_ceil(bs);
        let last_block = (target_end - 1) / bs;

        let mut file_key = derive_file_key(&self.master_key, file_id, &header.file_salt);
        let cipher = XChaCha20Poly1305::new(&Key::from(file_key));
        file_key.zeroize();

        let mut out = Vec::with_capacity((target_end - plaintext_offset) as usize);
        let mut cursor = 0usize;

        for block_idx in first_block..=last_block {
            let block_pt_start = block_idx * bs;
            let expected_pt_len = (header.plaintext_size - block_pt_start).min(bs) as usize;
            let expected_ct_len = expected_pt_len + AEAD_TAG_LEN;
            if cursor + expected_ct_len > ciphertext_slice.len() {
                return Err(CoreError::Crypto(format!(
                    "truncated ciphertext at block {block_idx}"
                )));
            }
            let ct_chunk = &ciphertext_slice[cursor..cursor + expected_ct_len];
            cursor += expected_ct_len;

            let is_last = block_idx + 1 == total_blocks;
            let nonce = block_nonce(&header.file_salt, block_idx);
            let aad = block_aad(file_id, block_idx, is_last, expected_pt_len as u32);
            let pt_chunk = cipher
                .decrypt(
                    &XNonce::from(nonce),
                    Payload {
                        msg: ct_chunk,
                        aad: &aad,
                    },
                )
                .map_err(|_| {
                    CoreError::Crypto(format!(
                        "authentication failed while decrypting block {block_idx}"
                    ))
                })?;

            let slice_start = plaintext_offset.saturating_sub(block_pt_start) as usize;
            let block_pt_end = block_pt_start + expected_pt_len as u64;
            let slice_end = (target_end.min(block_pt_end) - block_pt_start) as usize;
            out.extend_from_slice(&pt_chunk[slice_start..slice_end]);
        }

        Ok(out)
    }

    /// Decrypt an entire `TDE1` buffer.
    pub fn decrypt_all(&self, file_id: &str, ciphertext: &[u8]) -> CoreResult<Vec<u8>> {
        let header = FileEncryptionHeader::decode(ciphertext)?;
        if header.plaintext_size == 0 {
            return Ok(Vec::new());
        }
        self.decrypt_blocks(
            file_id,
            &header,
            0,
            &ciphertext[FILE_HEADER_LEN..],
            0,
            header.plaintext_size,
        )
    }

    /// Encrypt a UTF-8 file or folder name for storage inside caption tags.
    pub fn encrypt_name(&self, node_id: &str, name: &str) -> CoreResult<String> {
        let mut nonce = [0u8; 24];
        rand::rng().fill_bytes(&mut nonce);
        let mut name_key = derive_name_key(&self.master_key);
        let cipher = XChaCha20Poly1305::new(&Key::from(name_key));
        name_key.zeroize();
        let ct = cipher
            .encrypt(
                &XNonce::from(nonce),
                Payload {
                    msg: name.as_bytes(),
                    aad: node_id.as_bytes(),
                },
            )
            .map_err(|_| CoreError::Crypto("name encryption failed".into()))?;
        let mut combined = Vec::with_capacity(24 + ct.len());
        combined.extend_from_slice(&nonce);
        combined.extend_from_slice(&ct);
        Ok(URL_SAFE_NO_PAD.encode(combined))
    }

    /// Decrypt a base64url encrypted file or folder name from a caption tag.
    pub fn decrypt_name(&self, node_id: &str, encoded: &str) -> CoreResult<String> {
        let raw = URL_SAFE_NO_PAD
            .decode(encoded)
            .map_err(|e| CoreError::Crypto(format!("invalid encrypted name encoding: {e}")))?;
        if raw.len() < 24 + AEAD_TAG_LEN {
            return Err(CoreError::Crypto("encrypted name is truncated".into()));
        }
        let (nonce, ct) = raw.split_at(24);
        let mut nonce_arr = [0u8; 24];
        nonce_arr.copy_from_slice(nonce);
        let mut name_key = derive_name_key(&self.master_key);
        let cipher = XChaCha20Poly1305::new(&Key::from(name_key));
        name_key.zeroize();
        let pt = cipher
            .decrypt(
                &XNonce::from(nonce_arr),
                Payload {
                    msg: ct,
                    aad: node_id.as_bytes(),
                },
            )
            .map_err(|_| CoreError::Crypto("failed to decrypt node name".into()))?;
        String::from_utf8(pt)
            .map_err(|e| CoreError::Crypto(format!("decrypted name is not UTF-8: {e}")))
    }
}

fn derive_kek(
    passphrase: &str,
    salt: &[u8],
    mem_kib: u32,
    iterations: u32,
    parallelism: u32,
) -> CoreResult<[u8; 32]> {
    let params = Params::new(mem_kib, iterations, parallelism, Some(32))
        .map_err(|e| CoreError::Crypto(format!("invalid Argon2id params: {e}")))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut out = [0u8; 32];
    argon2
        .hash_password_into(passphrase.as_bytes(), salt, &mut out)
        .map_err(|e| CoreError::Crypto(format!("Argon2id derivation failed: {e}")))?;
    Ok(out)
}

/// Domain-separated HMAC-SHA256 derivation for per-file encryption keys.
fn derive_file_key(
    master_key: &MasterKey,
    file_id: &str,
    file_salt: &[u8; FILE_SALT_LEN],
) -> [u8; 32] {
    let mut msg = Vec::with_capacity(64 + file_id.len());
    msg.extend_from_slice(b"tdrive-v1-file-key|");
    msg.extend_from_slice(file_id.as_bytes());
    msg.push(b'|');
    msg.extend_from_slice(file_salt);
    hmac_sha256(master_key.as_bytes(), &msg)
}

fn derive_name_key(master_key: &MasterKey) -> [u8; 32] {
    hmac_sha256(master_key.as_bytes(), b"tdrive-v1-name-key")
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    const BLOCK_LEN: usize = 64;
    let mut key_block = [0u8; BLOCK_LEN];
    if key.len() > BLOCK_LEN {
        let digest = Sha256::digest(key);
        key_block[..32].copy_from_slice(&digest);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; BLOCK_LEN];
    let mut opad = [0x5cu8; BLOCK_LEN];
    for i in 0..BLOCK_LEN {
        ipad[i] ^= key_block[i];
        opad[i] ^= key_block[i];
    }
    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(data);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    let out = outer.finalize();
    let mut arr = [0u8; 32];
    arr.copy_from_slice(&out);
    arr
}

fn block_nonce(file_salt: &[u8; FILE_SALT_LEN], block_index: u64) -> [u8; 24] {
    let mut nonce = [0u8; 24];
    nonce[..16].copy_from_slice(&file_salt[..16]);
    nonce[16..24].copy_from_slice(&block_index.to_le_bytes());
    nonce
}

fn block_aad(file_id: &str, block_index: u64, is_last: bool, pt_len: u32) -> Vec<u8> {
    let mut aad = Vec::with_capacity(4 + file_id.len() + 8 + 1 + 4);
    aad.extend_from_slice(ENCRYPTED_MAGIC);
    aad.extend_from_slice(file_id.as_bytes());
    aad.extend_from_slice(&block_index.to_le_bytes());
    aad.push(u8::from(is_last));
    aad.extend_from_slice(&pt_len.to_le_bytes());
    aad
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vault_unlock_and_wrong_passphrase() {
        let (header, engine) =
            EncryptionEngine::create_vault_with_params("correct horse battery", true, 4096, 1, 1)
                .unwrap();
        let unlocked = EncryptionEngine::unlock_vault(&header, "correct horse battery").unwrap();
        assert_eq!(unlocked.master_key_bytes(), engine.master_key_bytes());
        assert!(EncryptionEngine::unlock_vault(&header, "wrong password").is_err());
    }

    #[test]
    fn range_read_decrypts_exact_slice_across_blocks() {
        let (_, engine) =
            EncryptionEngine::create_vault_with_params("pw", true, 4096, 1, 1).unwrap();
        let data: Vec<u8> = (0..5000u32).map(|i| (i % 251) as u8).collect();
        let ct = engine
            .encrypt_bytes_with_block_size("file-abc", &data, 1024)
            .unwrap();
        assert_eq!(
            ct.len() as u64,
            EncryptionEngine::encrypted_size(data.len() as u64, 1024)
        );
        let header = FileEncryptionHeader::decode(&ct).unwrap();
        // Range crossing block 1 -> 2 -> 3
        let (first, _last, ct_range) =
            EncryptionEngine::ciphertext_range_for_plaintext(&header, 1500, 1800).unwrap();
        let slice = &ct[ct_range.start as usize..ct_range.end as usize];
        let pt = engine
            .decrypt_blocks("file-abc", &header, first, slice, 1500, 1800)
            .unwrap();
        assert_eq!(pt, &data[1500..3300]);

        // Cross-file splicing must fail authentication
        assert!(
            engine
                .decrypt_blocks("other-file", &header, first, slice, 1500, 1800)
                .is_err()
        );
    }

    #[test]
    fn empty_file_and_name_encryption() {
        let (_, engine) =
            EncryptionEngine::create_vault_with_params("pw", true, 4096, 1, 1).unwrap();
        let ct = engine.encrypt_bytes("empty-1", &[]).unwrap();
        assert_eq!(
            engine.decrypt_all("empty-1", &ct).unwrap(),
            Vec::<u8>::new()
        );

        let enc_name = engine.encrypt_name("node-1", "گزارش محرمانه.pdf").unwrap();
        assert_eq!(
            engine.decrypt_name("node-1", &enc_name).unwrap(),
            "گزارش محرمانه.pdf"
        );
        assert!(engine.decrypt_name("node-2", &enc_name).is_err());
    }
}
