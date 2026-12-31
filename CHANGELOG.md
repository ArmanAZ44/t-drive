# Changelog

All notable changes to T-Drive are documented in this file.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and [Semantic Versioning](https://semver.org/).

## [1.0.1] - 2026-12-31

### Fixed
- **Streaming temp-file spooling in WinFsp adapter (`TDriveHandle`):** Replaced the in-memory `Vec<u8>` write buffer in `crates/tdrive-fs/src/winfsp_adapter.rs` with a sparse, block-indexed `WriteSpool` (`crates/tdrive-fs/src/spool.rs`) using fixed 64 KiB blocks for constant RAM usage across arbitrary file sizes, random-offset writes, truncate, extend, and overwrite.
- **No plaintext temp files on encrypted drives (even after a crash):** Encrypted drives now spool into `.espool` files encrypted block-by-block with fresh random `XNonce` values under a volatile, memory-only `XChaCha20-Poly1305` key (`ZeroizeOnDrop`). Orphaned `.spool`, `.espool`, and `.part` files are automatically swept on `VirtualFs` and desktop app startup.
- **Existing-file edit streaming & disk-space enforcement:** Editing an existing remote file now streams via `read_range` in 1 MiB chunks instead of `read_all`. `WriteSpool` checks free disk space upfront before allocating new physical blocks and maps `DiskFull` to `STATUS_DISK_FULL`. Writes to a locked encrypted vault are rejected early via `VirtualFs::upload_from_reader`.
- **Desktop startup polish:** Added default per-account `cache_dir` fallback if blank in `finalize_wizard_account`, started the background sync loop immediately after initial wizard mount, and swept orphaned staging spools on app startup.

### Changed
- **Monolith T-Cloud logo (Concept B):** Original cloud + drive + subtle `"T"` mark readable down to 16px, exported to PNG/ICO (16–256), light/dark taskbar tray variants (`tray-light`, `tray-dark`), NSIS header/sidebar BMPs, and README banner.
- **Fluent 2 / Windows 11 UI redesign:** Native Mica backdrop (`windowEffects`), merged custom frameless title bar with Windows 11 Snap Layouts (`TDriveSnapMaxOverlay`), automatic Windows theme & DWM accent color matching with manual override, Settings-style flat cards, full-window wizard with fixed header/footer (Back/Next always visible), and side-by-side Step 4 fitting tutorial (Windows 11 browser frame) and API inputs together without scrolling at `1060×720`.
- **Self-contained offline prerequisites (NSIS-only, single UAC prompt):** Bundles the unmodified signed `winfsp-2.2.26323.msi` (SHA-256 & Authenticode verified in CI), WebView2 `offlineInstaller`, and statically linked MSVC runtime (`+crt-static`). Removes all external WinFsp download prompts; adds one-button offline **Install / Repair WinFsp** in Setup Step 2 and Settings plus bilingual EN/FA NSIS handling for reboot-required (`3010`/`1641`), cancelled (`1602`/`1223`), busy (`1618`), and failure codes.

### Added
- Tests for plain/encrypted `WriteSpool` random writes, truncate/re-extend zeroing, overwrite, ciphertext tamper detection, disk-space rejection, orphan sweeping, 3 GiB sparse files (< 1 MiB physical disk), encrypted `WriteSpool -> VirtualFs::put_reader` integration, and WinFsp version comparison (`winfsp_check::tests::version_comparison_handles_winfsp_builds`).
- Windows CI E2E installer job verifying static CRT linkage (`dumpbin /dependents`), clean silent offline install, WinFsp uninstall + offline repair via `Install-WinFsp.ps1`, and silent upgrade from official signed WinFsp `2.1.25156` to `2.2.26323`.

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
