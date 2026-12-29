use scu_core::models::{SmartAttribute, SmartSeverity};

#[derive(Debug, Clone, Default)]
pub struct ParsedSmartData {
    pub model: Option<String>,
    pub serial: Option<String>,
    pub firmware: Option<String>,
    pub capacity_bytes: Option<u64>,
    pub sector_size_bytes: Option<u32>,
    pub rotation_rate: Option<u32>,
    pub temp_current_c: Option<f64>,
    pub power_on_hours: Option<u64>,
    pub total_bytes_written: Option<u64>,
    pub in_standby: bool,
    pub supports_smart: bool,
    pub error_message: Option<String>,
    pub attributes: Vec<SmartAttribute>,
}

/// Parses JSON output from `smartctl -j -a -n standby <device>`.
/// Compiled on all platforms so unit tests run identically on macOS, Linux, and Windows.
pub fn parse_smartctl_json(
    drive_id: &str,
    now_str: &str,
    json_bytes: &[u8],
    exit_code: i32,
) -> Option<ParsedSmartData> {
    let val: serde_json::Value = serde_json::from_slice(json_bytes).ok()?;

    let power_mode_standby = val
        .get("power_mode")
        .and_then(|v| v.as_str())
        .map(|s| {
            let up = s.to_ascii_uppercase();
            up == "STANDBY" || up == "SLEEP"
        })
        .unwrap_or(false);

    let messages: Vec<(String, String)> = val
        .get("smartctl")
        .and_then(|s| s.get("messages"))
        .and_then(|m| m.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|entry| {
                    let text = entry.get("string").and_then(|s| s.as_str())?;
                    let sev = entry
                        .get("severity")
                        .and_then(|s| s.as_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    Some((sev, text.trim().to_string()))
                })
                .collect()
        })
        .unwrap_or_default();

    let msg_standby = messages
        .iter()
        .any(|(_, text)| text.to_ascii_uppercase().contains("STANDBY"));

    let error_messages: Vec<String> = messages
        .iter()
        .filter(|(sev, _)| sev == "error" || (exit_code & 2) != 0)
        .map(|(_, text)| text.clone())
        .collect();
    let error_message = if !error_messages.is_empty() && !msg_standby {
        Some(error_messages.join(" | "))
    } else {
        None
    };

    let model = val
        .get("model_name")
        .or_else(|| val.get("scsi_model_name"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let serial = val
        .get("serial_number")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let firmware = val
        .get("firmware_version")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let capacity_bytes = val
        .get("user_capacity")
        .and_then(|u| u.get("bytes"))
        .and_then(|v| v.as_u64());
    let sector_size_bytes = val
        .get("logical_block_size")
        .and_then(|v| v.as_u64())
        .map(|v| v as u32);
    let rotation_rate = val
        .get("rotation_rate")
        .and_then(|v| v.as_u64())
        .map(|v| v as u32);

    // NOTE: smartctl exit code bit 1 (2) means "open failed" (e.g. permission denied,
    // unknown USB bridge) OR standby. Only treat the device as sleeping when smartctl
    // explicitly reports STANDBY/SLEEP in power_mode or messages.
    if power_mode_standby || msg_standby {
        return Some(ParsedSmartData {
            model,
            serial,
            firmware,
            capacity_bytes,
            sector_size_bytes,
            rotation_rate,
            in_standby: true,
            supports_smart: true,
            error_message: None,
            ..Default::default()
        });
    }

    let mut temp_current_c = val
        .get("temperature")
        .and_then(|t| t.get("current"))
        .and_then(|v| v.as_f64());
    let mut power_on_hours = val
        .get("power_on_time")
        .and_then(|p| p.get("hours"))
        .and_then(|v| v.as_u64());
    let mut total_bytes_written = None;
    let mut attributes = Vec::new();

    // Parse ATA S.M.A.R.T. table
    if let Some(table) = val
        .get("ata_smart_attributes")
        .and_then(|a| a.get("table"))
        .and_then(|t| t.as_array())
    {
        for row in table {
            let Some(attr_id) = row.get("id").and_then(|v| v.as_u64()).map(|v| v as u32) else {
                continue;
            };
            let name = row
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("Unknown_Attribute")
                .replace('_', " ");
            let current_val = row.get("value").and_then(|v| v.as_i64());
            let worst_val = row.get("worst").and_then(|v| v.as_i64());
            let threshold_val = row.get("thresh").and_then(|v| v.as_i64());
            let raw_u64 = row
                .get("raw")
                .and_then(|r| r.get("value"))
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            let raw_str = raw_u64.to_string();

            let (unit, severity, deduction_pts, desc) =
                classify_ata_attribute(attr_id, raw_u64, current_val, threshold_val);

            if attr_id == 9 && power_on_hours.is_none() {
                power_on_hours = Some(raw_u64);
            }
            if (attr_id == 194 || attr_id == 190) && temp_current_c.is_none() {
                let t = (raw_u64 & 0xFF) as f64;
                if (10.0..=110.0).contains(&t) {
                    temp_current_c = Some(t);
                }
            }

            attributes.push(SmartAttribute {
                id: format!("{}:{}", drive_id, attr_id),
                drive_id: drive_id.to_string(),
                attr_id,
                name,
                current_val,
                worst_val,
                threshold_val,
                raw_value: raw_str,
                normalized_unit: unit.to_string(),
                severity,
                deduction_pts,
                description: desc,
                updated_at: now_str.to_string(),
            });
        }
    }

    // Parse NVMe Health Information Log
    if let Some(nvme) = val.get("nvme_smart_health_information_log") {
        if let Some(pct_used) = nvme.get("percentage_used").and_then(|v| v.as_u64()) {
            let sev = if pct_used >= 80 {
                SmartSeverity::Critical
            } else if pct_used >= 50 {
                SmartSeverity::Warn
            } else {
                SmartSeverity::Ok
            };
            attributes.push(SmartAttribute {
                id: format!("{}:205", drive_id),
                drive_id: drive_id.to_string(),
                attr_id: 205,
                name: "Percentage Used".to_string(),
                current_val: Some((100u64.saturating_sub(pct_used)) as i64),
                worst_val: Some((100u64.saturating_sub(pct_used)) as i64),
                threshold_val: Some(10),
                raw_value: pct_used.to_string(),
                normalized_unit: "%".to_string(),
                severity: sev,
                deduction_pts: pct_used.min(100) as u8,
                description: format!("SSD endurance life is {}% consumed.", pct_used),
                updated_at: now_str.to_string(),
            });
        }

        if let Some(spare) = nvme.get("available_spare").and_then(|v| v.as_u64()) {
            let thresh = nvme
                .get("available_spare_threshold")
                .and_then(|v| v.as_u64())
                .unwrap_or(10);
            let sev = if spare <= thresh {
                SmartSeverity::Critical
            } else if spare <= thresh.saturating_add(15) {
                SmartSeverity::Warn
            } else {
                SmartSeverity::Ok
            };
            attributes.push(SmartAttribute {
                id: format!("{}:177", drive_id),
                drive_id: drive_id.to_string(),
                attr_id: 177,
                name: "Available Spare".to_string(),
                current_val: Some(spare as i64),
                worst_val: Some(spare as i64),
                threshold_val: Some(thresh as i64),
                raw_value: spare.to_string(),
                normalized_unit: "%".to_string(),
                severity: sev,
                deduction_pts: if spare < thresh {
                    (thresh - spare).min(50) as u8
                } else {
                    0
                },
                description: "Reserve flash blocks ready to replace worn cells.".to_string(),
                updated_at: now_str.to_string(),
            });
        }

        if let Some(media_errors) = nvme.get("media_errors").and_then(|v| v.as_u64()) {
            let pts = if media_errors > 0 {
                media_errors.saturating_mul(5).min(65) as u8
            } else {
                0
            };
            attributes.push(SmartAttribute {
                id: format!("{}:214", drive_id),
                drive_id: drive_id.to_string(),
                attr_id: 214,
                name: "Media & Data Integrity Errors".to_string(),
                current_val: Some(if media_errors == 0 { 100 } else { 50 }),
                worst_val: Some(if media_errors == 0 { 100 } else { 50 }),
                threshold_val: Some(0),
                raw_value: media_errors.to_string(),
                normalized_unit: "errors".to_string(),
                severity: if media_errors > 0 {
                    SmartSeverity::Critical
                } else {
                    SmartSeverity::Ok
                },
                deduction_pts: pts,
                description: "Uncorrectable NAND or controller integrity faults.".to_string(),
                updated_at: now_str.to_string(),
            });
        }

        if let Some(temp) = nvme.get("temperature").and_then(|v| v.as_f64()) {
            if temp_current_c.is_none() {
                temp_current_c = Some(temp);
            }
            attributes.push(SmartAttribute {
                id: format!("{}:194", drive_id),
                drive_id: drive_id.to_string(),
                attr_id: 194,
                name: "Drive Temperature".to_string(),
                current_val: Some(temp as i64),
                worst_val: None,
                threshold_val: Some(0),
                raw_value: format!("{:.0}", temp),
                normalized_unit: "°C".to_string(),
                severity: if temp >= 65.0 {
                    SmartSeverity::Critical
                } else if temp >= 55.0 {
                    SmartSeverity::Warn
                } else {
                    SmartSeverity::Ok
                },
                deduction_pts: 0,
                description: "NVMe composite thermal sensor reading.".to_string(),
                updated_at: now_str.to_string(),
            });
        }

        if let Some(poh) = nvme.get("power_on_hours").and_then(|v| v.as_u64()) {
            if power_on_hours.is_none() {
                power_on_hours = Some(poh);
            }
            attributes.push(SmartAttribute {
                id: format!("{}:9", drive_id),
                drive_id: drive_id.to_string(),
                attr_id: 9,
                name: "Power-On Hours".to_string(),
                current_val: Some(100),
                worst_val: Some(100),
                threshold_val: Some(0),
                raw_value: poh.to_string(),
                normalized_unit: "hrs".to_string(),
                severity: SmartSeverity::Ok,
                deduction_pts: 0,
                description: "Cumulative active operating hours.".to_string(),
                updated_at: now_str.to_string(),
            });
        }

        if let Some(units_written) = nvme.get("data_units_written").and_then(|v| v.as_u64()) {
            // NVMe data units are reported in multiples of 1000 * 512 bytes = 512,000 bytes
            total_bytes_written = Some(units_written.saturating_mul(512_000));
        }
    }

    let open_failed = (exit_code & 2) != 0 && attributes.is_empty() && model.is_none();
    let supports_smart = if open_failed {
        false
    } else {
        val.get("smart_support")
            .and_then(|s| s.get("available"))
            .and_then(|v| v.as_bool())
            .unwrap_or(!attributes.is_empty() || val.get("smart_status").is_some())
    };

    Some(ParsedSmartData {
        model,
        serial,
        firmware,
        capacity_bytes,
        sector_size_bytes,
        rotation_rate,
        temp_current_c,
        power_on_hours,
        total_bytes_written,
        in_standby: false,
        supports_smart,
        error_message,
        attributes,
    })
}

fn classify_ata_attribute(
    attr_id: u32,
    raw: u64,
    current_val: Option<i64>,
    threshold_val: Option<i64>,
) -> (&'static str, SmartSeverity, u8, String) {
    let below_thresh = match (current_val, threshold_val) {
        (Some(cur), Some(th)) if th > 0 => cur <= th,
        _ => false,
    };

    match attr_id {
        5 => {
            let pts = if raw > 0 {
                raw.saturating_mul(3).min(50) as u8
            } else {
                0
            };
            let sev = if below_thresh || raw >= 10 {
                SmartSeverity::Critical
            } else if raw > 0 {
                SmartSeverity::Warn
            } else {
                SmartSeverity::Ok
            };
            (
                "sectors",
                sev,
                pts,
                "Retired bad sectors moved to spare tracks.".to_string(),
            )
        }
        9 => (
            "hrs",
            SmartSeverity::Ok,
            0,
            "Cumulative active operating hours.".to_string(),
        ),
        187 => {
            let pts = if raw > 0 {
                raw.saturating_mul(4).min(35) as u8
            } else {
                0
            };
            let sev = if below_thresh || raw >= 5 {
                SmartSeverity::Critical
            } else if raw > 0 {
                SmartSeverity::Warn
            } else {
                SmartSeverity::Ok
            };
            (
                "errors",
                sev,
                pts,
                "Uncorrectable read errors reported by the controller.".to_string(),
            )
        }
        190 | 194 => {
            let t = raw & 0xFF;
            let sev = if t >= 60 {
                SmartSeverity::Critical
            } else if t >= 50 {
                SmartSeverity::Warn
            } else {
                SmartSeverity::Ok
            };
            (
                "°C",
                sev,
                0,
                "Drive thermal sensor reading.".to_string(),
            )
        }
        197 => {
            let pts = if raw > 0 {
                raw.saturating_mul(3).saturating_add(2).min(45) as u8
            } else {
                0
            };
            let sev = if below_thresh || raw >= 8 {
                SmartSeverity::Critical
            } else if raw > 0 {
                SmartSeverity::Warn
            } else {
                SmartSeverity::Ok
            };
            (
                "sectors",
                sev,
                pts,
                "Unstable sectors awaiting remapping on the next write.".to_string(),
            )
        }
        198 => {
            let pts = if raw > 0 {
                raw.saturating_mul(6).min(60) as u8
            } else {
                0
            };
            let sev = if below_thresh || raw > 0 {
                SmartSeverity::Critical
            } else {
                SmartSeverity::Ok
            };
            (
                "sectors",
                sev,
                pts,
                "Sectors that failed error correction during offline scan.".to_string(),
            )
        }
        199 => {
            let pts = if raw > 0 {
                (raw.min(15) as u8 / 3).max(1)
            } else {
                0
            };
            let sev = if raw > 0 {
                SmartSeverity::Warn
            } else {
                SmartSeverity::Ok
            };
            (
                "errors",
                sev,
                pts,
                "Interface cable or enclosure CRC checksum errors.".to_string(),
            )
        }
        _ => {
            let sev = if below_thresh {
                SmartSeverity::Warn
            } else {
                SmartSeverity::Ok
            };
            (
                "",
                sev,
                0,
                "Vendor-reported S.M.A.R.T. health counter.".to_string(),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ata_hdd_smartctl_json() {
        let json = br#"{
          "model_name": "ST8000VN004-2M2101",
          "serial_number": "WSD12345",
          "firmware_version": "SC60",
          "user_capacity": { "bytes": 8001563222016 },
          "logical_block_size": 512,
          "rotation_rate": 7200,
          "smart_support": { "available": true },
          "temperature": { "current": 44 },
          "power_on_time": { "hours": 18500 },
          "ata_smart_attributes": {
            "table": [
              { "id": 5, "name": "Reallocated_Sector_Ct", "value": 98, "worst": 98, "thresh": 10, "raw": { "value": 2 } },
              { "id": 197, "name": "Current_Pending_Sector", "value": 99, "worst": 99, "thresh": 0, "raw": { "value": 1 } },
              { "id": 194, "name": "Temperature_Celsius", "value": 44, "worst": 51, "thresh": 0, "raw": { "value": 44 } }
            ]
          }
        }"#;

        let parsed = parse_smartctl_json("nas:sda", "2026-12-29T09:00:00Z", json, 0)
            .expect("should parse ATA json");
        assert!(!parsed.in_standby);
        assert!(parsed.supports_smart);
        assert_eq!(parsed.model.as_deref(), Some("ST8000VN004-2M2101"));
        assert_eq!(parsed.serial.as_deref(), Some("WSD12345"));
        assert_eq!(parsed.rotation_rate, Some(7200));
        assert_eq!(parsed.temp_current_c, Some(44.0));
        assert_eq!(parsed.power_on_hours, Some(18500));
        assert_eq!(parsed.attributes.len(), 3);
        let realloc = parsed.attributes.iter().find(|a| a.attr_id == 5).unwrap();
        assert_eq!(realloc.severity, SmartSeverity::Warn);
        assert_eq!(realloc.deduction_pts, 6);
        let pending = parsed.attributes.iter().find(|a| a.attr_id == 197).unwrap();
        assert_eq!(pending.severity, SmartSeverity::Warn);
        assert_eq!(pending.deduction_pts, 5);
    }

    #[test]
    fn parses_nvme_smartctl_json() {
        let json = br#"{
          "model_name": "Samsung SSD 990 PRO 2TB",
          "serial_number": "S6Z2NJ0T112233",
          "firmware_version": "4B2QJXD7",
          "user_capacity": { "bytes": 2000398934016 },
          "logical_block_size": 512,
          "rotation_rate": 0,
          "smart_support": { "available": true },
          "nvme_smart_health_information_log": {
            "temperature": 39,
            "available_spare": 100,
            "available_spare_threshold": 10,
            "percentage_used": 7,
            "data_units_written": 100000,
            "power_on_hours": 3210,
            "media_errors": 0
          }
        }"#;

        let parsed = parse_smartctl_json("nas:nvme0n1", "2026-12-29T09:00:00Z", json, 0)
            .expect("should parse NVMe json");
        assert!(!parsed.in_standby);
        assert_eq!(parsed.temp_current_c, Some(39.0));
        assert_eq!(parsed.power_on_hours, Some(3210));
        assert_eq!(parsed.total_bytes_written, Some(51_200_000_000));
        let wear = parsed.attributes.iter().find(|a| a.attr_id == 205).unwrap();
        assert_eq!(wear.raw_value, "7");
        assert_eq!(wear.deduction_pts, 7);
        let media = parsed.attributes.iter().find(|a| a.attr_id == 214).unwrap();
        assert_eq!(media.severity, SmartSeverity::Ok);
    }

    #[test]
    fn detects_standby_mode_without_waking_hdd() {
        let json = br#"{
          "smartctl": {
            "exit_status": 2,
            "messages": [
              { "string": "Device is in STANDBY mode, exit(2)", "severity": "information" }
            ]
          },
          "power_mode": "STANDBY"
        }"#;

        let parsed = parse_smartctl_json("nas:sdb", "2026-12-29T09:00:00Z", json, 2)
            .expect("should parse standby json");
        assert!(parsed.in_standby);
        assert!(parsed.supports_smart);
        assert!(parsed.attributes.is_empty());
        assert!(parsed.error_message.is_none());
    }

    #[test]
    fn does_not_misclassify_permission_denied_exit_2_as_standby() {
        let json = br#"{
          "smartctl": {
            "exit_status": 2,
            "messages": [
              { "string": "Smartctl open device: /dev/sda failed: Operation not permitted", "severity": "error" }
            ]
          }
        }"#;

        let parsed = parse_smartctl_json("nas:sda", "2026-12-29T09:00:00Z", json, 2)
            .expect("should parse error json");
        assert!(!parsed.in_standby);
        assert!(!parsed.supports_smart);
        assert!(parsed
            .error_message
            .as_deref()
            .unwrap_or("")
            .contains("Operation not permitted"));
    }
}
