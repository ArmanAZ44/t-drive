<div align="center">

# T-Drive

**Mount your Telegram Saved Messages as a Windows cloud drive (`T:`)**

[English](README.md) · [فارسی (Persian)](README.fa.md)

[![License: GPL-3.0](https://img.shields.io/badge/License-GPL--3.0-blue.svg)](LICENSE)
[![Platform: Windows 10/11 x64](https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0078D6.svg)](#installation)

</div>

> **Unofficial application notice:** T-Drive is an independent, open-source project and is **not** affiliated with, endorsed by, or sponsored by Telegram FZ-LLC. Using MTProto user accounts with automated or high-volume file operations carries a risk of temporary `FLOOD_WAIT` limits or account restrictions under Telegram's Terms of Service. **Saved Messages is not a guaranteed backup service** — always keep independent backups of important data.

> **Zero built-in API credentials:** T-Drive ships with **no** embedded `api_id` or `api_hash`, and no API secrets are injected during release builds. During setup, every user enters their own credentials created at [my.telegram.org](https://my.telegram.org), guided by a built-in illustrated tutorial.

---

## Screenshots

> Add real Windows 11 screenshots from a release build under `docs/screenshots/`:
> - `docs/screenshots/wizard-en-light.png` — 7-step Setup Wizard (English, Light)
> - `docs/screenshots/wizard-api-fa-dark.png` — Illustrated `my.telegram.org` tutorial (Persian RTL, Dark)
> - `docs/screenshots/dashboard-multi-account.png` — Multi-account Dashboard (`T: Personal`, `U: Work`)
> - `docs/screenshots/transfers.png` — Transfer Manager & sanitized error log

---

## Features

- **Native Windows drive via WinFsp** (`winfsp-rs` `0.13.3+winfsp-2.1`) — full Explorer file & folder operations
- **Multiple accounts & drives** — mount several Telegram accounts simultaneously (`T: Personal`, `U: Work`, ...) with isolated sessions, SQLite indexes, caches, transfer queues, proxies, and encryption settings
- **7-step bilingual Setup Wizard** — English (LTR) and Persian (RTL with Vazirmatn font), light & dark themes, persistent step progress (never stores login codes or 2FA passwords)
- **Built-in illustrated `my.telegram.org` tutorial** — step-by-step visuals, paste-friendly inputs, format validation, troubleshooting tips, and share warning; reuses saved credentials by default when adding more accounts
- **Streaming reads & bounded LRU cache** — random-access range downloads without fetching entire files
- **Transparent chunking** — automatically splits files exceeding account limits (`2 GiB` standard, `4 GiB` Premium)
- **Versioned caption tags (`tdrive:v1:`)** — rebuild the entire SQLite (WAL) index from Telegram Saved Messages on any device
- **Safe overwrite protocol** — upload → verify size → atomic SQLite swap → delete old T-Drive-owned message
- **Read-only `/Inbox` folder** — pre-existing Saved Messages media stays untouched unless you explicitly opt in and confirm deletion
- **Multi-device sync** — picks up additions, renames, and deletions made on other devices
- **Optional client-side encryption (`TDE1`)** — Argon2id + XChaCha20-Poly1305 with 64 KiB AEAD blocks supporting O(1) authenticated range reads and optional encrypted filenames
- **SOCKS5 proxy before login** — with built-in "Test connection" latency probe (see [MTProxy evaluation](docs/MTPROXY_EVALUATION.md))
- **Explorer & antivirus safety** — marks uncached files `FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_NOT_CONTENT_INDEXED` and short-circuits metadata probes (`desktop.ini`, `Thumbs.db`, `:Zone.Identifier`) (see [guide](docs/EXPLORER_AND_ANTIVIRUS.md))
- **Transfer manager** — progress, speed, pause, resume, retry, crash recovery, and sanitized error log
- **Multi-user Windows security** — per-user `%LOCALAPPDATA%\T-Drive`, Windows DPAPI secret encryption, zeroized in-memory keys, logout secret wiping, and zero telemetry

---

## Installation (Windows 10/11 x64)

1. Download the latest installer (`T-Drive_*_x64-setup.exe` or `.msi`) and `SHA256SUMS.txt` from **Releases**.
2. Verify the download checksum in PowerShell:
   ```powershell
   Get-FileHash .\T-Drive_*_x64-setup.exe -Algorithm SHA256
   ```
3. **SmartScreen warning (unsigned builds):** Community builds without a paid code-signing certificate trigger *"Windows protected your PC"*. After verifying the SHA-256 checksum matches the release, click **More info → Run anyway**.
4. **WinFsp dependency:** The installer checks for [WinFsp](https://winfsp.dev/rel/). If missing, it opens the official WinFsp download page (or run `.\Install-WinFsp.ps1` / `winget install WinFsp.WinFsp`). Step 2 of the Setup Wizard also verifies WinFsp.
5. Launch **T-Drive** and follow the 7-step setup wizard.

### Uninstalling / Removing an Account
Removing an account inside T-Drive deletes **only local data** (session, index, cache, queue) and warns if unfinished uploads exist. Files stored in Telegram Saved Messages are **never** deleted.

---

## Building from Source

### Prerequisites
- Rust stable (`>= 1.90`, edition 2024)
- Node.js 22+ & npm
- On Windows: Visual Studio Build Tools (C++), WebView2 runtime, and WinFsp 2.x (`choco install winfsp` or https://winfsp.dev/rel/)

### Build & Test Commands
```bash
# Run Rust checks and tests (uses MockTelegramBackend — no Telegram account needed)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Run the headless end-to-end mock smoke test
cargo run -p tdrive-cli -- smoke-test

# Build the desktop UI frontend
cd apps/tdrive-desktop
npm ci
npm run typecheck
npm run build

# Build the Windows desktop app & installer (on Windows x64)
npx tauri build --target x86_64-pc-windows-msvc --bundles nsis,msi
```

No environment variables or Telegram API secrets are required at build time.

---

## Known Limitations

- **Account & ToS risk:** Heavy or automated usage may trigger `FLOOD_WAIT` or account restrictions. Comply with [Telegram's API Terms of Service](https://core.telegram.org/api/terms).
- **Not a backup guarantee:** Telegram can remove accounts or messages; keep separate offline/cloud backups.
- **No native MTProxy yet:** `grammers-mtsender` 0.12.0 supports SOCKS5 only; use a local SOCKS5 bridge for MTProxy links (see [docs/MTPROXY_EVALUATION.md](docs/MTPROXY_EVALUATION.md)).
- **No formal audit of `grammers`:** Upstream `grammers` notes its cryptography/MTProto implementation has not been formally audited.
- **Unsigned community installers:** Trigger Windows SmartScreen until signed with a code-signing certificate.
- **Platform support for mounting:** WinFsp mounting requires Windows 10/11 x64. Core, Telegram, sync, encryption, and CLI mock tests run cross-platform.

---

## Documentation

- [Design Document](docs/DESIGN.md)
- [MTProxy Evaluation](docs/MTPROXY_EVALUATION.md)
- [Explorer, Search Indexing & Antivirus Guide](docs/EXPLORER_AND_ANTIVIRUS.md)
- [Security Policy](SECURITY.md)
- [Contributing Guide](CONTRIBUTING.md)
- [Third-Party Notices](THIRD_PARTY_NOTICES.md)
- [Changelog](CHANGELOG.md)

## License

T-Drive is free software licensed under the **GNU General Public License v3.0 or later (GPL-3.0-or-later)**. See [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
