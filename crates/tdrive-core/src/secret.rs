use std::fmt;
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::error::{CoreError, CoreResult};

/// Sensitive UTF-8 string that is zeroed on drop and redacted in `Debug` output.
#[derive(Clone, PartialEq, Eq, Zeroize, ZeroizeOnDrop)]
pub struct SecretString(String);

impl SecretString {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn expose(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Debug for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretString([REDACTED])")
    }
}

/// Sensitive byte buffer that is zeroed on drop and redacted in `Debug` output.
#[derive(Clone, PartialEq, Eq, Zeroize, ZeroizeOnDrop)]
pub struct SecretBytes(Vec<u8>);

impl SecretBytes {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    pub fn expose(&self) -> &[u8] {
        &self.0
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Debug for SecretBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("SecretBytes")
            .field(&format_args!("[REDACTED; {} bytes]", self.0.len()))
            .finish()
    }
}

const DPAPI_MAGIC: &[u8; 4] = b"TDP1";
#[cfg(not(windows))]
const DEV_FALLBACK_MAGIC: &[u8; 4] = b"TDPX";
const ENTROPY_BYTES: &[u8] = b"org.tdrive.secret-envelope.v1";

/// Protects secrets at rest.
///
/// On Windows this uses DPAPI (`CryptProtectData` / `CryptUnprotectData`) bound
/// to the current Windows user profile with `CRYPTPROTECT_UI_FORBIDDEN`.
/// On non-Windows platforms (development and headless CI tests only), a distinct
/// `TDPX` envelope is written with owner-only (`0600`) file permissions. Windows
/// builds refuse to decode `TDPX` envelopes.
pub struct SecretProtector;

impl SecretProtector {
    /// Returns true if OS-backed DPAPI protection is active on this platform.
    pub const fn is_dpapi_backed() -> bool {
        cfg!(windows)
    }

    pub fn protect(plaintext: &[u8]) -> CoreResult<Vec<u8>> {
        Self::protect_with_entropy(plaintext, ENTROPY_BYTES)
    }

    pub fn unprotect(ciphertext: &[u8]) -> CoreResult<SecretBytes> {
        Self::unprotect_with_entropy(ciphertext, ENTROPY_BYTES)
    }

    #[cfg(windows)]
    #[allow(unsafe_code)]
    pub fn protect_with_entropy(plaintext: &[u8], entropy: &[u8]) -> CoreResult<Vec<u8>> {
        use windows::Win32::Foundation::{HLOCAL, LocalFree};
        use windows::Win32::Security::Cryptography::{
            CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData,
        };

        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: u32::try_from(plaintext.len())
                .map_err(|_| CoreError::Secret("secret payload too large".into()))?,
            pbData: plaintext.as_ptr().cast_mut(),
        };
        let entropy_blob = CRYPT_INTEGER_BLOB {
            cbData: u32::try_from(entropy.len())
                .map_err(|_| CoreError::Secret("entropy payload too large".into()))?,
            pbData: entropy.as_ptr().cast_mut(),
        };
        let mut out_blob = CRYPT_INTEGER_BLOB::default();

        // SAFETY: All input buffers live for the duration of the call and `out_blob`
        // is allocated by CryptProtectData and released via LocalFree below.
        unsafe {
            CryptProtectData(
                &in_blob,
                None,
                Some(&entropy_blob),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
            .map_err(|e| CoreError::Secret(format!("DPAPI protect failed: {e}")))?;

            let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
            let mut result = Vec::with_capacity(DPAPI_MAGIC.len() + slice.len());
            result.extend_from_slice(DPAPI_MAGIC);
            result.extend_from_slice(slice);

            let _ = LocalFree(Some(HLOCAL(out_blob.pbData.cast())));
            Ok(result)
        }
    }

    #[cfg(windows)]
    #[allow(unsafe_code)]
    pub fn unprotect_with_entropy(envelope: &[u8], entropy: &[u8]) -> CoreResult<SecretBytes> {
        use windows::Win32::Foundation::{HLOCAL, LocalFree};
        use windows::Win32::Security::Cryptography::{
            CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptUnprotectData,
        };

        if envelope.len() < 4 || &envelope[..4] != DPAPI_MAGIC {
            return Err(CoreError::Secret(
                "unsupported or non-DPAPI secret envelope on Windows".into(),
            ));
        }
        let raw = &envelope[4..];
        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: u32::try_from(raw.len())
                .map_err(|_| CoreError::Secret("envelope payload too large".into()))?,
            pbData: raw.as_ptr().cast_mut(),
        };
        let entropy_blob = CRYPT_INTEGER_BLOB {
            cbData: u32::try_from(entropy.len())
                .map_err(|_| CoreError::Secret("entropy payload too large".into()))?,
            pbData: entropy.as_ptr().cast_mut(),
        };
        let mut out_blob = CRYPT_INTEGER_BLOB::default();

        // SAFETY: Input slices stay valid during call; `out_blob` is copied into owned
        // memory, wiped, and released with LocalFree.
        unsafe {
            CryptUnprotectData(
                &in_blob,
                None,
                Some(&entropy_blob),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
            .map_err(|e| CoreError::Secret(format!("DPAPI unprotect failed: {e}")))?;

            let slice = std::slice::from_raw_parts_mut(out_blob.pbData, out_blob.cbData as usize);
            let plaintext = slice.to_vec();
            slice.zeroize();
            let _ = LocalFree(Some(HLOCAL(out_blob.pbData.cast())));
            Ok(SecretBytes::new(plaintext))
        }
    }

    #[cfg(not(windows))]
    pub fn protect_with_entropy(plaintext: &[u8], entropy: &[u8]) -> CoreResult<Vec<u8>> {
        use sha2::{Digest, Sha256};

        let mut mac = Sha256::new();
        mac.update(entropy);
        mac.update(DEV_FALLBACK_MAGIC);
        mac.update(plaintext);
        let tag = mac.finalize();

        let mut out = Vec::with_capacity(4 + 32 + plaintext.len());
        out.extend_from_slice(DEV_FALLBACK_MAGIC);
        out.extend_from_slice(&tag);
        out.extend_from_slice(plaintext);
        Ok(out)
    }

    #[cfg(not(windows))]
    pub fn unprotect_with_entropy(envelope: &[u8], entropy: &[u8]) -> CoreResult<SecretBytes> {
        use sha2::{Digest, Sha256};

        if envelope.len() < 36 {
            return Err(CoreError::Secret("secret envelope is truncated".into()));
        }
        if &envelope[..4] == DPAPI_MAGIC {
            return Err(CoreError::Secret(
                "Windows DPAPI envelope cannot be opened on non-Windows host".into(),
            ));
        }
        if &envelope[..4] != DEV_FALLBACK_MAGIC {
            return Err(CoreError::Secret("invalid secret envelope magic".into()));
        }
        let stored_tag = &envelope[4..36];
        let plaintext = &envelope[36..];

        let mut mac = Sha256::new();
        mac.update(entropy);
        mac.update(DEV_FALLBACK_MAGIC);
        mac.update(plaintext);
        let expected = mac.finalize();

        // Constant-time tag comparison
        let diff = stored_tag
            .iter()
            .zip(expected.iter())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b));
        if diff != 0 {
            return Err(CoreError::Secret(
                "secret envelope integrity check failed".into(),
            ));
        }
        Ok(SecretBytes::new(plaintext.to_vec()))
    }
}

/// Write a secret blob atomically to disk with restrictive owner-only permissions.
pub fn write_secret_file(path: &std::path::Path, plaintext: &[u8]) -> CoreResult<()> {
    let protected = SecretProtector::protect(plaintext)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
        restrict_dir_permissions(parent)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, &protected)?;
    restrict_file_permissions(&tmp)?;
    std::fs::rename(&tmp, path)?;
    restrict_file_permissions(path)?;
    Ok(())
}

/// Read and unprotect a secret blob from disk.
pub fn read_secret_file(path: &std::path::Path) -> CoreResult<SecretBytes> {
    let raw = std::fs::read(path)?;
    SecretProtector::unprotect(&raw)
}

/// Overwrite and remove a secret file if it exists.
pub fn shred_secret_file(path: &std::path::Path) -> CoreResult<()> {
    if !path.exists() {
        return Ok(());
    }
    if let Ok(meta) = std::fs::metadata(path) {
        let len = meta.len().min(4 * 1024 * 1024) as usize;
        if len > 0 {
            let zeros = vec![0u8; len];
            let _ = std::fs::write(path, &zeros);
        }
    }
    std::fs::remove_file(path)?;
    Ok(())
}

/// Restrict directory permissions to the current user where supported.
pub fn restrict_dir_permissions(path: &std::path::Path) -> CoreResult<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}

/// Restrict file permissions to the current user where supported.
pub fn restrict_file_permissions(path: &std::path::Path) -> CoreResult<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}

/// Encode protected bytes as base64 for storage inside JSON config files.
pub fn protect_to_base64(plaintext: &[u8]) -> CoreResult<String> {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    Ok(STANDARD.encode(SecretProtector::protect(plaintext)?))
}

/// Decode base64 protected bytes back into a zeroized `SecretString`.
pub fn unprotect_string_from_base64(encoded: &str) -> CoreResult<SecretString> {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    let raw = STANDARD
        .decode(encoded.trim())
        .map_err(|e| CoreError::Secret(format!("invalid base64 secret: {e}")))?;
    let bytes = SecretProtector::unprotect(&raw)?;
    let s = String::from_utf8(bytes.expose().to_vec())
        .map_err(|e| CoreError::Secret(format!("secret is not valid UTF-8: {e}")))?;
    Ok(SecretString::new(s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_string_redacts_debug() {
        let s = SecretString::new("super-secret-api-hash");
        let dbg = format!("{s:?}");
        assert!(!dbg.contains("super-secret"));
        assert!(dbg.contains("REDACTED"));
    }

    #[test]
    fn protect_roundtrip_and_tamper_detection() {
        let data = b"mtproto-auth-key-material";
        let env = SecretProtector::protect(data).unwrap();
        let out = SecretProtector::unprotect(&env).unwrap();
        assert_eq!(out.expose(), data);

        let mut tampered = env.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0xAA;
        assert!(SecretProtector::unprotect(&tampered).is_err());
    }
}
