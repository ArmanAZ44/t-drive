# Changelog

All notable changes to T-Drive are documented in this file.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and [Semantic Versioning](https://semver.org/).

## [1.0.0] - 2026-12-31

### Added
- **Multi-crate Rust architecture:** `tdrive-core`, `tdrive-telegram`, `tdrive-fs`, `tdrive-cli`, and `apps/tdrive-desktop` (Tauri 2 + React 19 + Vite).
- **User-provided Telegram API credentials:** Zero built-in `api_id`/`api_hash` and zero CI-injected API secrets. Includes an illustrated 5-step `my.telegram.org` tutorial, format validation, troubleshooting tips, and share warning.
- **7-step bilingual Setup Wizard (English LTR + Persian RTL):** Welcome/language/theme, WinFsp check & install helper, optional SOCKS5 proxy + connection test, API credentials, phone/code/2FA login, drive letter/name/cache/encryption setup, and success screen with "Open drive". Persists progress safely without saving login codes or 2FA passwords.
- **Multi-account & multi-drive dashboard:** Run multiple Telegram accounts simultaneously on isolated drive letters (e.g. `T: Personal`, `U: Work`), each with its own session, SQLite index, LRU cache, transfer queue, proxy, and encryption settings. Prevents duplicate accounts and drive letter conflicts.
- **Virtual filesystem & WinFsp integration:** Full CRUD, streaming reads, bounded LRU disk cache, resumable uploads, transparent chunking above 2 GiB (free) / 4 GiB (Premium), safe overwrite (upload → verify → atomic SQLite swap → delete old message), read-only `/Inbox` for pre-existing Saved Messages, versioned `tdrive:v1:` caption tags with full index rebuild, multi-device sync polling, and Explorer anti-mass-download attributes (`FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_NOT_CONTENT_INDEXED`).
- **Optional client-side encryption (`TDE1`):** Argon2id + XChaCha20-Poly1305 with 64 KiB AEAD blocks for O(1) authenticated range reads and optional encrypted filenames.
- **Security & data safety:** DPAPI secret protection on Windows, zeroized secret buffers, redacted debug logs, `FLOOD_WAIT` and `FILE_REFERENCE_EXPIRED` handling, disk-space pre-checks, crash recovery, and logout secret wiping.
- **Public release suite:** Bilingual README (English & Persian), `LICENSE`, `THIRD_PARTY_NOTICES.md`, `SECURITY.md`, `CONTRIBUTING.md`, `docs/MTPROXY_EVALUATION.md`, `docs/EXPLORER_AND_ANTIVIRUS.md`, GitHub Actions CI & release workflow with SHA-256 checksums, NSIS WinFsp dependency hook, and issue templates.
