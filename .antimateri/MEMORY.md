# Project Memory — Storage Check Up

Updated: 2026-12-31 13:25 UTC | Branch: `main` | Remote: https://github.com/moesstudio/storage-check-up.git

## Summary
- **Stack**: Rust workspace + Tauri v2 desktop/mobile app + Debian 13 CLI & CasaOS headless NAS agent (embedded web dashboard) + Playwright e2e
- **Status**: Updated through 2026-12-29 with Debian 13 CLI, CasaOS headless NAS agent, and `smartctl` SAT/NVMe fallback fixes. Local `target/` and 2 untracked generated Tauri schema files (`apps/tauri/src-tauri/gen/schemas/android-schema.json`, `mobile-schema.json`) exist.
- **Notes**: Supports desktop (macOS/Windows/Linux), Android/iOS mobile estimated health & custom launcher icons, and CasaOS/Debian 13 headless NAS monitoring with embedded web dashboard.

## Recent Commits
- `ea90cb2 fix: stop misclassifying smartctl open errors as standby, add SAT/NVMe fallback, and set CasaOS icon`
- `1a2ca7f feat: add Debian 13 CLI and CasaOS headless NAS agent with embedded web dashboard`
- `b762f0e feat: add mobile estimated health and custom Android launcher icons`
- `34a81ef fix: add mobile safe-area top padding for Android edge-to-edge status bar`

## Preserved Local Data & Structure
- **Important preserved items**: `.env.example`, `Icon Storage Check Up.jpeg`, `apps/`, `crates/`, `deploy/`, `e2e/`, `.git/`
- **Top-level entries**: `.antimateri`, `.env.example`, `.git`, `.github`, `.gitignore`, `Cargo.lock`, `Cargo.toml`, `Icon Storage Check Up.jpeg`, `LICENSE`, `README.md`, `apps`, `crates`, `deploy`, `e2e`, `target`

## Restore / Rebuild Commands After Moving
- `cargo check`

## Next Steps
- Add the new parent folder path to Antimateri **Allowed Paths**, then resume work directly from this `.antimateri/MEMORY.md` without rescanning the full repository.
