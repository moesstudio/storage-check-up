use chrono::{Duration, Utc};

use crate::identity::normalize_drive_id;
use crate::models::{
    AlertChannel, AlertMetric, AlertRule, DriveHardwareInfo, DriveInterface, DriveSummary,
    LogEvent, LogSeverity, NodeStatus, OsPlatform, PartitionInfo, PerformanceSample, RemoteNode,
    SmartAttribute, SmartSeverity, TemperatureSample,
};
use crate::scoring::evaluate_drive_health;

pub trait StorageBackend: Send + Sync {
    fn discover_local_node(&self) -> RemoteNode;
    fn discover_drives(&self) -> Vec<(DriveSummary, DriveHardwareInfo, Vec<SmartAttribute>)>;
    fn read_performance_sample(&self, drive_id: &str) -> Option<PerformanceSample>;
}

pub struct DemoDataset {
    pub nodes: Vec<RemoteNode>,
    pub drives: Vec<(DriveSummary, DriveHardwareInfo, Vec<SmartAttribute>)>,
    pub temp_samples: Vec<(String, Vec<TemperatureSample>)>,
    pub perf_samples: Vec<(String, Vec<PerformanceSample>)>,
    pub alert_rules: Vec<AlertRule>,
    pub logs: Vec<LogEvent>,
}

/// Deterministic baseline seed used for in-memory tests and multi-drive previews.
pub fn build_demo_dataset() -> DemoDataset {
    let now = Utc::now();
    let now_str = now.to_rfc3339();

    let local_node = RemoteNode {
        id: "node-local".to_string(),
        name: "MacBook-Pro-Workstation".to_string(),
        os_platform: OsPlatform::Macos,
        agent_version: "0.1.0".to_string(),
        endpoint_url: None,
        public_key_fingerprint: Some("ed25519:7f3a:91c2:44b8:0e12".to_string()),
        last_heartbeat_at: Some(now_str.clone()),
        status: NodeStatus::Online,
        is_local: true,
    };

    let nas_node = RemoteNode {
        id: "node-homelab-nas".to_string(),
        name: "homelab-nas-01".to_string(),
        os_platform: OsPlatform::Linux,
        agent_version: "0.1.0".to_string(),
        endpoint_url: Some("https://192.168.1.42:9443".to_string()),
        public_key_fingerprint: Some("ed25519:9a20:55d1:88c4:3b01".to_string()),
        last_heartbeat_at: Some((now - Duration::seconds(12)).to_rfc3339()),
        status: NodeStatus::Online,
        is_local: false,
    };

    let offline_node = RemoteNode {
        id: "node-studio-win".to_string(),
        name: "studio-workstation".to_string(),
        os_platform: OsPlatform::Windows,
        agent_version: "0.1.0".to_string(),
        endpoint_url: Some("https://192.168.1.88:9443".to_string()),
        public_key_fingerprint: Some("ed25519:1c4e:22a9:71f0:5d66".to_string()),
        last_heartbeat_at: Some((now - Duration::hours(4)).to_rfc3339()),
        status: NodeStatus::Offline,
        is_local: false,
    };

    // Drive 1: Local healthy NVMe
    let d1_id = normalize_drive_id("node-local", "/dev/disk0", "04C0A061223BA02E");
    let d1_attrs = vec![
        make_attr(&d1_id, 205, "Percentage Used", Some(98), Some(98), Some(10), "2", "%", SmartSeverity::Ok, 0, "SSD wear indicator across rated program/erase cycles.", &now_str),
        make_attr(&d1_id, 194, "Drive Temperature", Some(38), Some(52), Some(0), "38", "°C", SmartSeverity::Ok, 0, "Controller and NAND package temperature.", &now_str),
        make_attr(&d1_id, 9, "Power-On Hours", Some(100), Some(100), Some(0), "1420", "hrs", SmartSeverity::Ok, 0, "Cumulative active operating hours.", &now_str),
        make_attr(&d1_id, 214, "Media & Data Integrity Errors", Some(100), Some(100), Some(0), "0", "errors", SmartSeverity::Ok, 0, "Uncorrectable data integrity errors detected by controller.", &now_str),
        make_attr(&d1_id, 177, "Available Spare", Some(100), Some(100), Some(10), "100", "%", SmartSeverity::Ok, 0, "Remaining reserve NAND blocks available for remapping.", &now_str),
    ];
    let d1_eval = evaluate_drive_health(DriveInterface::NVMe, true, &d1_attrs, Some(38.0), Some(1420));
    let d1_summary = DriveSummary {
        id: d1_id.clone(),
        node_id: "node-local".to_string(),
        node_name: local_node.name.clone(),
        is_remote: false,
        device_path: "/dev/disk0".to_string(),
        model: "APPLE SSD AP0512Z".to_string(),
        serial: "04C0A061223BA02E".to_string(),
        firmware: "241.40.4".to_string(),
        interface: DriveInterface::NVMe,
        capacity_bytes: 500_277_792_768,
        health_pct: Some(d1_eval.health_pct),
        performance_pct: Some(d1_eval.performance_pct),
        status_text: d1_eval.status_text.clone(),
        estimated_days_left: d1_eval.estimated_days_left,
        power_on_hours: Some(1420),
        total_bytes_written: Some(18_420_000_000_000),
        temp_current_c: Some(38.0),
        temp_min_c: Some(31.0),
        temp_max_c: Some(46.0),
        supports_smart: true,
        is_system_boot: true,
        usb_bridge_limited: false,
        last_seen_at: now_str.clone(),
    };
    let d1_hw = DriveHardwareInfo {
        drive_id: d1_id.clone(),
        model: d1_summary.model.clone(),
        serial: d1_summary.serial.clone(),
        firmware: d1_summary.firmware.clone(),
        interface: DriveInterface::NVMe,
        transport_mode: "Apple Fabric PCIe Gen4 x4".to_string(),
        capacity_bytes: d1_summary.capacity_bytes,
        sector_size_bytes: 4096,
        trim_supported: true,
        smart_supported: true,
        buffer_size_bytes: None,
        form_factor: "Integrated NAND Module".to_string(),
        bus_detail: "Apple ANS3 Controller (NVMe 1.4)".to_string(),
        usb_bridge_chip: None,
        partitions: vec![
            PartitionInfo {
                name: "iSCPreboot".to_string(),
                device_node: "/dev/disk0s1".to_string(),
                filesystem: "APFS".to_string(),
                mount_point: None,
                size_bytes: 576_716_800,
                used_bytes: Some(412_000_000),
            },
            PartitionInfo {
                name: "Macintosh HD".to_string(),
                device_node: "/dev/disk0s2".to_string(),
                filesystem: "APFS".to_string(),
                mount_point: Some("/".to_string()),
                size_bytes: 494_332_366_848,
                used_bytes: Some(268_400_000_000),
            },
        ],
    };

    // Drive 2: Warning SATA SSD with 4 pending sectors (-14 pts -> 86%)
    let d2_id = normalize_drive_id("node-local", "/dev/disk4", "S64HNS0T804219A");
    let d2_attrs = vec![
        make_attr(&d2_id, 197, "Current Pending Sector Count", Some(96), Some(96), Some(0), "4", "sectors", SmartSeverity::Warn, 14, "Sectors awaiting reallocation on next write. Back up important files soon.", &now_str),
        make_attr(&d2_id, 5, "Reallocated Sectors Count", Some(100), Some(100), Some(10), "0", "sectors", SmartSeverity::Ok, 0, "Count of bad sectors already moved to spare area.", &now_str),
        make_attr(&d2_id, 194, "Drive Temperature", Some(52), Some(42), Some(0), "48", "°C", SmartSeverity::Warn, 0, "Internal drive thermistor reading.", &now_str),
        make_attr(&d2_id, 199, "UDMA CRC Error Count", Some(100), Some(100), Some(0), "0", "errors", SmartSeverity::Ok, 0, "Data transfer errors across the SATA/USB cable.", &now_str),
        make_attr(&d2_id, 9, "Power-On Hours", Some(92), Some(92), Some(0), "8920", "hrs", SmartSeverity::Ok, 0, "Cumulative active operating hours.", &now_str),
    ];
    let d2_eval = evaluate_drive_health(DriveInterface::SATA, true, &d2_attrs, Some(48.0), Some(8920));
    let d2_summary = DriveSummary {
        id: d2_id.clone(),
        node_id: "node-local".to_string(),
        node_name: local_node.name.clone(),
        is_remote: false,
        device_path: "/dev/disk4".to_string(),
        model: "Samsung SSD 870 EVO 2TB".to_string(),
        serial: "S64HNS0T804219A".to_string(),
        firmware: "SVT02B6Q".to_string(),
        interface: DriveInterface::SATA,
        capacity_bytes: 2_000_398_934_016,
        health_pct: Some(d2_eval.health_pct),
        performance_pct: Some(d2_eval.performance_pct),
        status_text: d2_eval.status_text.clone(),
        estimated_days_left: d2_eval.estimated_days_left,
        power_on_hours: Some(8920),
        total_bytes_written: Some(42_900_000_000_000),
        temp_current_c: Some(48.0),
        temp_min_c: Some(34.0),
        temp_max_c: Some(53.0),
        supports_smart: true,
        is_system_boot: false,
        usb_bridge_limited: false,
        last_seen_at: now_str.clone(),
    };
    let d2_hw = DriveHardwareInfo {
        drive_id: d2_id.clone(),
        model: d2_summary.model.clone(),
        serial: d2_summary.serial.clone(),
        firmware: d2_summary.firmware.clone(),
        interface: DriveInterface::SATA,
        transport_mode: "SATA 6.0 Gb/s (UASP SAT Bridge)".to_string(),
        capacity_bytes: d2_summary.capacity_bytes,
        sector_size_bytes: 512,
        trim_supported: true,
        smart_supported: true,
        buffer_size_bytes: Some(2_147_483_648),
        form_factor: "2.5-inch 7mm".to_string(),
        bus_detail: "Thunderbolt Dock SAT Pass-Through".to_string(),
        usb_bridge_chip: Some("ASMedia ASM2362 (SAT)".to_string()),
        partitions: vec![PartitionInfo {
            name: "ProjectScratch".to_string(),
            device_node: "/dev/disk4s2".to_string(),
            filesystem: "APFS".to_string(),
            mount_point: Some("/Volumes/ProjectScratch".to_string()),
            size_bytes: 1_999_800_000_000,
            used_bytes: Some(1_120_000_000_000),
        }],
    };

    // Drive 3: USB enclosure blocking S.M.A.R.T. + long 60+ char model name
    let d3_id = normalize_drive_id("node-local", "/dev/disk5", "USB9910428812F");
    let d3_eval = evaluate_drive_health(DriveInterface::USB, false, &[], None, None);
    let d3_summary = DriveSummary {
        id: d3_id.clone(),
        node_id: "node-local".to_string(),
        node_name: local_node.name.clone(),
        is_remote: false,
        device_path: "/dev/disk5".to_string(),
        model: "Portable USB 3.2 Gen2 NVMe Backup Enclosure Archive Drive Edition 4TB".to_string(),
        serial: "USB9910428812F".to_string(),
        firmware: "1.04".to_string(),
        interface: DriveInterface::USB,
        capacity_bytes: 4_000_787_030_016,
        health_pct: None,
        performance_pct: Some(100),
        status_text: d3_eval.status_text.clone(),
        estimated_days_left: None,
        power_on_hours: None,
        total_bytes_written: None,
        temp_current_c: None,
        temp_min_c: None,
        temp_max_c: None,
        supports_smart: false,
        is_system_boot: false,
        usb_bridge_limited: true,
        last_seen_at: now_str.clone(),
    };
    let d3_hw = DriveHardwareInfo {
        drive_id: d3_id.clone(),
        model: d3_summary.model.clone(),
        serial: d3_summary.serial.clone(),
        firmware: d3_summary.firmware.clone(),
        interface: DriveInterface::USB,
        transport_mode: "USB 3.2 Gen 2 (10 Gbps)".to_string(),
        capacity_bytes: d3_summary.capacity_bytes,
        sector_size_bytes: 4096,
        trim_supported: false,
        smart_supported: false,
        buffer_size_bytes: None,
        form_factor: "External USB Enclosure".to_string(),
        bus_detail: "USB Mass Storage (BOT)".to_string(),
        usb_bridge_chip: Some("Generic Bridge (S.M.A.R.T. pass-through blocked)".to_string()),
        partitions: vec![PartitionInfo {
            name: "TimeMachineVault".to_string(),
            device_node: "/dev/disk5s2".to_string(),
            filesystem: "APFS".to_string(),
            mount_point: Some("/Volumes/TimeMachineVault".to_string()),
            size_bytes: 4_000_200_000_000,
            used_bytes: Some(2_450_000_000_000),
        }],
    };

    // Drive 4: Remote NAS critical drive
    let d4_id = normalize_drive_id("node-homelab-nas", "/dev/sda", "WD-WCC7K4RT9102");
    let d4_attrs = vec![
        make_attr(&d4_id, 5, "Reallocated Sectors Count", Some(62), Some(62), Some(36), "12", "sectors", SmartSeverity::Critical, 36, "Bad sectors replaced by spare tracks.", &now_str),
        make_attr(&d4_id, 198, "Offline Uncorrectable Sector Count", Some(78), Some(78), Some(0), "4", "sectors", SmartSeverity::Critical, 24, "Uncorrectable read errors during background scan.", &now_str),
        make_attr(&d4_id, 194, "Drive Temperature", Some(41), Some(35), Some(0), "57", "°C", SmartSeverity::Critical, 0, "HDD enclosure thermal sensor.", &now_str),
        make_attr(&d4_id, 9, "Power-On Hours", Some(64), Some(64), Some(0), "31420", "hrs", SmartSeverity::Ok, 0, "Cumulative spindle hours.", &now_str),
    ];
    let d4_eval = evaluate_drive_health(DriveInterface::SATA, true, &d4_attrs, Some(57.0), Some(31420));
    let d4_summary = DriveSummary {
        id: d4_id.clone(),
        node_id: "node-homelab-nas".to_string(),
        node_name: nas_node.name.clone(),
        is_remote: true,
        device_path: "/dev/sda".to_string(),
        model: "WDC WD80EFZX-68UW8N0".to_string(),
        serial: "WD-WCC7K4RT9102".to_string(),
        firmware: "83.H0A83".to_string(),
        interface: DriveInterface::SATA,
        capacity_bytes: 8_001_563_222_016,
        health_pct: Some(d4_eval.health_pct),
        performance_pct: Some(d4_eval.performance_pct),
        status_text: d4_eval.status_text.clone(),
        estimated_days_left: d4_eval.estimated_days_left,
        power_on_hours: Some(31420),
        total_bytes_written: None,
        temp_current_c: Some(57.0),
        temp_min_c: Some(33.0),
        temp_max_c: Some(59.0),
        supports_smart: true,
        is_system_boot: false,
        usb_bridge_limited: false,
        last_seen_at: now_str.clone(),
    };
    let d4_hw = DriveHardwareInfo {
        drive_id: d4_id.clone(),
        model: d4_summary.model.clone(),
        serial: d4_summary.serial.clone(),
        firmware: d4_summary.firmware.clone(),
        interface: DriveInterface::SATA,
        transport_mode: "SATA 6.0 Gb/s (5400 RPM NAS)".to_string(),
        capacity_bytes: d4_summary.capacity_bytes,
        sector_size_bytes: 4096,
        trim_supported: false,
        smart_supported: true,
        buffer_size_bytes: Some(134_217_728),
        form_factor: "3.5-inch LFF".to_string(),
        bus_detail: "LSI SAS3008 HBA (IT Mode)".to_string(),
        usb_bridge_chip: None,
        partitions: vec![PartitionInfo {
            name: "zfs_pool_archive".to_string(),
            device_node: "/dev/sda1".to_string(),
            filesystem: "ZFS".to_string(),
            mount_point: Some("/mnt/tank".to_string()),
            size_bytes: 8_001_000_000_000,
            used_bytes: Some(5_720_000_000_000),
        }],
    };

    let temp_series_for = |base: f64| -> Vec<TemperatureSample> {
        (0..24)
            .rev()
            .map(|i| {
                let offset = ((i as f64) * 0.7).sin() * 3.5;
                TemperatureSample {
                    recorded_at: (now - Duration::hours(i)).to_rfc3339(),
                    temp_c: ((base + offset) * 10.0).round() / 10.0,
                }
            })
            .collect()
    };

    let perf_series_for = |read_mb: u64, write_mb: u64| -> Vec<PerformanceSample> {
        (0..20)
            .rev()
            .map(|i| {
                let wave = ((i % 5) as u64) * 18;
                PerformanceSample {
                    recorded_at: (now - Duration::seconds(i * 3)).to_rfc3339(),
                    read_bps: (read_mb + wave) * 1_000_000,
                    write_bps: (write_mb + wave / 2) * 1_000_000,
                    read_iops: (read_mb * 90) + wave * 12,
                    write_iops: (write_mb * 75) + wave * 9,
                    active_pct: (18.0 + (i % 6) as f64 * 6.5).min(95.0),
                }
            })
            .collect()
    };

    let alert_rules = vec![
        AlertRule {
            id: "rule-global-temp".to_string(),
            drive_id: None,
            metric: AlertMetric::Temp,
            warn_threshold: 50.0,
            critical_threshold: 60.0,
            channels: vec![AlertChannel::OsNotify, AlertChannel::Sound],
            webhook_url: None,
            enabled: true,
        },
        AlertRule {
            id: "rule-global-health".to_string(),
            drive_id: None,
            metric: AlertMetric::Health,
            warn_threshold: 85.0,
            critical_threshold: 60.0,
            channels: vec![AlertChannel::OsNotify, AlertChannel::Discord],
            webhook_url: Some("https://discord.com/api/webhooks/example".to_string()),
            enabled: true,
        },
    ];

    let logs = vec![
        LogEvent {
            id: "log-1".to_string(),
            drive_id: Some(d4_id.clone()),
            drive_model: Some(d4_summary.model.clone()),
            node_id: "node-homelab-nas".to_string(),
            occurred_at: (now - Duration::minutes(18)).to_rfc3339(),
            severity: LogSeverity::Critical,
            code: "TEMP_HIGH".to_string(),
            message: "Temperature reached 57.0 °C on WDC WD80EFZX-68UW8N0 (warning limit 50 °C).".to_string(),
            acknowledged: false,
        },
        LogEvent {
            id: "log-2".to_string(),
            drive_id: Some(d2_id.clone()),
            drive_model: Some(d2_summary.model.clone()),
            node_id: "node-local".to_string(),
            occurred_at: (now - Duration::hours(3)).to_rfc3339(),
            severity: LogSeverity::Warn,
            code: "SMART_PENDING_SECTOR".to_string(),
            message: "4 pending sectors detected (-14 pts Health). Back up important files soon.".to_string(),
            acknowledged: false,
        },
        LogEvent {
            id: "log-3".to_string(),
            drive_id: Some(d1_id.clone()),
            drive_model: Some(d1_summary.model.clone()),
            node_id: "node-local".to_string(),
            occurred_at: (now - Duration::hours(12)).to_rfc3339(),
            severity: LogSeverity::Info,
            code: "MONITOR_STARTED".to_string(),
            message: "Event-driven disk monitor initialized cleanly for APPLE SSD AP0512Z.".to_string(),
            acknowledged: true,
        },
    ];

    DemoDataset {
        nodes: vec![local_node, nas_node, offline_node],
        drives: vec![
            (d1_summary, d1_hw, d1_attrs),
            (d2_summary, d2_hw, d2_attrs),
            (d3_summary, d3_hw, Vec::new()),
            (d4_summary, d4_hw, d4_attrs),
        ],
        temp_samples: vec![
            (d1_id.clone(), temp_series_for(38.0)),
            (d2_id.clone(), temp_series_for(47.0)),
            (d4_id.clone(), temp_series_for(55.0)),
        ],
        perf_samples: vec![
            (d1_id, perf_series_for(1850, 1220)),
            (d2_id, perf_series_for(460, 390)),
            (d3_id, perf_series_for(320, 240)),
            (d4_id, perf_series_for(145, 118)),
        ],
        alert_rules,
        logs,
    }
}

#[allow(clippy::too_many_arguments)]
fn make_attr(
    drive_id: &str,
    attr_id: u32,
    name: &str,
    current_val: Option<i64>,
    worst_val: Option<i64>,
    threshold_val: Option<i64>,
    raw_value: &str,
    normalized_unit: &str,
    severity: SmartSeverity,
    deduction_pts: u8,
    description: &str,
    updated_at: &str,
) -> SmartAttribute {
    SmartAttribute {
        id: format!("{}:{}", drive_id, attr_id),
        drive_id: drive_id.to_string(),
        attr_id,
        name: name.to_string(),
        current_val,
        worst_val,
        threshold_val,
        raw_value: raw_value.to_string(),
        normalized_unit: normalized_unit.to_string(),
        severity,
        deduction_pts,
        description: description.to_string(),
        updated_at: updated_at.to_string(),
    }
}
