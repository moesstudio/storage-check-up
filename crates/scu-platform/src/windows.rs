use chrono::Utc;
use scu_core::models::{
    DriveHardwareInfo, DriveSummary, NodeStatus, OsPlatform, RemoteNode, SmartAttribute,
};

pub fn local_node() -> RemoteNode {
    RemoteNode {
        id: "node-local".to_string(),
        name: std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows-Host".to_string()),
        os_platform: OsPlatform::Windows,
        agent_version: env!("CARGO_PKG_VERSION").to_string(),
        endpoint_url: None,
        public_key_fingerprint: Some("ed25519:local-host".to_string()),
        last_heartbeat_at: Some(Utc::now().to_rfc3339()),
        status: NodeStatus::Online,
        is_local: true,
    }
}

/// Clean-room Windows storage enumeration interface (`\\.\PhysicalDriveN` / `DeviceIoControl`).
pub fn discover_windows_drives() -> Vec<(DriveSummary, DriveHardwareInfo, Vec<SmartAttribute>)> {
    Vec::new()
}
