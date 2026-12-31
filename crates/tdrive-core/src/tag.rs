use serde::{Deserialize, Serialize};

use crate::error::{CoreError, CoreResult};

pub const CAPTION_TAG_PREFIX: &str = "tdrive:v1:";
/// Maximum safe length for Telegram captions (standard non-Premium limit is 1024).
pub const MAX_CAPTION_LEN: usize = 1024;

/// Versioned JSON metadata tag stored inside Telegram Saved Messages text or captions
/// so the entire SQLite metadata tree can be rebuilt from Telegram at any time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "k")]
pub enum CaptionTag {
    /// Directory marker (text message).
    #[serde(rename = "d")]
    Dir {
        id: String,
        #[serde(rename = "p")]
        parent_id: String,
        #[serde(rename = "n", skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(rename = "en", skip_serializing_if = "Option::is_none")]
        encrypted_name: Option<String>,
        #[serde(rename = "m")]
        modified_at: i64,
    },
    /// Single-message file (document caption).
    #[serde(rename = "f")]
    File {
        id: String,
        #[serde(rename = "p")]
        parent_id: String,
        #[serde(rename = "n", skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(rename = "en", skip_serializing_if = "Option::is_none")]
        encrypted_name: Option<String>,
        #[serde(rename = "s")]
        size: u64,
        #[serde(rename = "m")]
        modified_at: i64,
        #[serde(rename = "e", default)]
        encrypted: u8,
        #[serde(rename = "h", skip_serializing_if = "Option::is_none")]
        sha256: Option<String>,
    },
    /// Individual chunk of a chunked large file (document caption).
    #[serde(rename = "c")]
    Chunk {
        id: String,
        #[serde(rename = "i")]
        index: u32,
        #[serde(rename = "tc")]
        total_chunks: u32,
        #[serde(rename = "off")]
        offset: u64,
        #[serde(rename = "len")]
        length: u64,
        #[serde(rename = "h", skip_serializing_if = "Option::is_none")]
        sha256: Option<String>,
    },
    /// Manifest describing a multi-chunk file (text message posted after all chunks).
    #[serde(rename = "m")]
    Manifest {
        id: String,
        #[serde(rename = "p")]
        parent_id: String,
        #[serde(rename = "n", skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(rename = "en", skip_serializing_if = "Option::is_none")]
        encrypted_name: Option<String>,
        #[serde(rename = "s")]
        size: u64,
        #[serde(rename = "m")]
        modified_at: i64,
        #[serde(rename = "e", default)]
        encrypted: u8,
        #[serde(rename = "tc")]
        total_chunks: u32,
        #[serde(rename = "cs")]
        chunk_size: u64,
        #[serde(rename = "h", skip_serializing_if = "Option::is_none")]
        sha256: Option<String>,
    },
    /// Encryption vault configuration header so another device can unlock with the passphrase.
    #[serde(rename = "cfg")]
    CryptoConfig {
        #[serde(rename = "hj")]
        header_json: String,
    },
}

impl CaptionTag {
    pub fn encode(&self) -> CoreResult<String> {
        let json = serde_json::to_string(self)?;
        let encoded = format!("{CAPTION_TAG_PREFIX}{json}");
        if encoded.chars().count() > MAX_CAPTION_LEN {
            return Err(CoreError::Tag(format!(
                "encoded caption tag exceeds Telegram {MAX_CAPTION_LEN}-char limit ({})",
                encoded.chars().count()
            )));
        }
        Ok(encoded)
    }

    pub fn decode(text: &str) -> Option<CoreResult<Self>> {
        let trimmed = text.trim();
        let json = trimmed.strip_prefix(CAPTION_TAG_PREFIX)?;
        Some(serde_json::from_str(json).map_err(|e| CoreError::Tag(format!("invalid v1 tag: {e}"))))
    }

    pub fn is_tdrive_text(text: &str) -> bool {
        text.trim_start().starts_with(CAPTION_TAG_PREFIX)
    }

    pub fn node_id(&self) -> Option<&str> {
        match self {
            Self::Dir { id, .. }
            | Self::File { id, .. }
            | Self::Chunk { id, .. }
            | Self::Manifest { id, .. } => Some(id),
            Self::CryptoConfig { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_all_tag_variants() {
        let tags = vec![
            CaptionTag::Dir {
                id: "dir-1".into(),
                parent_id: "root".into(),
                name: Some("Docs".into()),
                encrypted_name: None,
                modified_at: 1_700_000_000,
            },
            CaptionTag::File {
                id: "file-1".into(),
                parent_id: "dir-1".into(),
                name: Some("hello.txt".into()),
                encrypted_name: None,
                size: 123,
                modified_at: 1_700_000_001,
                encrypted: 0,
                sha256: Some("abc".into()),
            },
            CaptionTag::Chunk {
                id: "file-2".into(),
                index: 0,
                total_chunks: 3,
                offset: 0,
                length: 1024,
                sha256: Some("def".into()),
            },
            CaptionTag::Manifest {
                id: "file-2".into(),
                parent_id: "root".into(),
                name: None,
                encrypted_name: Some("base64url".into()),
                size: 3000,
                modified_at: 1_700_000_002,
                encrypted: 1,
                total_chunks: 3,
                chunk_size: 1024,
                sha256: Some("0123".into()),
            },
        ];

        for tag in tags {
            let encoded = tag.encode().unwrap();
            assert!(CaptionTag::is_tdrive_text(&encoded));
            let decoded = CaptionTag::decode(&encoded).unwrap().unwrap();
            assert_eq!(decoded, tag);
        }

        assert!(CaptionTag::decode("Normal Telegram message").is_none());
    }
}
