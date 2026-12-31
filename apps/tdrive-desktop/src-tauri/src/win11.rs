use serde::Serialize;
#[cfg(any(windows, test))]
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
#[cfg(windows)]
use tdrive_fs::PINNED_WINFSP_MSI_SHA256;
use tdrive_fs::{WinFspStatus, check_winfsp, locate_bundled_winfsp_msi};

#[derive(Debug, Clone, Serialize)]
pub struct SystemAppearance {
    pub theme: String,
    pub taskbar_theme: String,
    pub accent_hex: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct WinFspRepairResult {
    pub ok: bool,
    pub status: String,
    pub exit_code: Option<u32>,
    pub log_path: Option<String>,
    pub winfsp: WinFspStatus,
}

/// Detect Windows app theme, taskbar theme (for light/dark tray icons), and accent color.
pub fn detect_system_appearance() -> SystemAppearance {
    #[cfg(windows)]
    {
        detect_system_appearance_windows()
    }
    #[cfg(not(windows))]
    {
        SystemAppearance {
            theme: "light".into(),
            taskbar_theme: "dark".into(),
            accent_hex: "#0F6CBD".into(),
        }
    }
}

/// Locate the bundled signed WinFsp MSI (preferring Tauri resource_dir when available).
pub fn find_bundled_msi(resource_dir: Option<&Path>) -> Option<PathBuf> {
    if let Some(res) = resource_dir {
        let p = res
            .join("prerequisites")
            .join(tdrive_fs::PINNED_WINFSP_MSI_NAME);
        if p.is_file() {
            return Some(p);
        }
    }
    locate_bundled_winfsp_msi()
}

/// Verify SHA-256 of the bundled MSI and install/repair it silently via `msiexec.exe`
/// (requesting a single UAC prompt via `ShellExecuteExW` `"runas"` on Windows).
pub async fn repair_winfsp_from_bundle(resource_dir: Option<PathBuf>) -> WinFspRepairResult {
    #[cfg(not(windows))]
    {
        let _ = resource_dir;
        WinFspRepairResult {
            ok: false,
            status: "unsupported".into(),
            exit_code: None,
            log_path: None,
            winfsp: check_winfsp(),
        }
    }
    #[cfg(windows)]
    {
        tokio::task::spawn_blocking(move || repair_winfsp_windows(resource_dir.as_deref()))
            .await
            .unwrap_or_else(|_| WinFspRepairResult {
                ok: false,
                status: "failed".into(),
                exit_code: None,
                log_path: None,
                winfsp: check_winfsp(),
            })
    }
}

#[cfg(any(windows, test))]
fn verify_msi_sha256(path: &Path, expected_hex: &str) -> std::io::Result<bool> {
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let got = hex::encode(hasher.finalize());
    Ok(got.eq_ignore_ascii_case(expected_hex))
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn detect_system_appearance_windows() -> SystemAppearance {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows::core::{PCWSTR, w};

    fn read_dword(subkey: PCWSTR, value: PCWSTR) -> Option<u32> {
        let mut data = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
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

    let personalize = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let apps_light = read_dword(personalize, w!("AppsUseLightTheme")).unwrap_or(1) != 0;
    let sys_light = read_dword(personalize, w!("SystemUsesLightTheme")).unwrap_or(0) != 0;

    // DWM AccentColor is stored as 0xAABBGGRR.
    let accent_hex = read_dword(w!("Software\\Microsoft\\Windows\\DWM"), w!("AccentColor"))
        .map(|abgr| {
            let r = abgr & 0xFF;
            let g = (abgr >> 8) & 0xFF;
            let b = (abgr >> 16) & 0xFF;
            format!("#{r:02X}{g:02X}{b:02X}")
        })
        .unwrap_or_else(|| "#0F6CBD".into());

    SystemAppearance {
        theme: if apps_light { "light".into() } else { "dark".into() },
        taskbar_theme: if sys_light { "light".into() } else { "dark".into() },
        accent_hex,
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn repair_winfsp_windows(resource_dir: Option<&Path>) -> WinFspRepairResult {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
    use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    use windows::core::{PCWSTR, w};

    fn to_wide(s: impl AsRef<OsStr>) -> Vec<u16> {
        s.as_ref()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    let Some(msi_path) = find_bundled_msi(resource_dir) else {
        return WinFspRepairResult {
            ok: false,
            status: "missing_bundle".into(),
            exit_code: None,
            log_path: None,
            winfsp: check_winfsp(),
        };
    };

    match verify_msi_sha256(&msi_path, PINNED_WINFSP_MSI_SHA256) {
        Ok(true) => {}
        _ => {
            return WinFspRepairResult {
                ok: false,
                status: "hash_mismatch".into(),
                exit_code: None,
                log_path: None,
                winfsp: check_winfsp(),
            };
        }
    }

    let log_path = std::env::temp_dir().join("tdrive-winfsp-repair.log");
    let params = format!(
        "/i \"{}\" /qn /norestart /l*v \"{}\"",
        msi_path.display(),
        log_path.display()
    );
    let params_w = to_wide(&params);
    let file_w = to_wide("msiexec.exe");

    let mut sei = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file_w.as_ptr()),
        lpParameters: PCWSTR(params_w.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };

    let launched = unsafe { ShellExecuteExW(&mut sei) };
    if let Err(err) = launched {
        let cancelled = err.code().0 as u32 == 0x8007_04C7; // ERROR_CANCELLED
        return WinFspRepairResult {
            ok: false,
            status: if cancelled { "cancelled" } else { "failed" }.into(),
            exit_code: Some(err.code().0 as u32),
            log_path: Some(log_path.to_string_lossy().into_owned()),
            winfsp: check_winfsp(),
        };
    }

    let mut code = 1u32;
    if !sei.hProcess.is_invalid() {
        unsafe {
            let _ = WaitForSingleObject(sei.hProcess, INFINITE);
            let _ = GetExitCodeProcess(sei.hProcess, &mut code);
            let _ = CloseHandle(sei.hProcess);
        }
    }

    let (ok, status) = match code {
        0 => (true, "ok"),
        3010 | 1641 => (true, "reboot_required"),
        1602 | 1223 => (false, "cancelled"),
        1618 => (false, "busy"),
        _ => (false, "failed"),
    };

    WinFspRepairResult {
        ok,
        status: status.into(),
        exit_code: Some(code),
        log_path: Some(log_path.to_string_lossy().into_owned()),
        winfsp: check_winfsp(),
    }
}

/// Apply Windows 11 dark-mode DWM title frame hint matching the active UI theme.
pub fn sync_window_dark_mode(window: &tauri::WebviewWindow, dark: bool) {
    #[cfg(windows)]
    #[allow(unsafe_code)]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
        if let Ok(raw) = window.hwnd() {
            let hwnd = HWND(raw.0.cast());
            let val: i32 = i32::from(dark);
            unsafe {
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_USE_IMMERSIVE_DARK_MODE,
                    (&val as *const i32).cast(),
                    std::mem::size_of::<i32>() as u32,
                );
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (window, dark);
    }
}

/// Install an invisible child HWND positioned over our custom Maximize button (`46×40`
/// logical px, second button from the top-right edge) returning `HTMAXBUTTON` on
/// `WM_NCHITTEST` so Windows 11 displays native Snap Layouts on hover.
pub fn setup_snap_layout_support(window: &tauri::WebviewWindow) {
    #[cfg(windows)]
    #[allow(unsafe_code)]
    {
        use std::sync::OnceLock;
        use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
        use windows::Win32::Graphics::Gdi::{GetStockObject, HBRUSH, NULL_BRUSH};
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::UI::HiDpi::GetDpiForWindow;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, GWLP_USERDATA, GetClientRect, GetParent,
            GetWindowLongPtrW, HTMAXBUTTON, IsZoomed, RegisterClassW, SW_SHOW, SWP_ASYNCWINDOWPOS,
            SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowLongPtrW, SetWindowPos, ShowWindow,
            WM_NCHITTEST, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_SIZE, WNDCLASSW, WS_CHILD,
            WS_CLIPSIBLINGS, WS_VISIBLE,
        };
        use windows::core::w;

        const TITLEBAR_HEIGHT_LOGICAL: i32 = 40;
        const BUTTON_WIDTH_LOGICAL: i32 = 46;

        static CLASS_READY: OnceLock<bool> = OnceLock::new();

        unsafe extern "system" fn overlay_proc(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            match msg {
                WM_NCHITTEST => LRESULT(HTMAXBUTTON as isize),
                WM_NCLBUTTONDOWN if wparam.0 == HTMAXBUTTON as usize => LRESULT(0),
                WM_NCLBUTTONUP => {
                    if wparam.0 == HTMAXBUTTON as usize
                        && let Ok(parent) = unsafe { GetParent(hwnd) }
                    {
                        let zoomed = unsafe { IsZoomed(parent).as_bool() };
                        let cmd = if zoomed {
                            windows::Win32::UI::WindowsAndMessaging::SW_RESTORE
                        } else {
                            windows::Win32::UI::WindowsAndMessaging::SW_MAXIMIZE
                        };
                        unsafe {
                            let _ = ShowWindow(parent, cmd);
                        }
                        return LRESULT(0);
                    }
                    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
                }
                _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
            }
        }

        let Ok(raw_hwnd) = window.hwnd() else {
            return;
        };
        let parent = HWND(raw_hwnd.0.cast());

        let ready = *CLASS_READY.get_or_init(|| unsafe {
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            let wc = WNDCLASSW {
                lpfnWndProc: Some(overlay_proc),
                hInstance: hinst.into(),
                hbrBackground: HBRUSH(GetStockObject(NULL_BRUSH).0),
                lpszClassName: w!("TDriveSnapMaxOverlay"),
                ..Default::default()
            };
            RegisterClassW(&wc) != 0
        });
        if !ready {
            return;
        }

        let hinst = unsafe { GetModuleHandleW(None).unwrap_or_default() };
        let overlay = unsafe {
            CreateWindowExW(
                Default::default(),
                w!("TDriveSnapMaxOverlay"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
                0,
                0,
                BUTTON_WIDTH_LOGICAL,
                TITLEBAR_HEIGHT_LOGICAL,
                Some(parent),
                None,
                Some(hinst.into()),
                None,
            )
        };
        let Ok(overlay) = overlay else {
            return;
        };
        unsafe {
            let _ = SetWindowLongPtrW(overlay, GWLP_USERDATA, parent.0 as isize);
            let _ = ShowWindow(overlay, SW_SHOW);
        }

        let reposition = move || unsafe {
            let mut rc = RECT::default();
            if GetClientRect(parent, &mut rc).is_ok() {
                let dpi = GetDpiForWindow(parent).max(96) as i32;
                let bw = (BUTTON_WIDTH_LOGICAL * dpi + 48) / 96;
                let bh = (TITLEBAR_HEIGHT_LOGICAL * dpi + 48) / 96;
                let x = (rc.right - 2 * bw).max(0);
                let _ = SetWindowPos(
                    overlay,
                    Some(HWND::default()),
                    x,
                    0,
                    bw,
                    bh,
                    SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
        };
        reposition();

        let _ = (WM_SIZE, GetWindowLongPtrW);
        let parent_val = parent.0 as isize;
        let overlay_val = overlay.0 as isize;
        window.on_window_event(move |ev| {
            if matches!(
                ev,
                tauri::WindowEvent::Resized(_) | tauri::WindowEvent::ScaleFactorChanged { .. }
            ) {
                unsafe {
                    let p = HWND(parent_val as *mut _);
                    let o = HWND(overlay_val as *mut _);
                    let mut rc = RECT::default();
                    if GetClientRect(p, &mut rc).is_ok() {
                        let dpi = GetDpiForWindow(p).max(96) as i32;
                        let bw = (BUTTON_WIDTH_LOGICAL * dpi + 48) / 96;
                        let bh = (TITLEBAR_HEIGHT_LOGICAL * dpi + 48) / 96;
                        let x = (rc.right - 2 * bw).max(0);
                        let _ = SetWindowPos(
                            o,
                            Some(HWND::default()),
                            x,
                            0,
                            bw,
                            bh,
                            SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                        );
                    }
                }
            }
        });
    }
    #[cfg(not(windows))]
    {
        let _ = window;
    }
}
