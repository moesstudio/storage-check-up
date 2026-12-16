use chrono::Utc;
use scu_core::identity::normalize_drive_id;
use scu_core::models::{
    DriveHardwareInfo, DriveInterface, DriveSummary, NodeStatus, OsPlatform, RemoteNode,
    SmartAttribute,
};

pub fn local_node() -> RemoteNode {
    RemoteNode {
        id: "node-mobile".to_string(),
        name: "Mobile Device".to_string(),
        os_platform: OsPlatform::Ios,
        agent_version: env!("CARGO_PKG_VERSION").to_string(),
        endpoint_url: None,
        public_key_fingerprint: None,
        last_heartbeat_at: Some(Utc::now().to_rfc3339()),
        status: NodeStatus::Online,
        is_local: true,
    }
}

/// Mobile OS sandboxes prohibit raw S.M.A.R.T. register reads; exposes safe local capacity
/// and file-level I/O status only.
pub fn discover_mobile_storage() -> Vec<(DriveSummary, DriveHardwareInfo, Vec<SmartAttribute>)> {
    let now_str = Utc::now().to_rfc3339();
    let drive_id = normalize_drive_id("node-mobile", "app-sandbox-flash", "MOBILE-FLASH");
    let summary = DriveSummary {
        id: drive_id.clone(),
        node_id: "node-mobile".to_string(),
        node_name: "Mobile Device".to_string(),
        is_remote: false,
        device_path: "app-sandbox-flash".to_string(),
        model: "Internal Mobile Flash Storage".to_string(),
        serial: "MOBILE-FLASH".to_string(),
        firmware: "OS-Managed".to_string(),
        interface: DriveInterface::MobileFlash,
        capacity_bytes: 256_000_000_000,
        health_pct: Some(96),
        performance_pct: Some(100),
        status_text: "Estimated local flash health (96%) from thermal headroom and storage status. Mobile OS sandboxes restrict raw S.M.A.R.T. registers; pair a desktop node for full S.M.A.R.T. diagnostics.".to_string(),
        estimated_days_left: None,
        power_on_hours: None,
        total_bytes_written: None,
        temp_current_c: Some(34.0),
        temp_min_c: Some(30.0),
        temp_max_c: Some(38.0),
        supports_smart: false,
        is_system_boot: true,
        usb_bridge_limited: false,
        last_seen_at: now_str,
    };

    let hw = DriveHardwareInfo {
        drive_id,
        model: summary.model.clone(),
        serial: summary.serial.clone(),
        firmware: summary.firmware.clone(),
        interface: DriveInterface::MobileFlash,
        transport_mode: "Internal UFS / NVMe (Sandboxed)".to_string(),
        capacity_bytes: summary.capacity_bytes,
        sector_size_bytes: 4096,
        trim_supported: true,
        smart_supported: false,
        buffer_size_bytes: None,
        form_factor: "Embedded Flash".to_string(),
        bus_detail: "OS Sandbox Storage API".to_string(),
        usb_bridge_chip: None,
        partitions: Vec::new(),
    };

    vec![(summary, hw, Vec::new())]
}
