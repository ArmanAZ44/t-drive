#![cfg(windows)]

use parking_lot::Mutex;
use std::ffi::c_void;
use std::sync::Arc;
use tdrive_core::{NodeKind, NodeOrigin, normalize_virtual_path};
use tdrive_telegram::TelegramBackend;
use widestring::U16CStr;
use windows::Win32::Foundation::{
    STATUS_ACCESS_DENIED, STATUS_DIRECTORY_NOT_EMPTY, STATUS_INVALID_DEVICE_REQUEST,
    STATUS_OBJECT_NAME_COLLISION, STATUS_OBJECT_NAME_INVALID, STATUS_OBJECT_NAME_NOT_FOUND,
};
use windows::Win32::Storage::FileSystem::{FILE_ACCESS_RIGHTS, FILE_FLAGS_AND_ATTRIBUTES};
use winfsp::filesystem::{
    DirBuffer, DirInfo, DirMarker, FileInfo, FileSecurity, FileSystemContext, OpenFileInfo,
    VolumeInfo,
};
use winfsp::host::{FileSystemHost, VolumeParams};
use winfsp::{FspError, FspInit, Result as FspResult};

use crate::error::{FsError, FsResult};
use crate::vfs::VirtualFs;

/// Active WinFsp mount handle; unmounts cleanly on drop.
pub struct WinFspMountHandle {
    _init: FspInit,
    host: Option<FileSystemHost<TDriveWinFspContext>>,
}

impl WinFspMountHandle {
    pub fn unmount(&mut self) {
        if let Some(mut h) = self.host.take() {
            h.unmount();
            h.stop();
        }
    }
}

impl Drop for WinFspMountHandle {
    fn drop(&mut self) {
        self.unmount();
    }
}

/// Open file or directory handle passed across WinFsp callbacks.
pub struct TDriveHandle {
    path: String,
    is_dir: bool,
    origin: NodeOrigin,
    delete_on_close: Mutex<bool>,
    write_buffer: Mutex<Option<Vec<u8>>>,
    dir_buffer: DirBuffer,
}

pub struct TDriveWinFspContext {
    vfs: Arc<VirtualFs<dyn TelegramBackend>>,
    rt: tokio::runtime::Handle,
}

pub fn mount_vfs(
    drive_letter: &str,
    volume_label: &str,
    vfs: Arc<VirtualFs<dyn TelegramBackend>>,
) -> FsResult<WinFspMountHandle> {
    let init = winfsp::winfsp_init()
        .map_err(|e| FsError::WinFspUnavailable(format!("WinFsp init failed: {e:?}")))?;
    vfs.set_volume_label(volume_label);

    let mut params = VolumeParams::new();
    params.filesystem_name("T-Drive");
    params.sector_size(4096);
    params.sectors_per_allocation_unit(1);
    params.max_component_length(255);
    params.case_sensitive_search(false);
    params.case_preserved_names(true);
    params.unicode_on_disk(true);
    params.persistent_acls(false);
    params.reparse_points(false);
    params.post_cleanup_when_modified_only(true);
    params.um_file_context_is_user_context2(true);

    let ctx = TDriveWinFspContext {
        vfs,
        rt: tokio::runtime::Handle::current(),
    };
    let mut host = FileSystemHost::new(params, ctx)
        .map_err(|e| FsError::WinFspUnavailable(format!("failed to create WinFsp host: {e:?}")))?;
    host.mount(drive_letter)
        .map_err(|e| FsError::Other(format!("failed to mount drive {drive_letter}: {e:?}")))?;
    host.start()
        .map_err(|e| FsError::Other(format!("failed to start WinFsp dispatcher: {e:?}")))?;

    Ok(WinFspMountHandle {
        _init: init,
        host: Some(host),
    })
}

fn map_fs_error(err: FsError) -> FspError {
    match err {
        FsError::NotFound(_) => FspError::NTSTATUS(STATUS_OBJECT_NAME_NOT_FOUND),
        FsError::AlreadyExists(_) => FspError::NTSTATUS(STATUS_OBJECT_NAME_COLLISION),
        FsError::AccessDenied(_) => FspError::NTSTATUS(STATUS_ACCESS_DENIED),
        FsError::Core(tdrive_core::CoreError::InvalidName(_)) => {
            FspError::NTSTATUS(STATUS_OBJECT_NAME_INVALID)
        }
        FsError::Core(tdrive_core::CoreError::NotEmpty(_)) => {
            FspError::NTSTATUS(STATUS_DIRECTORY_NOT_EMPTY)
        }
        FsError::Core(tdrive_core::CoreError::ForeignReadOnly) => {
            FspError::NTSTATUS(STATUS_ACCESS_DENIED)
        }
        _ => FspError::NTSTATUS(STATUS_INVALID_DEVICE_REQUEST),
    }
}

fn unix_to_filetime(unix_secs: i64) -> u64 {
    const EPOCH_DIFF_SECS: i64 = 11_644_473_600;
    unix_secs.saturating_add(EPOCH_DIFF_SECS).max(0) as u64 * 10_000_000
}

fn fill_file_info(attr: &crate::vfs::NodeAttributes, out: &mut FileInfo) {
    out.file_attributes = attr.win_attributes;
    out.file_size = attr.node.size;
    out.allocation_size = attr.node.size.div_ceil(4096) * 4096;
    let ctime = unix_to_filetime(attr.node.created_at);
    let mtime = unix_to_filetime(attr.node.modified_at);
    out.creation_time = ctime;
    out.last_access_time = mtime;
    out.last_write_time = mtime;
    out.change_time = mtime;
    out.index_number = fnv1a_64(&attr.node.id);
}

fn fnv1a_64(input: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in input.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn u16_to_vpath(raw: &U16CStr) -> FspResult<String> {
    let s = raw.to_string_lossy();
    normalize_virtual_path(&s).map_err(|e| map_fs_error(e.into()))
}

impl FileSystemContext for TDriveWinFspContext {
    type FileContext = TDriveHandle;

    fn get_security_by_name(
        &self,
        file_name: &U16CStr,
        _security_descriptor: Option<&mut [c_void]>,
        _reparse_point_resolver: impl FnOnce(&U16CStr) -> Option<FileSecurity>,
    ) -> FspResult<FileSecurity> {
        let path = u16_to_vpath(file_name)?;
        let attr = self.vfs.stat(&path).map_err(map_fs_error)?;
        Ok(FileSecurity {
            reparse: false,
            sz_security_descriptor: 0,
            attributes: attr.win_attributes,
        })
    }

    fn open(
        &self,
        file_name: &U16CStr,
        _create_options: u32,
        _granted_access: FILE_ACCESS_RIGHTS,
        file_info: &mut OpenFileInfo,
    ) -> FspResult<Self::FileContext> {
        let path = u16_to_vpath(file_name)?;
        let attr = self.vfs.stat(&path).map_err(map_fs_error)?;
        fill_file_info(&attr, file_info.as_mut());
        Ok(TDriveHandle {
            path,
            is_dir: attr.node.kind == NodeKind::Directory,
            origin: attr.node.origin,
            delete_on_close: Mutex::new(false),
            write_buffer: Mutex::new(None),
            dir_buffer: DirBuffer::new(),
        })
    }

    fn create(
        &self,
        file_name: &U16CStr,
        create_options: u32,
        _granted_access: FILE_ACCESS_RIGHTS,
        _file_attributes: FILE_FLAGS_AND_ATTRIBUTES,
        _security_descriptor: Option<&[c_void]>,
        _allocation_size: u64,
        _extra_buffer: Option<&[u8]>,
        _extra_buffer_is_reparse_point: bool,
        file_info: &mut OpenFileInfo,
    ) -> FspResult<Self::FileContext> {
        const FILE_DIRECTORY_FILE: u32 = 0x0000_0001;
        let path = u16_to_vpath(file_name)?;
        let is_dir = (create_options & FILE_DIRECTORY_FILE) != 0;
        if is_dir {
            let node = self
                .rt
                .block_on(self.vfs.mkdir(&path))
                .map_err(map_fs_error)?;
            let attr = crate::vfs::NodeAttributes {
                win_attributes: VirtualFs::<dyn TelegramBackend>::win_attributes(&node),
                node,
            };
            fill_file_info(&attr, file_info.as_mut());
            Ok(TDriveHandle {
                path,
                is_dir: true,
                origin: NodeOrigin::Managed,
                delete_on_close: Mutex::new(false),
                write_buffer: Mutex::new(None),
                dir_buffer: DirBuffer::new(),
            })
        } else {
            // Stage empty buffer; actual upload commits on flush/cleanup.
            let node = self
                .rt
                .block_on(self.vfs.put_bytes(&path, &[]))
                .map_err(map_fs_error)?;
            let attr = crate::vfs::NodeAttributes {
                win_attributes: VirtualFs::<dyn TelegramBackend>::win_attributes(&node),
                node,
            };
            fill_file_info(&attr, file_info.as_mut());
            Ok(TDriveHandle {
                path,
                is_dir: false,
                origin: NodeOrigin::Managed,
                delete_on_close: Mutex::new(false),
                write_buffer: Mutex::new(Some(Vec::new())),
                dir_buffer: DirBuffer::new(),
            })
        }
    }

    fn close(&self, _context: Self::FileContext) {}

    fn cleanup(&self, context: &Self::FileContext, _file_name: Option<&U16CStr>, _flags: u32) {
        if let Some(buf) = context.write_buffer.lock().take() {
            let _ = self.rt.block_on(self.vfs.put_bytes(&context.path, &buf));
        }
        if *context.delete_on_close.lock() {
            let _ = self.rt.block_on(self.vfs.delete(&context.path, false));
        }
    }

    fn flush(
        &self,
        context: Option<&Self::FileContext>,
        file_info: &mut FileInfo,
    ) -> FspResult<()> {
        if let Some(ctx) = context {
            if let Some(buf) = ctx.write_buffer.lock().clone() {
                let node = self
                    .rt
                    .block_on(self.vfs.put_bytes(&ctx.path, &buf))
                    .map_err(map_fs_error)?;
                let attr = crate::vfs::NodeAttributes {
                    win_attributes: VirtualFs::<dyn TelegramBackend>::win_attributes(&node),
                    node,
                };
                fill_file_info(&attr, file_info);
                *ctx.write_buffer.lock() = None;
                return Ok(());
            }
            let attr = self.vfs.stat(&ctx.path).map_err(map_fs_error)?;
            fill_file_info(&attr, file_info);
        }
        Ok(())
    }

    fn get_file_info(
        &self,
        context: &Self::FileContext,
        file_info: &mut FileInfo,
    ) -> FspResult<()> {
        let attr = self.vfs.stat(&context.path).map_err(map_fs_error)?;
        fill_file_info(&attr, file_info);
        if let Some(buf) = context.write_buffer.lock().as_ref() {
            file_info.file_size = buf.len() as u64;
            file_info.allocation_size = (buf.len() as u64).div_ceil(4096) * 4096;
        }
        Ok(())
    }

    fn overwrite(
        &self,
        context: &Self::FileContext,
        _file_attributes: FILE_FLAGS_AND_ATTRIBUTES,
        _replace_file_attributes: bool,
        _allocation_size: u64,
        _extra_buffer: Option<&[u8]>,
        file_info: &mut FileInfo,
    ) -> FspResult<()> {
        if context.origin != NodeOrigin::Managed {
            return Err(FspError::NTSTATUS(STATUS_ACCESS_DENIED));
        }
        *context.write_buffer.lock() = Some(Vec::new());
        let attr = self.vfs.stat(&context.path).map_err(map_fs_error)?;
        fill_file_info(&attr, file_info);
        file_info.file_size = 0;
        file_info.allocation_size = 0;
        Ok(())
    }

    fn read(&self, context: &Self::FileContext, buffer: &mut [u8], offset: u64) -> FspResult<u32> {
        if let Some(buf) = context.write_buffer.lock().as_ref() {
            if offset >= buf.len() as u64 {
                return Ok(0);
            }
            let start = offset as usize;
            let n = (buf.len() - start).min(buffer.len());
            buffer[..n].copy_from_slice(&buf[start..start + n]);
            return Ok(n as u32);
        }
        let data = self
            .rt
            .block_on(self.vfs.read_range(&context.path, offset, buffer.len()))
            .map_err(map_fs_error)?;
        let n = data.len().min(buffer.len());
        buffer[..n].copy_from_slice(&data[..n]);
        Ok(n as u32)
    }

    fn write(
        &self,
        context: &Self::FileContext,
        buffer: &[u8],
        offset: u64,
        write_to_eof: bool,
        constrained_io: bool,
        file_info: &mut FileInfo,
    ) -> FspResult<u32> {
        if context.is_dir || context.origin != NodeOrigin::Managed {
            return Err(FspError::NTSTATUS(STATUS_ACCESS_DENIED));
        }
        let mut guard = context.write_buffer.lock();
        if guard.is_none() {
            let existing = self
                .rt
                .block_on(self.vfs.read_all(&context.path))
                .map_err(map_fs_error)?;
            *guard = Some(existing);
        }
        let data = guard.as_mut().unwrap();
        let pos = if write_to_eof {
            data.len()
        } else {
            offset as usize
        };
        if constrained_io {
            if pos >= data.len() {
                return Ok(0);
            }
            let n = (data.len() - pos).min(buffer.len());
            data[pos..pos + n].copy_from_slice(&buffer[..n]);
            file_info.file_size = data.len() as u64;
            return Ok(n as u32);
        }
        if pos + buffer.len() > data.len() {
            data.resize(pos + buffer.len(), 0);
        }
        data[pos..pos + buffer.len()].copy_from_slice(buffer);
        file_info.file_size = data.len() as u64;
        file_info.allocation_size = (data.len() as u64).div_ceil(4096) * 4096;
        Ok(buffer.len() as u32)
    }

    fn set_file_size(
        &self,
        context: &Self::FileContext,
        new_size: u64,
        set_allocation_size: bool,
        file_info: &mut FileInfo,
    ) -> FspResult<()> {
        if context.origin != NodeOrigin::Managed {
            return Err(FspError::NTSTATUS(STATUS_ACCESS_DENIED));
        }
        if !set_allocation_size {
            let mut guard = context.write_buffer.lock();
            if guard.is_none() {
                let existing = self
                    .rt
                    .block_on(self.vfs.read_all(&context.path))
                    .map_err(map_fs_error)?;
                *guard = Some(existing);
            }
            let data = guard.as_mut().unwrap();
            data.resize(new_size as usize, 0);
            file_info.file_size = new_size;
            file_info.allocation_size = new_size.div_ceil(4096) * 4096;
        }
        Ok(())
    }

    fn read_directory(
        &self,
        context: &Self::FileContext,
        _pattern: Option<&U16CStr>,
        marker: DirMarker,
        buffer: &mut [u8],
    ) -> FspResult<u32> {
        if let Ok(lock) = context.dir_buffer.acquire(marker.is_none(), None) {
            let entries = self.vfs.list_dir(&context.path).map_err(map_fs_error)?;
            for entry in entries {
                let mut info = DirInfo::<255>::new();
                info.set_name(&entry.node.name)
                    .map_err(|_| FspError::NTSTATUS(STATUS_OBJECT_NAME_INVALID))?;
                fill_file_info(&entry, info.file_info_mut());
                let _ = lock.write(&mut info);
            }
        }
        Ok(context.dir_buffer.read(marker, buffer))
    }

    fn rename(
        &self,
        _context: &Self::FileContext,
        file_name: &U16CStr,
        new_file_name: &U16CStr,
        replace_if_exists: bool,
    ) -> FspResult<()> {
        let old_p = u16_to_vpath(file_name)?;
        let new_p = u16_to_vpath(new_file_name)?;
        self.rt
            .block_on(self.vfs.rename(&old_p, &new_p, replace_if_exists))
            .map_err(map_fs_error)
    }

    fn set_delete(
        &self,
        context: &Self::FileContext,
        _file_name: &U16CStr,
        delete_file: bool,
    ) -> FspResult<()> {
        if context.origin != NodeOrigin::Managed {
            return Err(FspError::NTSTATUS(STATUS_ACCESS_DENIED));
        }
        *context.delete_on_close.lock() = delete_file;
        Ok(())
    }

    fn get_volume_info(&self, out_volume_info: &mut VolumeInfo) -> FspResult<()> {
        let label = self.vfs.volume_label();
        out_volume_info.set_volume_label(&label);
        out_volume_info.total_size = 1024 * 1024 * 1024 * 1024; // 1 TiB virtual capacity
        let used = self
            .vfs
            .index()
            .compute_usage(self.vfs.cache().max_bytes())
            .map(|u| u.total_logical_bytes)
            .unwrap_or(0);
        out_volume_info.free_size = out_volume_info.total_size.saturating_sub(used);
        Ok(())
    }

    fn set_volume_label(
        &self,
        volume_label: &U16CStr,
        volume_info: &mut VolumeInfo,
    ) -> FspResult<()> {
        self.vfs.set_volume_label(volume_label.to_string_lossy());
        self.get_volume_info(volume_info)
    }
}
