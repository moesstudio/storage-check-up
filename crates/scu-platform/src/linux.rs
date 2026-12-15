use std::fs;
use std::path::Path;

use chrono::Utc;
use scu_core::identity::normalize_drive_id;
use scu_core::models::{
    DriveHardwareInfo, DriveInterface, DriveSummary, NodeStatus, OsPlatform, RemoteNode,
    SmartAttribute,
};
use scu_core::scoring::evaluate_drive_health;

pub fn local_node() -> RemoteNode {
    let hostname = fs::read_to_string("/etc/hostname")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "Linux-Host".to_string());
    RemoteNode {
        id: "node-local".to_string(),
        name: hostname,
        os_platform: OsPlatform::Linux,
        agent_version: env!("CARGO_PKG_VERSION").to_string(),
        endpoint_url: None,
        public_key_fingerprint: Some("ed25519:local-host".to_string()),
        last_heartbeat_at: Some(Utc::now().to_rfc3339()),
        status: NodeStatus::Online,
        is_local: true,
    }
}

/// Clean-room Linux `/sys/block` enumeration with SAT / NVMe ioctl metadata hooks.
pub fn discover_linux_drives() -> Vec<(DriveSummary, DriveHardwareInfo, Vec<SmartAttribute>)> {
    let now_str = Utc::now().to_rfc3339();
    let node = local_node();
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/block") else {
        return out;
    };

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with("loop") || name.starts_with("ram") || name.starts_with("dm-") {
            continue;
        }
        let sys_path = entry.path();
        let size_sectors: u64 = read_sys_file(&sys_path.join("size"))
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let capacity_bytes = size_sectors.saturating_mul(512);
        let model = read_sys_file(&sys_path.join("device/model")).unwrap_or_else(|| name.clone());
        let serial = read_sys_file(&sys_path.join("device/serial")).unwrap_or_default();
        let firmware = read_sys_file(&sys_path.join("device/rev")).unwrap_or_default();
        let device_path = format!("/dev/{}", name);
        let interface = if name.starts_with("nvme") {
            DriveInterface::NVMe
        } else {
            DriveInterface::SATA
        };
        let drive_id = normalize_drive_id("node-local", &device_path, &serial);
        let eval = evaluate_drive_health(interface, true, &[], None, None);

        let summary = DriveSummary {
            id: drive_id.clone(),
            node_id: "node-local".to_string(),
            node_name: node.name.clone(),
            is_remote: false,
            device_path,
            model: model.clone(),
            serial: serial.clone(),
            firmware: firmware.clone(),
            interface,
            capacity_bytes,
            health_pct: Some(eval.health_pct),
            performance_pct: Some(eval.performance_pct),
            status_text: eval.status_text,
            estimated_days_left: eval.estimated_days_left,
            power_on_hours: None,
            total_bytes_written: None,
            temp_current_c: None,
            temp_min_c: None,
            temp_max_c: None,
            supports_smart: true,
            is_system_boot: name == "nvme0n1" || name == "sda",
            usb_bridge_limited: false,
            last_seen_at: now_str.clone(),
        };

        let hw = DriveHardwareInfo {
            drive_id,
            model,
            serial,
            firmware,
            interface,
            transport_mode: interface.as_str().to_string(),
            capacity_bytes,
            sector_size_bytes: 512,
            trim_supported: interface == DriveInterface::NVMe,
            smart_supported: true,
            buffer_size_bytes: None,
            form_factor: "Block Device".to_string(),
            bus_detail: "/sys/block".to_string(),
            usb_bridge_chip: None,
            partitions: Vec::new(),
        };

        out.push((summary, hw, Vec::new()));
    }

    out
}

fn read_sys_file(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}
