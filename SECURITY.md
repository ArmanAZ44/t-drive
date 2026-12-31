# Security Policy

## Supported Versions

| Version | Supported |
| --- | --- |
| `1.x` | Yes |

## Security Model

- **Zero built-in API credentials:** T-Drive ships with no embedded `api_id` or `api_hash`, and CI/CD workflows inject no Telegram API secrets. Every user supplies their own credentials from `https://my.telegram.org`.
- **Secrets at rest:** On Windows, Telegram session auth keys, saved `api_hash`, SOCKS5 proxy passwords, and optional remembered vault keys are encrypted with **Windows DPAPI** (`CryptProtectData` / `CryptUnprotectData`, `CRYPTPROTECT_UI_FORBIDDEN`) under `%LOCALAPPDATA%\T-Drive\`.
- **Wizard state hygiene:** `wizard_state.json` persists step progress and non-secret options only. Login codes and 2FA passwords are structurally excluded from persistence.
- **No telemetry:** T-Drive performs no analytics, crash reporting, tracking, or background network calls outside your configured Telegram DC connections (and optional SOCKS5 proxy).
- **Client-side encryption (`TDE1`):** Optional end-to-end encryption uses **Argon2id** (`64 MiB`, `t=3`, `p=1`, random 16-byte salt) to wrap a random 32-byte master key, and **XChaCha20-Poly1305** with per-file HKDF/HMAC-SHA256 derived keys and 64 KiB independent AEAD blocks supporting authenticated range reads.
- **Memory hygiene:** In-memory secrets (`SecretString`, `SecretBytes`, `MasterKey`) implement `ZeroizeOnDrop` and redact output in `Debug`.
- **Foreign message protection:** T-Drive refuses to modify or delete Saved Messages it did not create (surfaced in `/Inbox`) unless you explicitly enable and confirm foreign deletion.
- **Multi-user safety:** Per-user data directories only (`%LOCALAPPDATA%`); never `%PROGRAMDATA%`.

## Limitations & Residual Risks

- `grammers` has not undergone a formal third-party cryptographic audit (noted by upstream).
- Metadata (message counts, upload timestamps, approximate file sizes) remains visible to Telegram unless encrypted names and padding are applied.
- Saved Messages is **not** a guaranteed backup service; losing access to your Telegram account or violating Telegram ToS can cause permanent data loss.
- Release builds are unsigned unless a maintainer supplies a code-signing certificate; Windows SmartScreen may warn on unsigned executables.

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities.

Instead, report vulnerabilities privately through GitHub Security Advisories (**Security → Report a vulnerability** on the repository). Include:
1. T-Drive version and OS version
2. Steps to reproduce
3. Potential impact

Never include real `api_hash`, phone numbers, login codes, 2FA passwords, or `session.bin` files in reports.
