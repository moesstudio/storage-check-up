#!/usr/bin/env bash
set -euo pipefail

# Native installer for Debian 13 (Trixie) CLI / CasaOS NAS hosts
if [ "$(id -u)" -ne 0 ]; then
  echo "Please run as root: sudo bash install-debian-nas.sh" >&2
  exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
INSTALL_DIR="/opt/storage-check-up"
STATE_DIR="/var/lib/storage-check-up"

echo "[1/4] Installing S.M.A.R.T. utilities (smartmontools, nvme-cli)..."
apt-get update -y
apt-get install -y --no-install-recommends smartmontools nvme-cli ca-certificates

echo "[2/4] Installing scu-agent binary and Web UI to ${INSTALL_DIR}..."
mkdir -p "${INSTALL_DIR}/ui" "${STATE_DIR}"
install -m 0755 "${SCRIPT_DIR}/scu-agent" "${INSTALL_DIR}/scu-agent"
if [ -d "${SCRIPT_DIR}/ui" ]; then
  rm -rf "${INSTALL_DIR}/ui"
  cp -r "${SCRIPT_DIR}/ui" "${INSTALL_DIR}/ui"
fi

echo "[3/4] Installing systemd service..."
install -m 0644 "${SCRIPT_DIR}/scu-agent.service" /etc/systemd/system/scu-agent.service
systemctl daemon-reload
systemctl enable --now scu-agent.service

LAN_IP="$(hostname -I 2>/dev/null | awk '{print $1}' || echo '127.0.0.1')"
echo "[4/4] Done! Storage Check Up NAS Agent is running."
echo "  Dashboard: http://${LAN_IP}:7420"
echo "  Healthcheck: http://${LAN_IP}:7420/api/v1/health"
echo "  Logs: journalctl -u scu-agent -f"
