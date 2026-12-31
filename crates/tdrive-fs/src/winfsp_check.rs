use serde::{Deserialize, Serialize};

pub const WINFSP_DOWNLOAD_URL: &str = "https://winfsp.dev/rel/";
pub const WINFSP_RELEASES_GITHUB_URL: &str = "https://github.com/winfsp/winfsp/releases/latest";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WinFspStatus {
    pub installed: bool,
    pub platform_supported: bool,
    pub version: Option<String>,
    pub install_dir: Option<String>,
    pub dll_path: Option<String>,
    pub download_url: String,
    pub message: String,
}

/// Detect whether WinFsp is installed on Windows via the official registry keys.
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
            version: None,
            install_dir: None,
            dll_path: None,
            download_url: WINFSP_DOWNLOAD_URL.into(),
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
            let version = read_sz(key, w!("Version")).or_else(|| {
                if dll_exists {
                    Some("installed (2.x)".into())
                } else {
                    None
                }
            });
            return WinFspStatus {
                installed: dll_exists,
                platform_supported: true,
                version,
                install_dir: Some(install_dir),
                dll_path: Some(dll.to_string_lossy().into_owned()),
                download_url: WINFSP_DOWNLOAD_URL.into(),
                message: if dll_exists {
                    "WinFsp is installed and ready to mount drives.".into()
                } else {
                    "WinFsp registry entry was found, but winfsp-x64.dll is missing. Reinstall WinFsp.".into()
                },
            };
        }
    }

    WinFspStatus {
        installed: false,
        platform_supported: true,
        version: None,
        install_dir: None,
        dll_path: None,
        download_url: WINFSP_DOWNLOAD_URL.into(),
        message: "WinFsp is not installed. Click Download/Install WinFsp to enable drive mounting."
            .into(),
    }
}
