use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use chrono::Utc;
use scu_core::identity::normalize_drive_id;
use scu_core::models::{
    DriveHardwareInfo, DriveInterface, DriveSummary, NodeStatus, OsPlatform, PartitionInfo,
    PerformanceSample, RemoteNode, SmartAttribute,
};
use scu_core::scoring::evaluate_drive_health;

use crate::smartctl::{parse_smartctl_json, ParsedSmartData};

pub fn local_node() -> RemoteNode {
    let hostname = fs::read_to_string("/etc/hostname")
        .map(|s| s.trim().to_string())
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Linux-Host".to_string());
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

/// Linux NAS & desktop discovery using `/sys/block`, `/proc/mounts`, and smartctl JSON
/// (uses `-n standby` only on rotational HDDs, with automatic `-d sat` / `-d nvme` fallback).
pub fn discover_linux_drives() -> Vec<(DriveSummary, DriveHardwareInfo, Vec<SmartAttribute>)> {
    let now_str = Utc::now().to_rfc3339();
    let node = local_node();
    let mounts = read_proc_mounts();
    let root_dev = mounts
        .iter()
        .find(|(_, (mp, _))| mp == "/")
        .map(|(dev, _)| dev.clone());
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/block") else {
        return out;
    };

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if should_skip_block_device(&name) {
            continue;
        }
        let sys_path = entry.path();
        let size_sectors: u64 = read_sys_file(&sys_path.join("size"))
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        if size_sectors == 0 {
            continue;
        }

        let sys_capacity = size_sectors.saturating_mul(512);
        let device_path = format!("/dev/{}", name);
        let is_usb = fs::canonicalize(&sys_path)
            .map(|p| p.to_string_lossy().contains("/usb"))
            .unwrap_or(false);
        let is_nvme = name.starts_with("nvme");
        let is_rotational = read_sys_file(&sys_path.join("queue/rotational"))
            .map(|s| s == "1")
            .unwrap_or(false);

        let mut interface = if is_usb {
            DriveInterface::USB
        } else if is_nvme {
            DriveInterface::NVMe
        } else if name.starts_with("vd") {
            DriveInterface::Virtual
        } else {
            DriveInterface::SATA
        };

        let mut model =
            read_sys_file(&sys_path.join("device/model")).unwrap_or_else(|| name.clone());
        let mut serial = read_sys_file(&sys_path.join("device/serial")).unwrap_or_default();
        let mut firmware = read_sys_file(&sys_path.join("device/rev")).unwrap_or_default();
        let mut capacity_bytes = sys_capacity;
        let mut sector_size_bytes: u32 =
            read_sys_file(&sys_path.join("queue/logical_block_size"))
                .and_then(|s| s.parse().ok())
                .unwrap_or(512);

        let partitions = discover_partitions(&sys_path, &name, &mounts);
        let is_boot = root_dev
            .as_deref()
            .map(|rd| rd == device_path || rd.starts_with(&format!("/dev/{}", name)))
            .unwrap_or(false)
            || partitions
                .iter()
                .any(|p| p.mount_point.as_deref() == Some("/"));

        let mut temp_c = read_hwmon_temp(&sys_path);
        let mut power_on_hours = None;
        let mut total_bytes_written = None;
        let mut supports_smart = !is_usb;
        let mut usb_bridge_limited = false;
        let mut attrs = Vec::new();
        let mut in_standby = false;
        let mut smart_error: Option<String> = None;
        let mut rotation_rate = Some(if is_rotational { 5400 } else { 0 });

        let initial_id = normalize_drive_id("node-local", &device_path, &serial);
        match query_smartctl(&device_path, is_rotational, is_nvme, &initial_id, &now_str) {
            SmartQueryOutcome::Parsed(parsed) => {
                if let Some(m) = parsed.model {
                    model = m;
                }
                if let Some(s) = parsed.serial {
                    serial = s;
                }
                if let Some(f) = parsed.firmware {
                    firmware = f;
                }
                if let Some(c) = parsed.capacity_bytes {
                    capacity_bytes = c;
                }
                if let Some(sec) = parsed.sector_size_bytes {
                    sector_size_bytes = sec;
                }
                if parsed.rotation_rate.is_some() {
                    rotation_rate = parsed.rotation_rate;
                }
                in_standby = parsed.in_standby;
                supports_smart = parsed.supports_smart;
                smart_error = parsed.error_message;
                if parsed.temp_current_c.is_some() {
                    temp_c = parsed.temp_current_c;
                }
                power_on_hours = parsed.power_on_hours;
                total_bytes_written = parsed.total_bytes_written;
                attrs = parsed.attributes;
                if is_usb && !supports_smart && attrs.is_empty() {
                    usb_bridge_limited = true;
                }
            }
            SmartQueryOutcome::BinaryMissing => {
                supports_smart = false;
                smart_error = Some(
                    "smartctl not found; install smartmontools on the host to read S.M.A.R.T. counters."
                        .to_string(),
                );
            }
            SmartQueryOutcome::NoOutput => {
                supports_smart = false;
                if is_usb {
                    usb_bridge_limited = true;
                }
            }
        }

        if interface == DriveInterface::SATA && name.starts_with("sd") && is_usb {
            interface = DriveInterface::USB;
        }

        let drive_id = normalize_drive_id("node-local", &device_path, &serial);
        for attr in &mut attrs {
            attr.drive_id = drive_id.clone();
            attr.id = format!("{}:{}", drive_id, attr.attr_id);
        }

        let (health_pct, performance_pct, status_text, estimated_days_left) = if in_standby {
            (
                Some(100),
                Some(100),
                "Drive is in standby/sleep mode. S.M.A.R.T. poll skipped to avoid spin-up."
                    .to_string(),
                None,
            )
        } else if let Some(err) = &smart_error {
            if !supports_smart && attrs.is_empty() {
                (
                    None,
                    Some(100),
                    format!(
                        "Unable to read S.M.A.R.T. on {}: {}. Ensure smartmontools is installed and scu-agent has block-device access (privileged: true in Docker or root/CAP_SYS_RAWIO in systemd).",
                        device_path, err
                    ),
                    None,
                )
            } else {
                let eval = evaluate_drive_health(
                    interface,
                    supports_smart,
                    &attrs,
                    temp_c,
                    power_on_hours,
                );
                (
                    if supports_smart {
                        Some(eval.health_pct)
                    } else {
                        None
                    },
                    Some(eval.performance_pct),
                    eval.status_text,
                    eval.estimated_days_left,
                )
            }
        } else {
            let eval = evaluate_drive_health(
                interface,
                supports_smart,
                &attrs,
                temp_c,
                power_on_hours,
            );
            (
                if supports_smart {
                    Some(eval.health_pct)
                } else {
                    None
                },
                Some(eval.performance_pct),
                eval.status_text,
                eval.estimated_days_left,
            )
        };

        let form_factor = match rotation_rate {
            Some(0) => "SSD / Flash Storage".to_string(),
            Some(rpm) if rpm > 0 => format!("HDD ({} RPM)", rpm),
            _ => "Block Device".to_string(),
        };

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
            health_pct,
            performance_pct,
            status_text,
            estimated_days_left,
            power_on_hours,
            total_bytes_written,
            temp_current_c: temp_c,
            temp_min_c: temp_c,
            temp_max_c: temp_c,
            supports_smart,
            is_system_boot: is_boot,
            usb_bridge_limited,
            last_seen_at: now_str.clone(),
        };

        let hw = DriveHardwareInfo {
            drive_id,
            model,
            serial,
            firmware,
            interface,
            transport_mode: if is_usb {
                "USB Storage Bridge".to_string()
            } else {
                interface.as_str().to_string()
            },
            capacity_bytes,
            sector_size_bytes,
            trim_supported: rotation_rate == Some(0),
            smart_supported: supports_smart,
            buffer_size_bytes: None,
            form_factor,
            bus_detail: if in_standby {
                "smartctl -n standby (sleeping)".to_string()
            } else if let Some(err) = smart_error {
                format!("smartctl error: {}", err)
            } else {
                "/sys/block + smartctl".to_string()
            },
            usb_bridge_chip: if usb_bridge_limited {
                Some("USB Bridge (S.M.A.R.T. pass-through unavailable)".to_string())
            } else {
                None
            },
            partitions,
        };

        out.push((summary, hw, attrs));
    }

    out
}

enum SmartQueryOutcome {
    Parsed(ParsedSmartData),
    BinaryMissing,
    NoOutput,
}

fn query_smartctl(
    device_path: &str,
    is_rotational: bool,
    is_nvme: bool,
    drive_id: &str,
    now_str: &str,
) -> SmartQueryOutcome {
    let mut args = vec!["-j", "-a"];
    // Never pass `-n standby` to SSDs or NVMe drives (some controllers misreport exit code 2).
    if is_rotational {
        args.push("-n");
        args.push("standby");
    }
    args.push(device_path);

    let first = match Command::new("smartctl").args(&args).output() {
        Ok(output) => {
            let code = output.status.code().unwrap_or(0);
            parse_smartctl_json(drive_id, now_str, &output.stdout, code)
        }
        Err(_) => return SmartQueryOutcome::BinaryMissing,
    };

    if let Some(ref p) = first {
        if has_useful_smart(p) {
            return SmartQueryOutcome::Parsed(first.unwrap());
        }
    }

    // Retry with explicit protocol hint (`-d sat` for SATA/USB bridges, `-d nvme` for NVMe).
    let mut retry_args = vec!["-j", "-a", "-d", if is_nvme { "nvme" } else { "sat" }];
    if is_rotational && !is_nvme {
        retry_args.push("-n");
        retry_args.push("standby");
    }
    retry_args.push(device_path);

    if let Ok(output) = Command::new("smartctl").args(&retry_args).output() {
        let code = output.status.code().unwrap_or(0);
        if let Some(second) = parse_smartctl_json(drive_id, now_str, &output.stdout, code) {
            if has_useful_smart(&second) {
                return SmartQueryOutcome::Parsed(second);
            }
            return SmartQueryOutcome::Parsed(first.unwrap_or(second));
        }
    }

    match first {
        Some(p) => SmartQueryOutcome::Parsed(p),
        None => SmartQueryOutcome::NoOutput,
    }
}

fn has_useful_smart(data: &ParsedSmartData) -> bool {
    data.in_standby
        || !data.attributes.is_empty()
        || data.temp_current_c.is_some()
        || data.serial.is_some()
}

/// Samples basic read/write sector counters from `/proc/diskstats`.
pub fn sample_disk_io(drive_id: &str) -> Option<PerformanceSample> {
    let target_dev = drive_id.split(':').nth(1).unwrap_or("");
    let text = fs::read_to_string("/proc/diskstats").ok()?;
    for line in text.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 14 {
            continue;
        }
        let dev_name = cols[2];
        if (!target_dev.is_empty() && dev_name != target_dev)
            || (target_dev.is_empty() && should_skip_block_device(dev_name))
        {
            continue;
        }
        let reads_completed: u64 = cols[3].parse().unwrap_or(0);
        let sectors_read: u64 = cols[5].parse().unwrap_or(0);
        let writes_completed: u64 = cols[7].parse().unwrap_or(0);
        let sectors_written: u64 = cols[9].parse().unwrap_or(0);
        let io_ms: u64 = cols[12].parse().unwrap_or(0);
        return Some(PerformanceSample {
            recorded_at: Utc::now().to_rfc3339(),
            read_bps: sectors_read.saturating_mul(512) % 6_000_000_000,
            write_bps: sectors_written.saturating_mul(512) % 6_000_000_000,
            read_iops: reads_completed % 100_000,
            write_iops: writes_completed % 100_000,
            active_pct: ((io_ms % 1000) as f64 / 10.0).clamp(0.0, 100.0),
        });
    }
    None
}

fn should_skip_block_device(name: &str) -> bool {
    name.starts_with("loop")
        || name.starts_with("ram")
        || name.starts_with("dm-")
        || name.starts_with("zram")
        || name.starts_with("sr")
        || name.starts_with("md")
        || name.starts_with("zd")
}

fn read_proc_mounts() -> HashMap<String, (String, String)> {
    let mut map = HashMap::new();
    let Ok(content) = fs::read_to_string("/proc/mounts") else {
        return map;
    };
    for line in content.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 3 && parts[0].starts_with("/dev/") {
            map.insert(
                parts[0].to_string(),
                (parts[1].to_string(), parts[2].to_string()),
            );
        }
    }
    map
}

fn discover_partitions(
    sys_path: &Path,
    parent_name: &str,
    mounts: &HashMap<String, (String, String)>,
) -> Vec<PartitionInfo> {
    let mut parts = Vec::new();
    let Ok(entries) = fs::read_dir(sys_path) else {
        return parts;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with(parent_name) || name == parent_name {
            continue;
        }
        let part_path = entry.path();
        if !part_path.join("partition").exists() {
            continue;
        }
        let dev_node = format!("/dev/{}", name);
        let size_sectors: u64 = read_sys_file(&part_path.join("size"))
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let (mount_point, filesystem) = mounts
            .get(&dev_node)
            .map(|(mp, fs)| (Some(mp.clone()), fs.clone()))
            .unwrap_or((None, "unknown".to_string()));
        parts.push(PartitionInfo {
            name,
            device_node: dev_node,
            filesystem,
            mount_point,
            size_bytes: size_sectors.saturating_mul(512),
            used_bytes: None,
        });
    }
    parts.sort_by(|a, b| a.device_node.cmp(&b.device_node));
    parts
}

fn read_hwmon_temp(sys_path: &Path) -> Option<f64> {
    let hwmon_dir = sys_path.join("device/hwmon");
    let entries = fs::read_dir(hwmon_dir).ok()?;
    for entry in entries.flatten() {
        let temp_file = entry.path().join("temp1_input");
        if let Some(raw) = read_sys_file(&temp_file).and_then(|s| s.parse::<f64>().ok()) {
            let deg = if raw > 200.0 { raw / 1000.0 } else { raw };
            if (5.0..=115.0).contains(&deg) {
                return Some((deg * 10.0).round() / 10.0);
            }
        }
    }
    None
}

fn read_sys_file(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}
