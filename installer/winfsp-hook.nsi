# T-Drive NSIS Installer Hook — Offline Bundled WinFsp Silent Install & Upgrade
# Uses the installer's existing per-machine UAC elevation (single UAC prompt total).
# Never opens a browser or downloads anything from the internet.

!define WINFSP_MSI_NAME "winfsp-2.2.26323.msi"
!define WINFSP_REQ_MAJOR 2
!define WINFSP_REQ_MINOR 2
!define WINFSP_REQ_BUILD 26323

!macro NSIS_HOOK_POSTINSTALL
  DetailPrint "Checking WinFsp runtime (bundled offline version 2.2.26323)..."

  ; Check both WOW6432Node and native HKLM registry paths
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\WinFsp" "InstallDir"
  StrCmp $0 "" winfsp_check_native winfsp_check_dll

winfsp_check_native:
  ReadRegStr $0 HKLM "SOFTWARE\WinFsp" "InstallDir"
  StrCmp $0 "" winfsp_needs_install winfsp_check_dll

winfsp_check_dll:
  ; Verify the core DLL actually exists (catches broken/partial installs)
  IfFileExists "$0\bin\winfsp-x64.dll" winfsp_check_version winfsp_needs_install

winfsp_check_version:
  ; Compare installed DLL FileVersion against 2.2.26323 using built-in NSIS GetDLLVersion
  GetDLLVersion "$0\bin\winfsp-x64.dll" $R0 $R1
  IntOp $R2 $R0 >> 16     ; major
  IntOp $R3 $R0 & 0xFFFF  ; minor
  IntOp $R4 $R1 >> 16     ; build
  DetailPrint "Detected WinFsp DLL version: $R2.$R3.$R4"

  IntCmp $R2 ${WINFSP_REQ_MAJOR} 0 winfsp_needs_install winfsp_ok
  IntCmp $R3 ${WINFSP_REQ_MINOR} 0 winfsp_needs_install winfsp_ok
  IntCmp $R4 ${WINFSP_REQ_BUILD} winfsp_ok winfsp_needs_install winfsp_ok

winfsp_needs_install:
  IfFileExists "$INSTDIR\prerequisites\${WINFSP_MSI_NAME}" winfsp_run_msi winfsp_bundle_missing

winfsp_run_msi:
  DetailPrint "Installing/upgrading bundled WinFsp silently (offline)..."
  ExecWait '"$SYSDIR\msiexec.exe" /i "$INSTDIR\prerequisites\${WINFSP_MSI_NAME}" /qn /norestart /l*v "$TEMP\tdrive-winfsp-install.log"' $3
  DetailPrint "WinFsp MSI exit code: $3"

  StrCmp $3 "0" winfsp_ok
  StrCmp $3 "3010" winfsp_reboot_required
  StrCmp $3 "1641" winfsp_reboot_required
  StrCmp $3 "1602" winfsp_cancelled
  StrCmp $3 "1223" winfsp_cancelled
  StrCmp $3 "1618" winfsp_busy
  Goto winfsp_failed

winfsp_bundle_missing:
  IfSilent winfsp_done
  StrCmp $LANGUAGE "1065" winfsp_bundle_missing_fa
  MessageBox MB_OK|MB_ICONEXCLAMATION "The bundled WinFsp installer was not found at $INSTDIR\prerequisites\${WINFSP_MSI_NAME}. Please re-run the T-Drive installer."
  Goto winfsp_done
winfsp_bundle_missing_fa:
  MessageBox MB_OK|MB_ICONEXCLAMATION "فایل نصاب داخلی WinFsp یافت نشد ($INSTDIR\prerequisites\${WINFSP_MSI_NAME}). لطفاً نصاب تی‌درایو را دوباره اجرا کنید."
  Goto winfsp_done

winfsp_reboot_required:
  DetailPrint "WinFsp installed successfully; a Windows restart is required to finish setup."
  IfSilent winfsp_done
  StrCmp $LANGUAGE "1065" winfsp_reboot_required_fa
  MessageBox MB_OK|MB_ICONINFORMATION "WinFsp was installed successfully. Please restart Windows to finish setup before mounting drives."
  Goto winfsp_done
winfsp_reboot_required_fa:
  MessageBox MB_OK|MB_ICONINFORMATION "پیش‌نیاز WinFsp با موفقیت نصب شد. برای تکمیل راه‌اندازی و اتصال درایوها، لطفاً ویندوز را یک بار راه‌اندازی مجدد (Restart) کنید."
  Goto winfsp_done

winfsp_cancelled:
  IfSilent winfsp_done
  StrCmp $LANGUAGE "1065" winfsp_cancelled_fa
  MessageBox MB_OK|MB_ICONEXCLAMATION "WinFsp installation was cancelled. You can install or repair it offline anytime inside T-Drive from Setup Step 2 or Settings."
  Goto winfsp_done
winfsp_cancelled_fa:
  MessageBox MB_OK|MB_ICONEXCLAMATION "نصب پیش‌نیاز WinFsp لغو شد. می‌توانید هر زمان داخل برنامه از بخش تنظیمات یا مرحلهٔ ۲ ویزارد با یک کلیک آن را به‌صورت آفلاین نصب یا تعمیر کنید."
  Goto winfsp_done

winfsp_busy:
  IfSilent winfsp_done
  StrCmp $LANGUAGE "1065" winfsp_busy_fa
  MessageBox MB_OK|MB_ICONEXCLAMATION "Another Windows installation is currently in progress. Once it finishes, click Install / Repair WinFsp inside T-Drive."
  Goto winfsp_done
winfsp_busy_fa:
  MessageBox MB_OK|MB_ICONEXCLAMATION "نصب‌کنندهٔ دیگری در ویندوز در حال اجراست. پس از پایان آن، داخل برنامه دکمهٔ نصب/تعمیر WinFsp را بزنید."
  Goto winfsp_done

winfsp_failed:
  IfSilent winfsp_done
  StrCmp $LANGUAGE "1065" winfsp_failed_fa
  MessageBox MB_OK|MB_ICONEXCLAMATION "Offline WinFsp installation failed (exit code $3). Details were saved to $TEMP\tdrive-winfsp-install.log. You can retry offline from inside T-Drive."
  Goto winfsp_done
winfsp_failed_fa:
  MessageBox MB_OK|MB_ICONEXCLAMATION "نصب آفلاین WinFsp با کد خطای $3 ناموفق بود. گزارش فنی در $TEMP\tdrive-winfsp-install.log ذخیره شد. می‌توانید از داخل برنامه دوباره تلاش کنید."
  Goto winfsp_done

winfsp_ok:
  DetailPrint "WinFsp 2.2.26323 or newer is installed and ready."

winfsp_done:
!macroend
