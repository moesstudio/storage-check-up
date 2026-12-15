use std::path::Path;
use std::sync::{Arc, Mutex};

use chrono::{Duration, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use scu_core::backend::build_demo_dataset;
use scu_core::models::{
    AlertChannel, AlertMetric, AlertRule, AlertRuleInput, DriveHardwareInfo, DriveInterface,
    DriveOverview, DriveSummary, HealthDeduction, LogEvent, LogSeverity, NodeStatus, OsPlatform,
    PerfSnapshot, PerformanceSample, RemoteNode, SmartAttribute, SmartSeverity, SurfaceTestMode,
    SurfaceTestRun, SurfaceTestStatus, TempSeries, TemperatureSample,
};
use scu_core::rle::{decode_block_states, encode_block_states};
use scu_core::scoring::evaluate_drive_health;
use thiserror::Error;
use uuid::Uuid;

const INITIAL_SQL: &str = include_str!("../migrations/001_initial.sql");

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("Database error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Item not found: {0}")]
    NotFound(String),
}

#[derive(Clone)]
pub struct Store {
    conn: Arc<Mutex<Connection>>,
}

impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        if let Some(parent) = path.as_ref().parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).ok();
            }
        }
        let conn = Connection::open(path)?;
        let store = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        store.migrate()?;
        Ok(store)
    }

    pub fn open_in_memory() -> Result<Self, StoreError> {
        let conn = Connection::open_in_memory()?;
        let store = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        store.migrate()?;
        Ok(store)
    }

    fn migrate(&self) -> Result<(), StoreError> {
        let conn = self.conn.lock().expect("store lock");
        conn.execute_batch(INITIAL_SQL)?;
        Ok(())
    }

    pub fn seed_demo_if_empty(&self) -> Result<(), StoreError> {
        let count: i64 = {
            let conn = self.conn.lock().expect("store lock");
            conn.query_row("SELECT count(*) FROM drives", [], |r| r.get(0))?
        };
        if count > 0 {
            return Ok(());
        }

        let ds = build_demo_dataset();
        for node in &ds.nodes {
            self.upsert_remote_node(node, None)?;
        }
        for (summary, hw, attrs) in &ds.drives {
            let eval = evaluate_drive_health(
                summary.interface,
                summary.supports_smart,
                attrs,
                summary.temp_current_c,
                summary.power_on_hours,
            );
            self.upsert_drive(summary, hw, &eval.deductions)?;
            self.replace_smart_attributes(&summary.id, attrs)?;
        }
        for (drive_id, samples) in &ds.temp_samples {
            for s in samples {
                self.insert_temperature_sample(drive_id, &s.recorded_at, s.temp_c)?;
            }
        }
        for (drive_id, samples) in &ds.perf_samples {
            for s in samples {
                self.insert_performance_sample(drive_id, s)?;
            }
        }
        for rule in &ds.alert_rules {
            self.save_alert_rule(AlertRuleInput {
                id: Some(rule.id.clone()),
                drive_id: rule.drive_id.clone(),
                metric: rule.metric,
                warn_threshold: rule.warn_threshold,
                critical_threshold: rule.critical_threshold,
                channels: rule.channels.clone(),
                webhook_url: rule.webhook_url.clone(),
                enabled: rule.enabled,
            })?;
        }
        for log in &ds.logs {
            self.insert_log_event(log)?;
        }
        Ok(())
    }

    pub fn upsert_remote_node(
        &self,
        node: &RemoteNode,
        auth_token_hash: Option<&str>,
    ) -> Result<(), StoreError> {
        let conn = self.conn.lock().expect("store lock");
        conn.execute(
            "INSERT INTO remote_nodes (id, name, os_platform, agent_version, endpoint_url, public_key_fingerprint, auth_token_hash, last_heartbeat_at, status, is_local)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(id) DO UPDATE SET
               name = excluded.name,
               os_platform = excluded.os_platform,
               agent_version = excluded.agent_version,
               endpoint_url = excluded.endpoint_url,
               public_key_fingerprint = excluded.public_key_fingerprint,
               auth_token_hash = COALESCE(excluded.auth_token_hash, remote_nodes.auth_token_hash),
               last_heartbeat_at = excluded.last_heartbeat_at,
               status = excluded.status,
               updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
            params![
                node.id,
                node.name,
                node.os_platform.as_str(),
                node.agent_version,
                node.endpoint_url,
                node.public_key_fingerprint,
                auth_token_hash,
                node.last_heartbeat_at,
                node.status.as_str(),
                if node.is_local { 1 } else { 0 }
            ],
        )?;
        Ok(())
    }

    pub fn verify_node_token_hash(&self, token_hash: &str) -> Result<Option<RemoteNode>, StoreError> {
        let conn = self.conn.lock().expect("store lock");
        let mut stmt = conn.prepare(
            "SELECT id, name, os_platform, agent_version, endpoint_url, public_key_fingerprint, last_heartbeat_at, status, is_local
             FROM remote_nodes WHERE auth_token_hash = ?1 LIMIT 1",
        )?;
        let row = stmt
            .query_row(params![token_hash], |r| Ok(row_to_node(r)))
            .optional()?;
        Ok(row)
    }

    pub fn list_remote_nodes(&self) -> Result<Vec<RemoteNode>, StoreError> {
        let conn = self.conn.lock().expect("store lock");
        let mut stmt = conn.prepare(
            "SELECT id, name, os_platform, agent_version, endpoint_url, public_key_fingerprint, last_heartbeat_at, status, is_local
             FROM remote_nodes ORDER BY is_local DESC, name ASC",
        )?;
        let rows = stmt
            .query_map([], |r| Ok(row_to_node(r)))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn upsert_drive(
        &self,
        drive: &DriveSummary,
        hardware: &DriveHardwareInfo,
        deductions: &[HealthDeduction],
    ) -> Result<(), StoreError> {
        let conn = self.conn.lock().expect("store lock");
        let deductions_json = serde_json::to_string(deductions)?;
        let hw_json = serde_json::to_string(hardware)?;
        conn.execute(
            "INSERT INTO drives (
               id, node_id, device_path, model, serial, firmware, interface, capacity_bytes,
               health_pct, performance_pct, health_breakdown_json, hardware_info_json, status_text,
               estimated_days_left, power_on_hours, total_bytes_written, temp_current_c,
               temp_min_c, temp_max_c, supports_smart, is_system_boot, usb_bridge_limited, last_seen_at
             ) VALUES (
               ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8,
               ?9, ?10, ?11, ?12, ?13,
               ?14, ?15, ?16, ?17,
               ?18, ?19, ?20, ?21, ?22, ?23
             )
             ON CONFLICT(id) DO UPDATE SET
               model = excluded.model,
               firmware = excluded.firmware,
               interface = excluded.interface,
               capacity_bytes = excluded.capacity_bytes,
               health_pct = excluded.health_pct,
               performance_pct = excluded.performance_pct,
               health_breakdown_json = excluded.health_breakdown_json,
               hardware_info_json = excluded.hardware_info_json,
               status_text = excluded.status_text,
               estimated_days_left = excluded.estimated_days_left,
               power_on_hours = excluded.power_on_hours,
               total_bytes_written = excluded.total_bytes_written,
               temp_current_c = excluded.temp_current_c,
               temp_min_c = COALESCE(MIN(drives.temp_min_c, excluded.temp_min_c), excluded.temp_min_c),
               temp_max_c = COALESCE(MAX(drives.temp_max_c, excluded.temp_max_c), excluded.temp_max_c),
               supports_smart = excluded.supports_smart,
               is_system_boot = excluded.is_system_boot,
               usb_bridge_limited = excluded.usb_bridge_limited,
               last_seen_at = excluded.last_seen_at,
               updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
            params![
                drive.id,
                drive.node_id,
                drive.device_path,
                drive.model,
                drive.serial,
                drive.firmware,
                drive.interface.as_str(),
                drive.capacity_bytes as i64,
                drive.health_pct.map(i64::from),
                drive.performance_pct.map(i64::from),
                deductions_json,
                hw_json,
                drive.status_text,
                drive.estimated_days_left.map(i64::from),
                drive.power_on_hours.map(|v| v as i64),
                drive.total_bytes_written.map(|v| v as i64),
                drive.temp_current_c,
                drive.temp_min_c,
                drive.temp_max_c,
                if drive.supports_smart { 1 } else { 0 },
                if drive.is_system_boot { 1 } else { 0 },
                if drive.usb_bridge_limited { 1 } else { 0 },
                drive.last_seen_at,
            ],
        )?;
        Ok(())
    }

    pub fn list_drives(&self, node_id: Option<&str>) -> Result<Vec<DriveSummary>, StoreError> {
        let conn = self.conn.lock().expect("store lock");
        let sql = if node_id.is_some() {
            "SELECT d.id, d.node_id, n.name, CASE WHEN n.is_local = 1 THEN 0 ELSE 1 END,
                    d.device_path, d.model, d.serial, d.firmware, d.interface, d.capacity_bytes,
                    d.health_pct, d.performance_pct, d.status_text, d.estimated_days_left,
                    d.power_on_hours, d.total_bytes_written, d.temp_current_c, d.temp_min_c,
                    d.temp_max_c, d.supports_smart, d.is_system_boot, d.usb_bridge_limited, d.last_seen_at
             FROM drives d
             JOIN remote_nodes n ON n.id = d.node_id
             WHERE d.node_id = ?1
             ORDER BY d.is_system_boot DESC, d.model ASC"
        } else {
            "SELECT d.id, d.node_id, n.name, CASE WHEN n.is_local = 1 THEN 0 ELSE 1 END,
                    d.device_path, d.model, d.serial, d.firmware, d.interface, d.capacity_bytes,
                    d.health_pct, d.performance_pct, d.status_text, d.estimated_days_left,
                    d.power_on_hours, d.total_bytes_written, d.temp_current_c, d.temp_min_c,
                    d.temp_max_c, d.supports_smart, d.is_system_boot, d.usb_bridge_limited, d.last_seen_at
             FROM drives d
             JOIN remote_nodes n ON n.id = d.node_id
             ORDER BY n.is_local DESC, d.is_system_boot DESC, d.model ASC"
        };
        let mut stmt = conn.prepare(sql)?;
        let rows = if let Some(nid) = node_id {
            stmt.query_map(params![nid], |r| Ok(row_to_drive(r)))?
                .collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map([], |r| Ok(row_to_drive(r)))?
                .collect::<Result<Vec<_>, _>>()?
        };
        Ok(rows)
    }

    pub fn get_drive_overview(&self, drive_id: &str) -> Result<DriveOverview, StoreError> {
        let conn = self.conn.lock().expect("store lock");
        let mut stmt = conn.prepare(
            "SELECT d.id, d.node_id, n.name, CASE WHEN n.is_local = 1 THEN 0 ELSE 1 END,
                    d.device_path, d.model, d.serial, d.firmware, d.interface, d.capacity_bytes,
                    d.health_pct, d.performance_pct, d.status_text, d.estimated_days_left,
                    d.power_on_hours, d.total_bytes_written, d.temp_current_c, d.temp_min_c,
                    d.temp_max_c, d.supports_smart, d.is_system_boot, d.usb_bridge_limited, d.last_seen_at,
                    d.health_breakdown_json
             FROM drives d
             JOIN remote_nodes n ON n.id = d.node_id
             WHERE d.id = ?1",
        )?;
        let (drive, breakdown_json): (DriveSummary, String) = stmt
            .query_row(params![drive_id], |r| Ok((row_to_drive(r), r.get(23)?)))
            .optional()?
            .ok_or_else(|| StoreError::NotFound(drive_id.to_string()))?;

        let deductions: Vec<HealthDeduction> =
            serde_json::from_str(&breakdown_json).unwrap_or_default();

        let active_alert_count: i64 = conn.query_row(
            "SELECT count(*) FROM log_events WHERE drive_id = ?1 AND acknowledged = 0 AND severity != 'info'",
            params![drive_id],
            |r| r.get(0),
        )?;

        let recommendations = if drive.usb_bridge_limited {
            vec![
                "Connect directly via SATA/NVMe or a UASP/SAT-capable enclosure to view S.M.A.R.T. health counters.".to_string(),
            ]
        } else if deductions.is_empty() {
            vec!["Keep automated backups enabled and run a monthly Safe Read Check.".to_string()]
        } else {
            vec![
                "Back up critical folders soon and monitor pending or reallocated sector counts.".to_string(),
            ]
        };

        Ok(DriveOverview {
            drive,
            deductions,
            recommendations,
            active_alert_count: active_alert_count.max(0) as usize,
        })
    }

    pub fn get_drive_info(&self, drive_id: &str) -> Result<DriveHardwareInfo, StoreError> {
        let conn = self.conn.lock().expect("store lock");
        let hw_json: String = conn
            .query_row(
                "SELECT hardware_info_json FROM drives WHERE id = ?1",
                params![drive_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| StoreError::NotFound(drive_id.to_string()))?;
        Ok(serde_json::from_str(&hw_json)?)
    }

    pub fn replace_smart_attributes(
        &self,
        drive_id: &str,
        attrs: &[SmartAttribute],
    ) -> Result<(), StoreError> {
        let mut conn = self.conn.lock().expect("store lock");
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM smart_attributes WHERE drive_id = ?1",
            params![drive_id],
        )?;
        for a in attrs {
            tx.execute(
                "INSERT INTO smart_attributes (id, drive_id, attr_id, name, current_val, worst_val, threshold_val, raw_value, normalized_unit, severity, deduction_pts, description, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    a.id,
                    drive_id,
                    a.attr_id as i64,
                    a.name,
                    a.current_val,
                    a.worst_val,
                    a.threshold_val,
                    a.raw_value,
                    a.normalized_unit,
                    a.severity.as_str(),
                    i64::from(a.deduction_pts),
                    a.description,
                    a.updated_at,
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn get_smart_attributes(&self, drive_id: &str) -> Result<Vec<SmartAttribute>, StoreError> {
        let conn = self.conn.lock().expect("store lock");
        let mut stmt = conn.prepare(
            "SELECT id, drive_id, attr_id, name, current_val, worst_val, threshold_val, raw_value, normalized_unit, severity, deduction_pts, description, updated_at
             FROM smart_attributes WHERE drive_id = ?1 ORDER BY deduction_pts DESC, attr_id ASC",
        )?;
        let rows = stmt
            .query_map(params![drive_id], |r| {
                let sev_str: String = r.get(9)?;
                Ok(SmartAttribute {
                    id: r.get(0)?,
                    drive_id: r.get(1)?,
                    attr_id: r.get::<_, i64>(2)? as u32,
                    name: r.get(3)?,
                    current_val: r.get(4)?,
                    worst_val: r.get(5)?,
                    threshold_val: r.get(6)?,
                    raw_value: r.get(7)?,
                    normalized_unit: r.get(8)?,
                    severity: match sev_str.as_str() {
                        "warn" => SmartSeverity::Warn,
                        "critical" => SmartSeverity::Critical,
                        _ => SmartSeverity::Ok,
                    },
                    deduction_pts: r.get::<_, i64>(10)?.clamp(0, 100) as u8,
                    description: r.get(11)?,
                    updated_at: r.get(12)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn insert_temperature_sample(
        &self,
        drive_id: &str,
        recorded_at: &str,
        temp_c: f64,
    ) -> Result<(), StoreError> {
        let conn = self.conn.lock().expect("store lock");
        conn.execute(
            "INSERT INTO temperature_samples (drive_id, recorded_at, temp_c) VALUES (?1, ?2, ?3)",
            params![drive_id, recorded_at, temp_c],
        )?;
        Ok(())
    }

    pub fn get_temperature_history(
        &self,
        drive_id: &str,
        range: &str,
    ) -> Result<TempSeries, StoreError> {
        let conn = self.conn.lock().expect("store lock");
        let mut stmt = conn.prepare(
            "SELECT recorded_at, temp_c FROM temperature_samples WHERE drive_id = ?1 ORDER BY recorded_at ASC LIMIT 240",
        )?;
        let samples = stmt
            .query_map(params![drive_id], |r| {
                Ok(TemperatureSample {
                    recorded_at: r.get(0)?,
                    temp_c: r.get(1)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let (current_c, min_c, avg_c, max_c) = if samples.is_empty() {
            (None, None, None, None)
        } else {
            let cur = samples.last().map(|s| s.temp_c);
            let min = samples
                .iter()
                .map(|s| s.temp_c)
                .fold(f64::INFINITY, f64::min);
            let max = samples
                .iter()
                .map(|s| s.temp_c)
                .fold(f64::NEG_INFINITY, f64::max);
            let avg = samples.iter().map(|s| s.temp_c).sum::<f64>() / (samples.len() as f64);
            (
                cur,
                Some((min * 10.0).round() / 10.0),
                Some((avg * 10.0).round() / 10.0),
                Some((max * 10.0).round() / 10.0),
            )
        };

        Ok(TempSeries {
            drive_id: drive_id.to_string(),
            range: range.to_string(),
            sensor_supported: !samples.is_empty(),
            current_c,
            min_c,
            avg_c,
            max_c,
            warn_threshold_c: 50.0,
            critical_threshold_c: 60.0,
            samples,
        })
    }

    pub fn insert_performance_sample(
        &self,
        drive_id: &str,
        sample: &PerformanceSample,
    ) -> Result<(), StoreError> {
        let conn = self.conn.lock().expect("store lock");
        conn.execute(
            "INSERT INTO performance_samples (drive_id, recorded_at, read_bps, write_bps, read_iops, write_iops, active_pct)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                drive_id,
                sample.recorded_at,
                sample.read_bps as i64,
                sample.write_bps as i64,
                sample.read_iops as i64,
                sample.write_iops as i64,
                sample.active_pct,
            ],
        )?;
        Ok(())
    }

    pub fn get_performance_snapshot(&self, drive_id: &str) -> Result<PerfSnapshot, StoreError> {
        let conn = self.conn.lock().expect("store lock");
        let mut stmt = conn.prepare(
            "SELECT recorded_at, read_bps, write_bps, read_iops, write_iops, active_pct
             FROM performance_samples WHERE drive_id = ?1 ORDER BY recorded_at DESC LIMIT 60",
        )?;
        let mut samples = stmt
            .query_map(params![drive_id], |r| {
                Ok(PerformanceSample {
                    recorded_at: r.get(0)?,
                    read_bps: r.get::<_, i64>(1)? as u64,
                    write_bps: r.get::<_, i64>(2)? as u64,
                    read_iops: r.get::<_, i64>(3)? as u64,
                    write_iops: r.get::<_, i64>(4)? as u64,
                    active_pct: r.get(5)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        samples.reverse();

        let latest = samples.last().cloned().unwrap_or(PerformanceSample {
            recorded_at: Utc::now().to_rfc3339(),
            read_bps: 0,
            write_bps: 0,
            read_iops: 0,
            write_iops: 0,
            active_pct: 0.0,
        });

        let bottleneck_warning = if latest.active_pct >= 85.0 {
            Some("Drive queue saturation exceeded 85% active time.".to_string())
        } else {
            None
        };

        Ok(PerfSnapshot {
            drive_id: drive_id.to_string(),
            current_read_bps: latest.read_bps,
            current_write_bps: latest.write_bps,
            current_read_iops: latest.read_iops,
            current_write_iops: latest.write_iops,
            active_pct: latest.active_pct,
            queue_depth: if latest.active_pct > 50.0 { 4 } else { 1 },
            bottleneck_warning,
            samples,
        })
    }

    pub fn list_alert_rules(&self) -> Result<Vec<AlertRule>, StoreError> {
        let conn = self.conn.lock().expect("store lock");
        let mut stmt = conn.prepare(
            "SELECT id, drive_id, metric, warn_threshold, critical_threshold, channels_json, webhook_url, enabled
             FROM alert_rules ORDER BY drive_id IS NOT NULL, metric ASC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                let metric_str: String = r.get(2)?;
                let channels_str: String = r.get(5)?;
                let channels: Vec<AlertChannel> =
                    serde_json::from_str(&channels_str).unwrap_or_default();
                Ok(AlertRule {
                    id: r.get(0)?,
                    drive_id: r.get(1)?,
                    metric: match metric_str.as_str() {
                        "health" => AlertMetric::Health,
                        "smart_attr" => AlertMetric::SmartAttr,
                        "bad_sector" => AlertMetric::BadSector,
                        _ => AlertMetric::Temp,
                    },
                    warn_threshold: r.get(3)?,
                    critical_threshold: r.get(4)?,
                    channels,
                    webhook_url: r.get(6)?,
                    enabled: r.get::<_, i64>(7)? == 1,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn save_alert_rule(&self, input: AlertRuleInput) -> Result<AlertRule, StoreError> {
        match input.metric {
            AlertMetric::Temp | AlertMetric::BadSector => {
                if input.warn_threshold >= input.critical_threshold {
                    return Err(StoreError::Validation(
                        "Warning threshold must be strictly lower than critical threshold."
                            .to_string(),
                    ));
                }
            }
            AlertMetric::Health => {
                if input.warn_threshold <= input.critical_threshold {
                    return Err(StoreError::Validation(
                        "Health warning threshold must be higher than critical threshold."
                            .to_string(),
                    ));
                }
            }
            AlertMetric::SmartAttr => {}
        }

        let id = input
            .id
            .unwrap_or_else(|| format!("rule-{}", Uuid::new_v4()));
        let channels_json = serde_json::to_string(&input.channels)?;
        let conn = self.conn.lock().expect("store lock");
        conn.execute(
            "INSERT INTO alert_rules (id, drive_id, metric, warn_threshold, critical_threshold, channels_json, webhook_url, enabled)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET
               drive_id = excluded.drive_id,
               metric = excluded.metric,
               warn_threshold = excluded.warn_threshold,
               critical_threshold = excluded.critical_threshold,
               channels_json = excluded.channels_json,
               webhook_url = excluded.webhook_url,
               enabled = excluded.enabled,
               updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
            params![
                id,
                input.drive_id,
                input.metric.as_str(),
                input.warn_threshold,
                input.critical_threshold,
                channels_json,
                input.webhook_url,
                if input.enabled { 1 } else { 0 },
            ],
        )?;

        Ok(AlertRule {
            id,
            drive_id: input.drive_id,
            metric: input.metric,
            warn_threshold: input.warn_threshold,
            critical_threshold: input.critical_threshold,
            channels: input.channels,
            webhook_url: input.webhook_url,
            enabled: input.enabled,
        })
    }

    pub fn insert_log_event(&self, event: &LogEvent) -> Result<(), StoreError> {
        let conn = self.conn.lock().expect("store lock");
        conn.execute(
            "INSERT OR IGNORE INTO log_events (id, drive_id, node_id, occurred_at, severity, code, message, acknowledged)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                event.id,
                event.drive_id,
                event.node_id,
                event.occurred_at,
                event.severity.as_str(),
                event.code,
                event.message,
                if event.acknowledged { 1 } else { 0 },
            ],
        )?;
        Ok(())
    }

    pub fn list_log_events(
        &self,
        node_id: Option<&str>,
        drive_id: Option<&str>,
        severity: Option<LogSeverity>,
    ) -> Result<Vec<LogEvent>, StoreError> {
        let conn = self.conn.lock().expect("store lock");
        let mut stmt = conn.prepare(
            "SELECT l.id, l.drive_id, d.model, l.node_id, l.occurred_at, l.severity, l.code, l.message, l.acknowledged
             FROM log_events l
             LEFT JOIN drives d ON d.id = l.drive_id
             WHERE (?1 IS NULL OR l.node_id = ?1)
               AND (?2 IS NULL OR l.drive_id = ?2)
               AND (?3 IS NULL OR l.severity = ?3)
             ORDER BY l.occurred_at DESC
             LIMIT 500",
        )?;
        let sev_param = severity.map(|s| s.as_str().to_string());
        let rows = stmt
            .query_map(params![node_id, drive_id, sev_param], |r| {
                let sev_str: String = r.get(5)?;
                Ok(LogEvent {
                    id: r.get(0)?,
                    drive_id: r.get(1)?,
                    drive_model: r.get(2)?,
                    node_id: r.get(3)?,
                    occurred_at: r.get(4)?,
                    severity: match sev_str.as_str() {
                        "critical" => LogSeverity::Critical,
                        "warn" => LogSeverity::Warn,
                        _ => LogSeverity::Info,
                    },
                    code: r.get(6)?,
                    message: r.get(7)?,
                    acknowledged: r.get::<_, i64>(8)? == 1,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn ack_logs(&self, ids: &[String]) -> Result<usize, StoreError> {
        let mut conn = self.conn.lock().expect("store lock");
        let tx = conn.transaction()?;
        let mut updated = 0usize;
        for id in ids {
            updated += tx.execute(
                "UPDATE log_events SET acknowledged = 1 WHERE id = ?1",
                params![id],
            )?;
        }
        tx.commit()?;
        Ok(updated)
    }

    pub fn prune_old_samples(&self, days_to_keep: i64) -> Result<usize, StoreError> {
        let cutoff = (Utc::now() - Duration::days(days_to_keep)).to_rfc3339();
        let conn = self.conn.lock().expect("store lock");
        let t = conn.execute(
            "DELETE FROM temperature_samples WHERE recorded_at < ?1",
            params![cutoff],
        )?;
        let p = conn.execute(
            "DELETE FROM performance_samples WHERE recorded_at < ?1",
            params![cutoff],
        )?;
        Ok(t + p)
    }

    pub fn save_surface_test_run(&self, run: &SurfaceTestRun) -> Result<(), StoreError> {
        let rle = encode_block_states(&run.block_states);
        let conn = self.conn.lock().expect("store lock");
        conn.execute(
            "INSERT INTO surface_test_runs (
               id, drive_id, mode, status, started_at, ended_at, total_blocks,
               completed_blocks, bad_blocks, weak_blocks, slow_blocks, speed_mbps, block_states_rle
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
             ON CONFLICT(id) DO UPDATE SET
               status = excluded.status,
               ended_at = excluded.ended_at,
               completed_blocks = excluded.completed_blocks,
               bad_blocks = excluded.bad_blocks,
               weak_blocks = excluded.weak_blocks,
               slow_blocks = excluded.slow_blocks,
               speed_mbps = excluded.speed_mbps,
               block_states_rle = excluded.block_states_rle,
               updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
            params![
                run.id,
                run.drive_id,
                run.mode.as_str(),
                run.status.as_str(),
                run.started_at,
                run.ended_at,
                i64::from(run.total_blocks),
                i64::from(run.completed_blocks),
                i64::from(run.bad_blocks),
                i64::from(run.weak_blocks),
                i64::from(run.slow_blocks),
                run.speed_mbps,
                rle,
            ],
        )?;
        Ok(())
    }

    pub fn get_surface_test_run(&self, run_id: &str) -> Result<SurfaceTestRun, StoreError> {
        let conn = self.conn.lock().expect("store lock");
        let mut stmt = conn.prepare(
            "SELECT id, drive_id, mode, status, started_at, ended_at, total_blocks,
                    completed_blocks, bad_blocks, weak_blocks, slow_blocks, speed_mbps, block_states_rle
             FROM surface_test_runs WHERE id = ?1",
        )?;
        stmt.query_row(params![run_id], |r| {
            let mode_str: String = r.get(2)?;
            let status_str: String = r.get(3)?;
            let rle: Vec<u8> = r.get(12)?;
            Ok(SurfaceTestRun {
                id: r.get(0)?,
                drive_id: r.get(1)?,
                mode: match mode_str.as_str() {
                    "write" => SurfaceTestMode::Write,
                    "reinit" => SurfaceTestMode::Reinit,
                    "refresh" => SurfaceTestMode::Refresh,
                    _ => SurfaceTestMode::Read,
                },
                status: match status_str.as_str() {
                    "paused" => SurfaceTestStatus::Paused,
                    "completed" => SurfaceTestStatus::Completed,
                    "aborted" => SurfaceTestStatus::Aborted,
                    _ => SurfaceTestStatus::Running,
                },
                started_at: r.get(4)?,
                ended_at: r.get(5)?,
                total_blocks: r.get::<_, i64>(6)?.max(1) as u32,
                completed_blocks: r.get::<_, i64>(7)?.max(0) as u32,
                bad_blocks: r.get::<_, i64>(8)?.max(0) as u32,
                weak_blocks: r.get::<_, i64>(9)?.max(0) as u32,
                slow_blocks: r.get::<_, i64>(10)?.max(0) as u32,
                speed_mbps: r.get(11)?,
                block_states: decode_block_states(&rle),
            })
        })
        .optional()?
        .ok_or_else(|| StoreError::NotFound(run_id.to_string()))
    }

    pub fn revoke_remote_node(&self, node_id: &str) -> Result<bool, StoreError> {
        let conn = self.conn.lock().expect("store lock");
        let deleted = conn.execute(
            "DELETE FROM remote_nodes WHERE id = ?1 AND is_local = 0",
            params![node_id],
        )?;
        Ok(deleted > 0)
    }
}

fn row_to_node(r: &rusqlite::Row<'_>) -> RemoteNode {
    let os_str: String = r.get(2).unwrap_or_default();
    let status_str: String = r.get(7).unwrap_or_default();
    RemoteNode {
        id: r.get(0).unwrap_or_default(),
        name: r.get(1).unwrap_or_default(),
        os_platform: match os_str.as_str() {
            "windows" => OsPlatform::Windows,
            "linux" => OsPlatform::Linux,
            "ios" => OsPlatform::Ios,
            "android" => OsPlatform::Android,
            _ => OsPlatform::Macos,
        },
        agent_version: r.get(3).unwrap_or_default(),
        endpoint_url: r.get(4).unwrap_or(None),
        public_key_fingerprint: r.get(5).unwrap_or(None),
        last_heartbeat_at: r.get(6).unwrap_or(None),
        status: match status_str.as_str() {
            "stale" => NodeStatus::Stale,
            "offline" => NodeStatus::Offline,
            _ => NodeStatus::Online,
        },
        is_local: r.get::<_, i64>(8).unwrap_or(0) == 1,
    }
}

fn row_to_drive(r: &rusqlite::Row<'_>) -> DriveSummary {
    let iface_str: String = r.get(8).unwrap_or_default();
    DriveSummary {
        id: r.get(0).unwrap_or_default(),
        node_id: r.get(1).unwrap_or_default(),
        node_name: r.get(2).unwrap_or_default(),
        is_remote: r.get::<_, i64>(3).unwrap_or(0) == 1,
        device_path: r.get(4).unwrap_or_default(),
        model: r.get(5).unwrap_or_default(),
        serial: r.get(6).unwrap_or_default(),
        firmware: r.get(7).unwrap_or_default(),
        interface: match iface_str.as_str() {
            "NVMe" => DriveInterface::NVMe,
            "USB" => DriveInterface::USB,
            "SAS" => DriveInterface::SAS,
            "Virtual" => DriveInterface::Virtual,
            "MobileFlash" => DriveInterface::MobileFlash,
            _ => DriveInterface::SATA,
        },
        capacity_bytes: r.get::<_, i64>(9).unwrap_or(0).max(0) as u64,
        health_pct: r.get::<_, Option<i64>>(10).unwrap_or(None).map(|v| v as u8),
        performance_pct: r.get::<_, Option<i64>>(11).unwrap_or(None).map(|v| v as u8),
        status_text: r.get(12).unwrap_or_default(),
        estimated_days_left: r
            .get::<_, Option<i64>>(13)
            .unwrap_or(None)
            .map(|v| v as u32),
        power_on_hours: r
            .get::<_, Option<i64>>(14)
            .unwrap_or(None)
            .map(|v| v as u64),
        total_bytes_written: r
            .get::<_, Option<i64>>(15)
            .unwrap_or(None)
            .map(|v| v as u64),
        temp_current_c: r.get(16).unwrap_or(None),
        temp_min_c: r.get(17).unwrap_or(None),
        temp_max_c: r.get(18).unwrap_or(None),
        supports_smart: r.get::<_, i64>(19).unwrap_or(0) == 1,
        is_system_boot: r.get::<_, i64>(20).unwrap_or(0) == 1,
        usb_bridge_limited: r.get::<_, i64>(21).unwrap_or(0) == 1,
        last_seen_at: r.get(22).unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_and_queries_all_tables() {
        let store = Store::open_in_memory().expect("in memory store");
        store.seed_demo_if_empty().expect("seed demo");
        let drives = store.list_drives(None).expect("list drives");
        assert_eq!(drives.len(), 4);

        let overview = store.get_drive_overview(&drives[0].id).expect("overview");
        assert!(!overview.drive.model.is_empty());

        let logs = store.list_log_events(None, None, None).expect("logs");
        assert!(!logs.is_empty());
        let acked = store.ack_logs(&[logs[0].id.clone()]).expect("ack");
        assert_eq!(acked, 1);
    }

    #[test]
    fn validates_alert_rule_thresholds() {
        let store = Store::open_in_memory().expect("in memory store");
        let bad = store.save_alert_rule(AlertRuleInput {
            id: None,
            drive_id: None,
            metric: AlertMetric::Temp,
            warn_threshold: 65.0,
            critical_threshold: 55.0,
            channels: vec![AlertChannel::OsNotify],
            webhook_url: None,
            enabled: true,
        });
        assert!(matches!(bad, Err(StoreError::Validation(_))));
    }

    #[test]
    fn persists_wal_in_os_temp_dir() {
        let db_path = std::env::temp_dir().join(format!("scu-test-{}.sqlite", Uuid::new_v4()));
        let store = Store::open(&db_path).expect("open temp db");
        store.seed_demo_if_empty().expect("seed");
        assert_eq!(store.list_drives(None).unwrap().len(), 4);
        let _ = std::fs::remove_file(&db_path);
        let _ = std::fs::remove_file(db_path.with_extension("sqlite-wal"));
        let _ = std::fs::remove_file(db_path.with_extension("sqlite-shm"));
    }

    #[test]
    fn persists_surface_run_rle_and_revokes_remote_node() {
        let store = Store::open_in_memory().expect("in memory store");
        store.seed_demo_if_empty().expect("seed");
        let drives = store.list_drives(None).unwrap();

        let mut states = vec![scu_core::models::SurfaceBlockState::Good; 100];
        states[7] = scu_core::models::SurfaceBlockState::Weak;
        states[88] = scu_core::models::SurfaceBlockState::Bad;
        let run = SurfaceTestRun {
            id: "run-rle-1".into(),
            drive_id: drives[0].id.clone(),
            mode: SurfaceTestMode::Read,
            status: SurfaceTestStatus::Completed,
            started_at: Utc::now().to_rfc3339(),
            ended_at: Some(Utc::now().to_rfc3339()),
            total_blocks: 100,
            completed_blocks: 100,
            bad_blocks: 1,
            weak_blocks: 1,
            slow_blocks: 0,
            speed_mbps: 1850.0,
            block_states: states.clone(),
        };
        store.save_surface_test_run(&run).unwrap();
        let loaded = store.get_surface_test_run("run-rle-1").unwrap();
        assert_eq!(loaded.block_states, states);

        let peer = RemoteNode {
            id: "node-peer-revoke".into(),
            name: "Peer".into(),
            os_platform: OsPlatform::Ios,
            agent_version: "0.1.0".into(),
            endpoint_url: None,
            public_key_fingerprint: None,
            last_heartbeat_at: None,
            status: NodeStatus::Online,
            is_local: false,
        };
        store.upsert_remote_node(&peer, Some("hash-xyz")).unwrap();
        assert!(store.verify_node_token_hash("hash-xyz").unwrap().is_some());
        assert!(store.revoke_remote_node("node-peer-revoke").unwrap());
        assert!(store.verify_node_token_hash("hash-xyz").unwrap().is_none());
    }
}
