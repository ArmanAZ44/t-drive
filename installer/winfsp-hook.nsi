# T-Drive NSIS Installer Hook — WinFsp dependency check & guidance
# Included by Tauri's NSIS bundler via src-tauri/tauri.conf.json bundle.windows.nsis.installerHooks

!macro NSIS_HOOK_POSTINSTALL
  DetailPrint "Checking for WinFsp runtime..."
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\WinFsp" "InstallDir"
  StrCmp $0 "" 0 winfsp_found
  ReadRegStr $0 HKLM "SOFTWARE\WinFsp" "InstallDir"
  StrCmp $0 "" winfsp_missing winfsp_found

winfsp_missing:
  MessageBox MB_YESNO|MB_ICONINFORMATION \
    "T-Drive requires WinFsp (Windows File System Proxy) to mount Telegram Saved Messages as a Windows drive letter.$\r$\n$\r$\nWinFsp is not currently installed. Would you like to open the official WinFsp download page (https://winfsp.dev/rel/) now?$\r$\n$\r$\nYou can also install it later directly from Step 2 of the T-Drive setup wizard." \
    IDYES open_winfsp IDNO skip_winfsp

open_winfsp:
  ExecShell "open" "https://winfsp.dev/rel/"

skip_winfsp:
  DetailPrint "WinFsp not installed yet; T-Drive setup wizard will assist on first launch."
  Goto winfsp_done

winfsp_found:
  DetailPrint "WinFsp found at $0"

winfsp_done:
!macroend
