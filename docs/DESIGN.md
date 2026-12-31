# T-Drive Design Document

**Status:** Approved for implementation (v1.0.0 architecture)  
**License:** GPL-3.0-or-later  
**Target:** Windows 10/11 x64 (portable core/telegram/cli tested on Linux and Windows)

> **Unofficial application:** T-Drive is an independent open-source project and is not affiliated with, endorsed by, or sponsored by Telegram. Saved Messages is not a guaranteed backup service, and automated/heavy API use carries account restriction risks under Telegram's Terms of Service.

## 1. Goals & Non-Goals

**Goals**
- Mount each user's own Telegram Saved Messages as a Windows drive letter (default `T:`) using WinFsp (`winfsp` crate `0.13.3+winfsp-2.1`).
- Support multiple Telegram accounts simultaneously, each with its own drive letter, volume name, isolated session, SQLite index, LRU cache, transfer queue, proxy, and encryption settings.
- Ship with **zero built-in Telegram API credentials** and zero CI-injected API secrets. Every user supplies their own `api_id` and `api_hash` via an illustrated setup wizard (reusable by default when adding more accounts).
- Full bilingual UI in **English (LTR)** and **Persian (RTL, Vazirmatn font)** with light and dark themes, modern Windows 11 styling, keyboard accessibility, and strict mixed-direction isolation (`unicode-bidi: isolate`) for numbers, paths, phone numbers, and API credentials.
- Crash-safe, multi-user-safe, DPAPI-protected local storage with optional end-to-end client-side encryption supporting O(1) random-access range reads.
- Clean open-source release artifacts: installer handling WinFsp, GitHub Actions CI/CD, SHA-256 checksums, bilingual documentation, security/contributing policies, and issue templates.

**Non-Goals**
- Using the Telegram Bot API (MTProto user accounts only via `grammers-client` from Codeberg).
- Embedding telemetry, analytics, auto-updaters calling external servers, or shared server backends.
- Modifying or deleting Saved Messages that T-Drive did not create unless the user explicitly enables deletion of an Inbox item.
- Native MTProxy protocol obfuscation inside v1 (evaluated in `docs/MTPROXY_EVALUATION.md`; SOCKS5 proxy is built in and covers local MTProxy/Xray bridges).

## 2. Verified Dependency Versions (December 2026)

| Component | Source / Version | Notes |
| --- | --- | --- |
| Rust toolchain | Stable (`edition = "2024"`, verified on `rustc 1.100.0`) | Workspace resolver 3 |
| `grammers-client` / `grammers-mtsender` / `grammers-session` | `https://codeberg.org/Lonami/grammers` rev `e6d80fc016a5808ee30f47ce33cf75a009a45afd` (`0.12.0`) | `proxy` feature enables `socks5://` via `tokio-socks` |
| `winfsp` | `0.13.3+winfsp-2.1` (LGPL-3.0-only) | Windows-only dependency with `delayload` + `system` |
| `rusqlite` | `0.44.0` (bundled SQLite, WAL mode) | Metadata index, transfer queue, error log |
| `argon2` / `chacha20poly1305` / `zeroize` / `sha2` | `0.6.0` / `0.11.0` / `1.9.2` / `0.11.3` | Optional client-side E2EE |
| `tauri` / `tauri-build` | `2.13.1` / `2.8.1` | Desktop shell, tray, IPC |
| React / Vite / TypeScript | `19.3.1` / `8.4.6` / `7.1.2` | Bilingual RTL/LTR UI |

## 3. Workspace Architecture

```text
t-drive/
├── crates/
│   ├── tdrive-core/       # Domain types, SQLite WAL index, caption tags, cache, queue, crypto, DPAPI, accounts, wizard state
│   ├── tdrive-telegram/   # TelegramBackend trait, MockTelegramBackend (fault injection), GrammersTelegramBackend
│   ├── tdrive-fs/         # Platform-neutral VirtualFs engine, Explorer guard, AccountRuntime isolation, WinFsp adapter
│   └── tdrive-cli/        # Headless CLI binary (tdrive) for auth, mount, fs ops, sync, cache, transfers, encryption
├── apps/
│   └── tdrive-desktop/    # Tauri 2 (src-tauri/) + React/Vite UI (src/) + Vazirmatn & tutorial SVG assets
├── installer/             # NSIS / WiX hooks and WinFsp dependency detection/installation scripts
├── docs/                  # Bilingual docs, MTProxy evaluation, Explorer/AV guide, architecture diagrams
└── .github/               # CI workflows, tagged release workflow, issue templates
```

Dependency direction:
`tdrive-desktop` / `tdrive-cli` -> `tdrive-fs` -> (`tdrive-core`, `tdrive-telegram`) -> `tdrive-core`.

Each account runs inside its own isolated `AccountRuntime` with dedicated directories under `%LOCALAPPDATA%\T-Drive\accounts\<account-uuid>\`:
- `session.bin` (DPAPI-protected MTProto auth keys, DCs, cached self peer, updates state)
- `index.sqlite` (WAL mode: nodes, chunks, transfers, error_log, sync_state)
- `cache/` (LRU block/file cache bounded by per-account `cache_max_bytes`)
- `staging/` (resumable upload spools)
- `config.json` (account metadata, proxy settings with DPAPI-protected password, encryption header)

Global settings under `%LOCALAPPDATA%\T-Drive\`:
- `app_state.json` (language, theme, start-with-Windows, account list, default saved API credentials with DPAPI-protected `api_hash`)
- `wizard_state.json` (persisted setup wizard step & non-sensitive inputs; **never** stores login codes or 2FA passwords)

## 4. Storage Format & Data Safety

### 4.1 Caption JSON Tag (`tdrive:v1:`)
Every T-Drive-created message carries a compact versioned JSON tag prefixed with `tdrive:v1:` so captions stay well under Telegram's 1024-character limit:
- Folder marker (text message): `tdrive:v1:{"k":"d","id":"<uuid>","p":"<parent>","n":"<name>","m":<unix_ts>}`
- Single file (document message): `tdrive:v1:{"k":"f","id":"<uuid>","p":"<parent>","n":"<name>","s":<size>,"m":<unix_ts>,"e":<0|1>,"h":"<sha256>"}`
- Chunk message (document message): `tdrive:v1:{"k":"c","id":"<file_uuid>","i":<idx>,"tc":<total>,"off":<offset>,"len":<len>,"h":"<chunk_sha256>"}`
- Chunked manifest (text message): `tdrive:v1:{"k":"m","id":"<file_uuid>","p":"<parent>","n":"<name>","s":<total_size>,"m":<unix_ts>,"e":<0|1>,"tc":<total>,"cs":<chunk_size>,"h":"<full_sha256>"}`
- Encryption header (text message): `tdrive:v1:{"k":"cfg","salt":"<b64>","wrapped_mk":"<b64>","nonce":"<b64>","mem_kib":65536,"iters":3,"par":1,"enc_names":<0|1>}`

When encryption with `enc_names` is enabled, `n` is omitted and `en` carries the base64url XChaCha20-Poly1305 ciphertext of the UTF-8 name.

Non-tagged Saved Messages carrying media are surfaced under the virtual `/Inbox` directory as read-only items. T-Drive never edits or deletes them unless a user explicitly invokes foreign deletion.

### 4.2 Safe Overwrite Protocol
1. Check free disk space and write new payload into `staging/<transfer-uuid>.part`.
2. Compute SHA-256 (and encrypt into `TDE1` blocks if enabled).
3. Split into chunks if size exceeds account limit (`2 GiB` standard, `4 GiB` Premium).
4. Upload new message(s) to Saved Messages.
5. Verify uploaded message(s) via `get_messages_by_id` confirming presence and byte size.
6. Atomically update SQLite node and chunk rows inside a transaction.
7. Only after commit, delete old T-Drive-owned message ID(s).

### 4.3 Client-Side Encryption (`TDE1`) & Range Reads
- Key derivation: Argon2id (`64 MiB`, `t=3`, `p=1`, 16-byte salt) derives a 32-byte KEK wrapping a random 32-byte Master Key using XChaCha20-Poly1305.
- Per-file key: `HMAC-SHA256(master_key, "tdrive-v1-file-key" || file_id_bytes || file_salt)` (regenerated with fresh random 24-byte `file_salt` on every overwrite).
- Format: 64-byte header (`TDE1`, version `1`, `block_size = 65536`, `plaintext_size`, `file_salt`, reserved) followed by independent AEAD blocks (`plaintext_len + 16`-byte tag).
- Nonce: `file_salt[0..16] || u64_le(block_index)`.
- AAD: `"TDE1" || file_id || u64_le(block_index) || is_last || u32_le(block_plaintext_len)`.
- Random-access read `[offset, offset+len)` maps directly to ciphertext blocks `[first_block..=last_block]` with zero full-file download.

### 4.4 Explorer & Antivirus Guardrails
- Uncached remote files advertise `FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_NOT_CONTENT_INDEXED`.
- Known metadata probes (`desktop.ini`, `Thumbs.db`, `autorun.inf`, `folder.jpg`) and alternate data streams (`:Zone.Identifier`) short-circuit immediately without network calls.
- Invalid Windows filenames (`<>:"/\|?*`, control chars, trailing dots/spaces, reserved device names `CON`/`PRN`/`AUX`/`NUL`/`COM1-9`/`LPT1-9`) are rejected cleanly.

### 4.5 Fault Tolerance & Secrets Hygiene
- Handles `FLOOD_WAIT` (adaptive backoff and queue pausing), `FILE_REFERENCE_EXPIRED` (transparent message re-fetch and retry), network drops (resumable transfer queue), full disk checks, and startup crash recovery.
- `Debug` implementations redact `api_hash`, phone codes, 2FA passwords, proxy credentials, session keys, passphrases, and master keys.
- Windows DPAPI (`CryptProtectData` / `CryptUnprotectData` with `CRYPTPROTECT_UI_FORBIDDEN`) protects secrets at rest. Logout wipes local secret files and zeroes memory buffers via `zeroize`.
- Non-Windows dev/test builds use a clearly marked `0600` local fallback envelope that Windows builds refuse to read.

## 5. Multi-Account Isolation & Conflict Prevention
- Duplicate Telegram account detection by `telegram_user_id` before completing registration.
- Drive letter conflict checking against all configured T-Drive accounts and currently mounted OS drive letters.
- Each account spawns its own `AccountRuntime` task with panic containment so an error, flood-wait, proxy outage, or crash in one account never affects others.
- Removing an account deletes only `%LOCALAPPDATA%\T-Drive\accounts\<uuid>\`, never Telegram messages, and prompts a warning if unfinished uploads remain in that account's queue.

## 6. Setup Wizard & Persistence
7-step bilingual wizard (usable both on first run and in "Add account" mode):
1. Welcome, language, and theme
2. WinFsp detection and installation
3. Optional SOCKS5 proxy + "Test connection"
4. API credentials + illustrated `my.telegram.org` tutorial (reuse saved credentials option for additional accounts, format validation, troubleshooting, share warning)
5. Phone number, login code, and 2FA password
6. Drive letter, drive name, cache location & size limit, optional encryption
7. Summary & "Open drive"

Every step includes a Back button and localized errors. `wizard_state.json` persists step progress and non-secret values across restarts, strictly excluding login codes and 2FA passwords.
