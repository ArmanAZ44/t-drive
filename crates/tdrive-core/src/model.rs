use serde::{Deserialize, Serialize};
use std::fmt;
use uuid::Uuid;

/// Standard Telegram single-file upload limit for free accounts (2 GiB minus safety margin).
pub const FREE_UPLOAD_LIMIT: u64 = 2000 * 1024 * 1024;
/// Telegram Premium single-file upload limit (4 GiB minus safety margin).
pub const PREMIUM_UPLOAD_LIMIT: u64 = 4000 * 1024 * 1024;

/// Fixed virtual node ID for the filesystem root `/`.
pub const ROOT_NODE_ID: &str = "root";
/// Fixed virtual node ID for the read-only `/Inbox` folder containing non-T-Drive Saved Messages.
pub const INBOX_NODE_ID: &str = "inbox";
/// Display name of the Inbox folder at root.
pub const INBOX_FOLDER_NAME: &str = "Inbox";

pub type NodeId = String;
pub type AccountId = String;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    Directory,
    File,
}

/// Origin/ownership class of a node.
///
/// T-Drive strictly refuses to edit or delete `ForeignInbox` messages unless the user
/// passes an explicit override flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeOrigin {
    /// Virtual built-in directory (`/` or `/Inbox`).
    Virtual,
    /// Created and owned by T-Drive (tagged `tdrive:v1:`).
    Managed,
    /// Existing Saved Messages item not created by T-Drive.
    ForeignInbox,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FsNode {
    pub id: NodeId,
    pub parent_id: Option<NodeId>,
    pub name: String,
    pub kind: NodeKind,
    pub origin: NodeOrigin,
    /// Logical plaintext file size in bytes (0 for directories).
    pub size: u64,
    /// Stored ciphertext/wire byte size across all chunks.
    pub remote_size: u64,
    pub created_at: i64,
    pub modified_at: i64,
    pub encrypted: bool,
    pub sha256: Option<String>,
    /// Primary Telegram message ID (single-file message, folder marker, manifest, or Inbox msg).
    pub message_id: Option<i32>,
    /// Number of chunks when chunked (`0` for non-chunked files/directories).
    pub chunk_count: u32,
    /// Nominal chunk size in bytes when chunked.
    pub chunk_size: u64,
    /// Cached MIME type or Telegram document attribute hint.
    pub mime_type: Option<String>,
    /// Whether the remote document was downloaded to local cache.
    pub cached_bytes: u64,
    /// True when the local version has pending un-uploaded writes.
    pub dirty: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileChunk {
    pub node_id: NodeId,
    pub chunk_index: u32,
    pub total_chunks: u32,
    pub message_id: i32,
    /// Byte offset inside the remote (possibly encrypted) concatenated stream.
    pub offset: u64,
    /// Byte length of this chunk message.
    pub length: u64,
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AppLanguage {
    #[default]
    En,
    Fa,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AppTheme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum ProxyConfig {
    #[default]
    None,
    Socks5 {
        host: String,
        port: u16,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        username: Option<String>,
        /// DPAPI-protected password encoded as base64.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        password_protected: Option<String>,
    },
}

impl fmt::Debug for ProxyConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => f.write_str("ProxyConfig::None"),
            Self::Socks5 {
                host,
                port,
                username,
                password_protected,
            } => f
                .debug_struct("Socks5")
                .field("host", host)
                .field("port", port)
                .field("username", username)
                .field(
                    "password_protected",
                    &password_protected.as_ref().map(|_| "[REDACTED]"),
                )
                .finish(),
        }
    }
}

/// Persisted default API credentials (reusable across accounts by default).
/// `api_hash_protected` is protected with DPAPI (Windows) or owner-only envelope.
#[derive(Clone, Serialize, Deserialize)]
pub struct SavedApiCredentials {
    pub api_id: i32,
    pub api_hash_protected: String,
    pub updated_at: i64,
}

impl fmt::Debug for SavedApiCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SavedApiCredentials")
            .field("api_id", &self.api_id)
            .field("api_hash_protected", &"[REDACTED]")
            .field("updated_at", &self.updated_at)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncryptionSettings {
    pub enabled: bool,
    pub encrypt_filenames: bool,
    /// JSON-serialized `VaultHeader` when encryption is initialized.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header_json: Option<String>,
    /// Optional DPAPI-protected master key (only stored if user enables remember-unlock).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remembered_key_protected: Option<String>,
}

impl Default for EncryptionSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            encrypt_filenames: true,
            header_json: None,
            remembered_key_protected: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AccountStatus {
    #[default]
    Disconnected,
    Connecting,
    Mounted,
    Syncing,
    FloodWait {
        retry_after_secs: u64,
    },
    Locked,
    LoggedOut,
    Error,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct AccountConfig {
    pub id: AccountId,
    pub display_name: String,
    pub drive_letter: String,
    /// Telegram user ID once signed in (used to prevent duplicate accounts).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub telegram_user_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone_masked: Option<String>,
    #[serde(default)]
    pub is_premium: bool,
    pub api_id: i32,
    /// DPAPI-protected per-account `api_hash` (base64).
    pub api_hash_protected: String,
    #[serde(default)]
    pub uses_shared_api_credentials: bool,
    #[serde(default)]
    pub proxy: ProxyConfig,
    pub cache_dir: String,
    pub cache_max_bytes: u64,
    #[serde(default)]
    pub encryption: EncryptionSettings,
    #[serde(default)]
    pub auto_mount: bool,
    #[serde(default)]
    pub allow_inbox_delete: bool,
    pub created_at: i64,
    #[serde(default)]
    pub status: AccountStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
}

impl fmt::Debug for AccountConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccountConfig")
            .field("id", &self.id)
            .field("display_name", &self.display_name)
            .field("drive_letter", &self.drive_letter)
            .field("telegram_user_id", &self.telegram_user_id)
            .field("api_id", &self.api_id)
            .field("api_hash_protected", &"[REDACTED]")
            .field("proxy", &self.proxy)
            .field("cache_max_bytes", &self.cache_max_bytes)
            .field("is_premium", &self.is_premium)
            .field("status", &self.status)
            .finish()
    }
}

impl AccountConfig {
    pub fn upload_limit_bytes(&self) -> u64 {
        if self.is_premium {
            PREMIUM_UPLOAD_LIMIT
        } else {
            FREE_UPLOAD_LIMIT
        }
    }

    pub fn new_id() -> AccountId {
        Uuid::new_v4().to_string()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppState {
    pub version: u32,
    #[serde(default)]
    pub language: AppLanguage,
    #[serde(default)]
    pub theme: AppTheme,
    #[serde(default)]
    pub start_with_windows: bool,
    #[serde(default)]
    pub onboarding_completed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_api_credentials: Option<SavedApiCredentials>,
    #[serde(default)]
    pub accounts: Vec<AccountConfig>,
}

/// Persisted setup wizard state.
///
/// Login codes and 2FA passwords are **structurally absent** from this struct
/// so they can never be written to disk accidentally.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WizardState {
    pub in_progress: bool,
    pub is_add_account: bool,
    pub current_step: u8,
    pub language: AppLanguage,
    pub theme: AppTheme,
    pub proxy_mode: String,
    pub proxy_host: String,
    pub proxy_port: u16,
    pub proxy_username: String,
    pub use_saved_api_credentials: bool,
    pub api_id: String,
    pub phone_number: String,
    pub drive_letter: String,
    pub drive_name: String,
    pub cache_dir: String,
    pub cache_max_gb: u32,
    pub enable_encryption: bool,
    pub encrypt_filenames: bool,
    pub updated_at: i64,
}

impl Default for WizardState {
    fn default() -> Self {
        Self {
            in_progress: false,
            is_add_account: false,
            current_step: 1,
            language: AppLanguage::En,
            theme: AppTheme::System,
            proxy_mode: "none".into(),
            proxy_host: String::new(),
            proxy_port: 1080,
            proxy_username: String::new(),
            use_saved_api_credentials: false,
            api_id: String::new(),
            phone_number: String::new(),
            drive_letter: "T:".into(),
            drive_name: "Personal".into(),
            cache_dir: String::new(),
            cache_max_gb: 5,
            enable_encryption: false,
            encrypt_filenames: true,
            updated_at: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransferKind {
    Upload,
    Download,
    Overwrite,
    Delete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransferStatus {
    Pending,
    Running,
    Paused,
    WaitingFlood { retry_at: i64 },
    Retrying,
    Completed,
    Failed,
    Cancelled,
}

impl TransferStatus {
    pub fn is_unfinished(&self) -> bool {
        matches!(
            self,
            Self::Pending
                | Self::Running
                | Self::Paused
                | Self::WaitingFlood { .. }
                | Self::Retrying
        )
    }

    pub fn as_db_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Running => "running",
            Self::Paused => "paused",
            Self::WaitingFlood { .. } => "waiting_flood",
            Self::Retrying => "retrying",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferRecord {
    pub id: String,
    pub account_id: AccountId,
    pub node_id: Option<NodeId>,
    pub virtual_path: String,
    pub kind: TransferKind,
    pub status: TransferStatus,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub speed_bps: u64,
    pub attempts: u32,
    pub max_attempts: u32,
    pub spool_path: Option<String>,
    pub target_parent_id: Option<NodeId>,
    pub target_name: Option<String>,
    pub retry_at: Option<i64>,
    pub last_error: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorLogEntry {
    pub id: i64,
    pub account_id: AccountId,
    pub timestamp: i64,
    pub operation: String,
    pub path: Option<String>,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VolumeUsage {
    pub file_count: u64,
    pub folder_count: u64,
    pub inbox_count: u64,
    pub total_logical_bytes: u64,
    pub total_remote_bytes: u64,
    pub cache_used_bytes: u64,
    pub cache_max_bytes: u64,
    pub active_transfers: u64,
    pub unfinished_uploads: u64,
    pub error_count: u64,
}
