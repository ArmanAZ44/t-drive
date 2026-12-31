use anyhow::{Result, bail};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::sync::Arc;
use tdrive_core::{
    AccountConfig, AccountStatus, AccountStore, AppPaths, EncryptionSettings, ProxyConfig,
    protect_to_base64, validate_api_hash, validate_api_id, validate_drive_letter,
};
use tdrive_fs::{MultiAccountManager, check_winfsp};
use tdrive_telegram::{
    MTPROXY_SUPPORT_NOTE, MockTelegramBackend, format_proxy_redacted, test_connection,
};

#[derive(Parser)]
#[command(
    name = "tdrive",
    version,
    about = "T-Drive — Mount Telegram Saved Messages as a Windows cloud drive (unofficial, GPL-3.0)"
)]
struct Cli {
    /// Override per-user data directory
    #[arg(long)]
    data_dir: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Check WinFsp runtime installation status
    Winfsp,
    /// Manage configured Telegram accounts and drives
    Accounts {
        #[command(subcommand)]
        action: AccountsCmd,
    },
    /// Test direct or SOCKS5 connectivity to Telegram DC2
    Proxy {
        #[command(subcommand)]
        action: ProxyCmd,
    },
    /// Mount an account drive (requires Windows + WinFsp)
    Mount {
        #[arg(long)]
        account: String,
        #[arg(long)]
        drive: Option<String>,
        #[arg(long)]
        mock: bool,
    },
    /// Operate on files in an account (or --mock for offline testing)
    Fs {
        #[arg(long)]
        account: String,
        #[arg(long)]
        mock: bool,
        #[command(subcommand)]
        action: FsCmd,
    },
    /// Run a self-contained end-to-end smoke check using the mock Telegram backend
    SmokeTest,
}

#[derive(Subcommand)]
enum AccountsCmd {
    List,
    Add {
        #[arg(long)]
        name: String,
        #[arg(long)]
        drive: String,
        #[arg(long)]
        api_id: String,
        #[arg(long)]
        api_hash: String,
        #[arg(long)]
        proxy_host: Option<String>,
        #[arg(long)]
        proxy_port: Option<u16>,
        #[arg(long, default_value_t = 5)]
        cache_gb: u64,
    },
    Rename {
        #[arg(long)]
        account: String,
        #[arg(long)]
        name: String,
    },
    SetLetter {
        #[arg(long)]
        account: String,
        #[arg(long)]
        drive: String,
    },
    Logout {
        #[arg(long)]
        account: String,
    },
    Remove {
        #[arg(long)]
        account: String,
        /// Required when unfinished uploads remain in the account queue
        #[arg(long)]
        force: bool,
    },
}

#[derive(Subcommand)]
enum ProxyCmd {
    Test {
        #[arg(long)]
        host: Option<String>,
        #[arg(long)]
        port: Option<u16>,
        #[arg(long)]
        username: Option<String>,
        #[arg(long)]
        password: Option<String>,
        #[arg(long, default_value_t = 10)]
        timeout_secs: u64,
    },
    MtproxyInfo,
}

#[derive(Subcommand)]
enum FsCmd {
    Ls {
        #[arg(default_value = "/")]
        path: String,
    },
    Mkdir {
        path: String,
    },
    Put {
        local: PathBuf,
        remote: String,
    },
    Get {
        remote: String,
        local: PathBuf,
    },
    Rm {
        path: String,
        #[arg(long)]
        confirm_foreign: bool,
    },
    Rebuild,
    Sync,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let cli = Cli::parse();
    let paths = match cli.data_dir {
        Some(dir) => AppPaths::at(dir)?,
        None => AppPaths::default_user_paths()?,
    };
    let store = AccountStore::new(paths);

    match cli.command {
        Commands::Winfsp => {
            let status = check_winfsp();
            println!("{}", serde_json::to_string_pretty(&status)?);
        }
        Commands::Proxy { action } => match action {
            ProxyCmd::Test {
                host,
                port,
                username,
                password,
                timeout_secs,
            } => {
                let res = test_connection(
                    host.as_deref(),
                    port,
                    username.as_deref(),
                    password.as_deref(),
                    timeout_secs,
                )
                .await;
                println!("{}", serde_json::to_string_pretty(&res)?);
                if !res.ok {
                    std::process::exit(1);
                }
            }
            ProxyCmd::MtproxyInfo => {
                println!("{MTPROXY_SUPPORT_NOTE}");
            }
        },
        Commands::Accounts { action } => match action {
            AccountsCmd::List => {
                let state = store.load_state()?;
                if state.accounts.is_empty() {
                    println!("No accounts configured.");
                } else {
                    for a in state.accounts {
                        println!(
                            "{} | {} {} | status={:?} | proxy={} | encrypted={} | api_id={}",
                            a.id,
                            a.drive_letter,
                            a.display_name,
                            a.status,
                            format_proxy_redacted(&a.proxy),
                            a.encryption.enabled,
                            a.api_id
                        );
                    }
                }
            }
            AccountsCmd::Add {
                name,
                drive,
                api_id,
                api_hash,
                proxy_host,
                proxy_port,
                cache_gb,
            } => {
                let id = AccountConfig::new_id();
                let parsed_id = validate_api_id(&api_id)?;
                let parsed_hash = validate_api_hash(&api_hash)?;
                let letter = validate_drive_letter(&drive)?;
                let proxy = match (proxy_host, proxy_port) {
                    (Some(host), Some(port)) => ProxyConfig::Socks5 {
                        host,
                        port,
                        username: None,
                        password_protected: None,
                    },
                    _ => ProxyConfig::None,
                };
                let cfg = AccountConfig {
                    id: id.clone(),
                    display_name: name,
                    drive_letter: letter,
                    telegram_user_id: None,
                    username: None,
                    phone_masked: None,
                    is_premium: false,
                    api_id: parsed_id,
                    api_hash_protected: protect_to_base64(parsed_hash.as_bytes())?,
                    uses_shared_api_credentials: false,
                    proxy,
                    cache_dir: String::new(),
                    cache_max_bytes: cache_gb.max(1) * 1024 * 1024 * 1024,
                    encryption: EncryptionSettings::default(),
                    auto_mount: false,
                    allow_inbox_delete: false,
                    created_at: 0,
                    status: AccountStatus::Disconnected,
                    last_error: None,
                };
                let saved = store.add_account(cfg)?;
                println!("Added account {} on {}", saved.id, saved.drive_letter);
            }
            AccountsCmd::Rename { account, name } => {
                let updated = store.update_account(&account, |a| {
                    a.display_name = name;
                    Ok(())
                })?;
                println!("Renamed {} to '{}'", updated.id, updated.display_name);
            }
            AccountsCmd::SetLetter { account, drive } => {
                let letter = validate_drive_letter(&drive)?;
                let updated = store.update_account(&account, |a| {
                    a.drive_letter = letter;
                    Ok(())
                })?;
                println!(
                    "Updated {} drive letter to {}",
                    updated.id, updated.drive_letter
                );
            }
            AccountsCmd::Logout { account } => {
                store.wipe_account_secrets(&account)?;
                println!("Wiped local secrets for account {account}. Telegram files untouched.");
            }
            AccountsCmd::Remove { account, force } => {
                let db_path = store.paths().account_index_db(&account);
                if db_path.exists() && !force {
                    let idx = tdrive_core::MetadataIndex::open(&db_path)?;
                    let pending = idx.count_unfinished_uploads()?;
                    if pending > 0 {
                        bail!(
                            "Account has {pending} unfinished upload(s). Re-run with --force to remove local data (Telegram files are never deleted)."
                        );
                    }
                }
                store.remove_account_local(&account)?;
                println!(
                    "Removed local data for account {account}. Telegram files were NOT deleted."
                );
            }
        },
        Commands::Mount {
            account,
            drive,
            mock,
        } => {
            let cfg = store.get_account(&account)?;
            let target_drive = drive.unwrap_or_else(|| cfg.drive_letter.clone());
            let mgr = MultiAccountManager::new(store);
            let rt = if mock {
                mgr.connect_with_backend(cfg, Arc::new(MockTelegramBackend::authorized_default()))?
            } else {
                mgr.connect_account(&account).await?
            };
            rt.mount_winfsp(&target_drive)?;
            println!(
                "Mounted {} on {target_drive}. Press Ctrl+C to unmount.",
                rt.config.display_name
            );
            tokio::signal::ctrl_c().await?;
            mgr.disconnect_all().await;
        }
        Commands::Fs {
            account,
            mock,
            action,
        } => {
            let cfg = store.get_account(&account)?;
            let mgr = MultiAccountManager::new(store);
            let rt = if mock {
                mgr.connect_with_backend(cfg, Arc::new(MockTelegramBackend::authorized_default()))?
            } else {
                mgr.connect_account(&account).await?
            };
            match action {
                FsCmd::Ls { path } => {
                    for entry in rt.vfs.list_dir(&path)? {
                        println!(
                            "{:?}\t{}\t{}",
                            entry.node.kind, entry.node.size, entry.node.name
                        );
                    }
                }
                FsCmd::Mkdir { path } => {
                    let node = rt.vfs.mkdir(&path).await?;
                    println!("Created directory {} ({})", path, node.id);
                }
                FsCmd::Put { local, remote } => {
                    let node = rt.vfs.put_file(&remote, &local).await?;
                    println!("Uploaded {} ({} bytes)", remote, node.size);
                }
                FsCmd::Get { remote, local } => {
                    let n = rt.vfs.get_file(&remote, &local).await?;
                    println!("Downloaded {} ({n} bytes)", remote);
                }
                FsCmd::Rm {
                    path,
                    confirm_foreign,
                } => {
                    rt.vfs.delete(&path, confirm_foreign).await?;
                    println!("Deleted {path}");
                }
                FsCmd::Rebuild => {
                    let (managed, inbox) = rt.vfs.rebuild_index().await?;
                    println!("Index rebuilt: {managed} managed items, {inbox} Inbox items.");
                }
                FsCmd::Sync => {
                    let applied = rt.vfs.sync_once().await?;
                    println!("Sync complete: {applied} update(s) applied.");
                }
            }
            mgr.disconnect_all().await;
        }
        Commands::SmokeTest => {
            let tmp_dir = std::env::temp_dir().join(format!("tdrive-smoke-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&tmp_dir);
            let paths = AppPaths::at(tmp_dir.clone())?;
            let smoke_store = AccountStore::new(paths);
            let acc_id = AccountConfig::new_id();
            let cfg = AccountConfig {
                id: acc_id.clone(),
                display_name: "Smoke".into(),
                drive_letter: "T:".into(),
                telegram_user_id: Some(99),
                username: Some("smoke".into()),
                phone_masked: Some("+1••••99".into()),
                is_premium: false,
                api_id: 1,
                api_hash_protected: protect_to_base64(b"0123456789abcdef0123456789abcdef")?,
                uses_shared_api_credentials: false,
                proxy: ProxyConfig::None,
                cache_dir: String::new(),
                cache_max_bytes: 16 * 1024 * 1024,
                encryption: EncryptionSettings::default(),
                auto_mount: false,
                allow_inbox_delete: false,
                created_at: 0,
                status: AccountStatus::Disconnected,
                last_error: None,
            };
            let saved = smoke_store.add_account(cfg)?;
            let mgr = MultiAccountManager::new(smoke_store);
            let mock = Arc::new(MockTelegramBackend::authorized_default());
            mock.seed_foreign_media("existing.pdf", "saved before tdrive", b"PDFDATA".to_vec());
            let rt = mgr.connect_with_backend(saved, mock)?;
            let (_, inbox) = rt.vfs.rebuild_index().await?;
            rt.vfs.mkdir("/Notes").await?;
            rt.vfs
                .put_bytes("/Notes/hello.txt", b"Hello T-Drive!")
                .await?;
            let back = rt.vfs.read_all("/Notes/hello.txt").await?;
            assert_eq!(back, b"Hello T-Drive!");
            mgr.disconnect_all().await;
            let _ = std::fs::remove_dir_all(&tmp_dir);
            println!("Smoke test passed! Inbox={inbox}, round-trip verified.");
        }
    }
    Ok(())
}
