pub mod error;
pub mod runtime;
pub mod spool;
pub mod vfs;
pub mod winfsp_check;

#[cfg(windows)]
pub mod winfsp_adapter;

pub use error::{FsError, FsResult};
pub use runtime::{AccountRuntime, MultiAccountManager};
pub use spool::{SPOOL_BLOCK_SIZE, WriteSpool, WriteSpoolReader, sweep_orphan_spools};
pub use vfs::{
    FILE_ATTR_ARCHIVE, FILE_ATTR_DIRECTORY, FILE_ATTR_NORMAL, FILE_ATTR_NOT_CONTENT_INDEXED,
    FILE_ATTR_OFFLINE, FILE_ATTR_READONLY, NodeAttributes, VfsConfig, VirtualFs, sha256_hex,
};
pub use winfsp_check::{
    PINNED_WINFSP_MSI_NAME, PINNED_WINFSP_MSI_SHA256, PINNED_WINFSP_VERSION, WINFSP_COPYRIGHT,
    WINFSP_REPO_URL, WinFspStateKind, WinFspStatus, check_winfsp, compare_versions,
    locate_bundled_winfsp_msi,
};
