# Third-Party Notices

T-Drive is licensed under the **GNU General Public License v3.0 or later (GPL-3.0-or-later)**.  
The following open-source components are used directly or indirectly by T-Drive:

## Core Runtime & System Components

### WinFsp (Windows File System Proxy)
- **Attribution:** WinFsp - Windows File System Proxy, Copyright (C) Bill Zissimopoulos
- **Repository:** https://github.com/winfsp/winfsp
- **License:** GPLv3 with the WinFsp Exception for Free/Libre and Open Source Software (full text bundled in [`installer/WinFsp-License.txt`](installer/WinFsp-License.txt) and installed alongside T-Drive under `prerequisites/WinFsp-License.txt`)
- **Bundled installer:** T-Drive's official Windows release installer (`NSIS`) bundles the unmodified, signed upstream `winfsp-2.2.26323.msi` (SHA-256 `36ce01f9eedbbe6842b7fb4bedc79d7d4f71983e8aceb6877b46a07b331c7e19`), verified during CI by SHA-256 and Authenticode signature. It is **not** committed to git; CI fetches and verifies it directly from the pinned release in [`installer/winfsp-release.json`](installer/winfsp-release.json).

### Microsoft Edge WebView2 Runtime (Evergreen Offline Bootstrapper)
- Bundled by Tauri 2 (`webviewInstallMode: { "type": "offlineInstaller", "silent": true }`) to install WebView2 offline on Windows 10/11 when absent.

### winfsp-rs (`winfsp`, `winfsp-sys`)
- **Project:** https://github.com/SnowflakePowered/winfsp-rs
- **License:** LGPL-3.0-only
- **Version:** `0.13.3`

### grammers (`grammers-client`, `grammers-mtsender`, `grammers-session`, `grammers-tl-types`)
- **Project:** https://codeberg.org/Lonami/grammers (upstream migrated from archived GitHub repository in Feb 2026)
- **License:** MIT OR Apache-2.0
- **Version:** `0.12.0` (pinned rev `e6d80fc016a5808ee30f47ce33cf75a009a45afd`)

### SQLite (bundled via `rusqlite`)
- **Project:** https://sqlite.org / https://github.com/rusqlite/rusqlite
- **License:** Public Domain (SQLite) / MIT (`rusqlite`)

### Tauri 2
- **Project:** https://v2.tauri.app / https://github.com/tauri-apps/tauri
- **License:** MIT OR Apache-2.0

## Cryptography
- `argon2` (RustCrypto) — MIT OR Apache-2.0
- `chacha20poly1305` (RustCrypto) — MIT OR Apache-2.0
- `sha2` (RustCrypto) — MIT OR Apache-2.0
- `zeroize` (RustCrypto) — MIT OR Apache-2.0

## Async, Serialization & UI
- `tokio`, `tokio-socks`, `serde`, `serde_json`, `clap`, `tracing`, `uuid`, `chrono`, `thiserror`, `anyhow`, `directories`, `base64`, `hex`, `parking_lot`, `widestring`, `windows` (MIT OR Apache-2.0 / MIT)
- React 19, Vite, Lucide React (`MIT`)
- **Vazirmatn** Persian/Arabic variable font (https://github.com/rastikerdar/vazirmatn) — SIL Open Font License 1.1 (`OFL-1.1`)

## Disclaimer
Telegram is a trademark of Telegram FZ-LLC. T-Drive is an unofficial open-source project and is not affiliated with or endorsed by Telegram.
