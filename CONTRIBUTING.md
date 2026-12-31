# Contributing to T-Drive

Thank you for helping improve T-Drive!

## Guidelines

1. **License:** By submitting a contribution, you agree that it will be licensed under **GPL-3.0-or-later**.
2. **Never commit secrets:** Do **not** commit `api_id`, `api_hash`, session files, `.sqlite` databases, `.env` files, or real phone numbers. T-Drive ships with zero built-in Telegram API credentials.
3. **No telemetry:** Do not add analytics, trackers, or unrequested external calls.
4. **Verify crate APIs:** Do not invent `grammers` or `winfsp` APIs. Check the pinned upstream sources.
5. **Bilingual UI:** Every new user-facing string in `apps/tdrive-desktop` must be added to both English (`en`) and Persian (`fa`, RTL-safe) translations with proper `.ltr-token` isolation for numbers, paths, phone numbers, and API values.

## Development Setup

```bash
# Rust workspace tests (uses MockTelegramBackend — no Telegram account needed)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Headless smoke test
cargo run -p tdrive-cli -- smoke-test

# Frontend type-check & production build
cd apps/tdrive-desktop
npm ci
npm run typecheck
npm run build
```

For Windows testing with WinFsp, run T-Drive's offline NSIS installer (which installs the pinned signed WinFsp `2.2.26323` MSI) or pass the verified MSI to `installer/Install-WinFsp.ps1`, then run `cargo test --workspace` on Windows 10/11 x64.

## Pull Requests

- Keep commits small, focused, and logical.
- Ensure CI passes (`fmt`, `clippy`, `tests`, frontend build).
- Update `CHANGELOG.md` under `[Unreleased]` for user-visible changes.
