# Multi-stage Dockerfile for Storage Check Up Headless NAS Agent (Debian 13 / CasaOS)

# Stage 1: Build responsive React Web Dashboard UI
FROM node:22-bookworm-slim AS ui-builder
WORKDIR /src/apps/tauri/ui
COPY apps/tauri/ui/package*.json ./
RUN npm ci
COPY apps/tauri/ui ./
RUN npm run build

# Stage 2: Build headless Rust scu-agent binary
FROM rust:1-bookworm AS rust-builder
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY apps/tauri/src-tauri/Cargo.toml apps/tauri/src-tauri/build.rs ./apps/tauri/src-tauri/
COPY apps/tauri/src-tauri/src ./apps/tauri/src-tauri/src
RUN cargo build --release -p scu-agent --bin scu-agent

# Stage 3: Minimal Debian 13 (Trixie) runtime with smartmontools & nvme-cli
FROM debian:trixie-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends \
      smartmontools \
      nvme-cli \
      ca-certificates \
      curl \
    && rm -rf /var/lib/apt/lists/*

COPY --from=rust-builder /src/target/release/scu-agent /usr/local/bin/scu-agent
COPY --from=ui-builder /src/apps/tauri/ui/dist /app/ui

ENV SCU_BIND_ADDR=0.0.0.0:7420 \
    SCU_DB_PATH=/data/scu.db \
    SCU_WEB_DIR=/app/ui \
    SCU_POLL_SECS=30 \
    SCU_RETENTION_DAYS=90

VOLUME ["/data"]
EXPOSE 7420

HEALTHCHECK --interval=30s --timeout=5s --retries=3 \
  CMD curl -fsS http://127.0.0.1:7420/api/v1/health || exit 1

ENTRYPOINT ["/usr/local/bin/scu-agent"]
