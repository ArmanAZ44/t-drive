export type AppLanguage = "en" | "fa";
export type AppTheme = "light" | "dark" | "system";

export type AccountStatus =
  | "disconnected"
  | "connecting"
  | "mounted"
  | "syncing"
  | "locked"
  | "logged_out"
  | "error"
  | { flood_wait: { retry_after_secs: number } };

export interface ProxyInfo {
  mode: "none" | "socks5";
  host?: string;
  port?: number;
  username?: string;
  hasPassword?: boolean;
}

export interface VolumeUsage {
  file_count: number;
  folder_count: number;
  inbox_count: number;
  total_logical_bytes: number;
  total_remote_bytes: number;
  cache_used_bytes: number;
  cache_max_bytes: number;
  active_transfers: number;
  unfinished_uploads: number;
  error_count: number;
}

export interface AccountSummary {
  id: string;
  display_name: string;
  drive_letter: string;
  telegram_user_id?: number;
  username?: string;
  phone_masked?: string;
  is_premium: boolean;
  api_id: number;
  uses_shared_api_credentials: boolean;
  proxy: ProxyInfo;
  cache_dir: string;
  cache_max_bytes: number;
  encryption_enabled: boolean;
  encrypt_filenames: boolean;
  vault_unlocked: boolean;
  auto_mount: boolean;
  allow_inbox_delete: boolean;
  status: AccountStatus;
  last_error?: string;
  usage: VolumeUsage;
}

export interface SavedApiSummary {
  configured: boolean;
  api_id?: number;
  updated_at?: number;
}

export type WinFspStateKind = "ready" | "missing" | "outdated" | "broken" | "unsupported";

export interface WinFspStatus {
  installed: boolean;
  platform_supported: boolean;
  status_kind: WinFspStateKind;
  bundled_version: string;
  version?: string;
  install_dir?: string;
  dll_path?: string;
  is_outdated: boolean;
  bundled_msi_available: boolean;
  message: string;
}

export interface WinFspRepairResult {
  ok: boolean;
  status:
    | "ok"
    | "reboot_required"
    | "cancelled"
    | "busy"
    | "missing_bundle"
    | "hash_mismatch"
    | "failed"
    | "unsupported";
  exit_code?: number;
  log_path?: string;
  winfsp: WinFspStatus;
}

export interface TransferRecord {
  id: string;
  account_id: string;
  account_name: string;
  virtual_path: string;
  kind: "upload" | "download" | "overwrite" | "delete";
  status: "pending" | "running" | "paused" | "waiting_flood" | "retrying" | "completed" | "failed" | "cancelled";
  bytes_done: number;
  bytes_total: number;
  speed_bps: number;
  attempts: number;
  last_error?: string;
  updated_at: number;
}

export interface ErrorLogEntry {
  id: number;
  account_id: string;
  account_name: string;
  timestamp: number;
  operation: string;
  path?: string;
  code: string;
  message: string;
}

export interface WizardState {
  in_progress: boolean;
  is_add_account: boolean;
  current_step: number;
  language: AppLanguage;
  theme: AppTheme;
  proxy_mode: "none" | "socks5";
  proxy_host: string;
  proxy_port: number;
  proxy_username: string;
  use_saved_api_credentials: boolean;
  api_id: string;
  phone_number: string;
  drive_letter: string;
  drive_name: string;
  cache_dir: string;
  cache_max_gb: number;
  enable_encryption: boolean;
  encrypt_filenames: boolean;
  updated_at: number;
}

export interface AppSnapshot {
  is_preview_mode: boolean;
  language: AppLanguage;
  theme: AppTheme;
  system_theme: "light" | "dark";
  taskbar_theme: "light" | "dark";
  system_accent_hex: string;
  start_with_windows: boolean;
  onboarding_completed: boolean;
  saved_api: SavedApiSummary;
  winfsp: WinFspStatus;
  accounts: AccountSummary[];
  transfers: TransferRecord[];
  errors: ErrorLogEntry[];
  wizard: WizardState;
}

export interface ProxyTestResult {
  ok: boolean;
  latency_ms: number;
  target: string;
  message: string;
}
