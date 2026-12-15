# Storage Check Up

Cross-platform, dark-mode-first storage health monitor and S.M.A.R.T. diagnostics suite written in Rust and Tauri 2.0.

## Highlights

- **Transparent Health % Breakdown:** Explains exact point deductions per S.M.A.R.T. / NVMe counter in plain language instead of opaque percentages.
- **Cross-Platform Rust Core:** Shared workspace (`scu-core`, `scu-store`, `scu-platform`, `scu-agent`, and `apps/tauri`) supporting macOS, Windows, Linux, and mobile companion views.
- **Event-Driven & Wake-Safe:** Low-overhead telemetry with SQLite WAL persistence and thermal/health alert rules.
- **3-Layer Destructive Write Guards:** Refuses mounted boot drives, blocks remote destructive triggers, and requires typed serial confirmation (`serial_last4`).
- **Modern Alert Webhooks & Masked Exports:** Built-in Discord, Slack, Telegram, `ntfy`, Resend email, and HMAC-signed JSON alerts, plus HTML/JSON/CSV/TXT exports with serial redaction enabled by default.

## Quick Start

```bash
# Build frontend UI
npm --prefix apps/tauri/ui ci
npm --prefix apps/tauri/ui run build

# Run Rust workspace tests
cargo test --workspace

# Run Playwright E2E + Axe accessibility suite
npm --prefix apps/tauri/ui run test:e2e
```

## License

MIT License — Copyright (c) 2026 Mustamar. See [LICENSE](LICENSE).
