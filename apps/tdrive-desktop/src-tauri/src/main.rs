#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, State};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_opener::OpenerExt as _;
use tdrive_core::{
    AccountConfig, AccountStatus, AccountStore, AppLanguage, AppPaths, AppTheme,
    EncryptionSettings, ProxyConfig, VolumeUsage, WizardState, mask_phone, protect_to_base64,
    validate_api_hash, validate_api_id, validate_drive_letter, validate_phone_number,
};
use tdrive_fs::{MultiAccountManager, WinFspStatus, check_winfsp};
use tdrive_telegram::{
    GrammersTelegramBackend, LoginChallenge, ProxyTestResult, SignInOutcome, TelegramBackend,
    test_connection,
};
use uuid::Uuid;

mod win11;

struct PendingAuth {
    account_id: String,
    session_path: std::path::PathBuf,
    api_id: i32,
    api_hash_plain: String,
    proxy: ProxyConfig,
    backend: Arc<GrammersTelegramBackend>,
    challenge: Option<LoginChallenge>,
}

struct DesktopState {
    manager: MultiAccountManager,
    pending_auth: tokio::sync::Mutex<Option<PendingAuth>>,
    runtime_errors: Mutex<Vec<String>>,
}

#[derive(Serialize)]
struct SavedApiSummary {
    configured: bool,
    api_id: Option<i32>,
    updated_at: Option<i64>,
}

#[derive(Serialize)]
struct ProxyInfoDto {
    mode: String,
    host: Option<String>,
    port: Option<u16>,
    username: Option<String>,
    #[serde(rename = "hasPassword")]
    has_password: bool,
}

#[derive(Serialize)]
struct AccountSummaryDto {
    id: String,
    display_name: String,
    drive_letter: String,
    telegram_user_id: Option<i64>,
    username: Option<String>,
    phone_masked: Option<String>,
    is_premium: bool,
    api_id: i32,
    uses_shared_api_credentials: bool,
    proxy: ProxyInfoDto,
    cache_dir: String,
    cache_max_bytes: u64,
    encryption_enabled: bool,
    encrypt_filenames: bool,
    vault_unlocked: bool,
    auto_mount: bool,
    allow_inbox_delete: bool,
    status: AccountStatus,
    last_error: Option<String>,
    usage: VolumeUsage,
}

#[derive(Serialize)]
struct TransferDto {
    id: String,
    account_id: String,
    account_name: String,
    virtual_path: String,
    kind: tdrive_core::TransferKind,
    status: &'static str,
    bytes_done: u64,
    bytes_total: u64,
    speed_bps: u64,
    attempts: u32,
    last_error: Option<String>,
    updated_at: i64,
}

#[derive(Serialize)]
struct ErrorLogDto {
    id: i64,
    account_id: String,
    account_name: String,
    timestamp: i64,
    operation: String,
    path: Option<String>,
    code: String,
    message: String,
}

#[derive(Serialize)]
struct AppSnapshot {
    is_preview_mode: bool,
    language: AppLanguage,
    theme: AppTheme,
    system_theme: String,
    taskbar_theme: String,
    system_accent_hex: String,
    start_with_windows: bool,
    onboarding_completed: bool,
    saved_api: SavedApiSummary,
    winfsp: WinFspStatus,
    accounts: Vec<AccountSummaryDto>,
    transfers: Vec<TransferDto>,
    errors: Vec<ErrorLogDto>,
    wizard: WizardState,
}

fn build_snapshot(state: &DesktopState) -> Result<AppSnapshot, String> {
    let store = state.manager.store();
    let app_state = store.load_state().map_err(|e| e.to_string())?;
    let wizard = store.load_wizard_state().map_err(|e| e.to_string())?;
    let winfsp = check_winfsp();

    let mut accounts = Vec::with_capacity(app_state.accounts.len());
    let mut transfers = Vec::new();
    let mut errors = Vec::new();

    for acc in &app_state.accounts {
        let rt = state.manager.get_runtime(&acc.id);
        let usage = if let Some(ref r) = rt {
            r.usage().unwrap_or_default()
        } else {
            let db_path = store.paths().account_index_db(&acc.id);
            if db_path.exists() {
                tdrive_core::MetadataIndex::open(&db_path)
                    .and_then(|idx| idx.compute_usage(acc.cache_max_bytes))
                    .unwrap_or_default()
            } else {
                VolumeUsage {
                    cache_max_bytes: acc.cache_max_bytes,
                    ..Default::default()
                }
            }
        };

        let acc_label = format!("{} ({})", acc.display_name, acc.drive_letter);
        let db_path = store.paths().account_index_db(&acc.id);
        if db_path.exists()
            && let Ok(idx) = tdrive_core::MetadataIndex::open(&db_path)
        {
            if let Ok(list) = idx.list_transfers() {
                for tr in list {
                    transfers.push(TransferDto {
                        id: tr.id,
                        account_id: acc.id.clone(),
                        account_name: acc_label.clone(),
                        virtual_path: tr.virtual_path,
                        kind: tr.kind,
                        status: tr.status.as_db_str(),
                        bytes_done: tr.bytes_done,
                        bytes_total: tr.bytes_total,
                        speed_bps: tr.speed_bps,
                        attempts: tr.attempts,
                        last_error: tr.last_error,
                        updated_at: tr.updated_at,
                    });
                }
            }
            if let Ok(err_list) = idx.list_errors(100) {
                for err in err_list {
                    errors.push(ErrorLogDto {
                        id: err.id,
                        account_id: acc.id.clone(),
                        account_name: acc_label.clone(),
                        timestamp: err.timestamp,
                        operation: err.operation,
                        path: err.path,
                        code: err.code,
                        message: err.message,
                    });
                }
            }
        }

        let proxy = match &acc.proxy {
            ProxyConfig::None => ProxyInfoDto {
                mode: "none".into(),
                host: None,
                port: None,
                username: None,
                has_password: false,
            },
            ProxyConfig::Socks5 {
                host,
                port,
                username,
                password_protected,
            } => ProxyInfoDto {
                mode: "socks5".into(),
                host: Some(host.clone()),
                port: Some(*port),
                username: username.clone(),
                has_password: password_protected.is_some(),
            },
        };

        let vault_unlocked = rt.as_ref().is_some_and(|r| r.vfs.is_vault_unlocked());
        accounts.push(AccountSummaryDto {
            id: acc.id.clone(),
            display_name: acc.display_name.clone(),
            drive_letter: acc.drive_letter.clone(),
            telegram_user_id: acc.telegram_user_id,
            username: acc.username.clone(),
            phone_masked: acc.phone_masked.clone(),
            is_premium: acc.is_premium,
            api_id: acc.api_id,
            uses_shared_api_credentials: acc.uses_shared_api_credentials,
            proxy,
            cache_dir: acc.cache_dir.clone(),
            cache_max_bytes: acc.cache_max_bytes,
            encryption_enabled: acc.encryption.enabled,
            encrypt_filenames: acc.encryption.encrypt_filenames,
            vault_unlocked,
            auto_mount: acc.auto_mount,
            allow_inbox_delete: acc.allow_inbox_delete,
            status: acc.status,
            last_error: acc.last_error.clone(),
            usage,
        });
    }

    transfers.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    errors.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));

    let saved_api = match app_state.default_api_credentials {
        Some(c) => SavedApiSummary {
            configured: true,
            api_id: Some(c.api_id),
            updated_at: Some(c.updated_at),
        },
        None => SavedApiSummary {
            configured: false,
            api_id: None,
            updated_at: None,
        },
    };

    let sys = win11::detect_system_appearance();
    Ok(AppSnapshot {
        is_preview_mode: false,
        language: app_state.language,
        theme: app_state.theme,
        system_theme: sys.theme,
        taskbar_theme: sys.taskbar_theme,
        system_accent_hex: sys.accent_hex,
        start_with_windows: app_state.start_with_windows,
        onboarding_completed: app_state.onboarding_completed,
        saved_api,
        winfsp,
        accounts,
        transfers,
        errors,
        wizard,
    })
}

#[tauri::command]
fn get_app_snapshot(state: State<'_, DesktopState>) -> Result<AppSnapshot, String> {
    build_snapshot(&state)
}

#[tauri::command]
fn set_preferences(
    app: tauri::AppHandle,
    state: State<'_, DesktopState>,
    language: AppLanguage,
    theme: AppTheme,
    start_with_windows: bool,
) -> Result<AppSnapshot, String> {
    let store = state.manager.store();
    let mut app_state = store.load_state().map_err(|e| e.to_string())?;
    app_state.language = language;
    app_state.theme = theme;
    app_state.start_with_windows = start_with_windows;
    store.save_state(&app_state).map_err(|e| e.to_string())?;

    let autostart = app.autolaunch();
    if start_with_windows {
        let _ = autostart.enable();
    } else {
        let _ = autostart.disable();
    }
    if let Some(win) = app.get_webview_window("main") {
        let dark = match theme {
            AppTheme::Dark => true,
            AppTheme::Light => false,
            AppTheme::System => win11::detect_system_appearance().theme == "dark",
        };
        win11::sync_window_dark_mode(&win, dark);
    }
    build_snapshot(&state)
}

#[tauri::command]
fn get_system_appearance() -> win11::SystemAppearance {
    win11::detect_system_appearance()
}

#[tauri::command]
async fn repair_winfsp(app: tauri::AppHandle) -> win11::WinFspRepairResult {
    let resource_dir = app.path().resource_dir().ok();
    win11::repair_winfsp_from_bundle(resource_dir).await
}

#[tauri::command]
fn save_wizard_state(
    state: State<'_, DesktopState>,
    wizard: WizardState,
) -> Result<(), String> {
    state
        .manager
        .store()
        .save_wizard_state(&wizard)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn check_winfsp_status() -> WinFspStatus {
    check_winfsp()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProxyTestParams {
    mode: String,
    host: Option<String>,
    port: Option<u16>,
    username: Option<String>,
    password: Option<String>,
}

#[tauri::command]
async fn test_proxy_connection(params: ProxyTestParams) -> ProxyTestResult {
    if params.mode == "socks5" {
        test_connection(
            params.host.as_deref(),
            params.port,
            params.username.as_deref(),
            params.password.as_deref(),
            10,
        )
        .await
    } else {
        test_connection(None, None, None, None, 10).await
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuthRequestParams {
    api_id: i32,
    api_hash: String,
    use_saved_api: bool,
    phone: String,
    proxy_mode: String,
    proxy_host: Option<String>,
    proxy_port: Option<u16>,
    proxy_username: Option<String>,
    proxy_password: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AuthChallengeDto {
    challenge_id: String,
    phone_masked: String,
}

#[tauri::command]
async fn auth_request_code(
    state: State<'_, DesktopState>,
    params: AuthRequestParams,
) -> Result<AuthChallengeDto, String> {
    let store = state.manager.store();
    let (api_id, api_hash_plain) = if params.use_saved_api {
        let saved = store
            .load_default_api_credentials()
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "No saved default API credentials found.".to_string())?;
        (saved.0, saved.1.expose().to_string())
    } else {
        let id = validate_api_id(&params.api_id.to_string()).map_err(|e| e.to_string())?;
        let hash = validate_api_hash(&params.api_hash).map_err(|e| e.to_string())?;
        (id, hash)
    };
    let phone = validate_phone_number(&params.phone).map_err(|e| e.to_string())?;
    let proxy = build_proxy_config(
        &params.proxy_mode,
        params.proxy_host,
        params.proxy_port,
        params.proxy_username,
        params.proxy_password,
    )?;

    let account_id = Uuid::new_v4().to_string();
    store
        .paths()
        .ensure_account_dirs(&account_id)
        .map_err(|e| e.to_string())?;
    let session_path = store.paths().account_session_file(&account_id);
    let backend = Arc::new(
        GrammersTelegramBackend::connect(session_path.clone(), api_id, &proxy)
            .await
            .map_err(|e| e.to_string())?,
    );
    let challenge = backend
        .request_login_code(&phone, &api_hash_plain)
        .await
        .map_err(|e| e.to_string())?;

    let dto = AuthChallengeDto {
        challenge_id: challenge.id.clone(),
        phone_masked: mask_phone(&phone),
    };
    *state.pending_auth.lock().await = Some(PendingAuth {
        account_id,
        session_path,
        api_id,
        api_hash_plain,
        proxy,
        backend,
        challenge: Some(challenge),
    });
    Ok(dto)
}

#[derive(Serialize)]
struct AuthUserDto {
    id: i64,
    username: Option<String>,
    phone_masked: Option<String>,
    is_premium: bool,
}

#[derive(Serialize)]
struct SubmitCodeDto {
    status: String,
    hint: Option<String>,
    user: Option<AuthUserDto>,
}

#[tauri::command]
async fn auth_submit_code(
    state: State<'_, DesktopState>,
    challenge_id: String,
    code: String,
) -> Result<SubmitCodeDto, String> {
    let guard = state.pending_auth.lock().await;
    let pending = guard
        .as_ref()
        .ok_or_else(|| "No active login request. Send a code first.".to_string())?;
    let challenge = pending
        .challenge
        .as_ref()
        .filter(|c| c.id == challenge_id)
        .ok_or_else(|| "Login challenge expired. Request a new code.".to_string())?;

    match pending
        .backend
        .sign_in(challenge, &code)
        .await
        .map_err(|e| e.code().to_string())?
    {
        SignInOutcome::Authorized(u) => Ok(SubmitCodeDto {
            status: "authorized".into(),
            hint: None,
            user: Some(AuthUserDto {
                id: u.id,
                username: u.username,
                phone_masked: u.phone.as_deref().map(mask_phone),
                is_premium: u.is_premium,
            }),
        }),
        SignInOutcome::PasswordRequired { hint } => Ok(SubmitCodeDto {
            status: "password_required".into(),
            hint,
            user: None,
        }),
    }
}

#[tauri::command]
async fn auth_submit_password(
    state: State<'_, DesktopState>,
    password: String,
) -> Result<AuthUserDto, String> {
    let guard = state.pending_auth.lock().await;
    let pending = guard
        .as_ref()
        .ok_or_else(|| "No active 2FA session.".to_string())?;
    let user = pending
        .backend
        .check_password(&password)
        .await
        .map_err(|e| e.code().to_string())?;
    Ok(AuthUserDto {
        id: user.id,
        username: user.username,
        phone_masked: user.phone.as_deref().map(mask_phone),
        is_premium: user.is_premium,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FinalizeWizardParams {
    drive_letter: String,
    drive_name: String,
    cache_dir: String,
    cache_max_gb: u64,
    enable_encryption: bool,
    encrypt_filenames: bool,
    passphrase: Option<String>,
    api_id: i32,
    api_hash: String,
    use_saved_api: bool,
    proxy_mode: String,
    proxy_host: Option<String>,
    proxy_port: Option<u16>,
    proxy_username: Option<String>,
    proxy_password: Option<String>,
    telegram_user_id: Option<i64>,
    username: Option<String>,
    phone_masked: Option<String>,
    is_premium: Option<bool>,
}

#[tauri::command]
async fn finalize_wizard_account(
    state: State<'_, DesktopState>,
    params: FinalizeWizardParams,
) -> Result<AppSnapshot, String> {
    let store = state.manager.store();
    let letter = validate_drive_letter(&params.drive_letter).map_err(|e| e.to_string())?;
    let pending = state.pending_auth.lock().await.take();

    let (acc_id, api_id, api_hash_plain, proxy, _session_path, connected_backend) =
        if let Some(p) = pending {
            (
                p.account_id,
                p.api_id,
                p.api_hash_plain,
                p.proxy,
                Some(p.session_path),
                Some(p.backend),
            )
        } else {
            let (id, hash) = if params.use_saved_api {
                let s = store
                    .load_default_api_credentials()
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| "Saved API credentials missing.".to_string())?;
                (s.0, s.1.expose().to_string())
            } else {
                (
                    params.api_id,
                    validate_api_hash(&params.api_hash).map_err(|e| e.to_string())?,
                )
            };
            let px = build_proxy_config(
                &params.proxy_mode,
                params.proxy_host,
                params.proxy_port,
                params.proxy_username,
                params.proxy_password,
            )?;
            (AccountConfig::new_id(), id, hash, px, None, None)
        };

    // Save default API credentials for reuse on subsequent accounts if none exist yet.
    if store
        .load_default_api_credentials()
        .map_err(|e| e.to_string())?
        .is_none()
    {
        store
            .save_default_api_credentials(api_id, &api_hash_plain)
            .map_err(|e| e.to_string())?;
    }

    let cache_dir = if params.cache_dir.trim().is_empty() {
        store
            .paths()
            .account_default_cache_dir(&acc_id)
            .to_string_lossy()
            .to_string()
    } else {
        params.cache_dir.trim().to_string()
    };
    let api_hash_protected = protect_to_base64(api_hash_plain.as_bytes()).map_err(|e| e.to_string())?;
    let cfg = AccountConfig {
        id: acc_id.clone(),
        display_name: params.drive_name.trim().to_string(),
        drive_letter: letter.clone(),
        telegram_user_id: params.telegram_user_id,
        username: params.username,
        phone_masked: params.phone_masked,
        is_premium: params.is_premium.unwrap_or(false),
        api_id,
        api_hash_protected,
        uses_shared_api_credentials: params.use_saved_api,
        proxy,
        cache_dir,
        cache_max_bytes: params.cache_max_gb.max(1) * 1024 * 1024 * 1024,
        encryption: EncryptionSettings {
            enabled: params.enable_encryption,
            encrypt_filenames: params.encrypt_filenames,
            header_json: None,
            remembered_key_protected: None,
        },
        auto_mount: true,
        allow_inbox_delete: false,
        created_at: chrono::Utc::now().timestamp(),
        status: AccountStatus::Connecting,
        last_error: None,
    };
    let saved_cfg = store.add_account(cfg).map_err(|e| e.to_string())?;
    let _ = store.clear_wizard_state();

    if let Some(backend) = connected_backend {
        let rt = state
            .manager
            .connect_with_backend(saved_cfg.clone(), backend)
            .map_err(|e| e.to_string())?;
        if params.enable_encryption
            && let Some(ref pw) = params.passphrase
        {
            let hdr = rt
                .vfs
                .init_encryption(pw, params.encrypt_filenames)
                .await
                .map_err(|e| e.to_string())?;
            let hdr_json = serde_json::to_string(&hdr).map_err(|e| e.to_string())?;
            let _ = store.update_account(&acc_id, |a| {
                a.encryption.header_json = Some(hdr_json);
                Ok(())
            });
        }
        let _ = rt.vfs.rebuild_index().await;
        if check_winfsp().installed {
            match rt.mount_winfsp(&letter) {
                Ok(()) => {
                    rt.start_sync_loop(60);
                    let _ = store.update_account(&acc_id, |a| {
                        a.status = AccountStatus::Mounted;
                        Ok(())
                    });
                }
                Err(e) => {
                    let _ = store.update_account(&acc_id, |a| {
                        a.status = AccountStatus::Error;
                        a.last_error = Some(e.to_string());
                        Ok(())
                    });
                }
            }
        } else {
            let _ = store.update_account(&acc_id, |a| {
                a.status = AccountStatus::Disconnected;
                Ok(())
            });
        }
    }

    build_snapshot(&state)
}

#[tauri::command]
async fn account_action(
    app: tauri::AppHandle,
    state: State<'_, DesktopState>,
    account_id: String,
    action: String,
    force: bool,
) -> Result<AppSnapshot, String> {
    let store = state.manager.store();
    match action.as_str() {
        "mount" => {
            let cfg = store.get_account(&account_id).map_err(|e| e.to_string())?;
            let rt = state
                .manager
                .connect_account(&account_id)
                .await
                .map_err(|e| e.to_string())?;
            rt.mount_winfsp(&cfg.drive_letter).map_err(|e| e.to_string())?;
            rt.start_sync_loop(60);
            store
                .update_account(&account_id, |a| {
                    a.status = AccountStatus::Mounted;
                    a.last_error = None;
                    Ok(())
                })
                .map_err(|e| e.to_string())?;
        }
        "unmount" => {
            state.manager.disconnect_account(&account_id).await;
        }
        "open" => {
            let cfg = store.get_account(&account_id).map_err(|e| e.to_string())?;
            let path = format!("{}\\", cfg.drive_letter);
            let _ = app.opener().open_path(path, None::<&str>);
        }
        "sync" => {
            let rt = state
                .manager
                .connect_account(&account_id)
                .await
                .map_err(|e| e.to_string())?;
            rt.vfs.sync_once().await.map_err(|e| e.to_string())?;
        }
        "rebuild" => {
            let rt = state
                .manager
                .connect_account(&account_id)
                .await
                .map_err(|e| e.to_string())?;
            rt.vfs.rebuild_index().await.map_err(|e| e.to_string())?;
        }
        "lock" => {
            if let Some(rt) = state.manager.get_runtime(&account_id) {
                rt.vfs.lock_vault();
            }
            store
                .update_account(&account_id, |a| {
                    a.status = AccountStatus::Locked;
                    Ok(())
                })
                .map_err(|e| e.to_string())?;
        }
        "logout" => {
            if let Some(rt) = state.manager.get_runtime(&account_id) {
                let _ = rt.vfs.backend().sign_out().await;
            }
            state.manager.disconnect_account(&account_id).await;
            store
                .wipe_account_secrets(&account_id)
                .map_err(|e| e.to_string())?;
        }
        "remove" => {
            let db_path = store.paths().account_index_db(&account_id);
            if db_path.exists() && !force {
                let idx = tdrive_core::MetadataIndex::open(&db_path).map_err(|e| e.to_string())?;
                let pending = idx.count_unfinished_uploads().map_err(|e| e.to_string())?;
                if pending > 0 {
                    return Err(format!("Account has {pending} unfinished upload(s)."));
                }
            }
            state.manager.disconnect_account(&account_id).await;
            store
                .remove_account_local(&account_id)
                .map_err(|e| e.to_string())?;
        }
        _ => return Err(format!("Unknown action: {action}")),
    }
    build_snapshot(&state)
}

#[tauri::command]
fn rename_account(
    state: State<'_, DesktopState>,
    account_id: String,
    new_name: String,
) -> Result<AppSnapshot, String> {
    state
        .manager
        .store()
        .update_account(&account_id, |a| {
            a.display_name = new_name.trim().to_string();
            Ok(())
        })
        .map_err(|e| e.to_string())?;
    build_snapshot(&state)
}

#[tauri::command]
fn change_drive_letter(
    state: State<'_, DesktopState>,
    account_id: String,
    new_letter: String,
) -> Result<AppSnapshot, String> {
    let valid = validate_drive_letter(&new_letter).map_err(|e| e.to_string())?;
    state
        .manager
        .store()
        .update_account(&account_id, |a| {
            a.drive_letter = valid;
            Ok(())
        })
        .map_err(|e| e.to_string())?;
    build_snapshot(&state)
}

#[tauri::command]
fn unlock_vault(
    state: State<'_, DesktopState>,
    account_id: String,
    passphrase: String,
) -> Result<AppSnapshot, String> {
    let rt = state
        .manager
        .get_runtime(&account_id)
        .ok_or_else(|| "Mount or connect the account before unlocking the vault.".to_string())?;
    rt.vfs.unlock_vault(&passphrase).map_err(|e| e.to_string())?;
    state
        .manager
        .store()
        .update_account(&account_id, |a| {
            a.status = AccountStatus::Mounted;
            Ok(())
        })
        .map_err(|e| e.to_string())?;
    build_snapshot(&state)
}

#[tauri::command]
fn transfer_action(
    state: State<'_, DesktopState>,
    transfer_id: String,
    action: String,
) -> Result<AppSnapshot, String> {
    let store = state.manager.store();
    let app_state = store.load_state().map_err(|e| e.to_string())?;
    for acc in app_state.accounts {
        let db_path = store.paths().account_index_db(&acc.id);
        if !db_path.exists() {
            continue;
        }
        if let Ok(idx) = tdrive_core::MetadataIndex::open(&db_path) {
            let mgr = tdrive_core::TransferManager::new(acc.id, idx);
            let res = match action.as_str() {
                "pause" => mgr.pause(&transfer_id),
                "resume" => mgr.resume(&transfer_id),
                "retry" => mgr.retry(&transfer_id),
                "cancel" => mgr.cancel(&transfer_id),
                _ => return Err("Unknown transfer action".into()),
            };
            if res.is_ok() {
                break;
            }
        }
    }
    build_snapshot(&state)
}

#[tauri::command]
fn clear_error_log(state: State<'_, DesktopState>) -> Result<AppSnapshot, String> {
    let store = state.manager.store();
    let app_state = store.load_state().map_err(|e| e.to_string())?;
    for acc in app_state.accounts {
        let db_path = store.paths().account_index_db(&acc.id);
        if db_path.exists()
            && let Ok(idx) = tdrive_core::MetadataIndex::open(&db_path)
        {
            let _ = idx.clear_errors();
        }
    }
    state.runtime_errors.lock().clear();
    build_snapshot(&state)
}

#[tauri::command]
fn clear_saved_api_credentials(state: State<'_, DesktopState>) -> Result<AppSnapshot, String> {
    let store = state.manager.store();
    let mut app_state = store.load_state().map_err(|e| e.to_string())?;
    app_state.default_api_credentials = None;
    store.save_state(&app_state).map_err(|e| e.to_string())?;
    build_snapshot(&state)
}

fn build_proxy_config(
    mode: &str,
    host: Option<String>,
    port: Option<u16>,
    username: Option<String>,
    password: Option<String>,
) -> Result<ProxyConfig, String> {
    if mode != "socks5" {
        return Ok(ProxyConfig::None);
    }
    let h = host
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "SOCKS5 host is required.".to_string())?;
    let p = port.filter(|&n| n > 0).ok_or_else(|| "SOCKS5 port is required.".to_string())?;
    let password_protected = match password.filter(|pw| !pw.is_empty()) {
        Some(pw) => Some(protect_to_base64(pw.as_bytes()).map_err(|e| e.to_string())?),
        None => None,
    };
    Ok(ProxyConfig::Socks5 {
        host: h,
        port: p,
        username: username.filter(|u| !u.is_empty()),
        password_protected,
    })
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let paths = AppPaths::default_user_paths().expect("failed to resolve per-user data directory");
    let store = AccountStore::new(paths);
    if let Ok(app_state) = store.load_state() {
        for acc in &app_state.accounts {
            let _ = tdrive_fs::sweep_orphan_spools(&store.paths().account_staging_dir(&acc.id));
        }
    }
    let state = DesktopState {
        manager: MultiAccountManager::new(store),
        pending_auth: tokio::sync::Mutex::new(None),
        runtime_errors: Mutex::new(Vec::new()),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.show();
                let _ = win.set_focus();
            }
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(state)
        .setup(|app| {
            let show_item = MenuItem::with_id(app, "show", "Open T-Drive", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit T-Drive", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            let sys = win11::detect_system_appearance();
            if let Some(win) = app.get_webview_window("main") {
                win11::sync_window_dark_mode(&win, sys.theme == "dark");
                win11::setup_snap_layout_support(&win);
            }

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("T-Drive — Telegram Cloud Drive");
            let tray_bytes: &[u8] = if sys.taskbar_theme == "light" {
                include_bytes!("../icons/tray-light.png")
            } else {
                include_bytes!("../icons/tray-dark.png")
            };
            if let Ok(tray_img) = tauri::image::Image::from_bytes(tray_bytes) {
                tray_builder = tray_builder.icon(tray_img);
            } else if let Some(default_icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(default_icon.clone());
            }
            let _tray = tray_builder
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                    "quit" => {
                        let st = app.state::<DesktopState>();
                        tauri::async_runtime::block_on(st.manager.disconnect_all());
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        ..
                    } = event
                        && let Some(win) = tray.app_handle().get_webview_window("main")
                    {
                        let _ = win.show();
                        let _ = win.set_focus();
                    }
                })
                .build(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_app_snapshot,
            set_preferences,
            get_system_appearance,
            repair_winfsp,
            save_wizard_state,
            check_winfsp_status,
            test_proxy_connection,
            auth_request_code,
            auth_submit_code,
            auth_submit_password,
            finalize_wizard_account,
            account_action,
            rename_account,
            change_drive_letter,
            unlock_vault,
            transfer_action,
            clear_error_log,
            clear_saved_api_credentials,
        ])
        .run(tauri::generate_context!())
        .expect("error while running T-Drive desktop application");
}
