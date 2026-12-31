use std::path::Path;

use crate::error::{CoreError, CoreResult};

/// Query available free space (in bytes) on the filesystem containing `path`.
pub fn available_disk_space(path: &Path) -> CoreResult<u64> {
    let target = if path.exists() {
        path
    } else {
        path.parent().unwrap_or(path)
    };
    #[cfg(windows)]
    {
        available_disk_space_windows(target)
    }
    #[cfg(unix)]
    {
        available_disk_space_unix(target)
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = target;
        Ok(u64::MAX)
    }
}

/// Fail early with `CoreError::DiskFull` if fewer than `needed_bytes + reserve` are free.
pub fn ensure_disk_space(path: &Path, needed_bytes: u64, reserve_bytes: u64) -> CoreResult<()> {
    let required = needed_bytes.saturating_add(reserve_bytes);
    let available = available_disk_space(path)?;
    if available < required {
        return Err(CoreError::DiskFull {
            needed: required,
            available,
        });
    }
    Ok(())
}

#[cfg(unix)]
#[allow(unsafe_code)]
fn available_disk_space_unix(path: &Path) -> CoreResult<u64> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    let c_path = CString::new(path.as_os_str().as_bytes())
        .map_err(|_| CoreError::InvalidName("path contains NUL byte".into()))?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) };
    if rc != 0 {
        return Err(CoreError::Io(std::io::Error::last_os_error()));
    }
    Ok((stat.f_bavail as u64).saturating_mul(stat.f_frsize as u64))
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn available_disk_space_windows(path: &Path) -> CoreResult<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows::core::PCWSTR;

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut free_available = 0u64;
    // SAFETY: `wide` is NUL-terminated UTF-16 and lives through the call.
    unsafe {
        GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&mut free_available), None, None)
            .map_err(|e| CoreError::Io(std::io::Error::other(e.to_string())))?;
    }
    Ok(free_available)
}
