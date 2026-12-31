pub mod cache;
pub mod crypto;
pub mod disk;
pub mod error;
pub mod index;
pub mod model;
pub mod queue;
pub mod secret;
pub mod storage;
pub mod tag;
pub mod validation;

pub use cache::LruDiskCache;
pub use crypto::{
    DEFAULT_BLOCK_SIZE, EncryptionEngine, FILE_HEADER_LEN, FileEncryptionHeader, MasterKey,
    VaultHeader,
};
pub use disk::{available_disk_space, ensure_disk_space};
pub use error::{CoreError, CoreResult};
pub use index::{MetadataIndex, ScannedRemoteMessage};
pub use model::{
    AccountConfig, AccountId, AccountStatus, AppLanguage, AppState, AppTheme, EncryptionSettings,
    ErrorLogEntry, FREE_UPLOAD_LIMIT, FileChunk, FsNode, INBOX_FOLDER_NAME, INBOX_NODE_ID, NodeId,
    NodeKind, NodeOrigin, PREMIUM_UPLOAD_LIMIT, ProxyConfig, ROOT_NODE_ID, SavedApiCredentials,
    TransferKind, TransferRecord, TransferStatus, VolumeUsage, WizardState,
};
pub use queue::{TransferEvent, TransferManager, sanitize_error_message};
pub use secret::{
    SecretBytes, SecretProtector, SecretString, protect_to_base64, read_secret_file,
    restrict_dir_permissions, restrict_file_permissions, shred_secret_file,
    unprotect_string_from_base64, write_secret_file,
};
pub use storage::{AccountStore, AppPaths, list_os_mounted_drive_letters};
pub use tag::{CAPTION_TAG_PREFIX, CaptionTag, MAX_CAPTION_LEN};
pub use validation::{
    is_alternate_data_stream, is_explorer_metadata_probe, mask_phone, normalize_virtual_path,
    sanitize_foreign_filename, split_virtual_path, validate_api_hash, validate_api_id,
    validate_component_name, validate_drive_letter, validate_phone_number, validate_socks5_url,
};
