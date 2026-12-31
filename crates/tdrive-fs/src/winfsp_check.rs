use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

/// Pinned official signed WinFsp MSI bundled inside the T-Drive installer.
/// Must match `installer/winfsp-release.json`.
pub const PINNED_WINFSP_VERSION: &str = "2.2.26323";
pub const PINNED_WINFSP_MSI_NAME: &str = "winfsp-2.2.26323.msi";
pub const PINNED_WINFSP_MSI_SHA256: &str =
    "36ce01f9eedbbe6842b7fb4bedc79d7d4f71983e8aceb6877b46a07b331c7e19";
pub const WINFSP_COPYRIGHT: &str =
    "WinFsp - Windows File System Proxy, Copyright (C) Bill Zissimopoulos";
pub const WINFSP_REPO_URL: &str = "https://github.com/winfsp/winfsp";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WinFspStateKind {
    Ready,
    Missing,
    Outdated,
    Broken,
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WinFspStatus {
    pub installed: bool,
    pub platform_supported: bool,
    pub status_kind: WinFspStateKind,
    pub bundled_version: String,
    pub version: Option<String>,
    pub install_dir: Option<String>,
    pub dll_path: Option<String>,
    pub is_outdated: bool,
    pub bundled_msi_available: bool,
    pub message: String,
}

/// Compare dot-separated numeric version strings (e.g. `"2.1.25156"` vs `"2.2.26323"`).
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let parse = |s: &str| -> Vec<u64> {
        s.trim()
            .trim_start_matches(['v', 'V'])
            .split('.')
            .map(|p| {
                p.chars()
                    .take_while(char::is_ascii_digit)
                    .collect::<String>()
                    .parse::<u64>()
                    .unwrap_or(0)
            })
            .collect()
    };
    let va = parse(a);
    let vb = parse(b);
    let len = va.len().max(vb.len());
    for i in 0..len {
        let ai = va.get(i).copied().unwrap_or(0);
        let bi = vb.get(i).copied().unwrap_or(0);
        match ai.cmp(&bi) {
            Ordering::Equal => {}
            ord => return ord,
        }
    }
    Ordering::Equal
}

/// Locate the bundled signed WinFsp MSI installed next to T-Drive (under `prerequisites/`).
pub fn locate_bundled_winfsp_msi() -> Option<std::path::PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("prerequisites").join(PINNED_WINFSP_MSI_NAME));
        candidates.push(
            dir.join("resources")
                .join("prerequisites")
                .join(PINNED_WINFSP_MSI_NAME),
        );
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("prerequisites").join(PINNED_WINFSP_MSI_NAME));
    }
    candidates.into_iter().find(|p| p.is_file())
}

/// Detect whether WinFsp is installed, up to date, broken, or missing on Windows.
/// Never directs users to external download websites; repairs use the bundled MSI.
pub fn check_winfsp() -> WinFspStatus {
    #[cfg(windows)]
    {
        check_winfsp_windows()
    }
    #[cfg(not(windows))]
    {
        WinFspStatus {
            installed: false,
            platform_supported: false,
            status_kind: WinFspStateKind::Unsupported,
            bundled_version: PINNED_WINFSP_VERSION.into(),
            version: None,
            install_dir: None,
            dll_path: None,
            is_outdated: false,
            bundled_msi_available: locate_bundled_winfsp_msi().is_some(),
            message: "WinFsp mounting requires Windows 10/11 x64. Core, sync, encryption, and mock CLI tests run cross-platform.".into(),
        }
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn check_winfsp_windows() -> WinFspStatus {
    use std::path::PathBuf;
    use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    use windows::core::{PCWSTR, w};

    fn read_sz(subkey: PCWSTR, value: PCWSTR) -> Option<String> {
        let mut buf = [0u16; 512];
        let mut size = (buf.len() * std::mem::size_of::<u16>()) as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                subkey,
                value,
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        if status.is_err() {
            return None;
        }
        let u16_len = (size as usize) / 2;
        let trimmed = buf[..u16_len].split(|&c| c == 0).next()?;
        Some(String::from_utf16_lossy(trimmed))
    }

    fn read_dword(subkey: PCWSTR, value: PCWSTR) -> Option<u32> {
        use windows::Win32::System::Registry::RRF_RT_REG_DWORD;
        let mut data = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                subkey,
                value,
                RRF_RT_REG_DWORD,
                None,
                Some((&mut data as *mut u32).cast()),
                Some(&mut size),
            )
        };
        if status.is_err() { None } else { Some(data) }
    }

    fn format_winfsp_reg_version(raw: u32) -> String {
        let major = (raw >> 24) & 0xFF;
        let minor = (raw >> 16) & 0xFF;
        let patch = raw & 0xFFFF;
        format!("{major}.{minor}.{patch}")
    }

    let bundled_msi_available = locate_bundled_winfsp_msi().is_some();
    let subkeys = [w!("SOFTWARE\\WOW6432Node\\WinFsp"), w!("SOFTWARE\\WinFsp")];
    for key in subkeys {
        if let Some(install_dir) = read_sz(key, w!("InstallDir")) {
            let dll =
                PathBuf::from(&install_dir)
                    .join("bin")
                    .join(if cfg!(target_arch = "x86_64") {
                        "winfsp-x64.dll"
                    } else {
                        "winfsp-a64.dll"
                    });
            let dll_exists = dll.exists();
            let version = read_sz(key, w!("Version"))
                .or_else(|| read_dword(key, w!("Version")).map(format_winfsp_reg_version));
            let is_outdated = version
                .as_deref()
                .is_some_and(|v| compare_versions(v, PINNED_WINFSP_VERSION) == Ordering::Less);

            let (status_kind, message) = if !dll_exists {
                (
                    WinFspStateKind::Broken,
                    "WinFsp appears damaged or incomplete. Click Repair to restore it offline from T-Drive's bundled installer.".into(),
                )
            } else if is_outdated {
                (
                    WinFspStateKind::Outdated,
                    format!(
                        "WinFsp {} is older than bundled version {}. Click Repair to upgrade offline.",
                        version.as_deref().unwrap_or("unknown"),
                        PINNED_WINFSP_VERSION
                    ),
                )
            } else {
                (
                    WinFspStateKind::Ready,
                    "WinFsp is installed and ready to mount drives.".into(),
                )
            };

            return WinFspStatus {
                installed: dll_exists,
                platform_supported: true,
                status_kind,
                bundled_version: PINNED_WINFSP_VERSION.into(),
                version,
                install_dir: Some(install_dir),
                dll_path: Some(dll.to_string_lossy().into_owned()),
                is_outdated,
                bundled_msi_available,
                message,
            };
        }
    }

    WinFspStatus {
        installed: false,
        platform_supported: true,
        status_kind: WinFspStateKind::Missing,
        bundled_version: PINNED_WINFSP_VERSION.into(),
        version: None,
        install_dir: None,
        dll_path: None,
        is_outdated: false,
        bundled_msi_available,
        message: "WinFsp is not installed. Click Install / Repair to set it up offline from T-Drive's bundled installer.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_comparison_handles_winfsp_builds() {
        assert_eq!(compare_versions("2.1.25156", "2.2.26323"), Ordering::Less);
        assert_eq!(compare_versions("2.2.26323", "2.2.26323"), Ordering::Equal);
        assert_eq!(compare_versions("2.3.0", "2.2.26323"), Ordering::Greater);
        assert_eq!(compare_versions("v2.2", "2.2.0"), Ordering::Equal);
    }
}
