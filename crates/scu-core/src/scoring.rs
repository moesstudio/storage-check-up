use crate::models::{
    DriveInterface, HealthDeduction, SmartAttribute, SmartSeverity,
};

#[derive(Debug, Clone)]
pub struct HealthEvaluation {
    pub health_pct: u8,
    pub performance_pct: u8,
    pub deductions: Vec<HealthDeduction>,
    pub status_text: String,
    pub recommendations: Vec<String>,
    pub estimated_days_left: Option<u32>,
}

/// Evaluates S.M.A.R.T. / NVMe attributes deterministically and returns a
/// transparent point-deduction list along with calm, clear, precise diagnosis prose.
pub fn evaluate_drive_health(
    interface: DriveInterface,
    supports_smart: bool,
    attributes: &[SmartAttribute],
    temp_current_c: Option<f64>,
    power_on_hours: Option<u64>,
) -> HealthEvaluation {
    if !supports_smart {
        let status_text = if interface == DriveInterface::USB {
            "This USB enclosure does not pass S.M.A.R.T. health counters to the host OS. Basic capacity and mount health remain visible.".to_string()
        } else {
            "S.M.A.R.T. telemetry is unavailable for this device.".to_string()
        };
        return HealthEvaluation {
            health_pct: 100,
            performance_pct: 100,
            deductions: Vec::new(),
            status_text,
            recommendations: vec![
                "Connect directly via SATA/NVMe or use a UASP/SAT-compatible enclosure for full S.M.A.R.T. visibility.".to_string(),
            ],
            estimated_days_left: None,
        };
    }

    let mut deductions = Vec::new();
    let mut total_health_deduction: u16 = 0;
    let mut perf_deduction: u16 = 0;
    let mut nvme_wear_pct: Option<u16> = None;

    for attr in attributes {
        let raw_num = parse_raw_decimal(&attr.raw_value);
        match attr.attr_id {
            // ATA 5: Reallocated Sectors Count
            5 if raw_num > 0 => {
                let pts = (raw_num.saturating_mul(3)).min(50) as u8;
                total_health_deduction += u16::from(pts);
                perf_deduction += (pts / 3).min(20) as u16;
                deductions.push(HealthDeduction {
                    attr_id: attr.attr_id,
                    attr_name: attr.name.clone(),
                    points: pts,
                    reason: format!(
                        "{} reallocated sector(s) moved to spare blocks (-{} pts Health).",
                        raw_num, pts
                    ),
                    severity: if raw_num >= 10 {
                        SmartSeverity::Critical
                    } else {
                        SmartSeverity::Warn
                    },
                });
            }
            // ATA 197: Current Pending Sector Count
            197 if raw_num > 0 => {
                let pts = (raw_num.saturating_mul(3).saturating_add(2)).min(45) as u8;
                total_health_deduction += u16::from(pts);
                perf_deduction += (pts / 2).min(25) as u16;
                deductions.push(HealthDeduction {
                    attr_id: attr.attr_id,
                    attr_name: attr.name.clone(),
                    points: pts,
                    reason: format!(
                        "{} pending sector(s) waiting for remapping (-{} pts Health).",
                        raw_num, pts
                    ),
                    severity: if raw_num >= 8 {
                        SmartSeverity::Critical
                    } else {
                        SmartSeverity::Warn
                    },
                });
            }
            // ATA 198: Offline Uncorrectable Sector Count
            198 if raw_num > 0 => {
                let pts = (raw_num.saturating_mul(6)).min(60) as u8;
                total_health_deduction += u16::from(pts);
                perf_deduction += (pts / 2).min(30) as u16;
                deductions.push(HealthDeduction {
                    attr_id: attr.attr_id,
                    attr_name: attr.name.clone(),
                    points: pts,
                    reason: format!(
                        "{} uncorrectable sector error(s) detected (-{} pts Health).",
                        raw_num, pts
                    ),
                    severity: SmartSeverity::Critical,
                });
            }
            // ATA 187: Reported Uncorrectable Errors
            187 if raw_num > 0 => {
                let pts = (raw_num.saturating_mul(4)).min(35) as u8;
                total_health_deduction += u16::from(pts);
                deductions.push(HealthDeduction {
                    attr_id: attr.attr_id,
                    attr_name: attr.name.clone(),
                    points: pts,
                    reason: format!(
                        "{} uncorrectable read error(s) reported by controller (-{} pts Health).",
                        raw_num, pts
                    ),
                    severity: if raw_num >= 5 {
                        SmartSeverity::Critical
                    } else {
                        SmartSeverity::Warn
                    },
                });
            }
            // NVMe 0x05 / 205: Percentage Used
            205 | 0x05_00 if raw_num > 0 => {
                let capped = raw_num.min(100) as u8;
                nvme_wear_pct = Some(u16::from(capped));
                if capped > 0 {
                    total_health_deduction += u16::from(capped);
                    deductions.push(HealthDeduction {
                        attr_id: attr.attr_id,
                        attr_name: attr.name.clone(),
                        points: capped,
                        reason: format!(
                            "SSD endurance life is {}% consumed (-{} pts Health).",
                            capped, capped
                        ),
                        severity: if capped >= 80 {
                            SmartSeverity::Critical
                        } else if capped >= 50 {
                            SmartSeverity::Warn
                        } else {
                            SmartSeverity::Ok
                        },
                    });
                }
            }
            // NVMe Media & Data Integrity Errors (synthetic id 214)
            214 if raw_num > 0 => {
                let pts = (raw_num.saturating_mul(5)).min(65) as u8;
                total_health_deduction += u16::from(pts);
                perf_deduction += 15;
                deductions.push(HealthDeduction {
                    attr_id: attr.attr_id,
                    attr_name: attr.name.clone(),
                    points: pts,
                    reason: format!(
                        "{} NVMe media/integrity error(s) logged (-{} pts Health).",
                        raw_num, pts
                    ),
                    severity: SmartSeverity::Critical,
                });
            }
            // ATA 199: UDMA CRC Error Count (cables/enclosure)
            199 if raw_num > 0 => {
                let pts = (raw_num.min(15)) as u8;
                perf_deduction += (pts * 2).min(25) as u16;
                total_health_deduction += u16::from((pts / 3).max(1));
                let health_pts = (pts / 3).max(1);
                deductions.push(HealthDeduction {
                    attr_id: attr.attr_id,
                    attr_name: attr.name.clone(),
                    points: health_pts,
                    reason: format!(
                        "{} interface CRC transfer error(s) detected; inspect cable or enclosure (-{} pts Health).",
                        raw_num, health_pts
                    ),
                    severity: SmartSeverity::Warn,
                });
            }
            _ => {
                if attr.deduction_pts > 0 {
                    total_health_deduction += u16::from(attr.deduction_pts);
                    deductions.push(HealthDeduction {
                        attr_id: attr.attr_id,
                        attr_name: attr.name.clone(),
                        points: attr.deduction_pts,
                        reason: format!(
                            "{} flagged (-{} pts Health).",
                            attr.name, attr.deduction_pts
                        ),
                        severity: attr.severity,
                    });
                }
            }
        }
    }

    if let Some(temp) = temp_current_c {
        if temp >= 65.0 {
            perf_deduction += 15;
            total_health_deduction += 5;
            deductions.push(HealthDeduction {
                attr_id: 194,
                attr_name: "Drive Temperature".to_string(),
                points: 5,
                reason: format!(
                    "Current temperature is {:.1} °C, above safe 65 °C operating envelope (-5 pts Health).",
                    temp
                ),
                severity: SmartSeverity::Critical,
            });
        } else if temp >= 55.0 {
            perf_deduction += 5;
        }
    }

    let health_pct = 100u16.saturating_sub(total_health_deduction).min(100) as u8;
    let performance_pct = 100u16.saturating_sub(perf_deduction).min(100) as u8;

    let mut recommendations = Vec::new();
    let status_text = if health_pct >= 90 && deductions.is_empty() {
        recommendations.push("Keep regular automated backups active.".to_string());
        "All clear. No bad sectors or thermal warnings recorded.".to_string()
    } else if health_pct >= 80 {
        let first_reason = deductions
            .first()
            .map(|d| d.reason.as_str())
            .unwrap_or("Minor wear detected.");
        recommendations.push("Consider backing up important files soon and monitor weekly.".to_string());
        format!(
            "Health is {}% (-{} pts total). {}",
            health_pct,
            100u8.saturating_sub(health_pct),
            first_reason
        )
    } else if health_pct >= 50 {
        recommendations.push("Back up critical data immediately and run a non-destructive Read Check.".to_string());
        format!(
            "Attention needed: Health dropped to {}% (-{} pts from {} counter(s)).",
            health_pct,
            100u8.saturating_sub(health_pct),
            deductions.len()
        )
    } else {
        recommendations.push("Back up this drive before running any write tests or heavy workloads.".to_string());
        recommendations.push("Plan prompt drive replacement.".to_string());
        format!(
            "Urgent: Media or sector errors reduced Health to {}%. Back up this drive before running any write tests.",
            health_pct
        )
    };

    let estimated_days_left = estimate_days_left(health_pct, nvme_wear_pct, power_on_hours);

    HealthEvaluation {
        health_pct,
        performance_pct,
        deductions,
        status_text,
        recommendations,
        estimated_days_left,
    }
}

fn estimate_days_left(
    health_pct: u8,
    nvme_wear_pct: Option<u16>,
    power_on_hours: Option<u64>,
) -> Option<u32> {
    if health_pct < 40 {
        return Some(30);
    }
    if let (Some(wear), Some(poh)) = (nvme_wear_pct, power_on_hours) {
        if wear > 0 && poh > 24 {
            let remaining_wear = 100u64.saturating_sub(u64::from(wear));
            let hours_per_pct = poh / u64::from(wear).max(1);
            let remaining_days = (remaining_wear * hours_per_pct) / 24;
            return Some(remaining_days.clamp(30, 3650) as u32);
        }
    }
    if health_pct >= 95 {
        Some(1000)
    } else if health_pct >= 80 {
        Some(540)
    } else {
        Some(180)
    }
}

pub fn parse_raw_decimal(raw: &str) -> u64 {
    let trimmed = raw.trim();
    if let Some(hex_part) = trimmed.strip_prefix("0x").or_else(|| trimmed.strip_prefix("0X")) {
        u64::from_str_radix(hex_part, 16).unwrap_or(0)
    } else {
        trimmed
            .split_whitespace()
            .next()
            .and_then(|tok| tok.parse::<u64>().ok())
            .unwrap_or(0)
    }
}
