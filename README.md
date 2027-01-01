<div align="center">

<img src="docs/assets/tdrive-banner.png" alt="T-Drive — Mount Telegram Saved Messages as a Windows 11 Cloud Drive" width="100%">

<br>

**اتصال پیام‌های ذخیره‌شدهٔ تلگرام (`Saved Messages`) به‌عنوان یک درایو ابری بومی در ویندوز (`T:`)**

*Mount your Telegram Saved Messages as a native Windows 10/11 cloud drive — offline WinFsp installer, Fluent 2 bilingual FA/EN UI, multi-account isolation, and optional client-side E2EE.*

<br>

[![Latest Release](https://img.shields.io/github/v/release/ArmanAZ44/t-drive?style=flat-square&logo=github&label=release&color=0078D4)](https://github.com/ArmanAZ44/t-drive/releases/latest)
[![CI](https://github.com/ArmanAZ44/t-drive/actions/workflows/ci.yml/badge.svg)](https://github.com/ArmanAZ44/t-drive/actions/workflows/ci.yml)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0078D6?style=flat-square&logo=windows11&logoColor=white)](#download)
[![Rust](https://img.shields.io/badge/Rust-Edition%202024-DEA584?style=flat-square&logo=rust&logoColor=white)](Cargo.toml)
[![Tauri 2](https://img.shields.io/badge/Tauri-2.x-24C8DB?style=flat-square&logo=tauri&logoColor=white)](apps/tdrive-desktop/package.json)
[![WinFsp Bundled](https://img.shields.io/badge/WinFsp-2.2.26323%20Offline-2DD4BF?style=flat-square)](#download)
[![License: GPL-3.0](https://img.shields.io/badge/License-GPL--3.0-blue?style=flat-square)](LICENSE)
[![Telegram](https://img.shields.io/badge/Telegram-ArmanAZPC-229ED9?style=flat-square&logo=telegram&logoColor=white)](https://t.me/ArmanAZPC)

<br>

[![Download Latest Windows Installer](https://img.shields.io/badge/%E2%AC%87%EF%B8%8F%20Download%20T--Drive%20v1.0.1-Windows%20x64%20Offline%20Installer%20(292%20MB)-0078D4?style=for-the-badge&logo=windows11&logoColor=white)](https://github.com/ArmanAZ44/t-drive/releases/download/v1.0.1/T-Drive_1.0.1_x64-setup.exe)
[![All Releases](https://img.shields.io/badge/All%20Versions%20%26%20CLI-Releases-0F766E?style=for-the-badge&logo=github&logoColor=white)](https://github.com/ArmanAZ44/t-drive/releases)

<br>

**⬇️ [دانلود / Download](#download)** &nbsp;·&nbsp; **🖼️ [تصاویر / Gallery](#gallery)** &nbsp;·&nbsp; **🏗️ [معماری / Architecture](#architecture)** &nbsp;·&nbsp; **🇮🇷 [فارسی](#persian)** &nbsp;·&nbsp; **🇬🇧 [English](#english)**

</div>

---

<a id="download"></a>

## ⬇️ دانلود سریع / Quick Download — `v1.0.1`

همهٔ پیش‌نیازها (نسخهٔ امضاشدهٔ **WinFsp `2.2.26323`**، نصاب آفلاین **WebView2** و **MSVC Runtime ایستا**) داخل **یک فایل نصاب** قرار دارند و برای نصب به اینترنت یا دانلود جداگانه نیازی نیست.

| فایل / File | نسخه / کاربرد — Description | حجم / Size | لینک مستقیم / Direct Download |
| :--- | :--- | :---: | :---: |
| **`T-Drive_1.0.1_x64-setup.exe`** | **پیشنهادی (نصاب آفلاین ویندوز ۱۰/۱۱)** — شامل WinFsp و WebView2 با یک درخواست UAC | `292 MB` | [**دانلود نصاب / Download**](https://github.com/ArmanAZ44/t-drive/releases/download/v1.0.1/T-Drive_1.0.1_x64-setup.exe) |
| **`tdrive-cli-x86_64-windows.exe`** | ابزار خط فرمان (`CLI`) مستقل ویندوز برای مدیریت حساب‌ها، sync و smoke-test | `7.5 MB` | [دانلود CLI](https://github.com/ArmanAZ44/t-drive/releases/download/v1.0.1/tdrive-cli-x86_64-windows.exe) |
| **`Install-WinFsp.ps1`** | اسکریپت کمکی تعمیر/نصب آفلاین WinFsp | `2.4 KB` | [دانلود اسکریپت](https://github.com/ArmanAZ44/t-drive/releases/download/v1.0.1/Install-WinFsp.ps1) |
| **`SHA256SUMS.txt`** | فایل بررسی سلامت و اصالت دانلودها (SHA-256) | `364 B` | [دریافت هش‌ها](https://github.com/ArmanAZ44/t-drive/releases/download/v1.0.1/SHA256SUMS.txt) |

> **بررسی هش دانلود در PowerShell:** `Get-FileHash .\T-Drive_1.0.1_x64-setup.exe -Algorithm SHA256`  
> هش مورد انتظار نصاب: `69f2e78722518aba70a996987c220a9444f883b13408e920485536a385866a13`  
> *(برای دسترسی همیشگی به آخرین نسخه یا دیدن نسخه‌های قبلی: [صفحهٔ Releases](https://github.com/ArmanAZ44/t-drive/releases))*

<details>
<summary><b>⚠️ وضعیت تست و نکات مهم قبل از نصب / Verification Status &amp; Important Notes</b></summary>

<br>

- **برنامهٔ غیررسمی:** تی‌درایو مستقل و متن‌باز است و هیچ وابستگی به Telegram FZ-LLC ندارد. استفادهٔ سنگین یا خودکار ممکن است باعث `FLOOD_WAIT` یا محدودیت حساب شود. **Saved Messages سرویس پشتیبان‌گیری تضمینی نیست.**
- **بدون کلید API داخلی:** هیچ `api_id` یا `api_hash` درون برنامه وجود ندارد؛ هر کاربر هنگام راه‌اندازی کلید شخصی خودش را از [my.telegram.org](https://my.telegram.org) با کمک راهنمای تصویری داخلی وارد می‌کند.
- **هشدار SmartScreen (نسخهٔ امضانشده):** پس از تطبیق هش SHA-256، در پیام *"Windows protected your PC"* روی **More info → Run anyway** کلیک کنید.
- **وضعیت تست:** تمام تست‌های خودکار لینوکس و ویندوز CI (۳۱ تست Rust، بررسی لینک ایستای CRT، نصب خام آفلاین، تعمیر WinFsp و ارتقای بی‌صدا از `2.1.25156` به `2.2.26323`) پاس شده‌اند. ظاهر Mica و Snap Layouts و نشست واقعی MTProto هنوز روی یک سیستم فیزیکی ویندوز ۱۱ توسط کاربر تست نهایی نشده‌اند.

</details>

---

<a id="gallery"></a>

## 🖼️ پیش‌نمایش رابط کاربری / Interface Showcase

<div align="center">

<img src="docs/assets/tdrive-showcase.png" alt="T-Drive v1.0.1 Fluent 2 Interface Showcase — EN/FA, Light/Dark" width="100%">

</div>

<details>
<summary><b>مشاهدهٔ تمام ۶ تصویر با کیفیت بالا / View all 6 high-resolution screenshots</b></summary>

<br>

| داشبورد چندحسابه — انگلیسی روشن (Dashboard — EN Light) | داشبورد چندحسابه — فارسی تاریک (Dashboard — FA RTL Dark) |
| :---: | :---: |
| <img src="docs/screenshots/dashboard-en-light.png" alt="T-Drive Dashboard English Light" width="100%"> | <img src="docs/screenshots/dashboard-fa-dark.png" alt="T-Drive Dashboard Persian RTL Dark" width="100%"> |

| آموزش تصویری API — گام ۴ ویزارد (Wizard Step 4 — FA Dark) | مدیریت انتقال‌ها و خطاها (Transfer Manager — EN Dark) |
| :---: | :---: |
| <img src="docs/screenshots/wizard-api-fa-dark.png" alt="T-Drive Setup Wizard Step 4 API Tutorial Persian Dark" width="100%"> | <img src="docs/screenshots/transfers-en-dark.png" alt="T-Drive Transfer Manager English Dark" width="100%"> |

| تنظیمات و وضعیت آفلاین WinFsp (Settings — FA Light) | خوش‌آمدگویی و انتخاب زبان/تم (Wizard Step 1 — EN Light) |
| :---: | :---: |
| <img src="docs/screenshots/settings-fa-light.png" alt="T-Drive Settings Persian Light" width="100%"> | <img src="docs/screenshots/wizard-en-light.png" alt="T-Drive Setup Wizard Step 1 English Light" width="100%"> |

<sub>تصاویر بالا مستقیماً از رابط کاربری واقعی <code>T-Drive v1.0.1</code> (حالت پیش‌نمایش مرورگر با دادهٔ نمونه) گرفته شده‌اند. افکت شیشه‌ای Mica و منوی Snap Layouts به‌صورت بومی روی ویندوز ۱۱ فعال می‌شوند.</sub>

</details>

---

<a id="architecture"></a>

## 🏗️ معماری سیستم / System Architecture

<div align="center">

<img src="docs/assets/tdrive-architecture.png" alt="T-Drive Architecture — Isolated Multi-Account Windows Cloud Drive" width="100%">

</div>

<details>
<summary><b>مشاهدهٔ دیاگرام متنی (Mermaid) / View Mermaid source diagram</b></summary>

```mermaid
flowchart LR
    E["Windows Explorer (T: / U:)"] <--> W["WinFsp 2.2.26323 (Bundled Offline)"]
    W <--> FS["tdrive-fs · VirtualFs & WriteSpool"]
    FS <--> C["tdrive-core · SQLite WAL, TDE1 E2EE, DPAPI"]
    C <--> TG["tdrive-telegram · grammers MTProto + SOCKS5"]
    TG <--> SM["Telegram Saved Messages (tdrive:v1: + /Inbox)"]
```

</details>

---

<a id="persian"></a>

<div dir="rtl">

## 🇮🇷 توضیحات فارسی

### تی‌درایو چیست؟
**تی‌درایو (`T-Drive`)** یک برنامهٔ دسکتاپ متن‌باز برای ویندوز ۱۰ و ۱۱ است که بخش **Saved Messages** حساب تلگرام شما را مثل یک درایو ابری واقعی (مثلاً `T:` یا `U:`) درون File Explorer متصل می‌کند.

### ویژگی‌های کلیدی
- **رابط کاربری بومی ویندوز ۱۱ (Fluent 2):** پس‌زمینهٔ شیشه‌ای Mica، نوار عنوان یکپارچه با پشتیبانی از Snap Layouts، هماهنگی خودکار با پوسته و رنگ تأکیدی ویندوز، فونت Segoe UI Variable برای انگلیسی و **فونت داخلی وزیرمتن (Vazirmatn)** برای فارسی راست‌به‌چپ.
- **نصاب کاملاً آفلاین و خودبسنده (`NSIS`):** شامل فایل امضاشده و بدون تغییر **WinFsp `2.2.26323`**، نصاب آفلاین **WebView2** و اتصال ایستای **MSVC Runtime** در یک فایل اجرایی با **تنها یک درخواست UAC**.
- **تعمیر آفلاین WinFsp با یک کلیک:** اگر WinFsp بعدها حذف یا خراب شد، از **تنظیمات ← وضعیت WinFsp** (یا گام ۲ ویزارد) بدون اینترنت تعمیر یا ارتقا دهید.
- **پشتیبانی هم‌زمان از چند حساب و چند درایو:** اتصال هم‌زمان چندین اکانت (`T: شخصی`، `U: کاری` و...) با نشست، دیتابیس SQLite، کش LRU، صف انتقال، پروکسی و تنظیمات رمزنگاری کاملاً مستقل.
- **ویزارد راه‌اندازی ۷ مرحله‌ای دوزبانه:** هدر و فوتر ثابت (دکمه‌های بازگشت و بعدی همیشه در دسترس)، آموزش تصویری گام‌به‌گام `my.telegram.org` در قالب پنجرهٔ مرورگر در کنار فیلدهای API بدون نیاز به اسکرول در اندازهٔ `1060×720`.
- **ذخیره‌سازی موقت جریانی (`WriteSpool`):** با بلاک‌های پراکندهٔ ۶۴ کیلوبایتی برای مصرف ثابت رم در فایل‌های بزرگ؛ در درایوهای رمزنگاری‌شده فایل موقت با کلید موقت رم (`XChaCha20-Poly1305`) رمز می‌شود تا حتی پس از کرش هم دادهٔ خام روی دیسک نماند.
- **تکه‌بندی شفاف (Chunking) و خواندن جریانی:** پشتیبانی از فایل‌های بزرگ‌تر از سقف تلگرام (`2 GiB` رایگان، `4 GiB` پرمیوم) و دانلود بازه‌ای (Range Read) بدون نیاز به دریافت کل فایل.
- **تگ JSON نسخه‌بندی‌شده (`tdrive:v1:`):** امکان بازسازی کامل فهرست SQLite (حالت WAL) از روی تلگرام روی هر کامپیوتر دیگر.
- **بازنویسی ایمن فایل‌ها:** آپلود ← بررسی حجم ← جایگزینی اتمیک در SQLite ← حذف پیام قبلی تی‌درایو.
- **پوشهٔ فقط‌خواندنی `/Inbox`:** فایل‌های قدیمی Saved Messages بدون اجازهٔ صریح شما هرگز دستکاری یا حذف نمی‌شوند.
- **رمزنگاری سمت کاربر اختیاری (`TDE1`):** الگوریتم `Argon2id + XChaCha20-Poly1305` با بلاک‌های ۶۴ کیلوبایتی و امکان رمزنگاری نام فایل‌ها.
- **پروکسی SOCKS5 پیش از ورود:** مجهز به تست اتصال و سنجش تأخیر پیش از لاگین (ارزیابی MTProxy در [docs/MTPROXY_EVALUATION.md](docs/MTPROXY_EVALUATION.md)).
- **محافظت از دانلود ناخواسته و امنیت چندکاربره:** جلوگیری از اسکن بی‌دلیل Explorer/آنتی‌ویروس، ذخیرهٔ مجزا در `%LOCALAPPDATA%\T-Drive`، رمزگذاری اسرار با Windows DPAPI، صفر کردن کلیدها در حافظه و **بدون هیچ‌گونه تله‌متری**.

### راهنمای نصب سریع
1. فایل **`T-Drive_1.0.1_x64-setup.exe`** را از بخش [دانلود سریع](#download) دریافت کنید.
2. *(پیشنهادی)* در PowerShell هش فایل را بررسی کنید:
   ```powershell
   Get-FileHash .\T-Drive_1.0.1_x64-setup.exe -Algorithm SHA256
   ```
3. اگر ویندوز هشدار SmartScreen نمایش داد، پس از تأیید هش روی **More info → Run anyway** بزنید.
4. نصاب را اجرا کرده و یک بار مجوز **UAC** را تأیید کنید. تی‌درایو، WebView2 و WinFsp به‌صورت خودکار و آفلاین نصب می‌شوند.
5. تی‌درایو را باز کنید و ویزارد ۷ مرحله‌ای را (همراه با راهنمای ساخت کلید در `my.telegram.org`) تکمیل نمایید.

> **نکته دربارهٔ حذف حساب:** حذف یک حساب در تی‌درایو **فقط داده‌های محلی** را پاک می‌کند و در صورت وجود آپلود ناتمام هشدار می‌دهد؛ هیچ فایلی از روی تلگرام حذف نمی‌شود.  
> **چرا فقط نصاب NSIS (بدون `.msi`)؟** Windows Installer اجازهٔ اجرای هم‌زمان یک `msiexec` داخلی برای WinFsp درون فایل `.msi` دیگر را نمی‌دهد (خطای `1618`). نصاب NSIS همهٔ پیش‌نیازها را تمیز و با یک UAC اجرا می‌کند.

---

<a id="english"></a>

</div>

## 🇬🇧 English Documentation

> **Unofficial application notice:** T-Drive is an independent, open-source project and is **not** affiliated with, endorsed by, or sponsored by Telegram FZ-LLC. Using MTProto user accounts with automated or high-volume file operations carries a risk of temporary `FLOOD_WAIT` limits or account restrictions under Telegram's Terms of Service. **Saved Messages is not a guaranteed backup service** — always keep independent backups of important data.

> **Zero built-in API credentials:** T-Drive ships with **no** embedded `api_id` or `api_hash`, and no API secrets are injected during release builds. Every user enters their own credentials created at [my.telegram.org](https://my.telegram.org), guided by a built-in illustrated tutorial.

### Features

- **Native Windows 11 Fluent 2 UI** — Mica backdrop, merged custom title bar with Snap Layouts, automatic Windows theme & accent color matching (with manual override), Segoe UI Variable (English) & bundled Vazirmatn (Persian RTL)
- **Self-contained offline installer** — bundles the unmodified signed **WinFsp `2.2.26323` MSI**, **WebView2 offline installer**, and **statically linked MSVC runtime (`+crt-static`)** in a single per-machine NSIS installer with **one UAC prompt** and zero external downloads
- **One-button offline WinFsp repair** — repair or upgrade WinFsp offline anytime from Setup Step 2 or Settings (`%ProgramFiles%\T-Drive\prerequisites\`)
- **Native Windows drive via WinFsp** (`winfsp-rs` `0.13.3`) — Explorer file & folder operations with sparse 64 KiB `WriteSpool` temp-file spooling and ephemeral `XChaCha20-Poly1305` encryption on E2EE drives
- **Multiple accounts & drives** — mount several Telegram accounts simultaneously (`T: Personal`, `U: Work`, ...) with isolated sessions, SQLite indexes, caches, queues, proxies, and encryption settings
- **7-step bilingual Setup Wizard** — fixed header & footer (Back/Next always visible), side-by-side Windows-frame `my.telegram.org` tutorial & API inputs fitting cleanly at `1060×720`, persistent progress (never stores login codes or 2FA passwords)
- **Streaming reads & bounded LRU cache** — random-access range downloads without fetching entire files
- **Transparent chunking** — automatically splits files exceeding account limits (`2 GiB` free, `4 GiB` Premium)
- **Versioned caption tags (`tdrive:v1:`)** — rebuild the SQLite (WAL) index from Telegram Saved Messages on any device
- **Safe overwrite protocol** — upload → verify size → atomic SQLite swap → delete old T-Drive-owned message
- **Read-only `/Inbox` folder** — pre-existing Saved Messages media stays untouched unless you explicitly opt in
- **Optional client-side encryption (`TDE1`)** — Argon2id + XChaCha20-Poly1305 with 64 KiB AEAD blocks for O(1) authenticated range reads and optional encrypted filenames
- **SOCKS5 proxy before login** — with built-in "Test connection" latency probe (see [MTProxy evaluation](docs/MTPROXY_EVALUATION.md))
- **Explorer & antivirus safety** — marks uncached files `FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_NOT_CONTENT_INDEXED` and ignores probes (`desktop.ini`, `Thumbs.db`, `:Zone.Identifier`) (see [guide](docs/EXPLORER_AND_ANTIVIRUS.md))
- **Multi-user Windows security** — per-user `%LOCALAPPDATA%\T-Drive`, Windows DPAPI secret encryption, zeroized in-memory keys, logout secret wiping, and zero telemetry

### Building from Source

**Prerequisites:** Rust stable (`>= 1.90`, edition 2024), Node.js 22+ & npm. On Windows x64, Visual Studio Build Tools (C++) and the pinned signed `winfsp-2.2.26323.msi` (see `installer/winfsp-release.json`) placed in `apps/tdrive-desktop/src-tauri/prerequisites/`.

```bash
# Rust checks & tests (uses MockTelegramBackend — no Telegram account needed)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Headless CLI end-to-end mock smoke test
cargo run -p tdrive-cli -- smoke-test

# Desktop UI frontend
cd apps/tdrive-desktop
npm ci
npm run typecheck
npm run build

# Windows x64 offline NSIS installer (with WinFsp MSI staged)
npx tauri build --target x86_64-pc-windows-msvc --bundles nsis
```

No environment variables or Telegram API secrets are required at build time.

### Known Limitations

- **Account & ToS risk:** Heavy or automated usage may trigger `FLOOD_WAIT` or account restrictions. Comply with [Telegram's API Terms of Service](https://core.telegram.org/api/terms).
- **Not a backup guarantee:** Telegram can remove accounts or messages; keep separate offline/cloud backups.
- **No native MTProxy yet:** `grammers-mtsender` `0.12.0` supports SOCKS5 only; use a local SOCKS5 bridge for MTProxy links (see [docs/MTPROXY_EVALUATION.md](docs/MTPROXY_EVALUATION.md)).
- **No formal audit of `grammers`:** Upstream `grammers` notes its cryptography/MTProto implementation has not been formally audited.
- **Unsigned community installers:** Trigger Windows SmartScreen until signed with a code-signing certificate.
- **Platform support for mounting:** WinFsp mounting requires Windows 10/11 x64. Core, Telegram, sync, encryption, and CLI mock tests run cross-platform.

### Documentation

- [فارسی — راهنمای کامل (README.fa.md)](README.fa.md)
- [Design Document](docs/DESIGN.md)
- [MTProxy Evaluation](docs/MTPROXY_EVALUATION.md)
- [Explorer, Search Indexing & Antivirus Guide](docs/EXPLORER_AND_ANTIVIRUS.md)
- [Security Policy](SECURITY.md)
- [Contributing Guide](CONTRIBUTING.md)
- [Third-Party Notices](THIRD_PARTY_NOTICES.md)
- [Changelog](CHANGELOG.md)

## License & WinFsp Attribution

T-Drive is free software licensed under the **GNU General Public License v3.0 or later (GPL-3.0-or-later)**. See [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Includes the unmodified signed installer for **WinFsp - Windows File System Proxy, Copyright (C) Bill Zissimopoulos** ([https://github.com/winfsp/winfsp](https://github.com/winfsp/winfsp)), distributed under GPLv3 with the FLOSS exception (`installer/WinFsp-License.txt`).
