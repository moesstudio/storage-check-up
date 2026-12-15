use chrono::Utc;
use scu_core::models::{AlertMetric, DriveSummary, LogEvent, LogSeverity};
use scu_store::Store;
use uuid::Uuid;

/// Evaluates alert rules against a drive snapshot without waking sleeping/standby drives.
pub fn evaluate_drive_alerts(store: &Store, drive: &DriveSummary) -> Vec<LogEvent> {
    let Ok(rules) = store.list_alert_rules() else {
        return Vec::new();
    };
    let mut triggered = Vec::new();
    let now = Utc::now().to_rfc3339();

    for rule in rules.into_iter().filter(|r| r.enabled) {
        if let Some(target_id) = &rule.drive_id {
            if target_id != &drive.id {
                continue;
            }
        }

        match rule.metric {
            AlertMetric::Temp => {
                if let Some(temp) = drive.temp_current_c {
                    if temp >= rule.critical_threshold {
                        triggered.push(LogEvent {
                            id: format!("evt-{}", Uuid::new_v4()),
                            drive_id: Some(drive.id.clone()),
                            drive_model: Some(drive.model.clone()),
                            node_id: drive.node_id.clone(),
                            occurred_at: now.clone(),
                            severity: LogSeverity::Critical,
                            code: "TEMP_CRITICAL".to_string(),
                            message: format!(
                                "Temperature reached {:.1} °C on {} (critical limit {:.0} °C).",
                                temp, drive.model, rule.critical_threshold
                            ),
                            acknowledged: false,
                        });
                    } else if temp >= rule.warn_threshold {
                        triggered.push(LogEvent {
                            id: format!("evt-{}", Uuid::new_v4()),
                            drive_id: Some(drive.id.clone()),
                            drive_model: Some(drive.model.clone()),
                            node_id: drive.node_id.clone(),
                            occurred_at: now.clone(),
                            severity: LogSeverity::Warn,
                            code: "TEMP_WARN".to_string(),
                            message: format!(
                                "Temperature reached {:.1} °C on {} (warning limit {:.0} °C).",
                                temp, drive.model, rule.warn_threshold
                            ),
                            acknowledged: false,
                        });
                    }
                }
            }
            AlertMetric::Health => {
                if let Some(health) = drive.health_pct {
                    let hf = f64::from(health);
                    if hf <= rule.critical_threshold {
                        triggered.push(LogEvent {
                            id: format!("evt-{}", Uuid::new_v4()),
                            drive_id: Some(drive.id.clone()),
                            drive_model: Some(drive.model.clone()),
                            node_id: drive.node_id.clone(),
                            occurred_at: now.clone(),
                            severity: LogSeverity::Critical,
                            code: "HEALTH_CRITICAL".to_string(),
                            message: format!(
                                "Health dropped to {}% on {}. Back up important files immediately.",
                                health, drive.model
                            ),
                            acknowledged: false,
                        });
                    } else if hf <= rule.warn_threshold {
                        triggered.push(LogEvent {
                            id: format!("evt-{}", Uuid::new_v4()),
                            drive_id: Some(drive.id.clone()),
                            drive_model: Some(drive.model.clone()),
                            node_id: drive.node_id.clone(),
                            occurred_at: now.clone(),
                            severity: LogSeverity::Warn,
                            code: "HEALTH_WARN".to_string(),
                            message: format!(
                                "Health dropped to {}% on {}. Check S.M.A.R.T. details.",
                                health, drive.model
                            ),
                            acknowledged: false,
                        });
                    }
                }
            }
            _ => {}
        }
    }

    for evt in &triggered {
        let _ = store.insert_log_event(evt);
    }
    triggered
}
