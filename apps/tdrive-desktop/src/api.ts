import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import type {
  AccountSummary,
  AppLanguage,
  AppSnapshot,
  AppTheme,
  ProxyTestResult,
  WinFspRepairResult,
  WinFspStatus,
  WizardState,
} from "./types";

const isTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const PREVIEW_STORAGE_KEY = "tdrive_preview_state_v1";

function createDefaultWizard(lang: AppLanguage = "en", theme: AppTheme = "system"): WizardState {
  return {
    in_progress: false,
    is_add_account: false,
    current_step: 1,
    language: lang,
    theme,
    proxy_mode: "none",
    proxy_host: "",
    proxy_port: 1080,
    proxy_username: "",
    use_saved_api_credentials: false,
    api_id: "",
    phone_number: "",
    drive_letter: "T:",
    drive_name: "Personal",
    cache_dir: "C:\\Users\\Demo\\AppData\\Local\\T-Drive\\accounts\\default\\cache",
    cache_max_gb: 5,
    enable_encryption: false,
    encrypt_filenames: true,
    updated_at: Date.now(),
  };
}

function defaultPreviewSnapshot(): AppSnapshot {
  return {
    is_preview_mode: true,
    language: "en",
    theme: "system",
    system_theme: "light",
    taskbar_theme: "dark",
    system_accent_hex: "#0F6CBD",
    start_with_windows: false,
    onboarding_completed: true,
    saved_api: { configured: true, api_id: 29481024, updated_at: Math.floor(Date.now() / 1000) - 86400 },
    winfsp: {
      installed: false,
      platform_supported: false,
      status_kind: "unsupported",
      bundled_version: "2.2.26323",
      version: undefined,
      install_dir: undefined,
      dll_path: undefined,
      is_outdated: false,
      bundled_msi_available: false,
      message: "Browser preview mode — WinFsp offline install/repair runs in the Windows desktop app.",
    },
    accounts: [
      {
        id: "demo-personal",
        display_name: "Personal",
        drive_letter: "T:",
        telegram_user_id: 10042001,
        username: "arman_personal",
        phone_masked: "+98••••45",
        is_premium: true,
        api_id: 29481024,
        uses_shared_api_credentials: true,
        proxy: { mode: "none" },
        cache_dir: "C:\\Users\\Demo\\AppData\\Local\\T-Drive\\accounts\\demo-personal\\cache",
        cache_max_bytes: 5 * 1024 * 1024 * 1024,
        encryption_enabled: true,
        encrypt_filenames: true,
        vault_unlocked: true,
        auto_mount: true,
        allow_inbox_delete: false,
        status: "mounted",
        usage: {
          file_count: 142,
          folder_count: 18,
          inbox_count: 27,
          total_logical_bytes: 18.4 * 1024 * 1024 * 1024,
          total_remote_bytes: 18.42 * 1024 * 1024 * 1024,
          cache_used_bytes: 1.8 * 1024 * 1024 * 1024,
          cache_max_bytes: 5 * 1024 * 1024 * 1024,
          active_transfers: 1,
          unfinished_uploads: 1,
          error_count: 0,
        },
      },
      {
        id: "demo-work",
        display_name: "Work",
        drive_letter: "U:",
        telegram_user_id: 10042002,
        username: "studio_archive",
        phone_masked: "+98••••89",
        is_premium: false,
        api_id: 29481024,
        uses_shared_api_credentials: true,
        proxy: { mode: "socks5", host: "127.0.0.1", port: 1080, username: "", hasPassword: false },
        cache_dir: "C:\\Users\\Demo\\AppData\\Local\\T-Drive\\accounts\\demo-work\\cache",
        cache_max_bytes: 4 * 1024 * 1024 * 1024,
        encryption_enabled: false,
        encrypt_filenames: false,
        vault_unlocked: false,
        auto_mount: false,
        allow_inbox_delete: false,
        status: { flood_wait: { retry_after_secs: 28 } },
        last_error: "Rate-limited on /Archive/raw_backup.tar; other drives remain unaffected.",
        usage: {
          file_count: 64,
          folder_count: 9,
          inbox_count: 11,
          total_logical_bytes: 6.2 * 1024 * 1024 * 1024,
          total_remote_bytes: 6.2 * 1024 * 1024 * 1024,
          cache_used_bytes: 640 * 1024 * 1024,
          cache_max_bytes: 4 * 1024 * 1024 * 1024,
          active_transfers: 1,
          unfinished_uploads: 0,
          error_count: 1,
        },
      },
    ],
    transfers: [
      {
        id: "tr-1",
        account_id: "demo-personal",
        account_name: "Personal (T:)",
        virtual_path: "/Videos/family_trip_4k.mkv",
        kind: "upload",
        status: "running",
        bytes_done: 1_450_000_000,
        bytes_total: 2_380_000_000,
        speed_bps: 14_200_000,
        attempts: 1,
        updated_at: Math.floor(Date.now() / 1000) - 2,
      },
      {
        id: "tr-2",
        account_id: "demo-work",
        account_name: "Work (U:)",
        virtual_path: "/Archive/raw_backup.tar",
        kind: "download",
        status: "waiting_flood",
        bytes_done: 210_000_000,
        bytes_total: 980_000_000,
        speed_bps: 0,
        attempts: 2,
        last_error: "FLOOD_WAIT_28",
        updated_at: Math.floor(Date.now() / 1000) - 10,
      },
      {
        id: "tr-3",
        account_id: "demo-personal",
        account_name: "Personal (T:)",
        virtual_path: "/Docs/tax_2026.pdf",
        kind: "upload",
        status: "completed",
        bytes_done: 4_120_000,
        bytes_total: 4_120_000,
        speed_bps: 0,
        attempts: 1,
        updated_at: Math.floor(Date.now() / 1000) - 340,
      },
    ],
    errors: [
      {
        id: 1,
        account_id: "demo-work",
        account_name: "Work (U:)",
        timestamp: Math.floor(Date.now() / 1000) - 10,
        operation: "download",
        path: "/Archive/raw_backup.tar",
        code: "FLOOD_WAIT",
        message: "Rate-limited by Telegram; retrying automatically in 28s. Personal (T:) is unaffected.",
      },
    ],
    wizard: createDefaultWizard("en", "system"),
  };
}

function loadPreview(): AppSnapshot {
  try {
    const raw = localStorage.getItem(PREVIEW_STORAGE_KEY);
    if (raw) {
      return JSON.parse(raw) as AppSnapshot;
    }
  } catch {
    // ignore storage errors
  }
  const snap = defaultPreviewSnapshot();
  savePreview(snap);
  return snap;
}

function savePreview(snap: AppSnapshot) {
  try {
    // Never store passwords or codes in preview storage.
    localStorage.setItem(PREVIEW_STORAGE_KEY, JSON.stringify(snap));
  } catch {
    // ignore storage errors
  }
}

export async function fetchSnapshot(): Promise<AppSnapshot> {
  if (isTauri()) {
    return invoke<AppSnapshot>("get_app_snapshot");
  }
  return loadPreview();
}

export async function setPreferences(language: AppLanguage, theme: AppTheme, startWithWindows: boolean): Promise<AppSnapshot> {
  if (isTauri()) {
    return invoke<AppSnapshot>("set_preferences", { language, theme, startWithWindows });
  }
  const snap = loadPreview();
  snap.language = language;
  snap.theme = theme;
  snap.start_with_windows = startWithWindows;
  savePreview(snap);
  return snap;
}

export async function saveWizardState(wizard: WizardState): Promise<void> {
  // Defense-in-depth: strip anything unexpected before persisting.
  const sanitized: WizardState = {
    in_progress: wizard.in_progress,
    is_add_account: wizard.is_add_account,
    current_step: wizard.current_step,
    language: wizard.language,
    theme: wizard.theme,
    proxy_mode: wizard.proxy_mode,
    proxy_host: wizard.proxy_host,
    proxy_port: wizard.proxy_port,
    proxy_username: wizard.proxy_username,
    use_saved_api_credentials: wizard.use_saved_api_credentials,
    api_id: wizard.api_id,
    phone_number: wizard.phone_number,
    drive_letter: wizard.drive_letter,
    drive_name: wizard.drive_name,
    cache_dir: wizard.cache_dir,
    cache_max_gb: wizard.cache_max_gb,
    enable_encryption: wizard.enable_encryption,
    encrypt_filenames: wizard.encrypt_filenames,
    updated_at: Math.floor(Date.now() / 1000),
  };
  if (isTauri()) {
    await invoke("save_wizard_state", { wizard: sanitized });
    return;
  }
  const snap = loadPreview();
  snap.wizard = sanitized;
  savePreview(snap);
}

export async function recheckWinFsp(): Promise<WinFspStatus> {
  if (isTauri()) {
    return invoke<WinFspStatus>("check_winfsp_status");
  }
  return {
    installed: false,
    platform_supported: false,
    status_kind: "unsupported",
    bundled_version: "2.2.26323",
    is_outdated: false,
    bundled_msi_available: false,
    message: "Browser preview mode — WinFsp offline install/repair runs in the Windows desktop app.",
  };
}

export async function repairWinFsp(): Promise<WinFspRepairResult> {
  if (isTauri()) {
    return invoke<WinFspRepairResult>("repair_winfsp");
  }
  return {
    ok: false,
    status: "unsupported",
    winfsp: await recheckWinFsp(),
  };
}

export async function testProxyConnection(params: {
  mode: "none" | "socks5";
  host?: string;
  port?: number;
  username?: string;
  password?: string;
}): Promise<ProxyTestResult> {
  if (isTauri()) {
    return invoke<ProxyTestResult>("test_proxy_connection", { params });
  }
  await new Promise((r) => setTimeout(r, 450));
  if (params.mode === "socks5" && (!params.host || !params.port)) {
    return {
      ok: false,
      latency_ms: 0,
      target: "149.154.167.50:443",
      message: "Enter a SOCKS5 host and port.",
    };
  }
  return {
    ok: true,
    latency_ms: params.mode === "socks5" ? 84 : 52,
    target: "149.154.167.50:443",
    message:
      params.mode === "socks5"
        ? `Simulated SOCKS5 reachability OK (${params.host}:${params.port})`
        : "Simulated direct reachability OK",
  };
}

export async function startLogin(params: {
  apiId: number;
  apiHash: string;
  useSavedApi: boolean;
  phone: string;
  proxyMode: "none" | "socks5";
  proxyHost?: string;
  proxyPort?: number;
  proxyUsername?: string;
  proxyPassword?: string;
}): Promise<{ challengeId: string; phoneMasked: string }> {
  if (isTauri()) {
    return invoke("auth_request_code", { params });
  }
  await new Promise((r) => setTimeout(r, 450));
  return { challengeId: "demo-challenge-1", phoneMasked: params.phone.slice(0, 4) + "••••" + params.phone.slice(-2) };
}

export async function verifyLoginCode(challengeId: string, code: string): Promise<{
  status: "authorized" | "password_required";
  hint?: string;
  user?: { id: number; username?: string; phone_masked?: string; is_premium: boolean };
}> {
  if (isTauri()) {
    return invoke("auth_submit_code", { challengeId, code });
  }
  await new Promise((r) => setTimeout(r, 350));
  if (code.trim() !== "12345") {
    throw new Error("PHONE_CODE_INVALID");
  }
  return { status: "password_required", hint: "tdrive" };
}

export async function verifyTwoFactorPassword(password: string): Promise<{
  id: number;
  username?: string;
  phone_masked?: string;
  is_premium: boolean;
}> {
  if (isTauri()) {
    return invoke("auth_submit_password", { password });
  }
  await new Promise((r) => setTimeout(r, 350));
  if (password !== "tdrive") {
    throw new Error("PASSWORD_HASH_INVALID");
  }
  return { id: Math.floor(20000000 + Math.random() * 900000), username: "new_user", phone_masked: "+98••••12", is_premium: false };
}

export async function finalizeWizardAccount(params: {
  driveLetter: string;
  driveName: string;
  cacheDir: string;
  cacheMaxGb: number;
  enableEncryption: boolean;
  encryptFilenames: boolean;
  passphrase?: string;
  apiId: number;
  apiHash: string;
  useSavedApi: boolean;
  proxyMode: "none" | "socks5";
  proxyHost?: string;
  proxyPort?: number;
  proxyUsername?: string;
  proxyPassword?: string;
  telegramUserId?: number;
  username?: string;
  phoneMasked?: string;
  isPremium?: boolean;
}): Promise<AppSnapshot> {
  if (isTauri()) {
    return invoke<AppSnapshot>("finalize_wizard_account", { params });
  }
  const snap = loadPreview();
  if (snap.accounts.some((a) => a.drive_letter.toUpperCase() === params.driveLetter.toUpperCase())) {
    throw new Error(`Drive ${params.driveLetter} is already assigned.`);
  }
  const id = `acc-${Date.now()}`;
  const newAcc: AccountSummary = {
    id,
    display_name: params.driveName.trim() || "Drive",
    drive_letter: params.driveLetter.toUpperCase(),
    telegram_user_id: params.telegramUserId ?? Math.floor(Math.random() * 1000000),
    username: params.username ?? "telegram_user",
    phone_masked: params.phoneMasked ?? "+98••••00",
    is_premium: Boolean(params.isPremium),
    api_id: params.apiId,
    uses_shared_api_credentials: params.useSavedApi,
    proxy:
      params.proxyMode === "socks5"
        ? { mode: "socks5", host: params.proxyHost, port: params.proxyPort, username: params.proxyUsername }
        : { mode: "none" },
    cache_dir: params.cacheDir,
    cache_max_bytes: Math.max(1, params.cacheMaxGb) * 1024 * 1024 * 1024,
    encryption_enabled: params.enableEncryption,
    encrypt_filenames: params.encryptFilenames,
    vault_unlocked: params.enableEncryption,
    auto_mount: true,
    allow_inbox_delete: false,
    status: "mounted",
    usage: {
      file_count: 0,
      folder_count: 0,
      inbox_count: 4,
      total_logical_bytes: 0,
      total_remote_bytes: 0,
      cache_used_bytes: 0,
      cache_max_bytes: Math.max(1, params.cacheMaxGb) * 1024 * 1024 * 1024,
      active_transfers: 0,
      unfinished_uploads: 0,
      error_count: 0,
    },
  };
  snap.accounts.push(newAcc);
  snap.saved_api = { configured: true, api_id: params.apiId, updated_at: Math.floor(Date.now() / 1000) };
  snap.onboarding_completed = true;
  snap.wizard.in_progress = false;
  savePreview(snap);
  return snap;
}

export async function accountAction(
  accountId: string,
  action: "mount" | "unmount" | "sync" | "rebuild" | "lock" | "logout" | "remove" | "open",
  extra?: { force?: boolean }
): Promise<AppSnapshot> {
  if (isTauri()) {
    return invoke<AppSnapshot>("account_action", { accountId, action, force: extra?.force ?? false });
  }
  const snap = loadPreview();
  const acc = snap.accounts.find((a) => a.id === accountId);
  if (!acc) return snap;
  if (action === "mount") {
    acc.status = "mounted";
    acc.last_error = undefined;
  } else if (action === "unmount") {
    acc.status = "disconnected";
  } else if (action === "sync" || action === "rebuild") {
    acc.status = "mounted";
  } else if (action === "lock") {
    acc.vault_unlocked = false;
    acc.status = "locked";
  } else if (action === "logout") {
    acc.status = "logged_out";
    acc.vault_unlocked = false;
  } else if (action === "remove") {
    snap.accounts = snap.accounts.filter((a) => a.id !== accountId);
    snap.transfers = snap.transfers.filter((t) => t.account_id !== accountId);
  }
  savePreview(snap);
  return snap;
}

export async function renameAccount(accountId: string, newName: string): Promise<AppSnapshot> {
  if (isTauri()) {
    return invoke<AppSnapshot>("rename_account", { accountId, newName });
  }
  const snap = loadPreview();
  const acc = snap.accounts.find((a) => a.id === accountId);
  if (acc) acc.display_name = newName.trim();
  savePreview(snap);
  return snap;
}

export async function changeDriveLetter(accountId: string, newLetter: string): Promise<AppSnapshot> {
  if (isTauri()) {
    return invoke<AppSnapshot>("change_drive_letter", { accountId, newLetter });
  }
  const snap = loadPreview();
  const norm = newLetter.toUpperCase().endsWith(":") ? newLetter.toUpperCase() : `${newLetter.toUpperCase()}:`;
  if (snap.accounts.some((a) => a.id !== accountId && a.drive_letter.toUpperCase() === norm)) {
    throw new Error(`Drive ${norm} is already in use.`);
  }
  const acc = snap.accounts.find((a) => a.id === accountId);
  if (acc) acc.drive_letter = norm;
  savePreview(snap);
  return snap;
}

export async function unlockAccountVault(accountId: string, passphrase: string): Promise<AppSnapshot> {
  if (isTauri()) {
    return invoke<AppSnapshot>("unlock_vault", { accountId, passphrase });
  }
  if (!passphrase || passphrase.length < 4) throw new Error("Incorrect passphrase");
  const snap = loadPreview();
  const acc = snap.accounts.find((a) => a.id === accountId);
  if (acc) {
    acc.vault_unlocked = true;
    acc.status = "mounted";
  }
  savePreview(snap);
  return snap;
}

export async function transferAction(transferId: string, action: "pause" | "resume" | "retry" | "cancel"): Promise<AppSnapshot> {
  if (isTauri()) {
    return invoke<AppSnapshot>("transfer_action", { transferId, action });
  }
  const snap = loadPreview();
  const tr = snap.transfers.find((t) => t.id === transferId);
  if (tr) {
    if (action === "pause") tr.status = "paused";
    if (action === "resume" || action === "retry") tr.status = "running";
    if (action === "cancel") tr.status = "cancelled";
  }
  savePreview(snap);
  return snap;
}

export async function clearErrorLog(): Promise<AppSnapshot> {
  if (isTauri()) {
    return invoke<AppSnapshot>("clear_error_log");
  }
  const snap = loadPreview();
  snap.errors = [];
  snap.accounts.forEach((a) => {
    a.usage.error_count = 0;
  });
  savePreview(snap);
  return snap;
}

export async function clearSavedApiCredentials(): Promise<AppSnapshot> {
  if (isTauri()) {
    return invoke<AppSnapshot>("clear_saved_api_credentials");
  }
  const snap = loadPreview();
  snap.saved_api = { configured: false };
  savePreview(snap);
  return snap;
}

export async function openExternalUrl(url: string): Promise<void> {
  if (isTauri()) {
    await openUrl(url);
  } else {
    window.open(url, "_blank", "noopener,noreferrer");
  }
}

export async function pickDirectory(): Promise<string | null> {
  if (isTauri()) {
    const selected = await openDialog({ directory: true, multiple: false });
    return typeof selected === "string" ? selected : null;
  }
  return "C:\\TDriveCache";
}
