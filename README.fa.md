<div dir="rtl" align="center">

<img src="docs/assets/tdrive-banner.png" alt="بنر تی‌درایو — اتصال Saved Messages تلگرام به‌عنوان درایو ابری ویندوز" width="100%">

# T-Drive (تی‌درایو)

**اتصال پیام‌های ذخیره‌شدهٔ تلگرام (`Saved Messages`) به‌عنوان یک درایو ابری بومی در ویندوز (`T:`)**

[![Latest Release](https://img.shields.io/github/v/release/ArmanAZ44/t-drive?style=flat-square&logo=github&label=release&color=0078D4)](https://github.com/ArmanAZ44/t-drive/releases/latest)
[![CI](https://github.com/ArmanAZ44/t-drive/actions/workflows/ci.yml/badge.svg)](https://github.com/ArmanAZ44/t-drive/actions/workflows/ci.yml)
[![Platform](https://img.shields.io/badge/Windows-10%2F11%20x64-0078D6?style=flat-square&logo=windows11&logoColor=white)](#download-fa)
[![License: GPL-3.0](https://img.shields.io/badge/License-GPL--3.0-blue?style=flat-square)](LICENSE)

<br>

[![دانلود آخرین نسخه تی‌درایو](https://img.shields.io/badge/%E2%AC%87%EF%B8%8F%20Download%20T--Drive%20v1.0.1-Windows%20x64%20Offline%20(292%20MB)-0078D4?style=for-the-badge&logo=windows11&logoColor=white)](https://github.com/ArmanAZ44/t-drive/releases/download/v1.0.1/T-Drive_1.0.1_x64-setup.exe)

<br>

[English (README.md)](README.md) · [فارسی](README.fa.md) · [⬇️ دانلود](#download-fa) · [🖼️ تصاویر](#gallery-fa) · [🏗️ معماری](#arch-fa)

</div>

<div dir="rtl">

> **هشدار برنامهٔ غیررسمی:** تی‌درایو یک پروژهٔ مستقل و متن‌باز است و هیچ وابستگی یا تأییدی از سوی Telegram FZ-LLC ندارد. استفادهٔ خودکار یا حجیم از API تلگرام می‌تواند باعث محدودیت موقت (`FLOOD_WAIT`) یا مسدودشدن حساب کاربری شود. **بخش Saved Messages سرویس پشتیبان‌گیری تضمینی نیست**؛ همیشه از فایل‌های مهم نسخهٔ پشتیبان مستقل داشته باشید.

> **بدون کلید API داخلی:** تی‌درایو هیچ `api_id` یا `api_hash` پیش‌فرض ندارد و هیچ کلیدی در فرآیند بیلد یا GitHub Actions تزریق نمی‌شود. هر کاربر هنگام راه‌اندازی، کلیدهای اختصاصی خودش را از سایت [my.telegram.org](https://my.telegram.org) با کمک راهنمای تصویری داخلی وارد می‌کند.

---

<a id="download-fa"></a>

## ⬇️ دانلود نسخهٔ `v1.0.1` (کاملاً آفلاین)

| فایل | توضیحات | حجم | لینک مستقیم |
| :--- | :--- | :---: | :---: |
| **`T-Drive_1.0.1_x64-setup.exe`** | **پیشنهادی (نصاب آفلاین ویندوز ۱۰/۱۱)** — شامل WinFsp `2.2.26323`، WebView2 و MSVC Runtime ایستا | `292 MB` | [**دانلود نصاب**](https://github.com/ArmanAZ44/t-drive/releases/download/v1.0.1/T-Drive_1.0.1_x64-setup.exe) |
| **`tdrive-cli-x86_64-windows.exe`** | ابزار خط فرمان (`CLI`) مستقل ویندوز | `7.5 MB` | [دانلود CLI](https://github.com/ArmanAZ44/t-drive/releases/download/v1.0.1/tdrive-cli-x86_64-windows.exe) |
| **`Install-WinFsp.ps1`** | اسکریپت کمکی نصب/تعمیر آفلاین WinFsp | `2.4 KB` | [دانلود اسکریپت](https://github.com/ArmanAZ44/t-drive/releases/download/v1.0.1/Install-WinFsp.ps1) |
| **`SHA256SUMS.txt`** | هش‌های SHA-256 برای راستی‌آزمایی فایل‌ها | `364 B` | [دریافت هش‌ها](https://github.com/ArmanAZ44/t-drive/releases/download/v1.0.1/SHA256SUMS.txt) |

مشاهدهٔ همهٔ نسخه‌ها و یادداشت‌های انتشار: [صفحهٔ Releases](https://github.com/ArmanAZ44/t-drive/releases)

---

<a id="gallery-fa"></a>

## 🖼️ تصاویر و پیش‌نمایش رابط کاربری

<div align="center">

<img src="docs/assets/tdrive-showcase.png" alt="پیش‌نمایش رابط کاربری تی‌درایو" width="100%">

</div>

<details>
<summary><b>مشاهدهٔ تمام ۶ تصویر با کیفیت بالا</b></summary>

<br>

| داشبورد چندحسابه — فارسی تاریک | داشبورد چندحسابه — انگلیسی روشن |
| :---: | :---: |
| <img src="docs/screenshots/dashboard-fa-dark.png" alt="داشبورد فارسی تاریک" width="100%"> | <img src="docs/screenshots/dashboard-en-light.png" alt="داشبورد انگلیسی روشن" width="100%"> |

| آموزش تصویری API در ویزارد (گام ۴) | مدیریت انتقال‌ها و صف FLOOD_WAIT |
| :---: | :---: |
| <img src="docs/screenshots/wizard-api-fa-dark.png" alt="ویزارد گام ۴ آموزش API" width="100%"> | <img src="docs/screenshots/transfers-en-dark.png" alt="مدیریت انتقال‌ها" width="100%"> |

| تنظیمات و وضعیت آفلاین WinFsp | خوش‌آمدگویی و انتخاب زبان/تم (گام ۱) |
| :---: | :---: |
| <img src="docs/screenshots/settings-fa-light.png" alt="تنظیمات و WinFsp" width="100%"> | <img src="docs/screenshots/wizard-en-light.png" alt="ویزارد گام ۱" width="100%"> |

<sub>تصاویر از رابط کاربری واقعی <code>T-Drive v1.0.1</code> در حالت پیش‌نمایش مرورگر (دادهٔ نمونه) گرفته شده‌اند؛ افکت Mica و Snap Layouts به‌صورت بومی در ویندوز ۱۱ فعال می‌شوند.</sub>

</details>

---

<a id="arch-fa"></a>

## 🏗️ معماری سیستم

<div align="center">

<img src="docs/assets/tdrive-architecture.png" alt="معماری چندحسابه تی‌درایو" width="100%">

</div>

---

## ویژگی‌ها

- **رابط کاربری بومی ویندوز ۱۱ (Fluent 2)** — پس‌زمینهٔ Mica، نوار عنوان یکپارچه با پشتیبانی از Snap Layouts، هماهنگی خودکار با پوسته و رنگ تأکیدی ویندوز، فونت Segoe UI Variable برای انگلیسی و فونت داخلی وزیرمتن (Vazirmatn) برای فارسی راست‌به‌چپ
- **نصاب کاملاً آفلاین و خودبسنده** — شامل نسخهٔ رسمی و امضاشدهٔ **WinFsp `2.2.26323`**، نصاب آفلاین **WebView2** و اتصال ایستای **MSVC Runtime** در یک فایل NSIS با **یک درخواست UAC** و بدون نیاز به دانلود دستی هیچ پیش‌نیازی
- **تعمیر آفلاین WinFsp با یک کلیک** — اگر WinFsp حذف یا آسیب‌دیده شود، از مرحلهٔ ۲ ویزارد یا بخش تنظیمات بدون اینترنت بازسازی می‌شود
- **درایو بومی ویندوز با WinFsp** (`winfsp-rs` نسخهٔ `0.13.3`) — پشتیبانی کامل از عملیات فایل و پوشه در Explorer با فایل موقت جریانی (`WriteSpool`) و رمزنگاری فایل موقت روی درایوهای رمزنگاری‌شده
- **پشتیبانی از چند حساب و چند درایو هم‌زمان** (`T: شخصی`، `U: کاری` و...) با نشست، پایگاه‌دادهٔ SQLite، کش، صف انتقال، پروکسی و تنظیمات رمزنگاری کاملاً مجزا
- **ویزارد راه‌اندازی ۷ مرحله‌ای دوزبانه** — هدر و فوتر ثابت (دکمه‌های بازگشت/بعدی همیشه قابل مشاهده)، نمایش هم‌زمان آموزش با قاب مرورگر ویندوزی و فیلدهای API در اندازهٔ `1060×720` بدون نیاز به اسکرول
- **خواندن جریانی (Streaming) و کش LRU با سقف حجم**
- **تکه‌بندی شفاف (Chunking)** برای فایل‌های بزرگ‌تر از محدودیت حساب (`2 GiB` رایگان، `4 GiB` پرمیوم)
- **تگ JSON نسخه‌بندی‌شده در کپشن (`tdrive:v1:`)** برای بازسازی کامل فهرست SQLite از روی تلگرام
- **بازنویسی ایمن فایل‌ها:** آپلود ← بررسی سلامت و حجم ← جایگزینی اتمیک در SQLite ← حذف پیام قدیمی
- **پوشهٔ فقط‌خواندنی `Inbox`** برای فایل‌های قدیمی Saved Messages (هرگز بدون اجازهٔ صریح شما حذف یا ویرایش نمی‌شوند)
- **رمزنگاری سمت کاربر اختیاری (`TDE1`)** با Argon2id + XChaCha20-Poly1305 و خواندن تصادفی بازه‌ای (Range Read)
- **پروکسی SOCKS5 پیش از ورود** همراه با دکمهٔ «تست اتصال» (ارزیابی MTProxy در [docs/MTPROXY_EVALUATION.md](docs/MTPROXY_EVALUATION.md))
- **محافظت از دانلودهای ناخواستهٔ Explorer / آنتی‌ویروس / Indexer**
- **امنیت چندکاربره در ویندوز:** ذخیره در `%LOCALAPPDATA%\T-Drive`، رمزگذاری اسرار با DPAPI، پاک‌سازی امن هنگام خروج و **بدون هیچ‌گونه تله‌متری**

---

## نصب در ویندوز ۱۰/۱۱ (۶۴ بیتی)

تی‌درایو **کاملاً آفلاین** نصب می‌شود و همهٔ پیش‌نیازها داخل خود نصاب قرار دارند:

1. فایل `T-Drive_1.0.1_x64-setup.exe` و `SHA256SUMS.txt` را از بخش **Releases** دریافت کنید.
2. هش SHA-256 فایل را در PowerShell بررسی کنید:
   ```powershell
   Get-FileHash .\T-Drive_1.0.1_x64-setup.exe -Algorithm SHA256
   ```
   هش مورد انتظار: `69f2e78722518aba70a996987c220a9444f883b13408e920485536a385866a13`
3. **هشدار SmartScreen (نسخه‌های امضانشده):** در نسخه‌هایی که گواهی امضای کد تجاری ندارند، ممکن است ویندوز پیام *"Windows protected your PC"* نمایش دهد. پس از تطبیق هش، روی **More info → Run anyway** بزنید.
4. نصاب را اجرا کرده و یک بار درخواست **UAC** را تأیید کنید. نصب کاملاً آفلاین است و به‌صورت خودکار موارد زیر را نصب/ارتقا می‌دهد:
   - **تی‌درایو** (`%ProgramFiles%\T-Drive`) با MSVC Runtime ایستا
   - **WebView2 Runtime** (در صورت نبودن، از بستهٔ آفلاین همراه)
   - **WinFsp `2.2.26323`** (در صورت نبودن، قدیمی‌بودن یا آسیب‌دیدگی، به‌صورت بی‌صدا از MSI رسمی امضاشدهٔ داخلی)
   - پیام‌های شفاف فارسی و انگلیسی برای وضعیت نیاز به ری‌استارت (`3010`/`1641`)، لغو (`1602`/`1223`)، تداخل نصاب دیگر (`1618`) و خطا
5. برنامهٔ **T-Drive** را اجرا کرده و ویزارد ۷ مرحله‌ای را تکمیل کنید.

> **چرا فقط نصاب NSIS (بدون `.msi`)؟** Windows Installer اجازهٔ اجرای هم‌زمان یک `msiexec` داخلی (برای WinFsp) را درون یک نصاب `.msi` دیگر نمی‌دهد (خطای `1618`). نصاب NSIS همهٔ پیش‌نیازها را تمیز و با یک UAC اجرا می‌کند.

### تعمیر آفلاین WinFsp
اگر WinFsp بعدها حذف یا خراب شد، در برنامه از **تنظیمات ← وضعیت WinFsp** (یا مرحلهٔ ۲ ویزارد) روی **نصب / تعمیر WinFsp** بزنید تا بدون اینترنت از نسخهٔ داخل `%ProgramFiles%\T-Drive\prerequisites\` بازسازی شود. اسکریپت `Install-WinFsp.ps1` نیز آفلاین کار می‌کند.

> **نکته دربارهٔ حذف حساب:** حذف یک حساب در تی‌درایو **فقط داده‌های محلی** را پاک می‌کند و در صورت وجود آپلود ناتمام هشدار می‌دهد؛ هیچ فایلی از روی تلگرام حذف نمی‌شود.

---

## ساخت از سورس (Build)

```bash
# اجرای تست‌های Rust (با MockTelegramBackend؛ نیازی به حساب تلگرام نیست)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# تست دود آفلاین CLI
cargo run -p tdrive-cli -- smoke-test

# ساخت رابط کاربری React + Vite
cd apps/tdrive-desktop
npm ci
npm run typecheck
npm run build

# ساخت نصاب آفلاین ویندوز (روی ویندوز x64 پس از قراردادن WinFsp MSI در prerequisites/)
npx tauri build --target x86_64-pc-windows-msvc --bundles nsis
```

---

## محدودیت‌های شناخته‌شده

- ریسک `FLOOD_WAIT` و محدودیت حساب طبق قوانین استفاده از API تلگرام
- عدم تضمین نگهداری دائمی فایل‌ها توسط Saved Messages
- عدم پشتیبانی بومی از MTProxy در نسخهٔ `0.12.0` کتابخانهٔ `grammers` (از پل محلی SOCKS5 استفاده کنید)
- کتابخانهٔ `grammers` هنوز ممیزی امنیتی رسمی نداشته است
- نصب‌کننده‌های بدون امضای دیجیتال با هشدار SmartScreen مواجه می‌شوند

## مجوز و قدردانی از WinFsp

تی‌درایو تحت مجوز **GPL-3.0-or-later** منتشر شده است. فایل‌های [LICENSE](LICENSE) و [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) را ببینید.

این برنامه شامل نصاب رسمی و بدون تغییر **WinFsp - Windows File System Proxy, Copyright (C) Bill Zissimopoulos** ([https://github.com/winfsp/winfsp](https://github.com/winfsp/winfsp)) تحت مجوز GPLv3 با استثنای FLOSS (`installer/WinFsp-License.txt`) است.

</div>
