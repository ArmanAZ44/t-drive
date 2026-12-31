use directories::ProjectDirs;
use std::path::{Path, PathBuf};

use crate::error::{CoreError, CoreResult};
use crate::model::{
    AccountConfig, AccountId, AccountStatus, AppState, SavedApiCredentials, WizardState,
};
use crate::secret::{
    SecretString, protect_to_base64, restrict_dir_permissions, restrict_file_permissions,
    shred_secret_file, unprotect_string_from_base64,
};
use crate::validation::{validate_api_hash, validate_drive_letter};

/// Resolves per-user storage paths (never shared system directories).
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub root_dir: PathBuf,
}

impl AppPaths {
    pub fn default_user_paths() -> CoreResult<Self> {
        let proj = ProjectDirs::from("org", "tdrive", "T-Drive")
            .ok_or_else(|| CoreError::Secret("unable to resolve per-user app data dir".into()))?;
        let root_dir = proj.data_local_dir().to_path_buf();
        Self::at(root_dir)
    }

    pub fn at(root_dir: PathBuf) -> CoreResult<Self> {
        std::fs::create_dir_all(&root_dir)?;
        restrict_dir_permissions(&root_dir)?;
        std::fs::create_dir_all(root_dir.join("accounts"))?;
        restrict_dir_permissions(&root_dir.join("accounts"))?;
        Ok(Self { root_dir })
    }

    pub fn app_state_file(&self) -> PathBuf {
        self.root_dir.join("app_state.json")
    }

    pub fn wizard_state_file(&self) -> PathBuf {
        self.root_dir.join("wizard_state.json")
    }

    pub fn account_dir(&self, account_id: &str) -> PathBuf {
        self.root_dir.join("accounts").join(account_id)
    }

    pub fn account_session_file(&self, account_id: &str) -> PathBuf {
        self.account_dir(account_id).join("session.bin")
    }

    pub fn account_index_db(&self, account_id: &str) -> PathBuf {
        self.account_dir(account_id).join("index.sqlite")
    }

    pub fn account_default_cache_dir(&self, account_id: &str) -> PathBuf {
        self.account_dir(account_id).join("cache")
    }

    pub fn account_staging_dir(&self, account_id: &str) -> PathBuf {
        self.account_dir(account_id).join("staging")
    }

    pub fn ensure_account_dirs(&self, account_id: &str) -> CoreResult<()> {
        let base = self.account_dir(account_id);
        for d in [base.clone(), base.join("cache"), base.join("staging")] {
            std::fs::create_dir_all(&d)?;
            restrict_dir_permissions(&d)?;
        }
        Ok(())
    }
}

/// Manages global state, multi-account isolation, saved API credentials, and wizard persistence.
#[derive(Debug, Clone)]
pub struct AccountStore {
    paths: AppPaths,
}

impl AccountStore {
    pub fn new(paths: AppPaths) -> Self {
        Self { paths }
    }

    pub fn paths(&self) -> &AppPaths {
        &self.paths
    }

    pub fn load_state(&self) -> CoreResult<AppState> {
        let path = self.paths.app_state_file();
        if !path.exists() {
            return Ok(AppState {
                version: 1,
                ..Default::default()
            });
        }
        let raw = std::fs::read_to_string(&path)?;
        let state: AppState = serde_json::from_str(&raw)?;
        Ok(state)
    }

    pub fn save_state(&self, state: &AppState) -> CoreResult<()> {
        write_json_atomic(&self.paths.app_state_file(), state)
    }

    pub fn load_wizard_state(&self) -> CoreResult<WizardState> {
        let path = self.paths.wizard_state_file();
        if !path.exists() {
            return Ok(WizardState::default());
        }
        let raw = std::fs::read_to_string(&path)?;
        let state: WizardState = serde_json::from_str(&raw)?;
        Ok(state)
    }

    pub fn save_wizard_state(&self, wizard: &WizardState) -> CoreResult<()> {
        let mut copy = wizard.clone();
        copy.updated_at = chrono::Utc::now().timestamp();
        write_json_atomic(&self.paths.wizard_state_file(), &copy)
    }

    pub fn clear_wizard_state(&self) -> CoreResult<()> {
        let path = self.paths.wizard_state_file();
        if path.exists() {
            std::fs::remove_file(path)?;
        }
        Ok(())
    }

    /// Save default user-provided Telegram API credentials (reused by default for new accounts).
    pub fn save_default_api_credentials(&self, api_id: i32, api_hash: &str) -> CoreResult<()> {
        let normalized_hash = validate_api_hash(api_hash)?;
        let protected = protect_to_base64(normalized_hash.as_bytes())?;
        let mut state = self.load_state()?;
        state.default_api_credentials = Some(SavedApiCredentials {
            api_id,
            api_hash_protected: protected,
            updated_at: chrono::Utc::now().timestamp(),
        });
        self.save_state(&state)
    }

    /// Read and unprotect the saved default API credentials, if any.
    pub fn load_default_api_credentials(&self) -> CoreResult<Option<(i32, SecretString)>> {
        let state = self.load_state()?;
        let Some(creds) = state.default_api_credentials else {
            return Ok(None);
        };
        let hash = unprotect_string_from_base64(&creds.api_hash_protected)?;
        Ok(Some((creds.api_id, hash)))
    }

    /// Check whether a drive letter conflicts with another T-Drive account or system drive.
    pub fn check_drive_letter_available(
        &self,
        letter: &str,
        exclude_account_id: Option<&str>,
    ) -> CoreResult<String> {
        let normalized = validate_drive_letter(letter)?;
        let state = self.load_state()?;
        for acc in &state.accounts {
            if exclude_account_id == Some(acc.id.as_str()) {
                continue;
            }
            if acc.drive_letter.eq_ignore_ascii_case(&normalized) {
                return Err(CoreError::Conflict(format!(
                    "Drive {normalized} is already assigned to account '{}'",
                    acc.display_name
                )));
            }
        }
        Ok(normalized)
    }

    /// Suggest the first free drive letter preferring `T:`, then `U:`..`Z:`, then `S:`..`D:`.
    pub fn suggest_drive_letter(&self) -> CoreResult<String> {
        let state = self.load_state()?;
        let used: Vec<String> = state
            .accounts
            .iter()
            .map(|a| a.drive_letter.to_ascii_uppercase())
            .collect();
        let mut preferred = Vec::new();
        for ch in 'T'..='Z' {
            preferred.push(format!("{ch}:"));
        }
        for ch in ('D'..='S').rev() {
            preferred.push(format!("{ch}:"));
        }
        let os_used = list_os_mounted_drive_letters();
        for cand in preferred {
            if !used.contains(&cand) && !os_used.contains(&cand) {
                return Ok(cand);
            }
        }
        Ok("T:".into())
    }

    /// Register a new isolated account, rejecting duplicate Telegram user IDs and drive conflicts.
    pub fn add_account(&self, mut config: AccountConfig) -> CoreResult<AccountConfig> {
        config.drive_letter = self.check_drive_letter_available(&config.drive_letter, None)?;
        let mut state = self.load_state()?;

        if let Some(tg_id) = config.telegram_user_id
            && let Some(existing) = state
                .accounts
                .iter()
                .find(|a| a.telegram_user_id == Some(tg_id))
        {
            return Err(CoreError::Conflict(format!(
                "This Telegram account is already added as '{}' ({})",
                existing.display_name, existing.drive_letter
            )));
        }

        self.paths.ensure_account_dirs(&config.id)?;
        if config.cache_dir.trim().is_empty() {
            config.cache_dir = self
                .paths
                .account_default_cache_dir(&config.id)
                .to_string_lossy()
                .into_owned();
        }
        state.accounts.push(config.clone());
        state.onboarding_completed = true;
        self.save_state(&state)?;
        Ok(config)
    }

    pub fn update_account<F>(&self, account_id: &str, f: F) -> CoreResult<AccountConfig>
    where
        F: FnOnce(&mut AccountConfig) -> CoreResult<()>,
    {
        let mut state = self.load_state()?;
        let pos = state
            .accounts
            .iter()
            .position(|a| a.id == account_id)
            .ok_or_else(|| CoreError::NotFound(format!("account {account_id}")))?;
        let mut updated = state.accounts[pos].clone();
        f(&mut updated)?;

        // Re-check drive letter uniqueness across all other accounts.
        for (idx, other) in state.accounts.iter().enumerate() {
            if idx != pos
                && other
                    .drive_letter
                    .eq_ignore_ascii_case(&updated.drive_letter)
            {
                return Err(CoreError::Conflict(format!(
                    "Drive {} is already assigned to '{}'",
                    updated.drive_letter, other.display_name
                )));
            }
        }
        // Re-check Telegram user uniqueness.
        if let Some(tg_id) = updated.telegram_user_id {
            for (idx, other) in state.accounts.iter().enumerate() {
                if idx != pos && other.telegram_user_id == Some(tg_id) {
                    return Err(CoreError::Conflict(format!(
                        "This Telegram account is already registered as '{}'",
                        other.display_name
                    )));
                }
            }
        }

        state.accounts[pos] = updated.clone();
        self.save_state(&state)?;
        Ok(updated)
    }

    pub fn get_account(&self, account_id: &str) -> CoreResult<AccountConfig> {
        let state = self.load_state()?;
        state
            .accounts
            .into_iter()
            .find(|a| a.id == account_id)
            .ok_or_else(|| CoreError::NotFound(format!("account {account_id}")))
    }

    pub fn unprotect_account_api_hash(&self, config: &AccountConfig) -> CoreResult<SecretString> {
        unprotect_string_from_base64(&config.api_hash_protected)
    }

    /// Logout: wipe local session file, remembered encryption key, and mark account LoggedOut.
    /// Does NOT delete cached metadata or Telegram cloud files.
    pub fn wipe_account_secrets(&self, account_id: &str) -> CoreResult<()> {
        let session_path = self.paths.account_session_file(account_id);
        let _ = shred_secret_file(&session_path);
        self.update_account(account_id, |acc| {
            acc.encryption.remembered_key_protected = None;
            acc.status = AccountStatus::LoggedOut;
            Ok(())
        })?;
        Ok(())
    }

    /// Remove an account's LOCAL data directory only. Never deletes files on Telegram.
    pub fn remove_account_local(&self, account_id: &str) -> CoreResult<AccountId> {
        let mut state = self.load_state()?;
        let before = state.accounts.len();
        let removed = state.accounts.iter().find(|a| a.id == account_id).cloned();
        state.accounts.retain(|a| a.id != account_id);
        if state.accounts.len() == before {
            return Err(CoreError::NotFound(format!("account {account_id}")));
        }
        self.save_state(&state)?;

        let dir = self.paths.account_dir(account_id);
        let _ = shred_secret_file(&self.paths.account_session_file(account_id));
        if dir.exists() {
            std::fs::remove_dir_all(&dir)?;
        }
        if let Some(acc) = removed {
            let custom_cache = PathBuf::from(&acc.cache_dir);
            if custom_cache.exists() && custom_cache != dir.join("cache") {
                // Only remove cache files owned by T-Drive, never arbitrary user folders.
                if let Ok(entries) = std::fs::read_dir(&custom_cache) {
                    for entry in entries.flatten() {
                        if entry.path().extension().and_then(|e| e.to_str()) == Some("cache") {
                            let _ = std::fs::remove_file(entry.path());
                        }
                    }
                }
            }
        }
        Ok(account_id.to_string())
    }
}

/// Enumerate drive letters currently mounted on Windows. Empty on non-Windows hosts.
pub fn list_os_mounted_drive_letters() -> Vec<String> {
    #[cfg(windows)]
    #[allow(unsafe_code)]
    {
        use windows::Win32::Storage::FileSystem::GetLogicalDrives;
        let mask = unsafe { GetLogicalDrives() };
        let mut out = Vec::new();
        for i in 0..26u32 {
            if (mask & (1u32 << i)) != 0 {
                let ch = (b'A' + i as u8) as char;
                out.push(format!("{ch}:"));
            }
        }
        out
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

fn write_json_atomic<T: serde::Serialize>(path: &Path, value: &T) -> CoreResult<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
        restrict_dir_permissions(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    let json = serde_json::to_string_pretty(value)?;
    std::fs::write(&tmp, json)?;
    restrict_file_permissions(&tmp)?;
    std::fs::rename(&tmp, path)?;
    restrict_file_permissions(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{EncryptionSettings, ProxyConfig};

    fn sample_account(id: &str, name: &str, letter: &str, tg_id: i64) -> AccountConfig {
        AccountConfig {
            id: id.into(),
            display_name: name.into(),
            drive_letter: letter.into(),
            telegram_user_id: Some(tg_id),
            username: Some(name.to_lowercase()),
            phone_masked: Some("+98••••67".into()),
            is_premium: false,
            api_id: 123456,
            api_hash_protected: protect_to_base64(b"0123456789abcdef0123456789abcdef").unwrap(),
            uses_shared_api_credentials: true,
            proxy: ProxyConfig::None,
            cache_dir: String::new(),
            cache_max_bytes: 1024 * 1024 * 1024,
            encryption: EncryptionSettings::default(),
            auto_mount: true,
            allow_inbox_delete: false,
            created_at: 1,
            status: AccountStatus::Disconnected,
            last_error: None,
        }
    }

    #[test]
    fn prevents_duplicate_accounts_and_drive_conflicts() {
        let tmp = tempfile::tempdir().unwrap();
        let store = AccountStore::new(AppPaths::at(tmp.path().to_path_buf()).unwrap());

        store
            .add_account(sample_account("a1", "Personal", "T:", 1001))
            .unwrap();
        // Same drive letter rejected
        assert!(
            store
                .add_account(sample_account("a2", "Work", "T:", 1002))
                .is_err()
        );
        // Same Telegram user ID rejected
        assert!(
            store
                .add_account(sample_account("a3", "Dup", "U:", 1001))
                .is_err()
        );
        // Distinct account and drive letter succeeds
        store
            .add_account(sample_account("a2", "Work", "U:", 1002))
            .unwrap();
        assert_eq!(store.suggest_drive_letter().unwrap(), "V:");
        assert_eq!(store.load_state().unwrap().accounts.len(), 2);

        // Removing account removes local dir only
        store.remove_account_local("a1").unwrap();
        assert!(!store.paths().account_dir("a1").exists());
        assert_eq!(store.load_state().unwrap().accounts.len(), 1);
    }

    #[test]
    fn wizard_state_persists_without_login_secrets() {
        let tmp = tempfile::tempdir().unwrap();
        let store = AccountStore::new(AppPaths::at(tmp.path().to_path_buf()).unwrap());
        let wiz = WizardState {
            in_progress: true,
            current_step: 4,
            api_id: "123456".into(),
            phone_number: "+989120001122".into(),
            ..Default::default()
        };
        store.save_wizard_state(&wiz).unwrap();
        let raw = std::fs::read_to_string(store.paths().wizard_state_file()).unwrap();
        assert!(!raw.contains("login_code"));
        assert!(!raw.contains("password"));
        assert_eq!(store.load_wizard_state().unwrap().current_step, 4);
    }
}
