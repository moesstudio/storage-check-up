# Storage Check Up

Cross-platform, dark-mode-first storage health monitor and S.M.A.R.T. diagnostics suite written in Rust and Tauri 2.0.

## Supported Platforms

- **macOS:** Apple Silicon (`aarch64-apple-darwin` `.dmg`) & Intel (`x86_64-apple-darwin` `.dmg`)
- **Windows:** x64 (`x86_64-pc-windows-msvc` `.zip`) & ARM64 (`aarch64-pc-windows-msvc` `.zip`)
- **Linux:** x64 (`x86_64-unknown-linux-gnu` `.tar.gz`)
- **Linux NAS (Debian 13 CLI & CasaOS):** Headless `scu-agent` binary with embedded Web Dashboard, standby-safe `smartctl -n standby`, Docker Compose (`deploy/casaos/docker-compose.yml`), and `systemd` unit
- **Mobile:** Android (`universal .apk` via Tauri 2.0) & iOS (via `cargo tauri ios build` / Xcode)

## Highlights

- **Transparent Health % Breakdown:** Explains exact point deductions per S.M.A.R.T. / NVMe counter in plain language instead of opaque percentages.
- **Cross-Platform Rust Core:** Shared workspace (`scu-core`, `scu-store`, `scu-platform`, `scu-agent`, and `apps/tauri`) supporting desktop and mobile companion workflows.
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

# Build desktop binaries (macOS Apple Silicon & Intel)
cargo build --release -p storage-check-up --target aarch64-apple-darwin
cargo build --release -p storage-check-up --target x86_64-apple-darwin

# Mobile (requires Android SDK/NDK or Xcode)
cd apps/tauri && npx @tauri-apps/cli@2 android build --apk
cd apps/tauri && npx @tauri-apps/cli@2 ios build
```

## NAS Deployment (Debian 13 CLI & CasaOS)

Run **Storage Check Up** completely headless on a Debian 13 CLI NAS with zero desktop dependencies. It polls physical drives using `smartctl -j -a -n standby` (never spinning up sleeping HDDs), exposes a web dashboard on port `7420`, sends Discord/Slack/Telegram/`ntfy` webhooks, and pairs via QR code with desktop & mobile apps.

### Option 1: CasaOS / Docker Compose

Import [deploy/casaos/docker-compose.yml](deploy/casaos/docker-compose.yml) as a Custom App in CasaOS, or build directly on the NAS:

```bash
docker build -f deploy/docker/Dockerfile -t storage-check-up-agent:latest .
docker compose -f deploy/casaos/docker-compose.yml up -d
# Open http://<nas-ip>:7420
```

### Option 2: Native Debian 13 `systemd` Service

Download `storage-check-up-nas-agent-linux-x64.tar.gz` from Releases, extract it, and run:

```bash
sudo bash install-debian-nas.sh
sudo systemctl status scu-agent
# Open http://<nas-ip>:7420
```

## License

MIT License — Copyright (c) 2026 Mustamar. See [LICENSE](LICENSE).
