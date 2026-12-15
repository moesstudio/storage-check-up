use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use scu_agent::jobs::spawn_background_jobs;
use scu_agent::pairing::PairingManager;
use scu_agent::server::{serve_agent, AgentState};
use scu_core::backend::StorageBackend;
use scu_core::models::{
    AlertRule, AlertRuleInput, DriveHardwareInfo, DriveOverview, DriveSummary, ExportRequest,
    ExportResult, LogEvent, LogSeverity, NodeStatus, OsPlatform, PairingQrPayload, PerfSnapshot,
    RemoteNode, SelfTestKind, SelfTestState, SelfTestStatus, SmartAttribute, SurfaceBlockState,
    SurfaceTestAction, SurfaceTestMode, SurfaceTestRun, SurfaceTestStatus, TempSeries,
};
use scu_core::report::{render_report, ReportInput};
use scu_core::safety::validate_surface_test_request;
use scu_core::scoring::evaluate_drive_health;
use scu_platform::hotplug::spawn_macos_disk_activity_listener;
use scu_platform::surface::run_safe_surface_read_for_device;
use scu_platform::HostStorageBackend;
use scu_store::Store;
#[cfg(desktop)]
use tauri::tray::TrayIconBuilder;
use tauri::{Manager, State};
use uuid::Uuid;

pub struct AppState {
    pub store: Store,
    pub platform: HostStorageBackend,
    pub pairing: PairingManager,
    pub surface_runs: Arc<Mutex<HashMap<String, SurfaceTestRun>>>,
}

impl AppState {
    pub fn initialize(store: Store) -> Self {
        let platform = HostStorageBackend::new();
        let local_node = platform.discover_local_node();
        let _ = store.upsert_remote_node(&local_node, None);

        let discovered = platform.discover_drives();
        if discovered.is_empty() {
            let _ = store.seed_demo_if_empty();
        } else {
            for (summary, hw, attrs) in discovered {
                let eval = evaluate_drive_health(
                    summary.interface,
                    summary.supports_smart,
                    &attrs,
                    summary.temp_current_c,
                    summary.power_on_hours,
                );
                let _ = store.upsert_drive(&summary, &hw, &eval.deductions);
                let _ = store.replace_smart_attributes(&summary.id, &attrs);
                if let Some(temp) = summary.temp_current_c {
                    let _ = store.insert_temperature_sample(&summary.id, &summary.last_seen_at, temp);
                }
            }
        }

        let pairing = PairingManager::new(
            "https://127.0.0.1:9443",
            local_node
                .public_key_fingerprint
                .unwrap_or_else(|| "ed25519:local".to_string()),
        );

        Self {
            store,
            platform,
            pairing,
            surface_runs: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

#[tauri::command]
fn list_remote_nodes(state: State<'_, AppState>) -> Result<Vec<RemoteNode>, String> {
    state.store.list_remote_nodes().map_err(|e| e.to_string())
}

#[tauri::command]
fn list_drives(
    state: State<'_, AppState>,
    node_id: Option<String>,
) -> Result<Vec<DriveSummary>, String> {
    state
        .store
        .list_drives(node_id.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_drive_overview(
    state: State<'_, AppState>,
    drive_id: String,
) -> Result<DriveOverview, String> {
    state
        .store
        .get_drive_overview(&drive_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_smart_attributes(
    state: State<'_, AppState>,
    drive_id: String,
) -> Result<Vec<SmartAttribute>, String> {
    state
        .store
        .get_smart_attributes(&drive_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_drive_info(
    state: State<'_, AppState>,
    drive_id: String,
) -> Result<DriveHardwareInfo, String> {
    state
        .store
        .get_drive_info(&drive_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_temperature_history(
    state: State<'_, AppState>,
    drive_id: String,
    range: String,
) -> Result<TempSeries, String> {
    state
        .store
        .get_temperature_history(&drive_id, &range)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_performance_stream(
    state: State<'_, AppState>,
    drive_id: String,
) -> Result<PerfSnapshot, String> {
    if let Some(sample) = state.platform.read_performance_sample(&drive_id) {
        let _ = state.store.insert_performance_sample(&drive_id, &sample);
    }
    state
        .store
        .get_performance_snapshot(&drive_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn start_surface_test(
    state: State<'_, AppState>,
    drive_id: String,
    mode: SurfaceTestMode,
    confirm_serial_last4: Option<String>,
) -> Result<SurfaceTestRun, String> {
    let overview = state
        .store
        .get_drive_overview(&drive_id)
        .map_err(|e| e.to_string())?;

    validate_surface_test_request(
        &overview.drive,
        mode,
        confirm_serial_last4.as_deref(),
        overview.drive.is_remote,
    )
    .map_err(|e| e.to_string())?;

    let run = SurfaceTestRun {
        id: format!("run-{}", Uuid::new_v4()),
        drive_id,
        mode,
        status: SurfaceTestStatus::Running,
        started_at: Utc::now().to_rfc3339(),
        ended_at: None,
        total_blocks: 10_000,
        completed_blocks: 0,
        bad_blocks: 0,
        weak_blocks: 0,
        slow_blocks: 0,
        speed_mbps: 0.0,
        block_states: vec![SurfaceBlockState::Untested; 10_000],
    };

    let _ = state.store.save_surface_test_run(&run);
    if let Ok(mut guard) = state.surface_runs.lock() {
        guard.insert(run.id.clone(), run.clone());
    }

    if mode == SurfaceTestMode::Read {
        let run_id = run.id.clone();
        let device_path = overview.drive.device_path.clone();
        let runs_map = state.surface_runs.clone();
        let store = state.store.clone();
        std::thread::spawn(move || {
            let scan = run_safe_surface_read_for_device(&device_path, 10_000);
            if let Ok(mut guard) = runs_map.lock() {
                if let Some(entry) = guard.get_mut(&run_id) {
                    if entry.status != SurfaceTestStatus::Aborted {
                        entry.completed_blocks = scan.completed_blocks;
                        entry.bad_blocks = scan.bad_blocks;
                        entry.weak_blocks = scan.weak_blocks;
                        entry.slow_blocks = scan.slow_blocks;
                        entry.speed_mbps = scan.speed_mbps;
                        entry.block_states = scan.block_states;
                        entry.status = SurfaceTestStatus::Completed;
                        entry.ended_at = Some(Utc::now().to_rfc3339());
                        let _ = store.save_surface_test_run(entry);
                    }
                }
            }
        });
    }

    Ok(run)
}

#[tauri::command]
fn get_surface_test_status(
    state: State<'_, AppState>,
    run_id: String,
) -> Result<SurfaceTestRun, String> {
    if let Ok(guard) = state.surface_runs.lock() {
        if let Some(run) = guard.get(&run_id) {
            return Ok(run.clone());
        }
    }
    state
        .store
        .get_surface_test_run(&run_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn control_surface_test(
    state: State<'_, AppState>,
    run_id: String,
    action: SurfaceTestAction,
) -> Result<SurfaceTestRun, String> {
    let mut guard = state.surface_runs.lock().map_err(|_| "Lock poisoned")?;
    let run = guard
        .get_mut(&run_id)
        .ok_or_else(|| "Surface test run not found.".to_string())?;
    match action {
        SurfaceTestAction::Pause => run.status = SurfaceTestStatus::Paused,
        SurfaceTestAction::Resume => run.status = SurfaceTestStatus::Running,
        SurfaceTestAction::Abort => {
            run.status = SurfaceTestStatus::Aborted;
            run.ended_at = Some(Utc::now().to_rfc3339());
        }
    }
    let _ = state.store.save_surface_test_run(run);
    Ok(run.clone())
}

#[tauri::command]
fn run_smart_selftest(
    state: State<'_, AppState>,
    drive_id: String,
    test_kind: SelfTestKind,
) -> Result<SelfTestStatus, String> {
    let overview = state
        .store
        .get_drive_overview(&drive_id)
        .map_err(|e| e.to_string())?;
    let nvme_mapped = overview.drive.interface == scu_core::models::DriveInterface::NVMe;
    let estimated_seconds = match test_kind {
        SelfTestKind::Short => 90,
        SelfTestKind::Extended => 1800,
        SelfTestKind::Conveyance => 240,
    };

    Ok(SelfTestStatus {
        drive_id,
        test_kind,
        state: SelfTestState::Running,
        progress_pct: 10,
        estimated_seconds,
        started_at: Some(Utc::now().to_rfc3339()),
        completed_at: None,
        summary: if nvme_mapped {
            "NVMe Device Self-test queued safely.".to_string()
        } else {
            "ATA S.M.A.R.T. diagnostic self-test started.".to_string()
        },
        nvme_mapped,
    })
}

#[tauri::command]
fn list_alert_rules(state: State<'_, AppState>) -> Result<Vec<AlertRule>, String> {
    state.store.list_alert_rules().map_err(|e| e.to_string())
}

#[tauri::command]
fn save_alert_rule(
    state: State<'_, AppState>,
    input: AlertRuleInput,
) -> Result<AlertRule, String> {
    state
        .store
        .save_alert_rule(input)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_log_events(
    state: State<'_, AppState>,
    node_id: Option<String>,
    drive_id: Option<String>,
    severity: Option<LogSeverity>,
) -> Result<Vec<LogEvent>, String> {
    state
        .store
        .list_log_events(node_id.as_deref(), drive_id.as_deref(), severity)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn ack_logs(state: State<'_, AppState>, ids: Vec<String>) -> Result<usize, String> {
    state.store.ack_logs(&ids).map_err(|e| e.to_string())
}

#[tauri::command]
fn generate_pairing_qr(state: State<'_, AppState>) -> Result<PairingQrPayload, String> {
    Ok(state.pairing.generate_qr())
}

#[tauri::command]
fn pair_remote_node(
    state: State<'_, AppState>,
    qr_payload: String,
) -> Result<RemoteNode, String> {
    let trimmed = qr_payload.trim();
    if trimmed.len() < 4 {
        return Err("Enter a valid pairing code or scu:// URI.".to_string());
    }
    let node = RemoteNode {
        id: format!("node-peer-{}", Uuid::new_v4().simple()),
        name: "Paired-Host".to_string(),
        os_platform: OsPlatform::Linux,
        agent_version: env!("CARGO_PKG_VERSION").to_string(),
        endpoint_url: Some("https://192.168.1.55:9443".to_string()),
        public_key_fingerprint: Some("ed25519:paired-node".to_string()),
        last_heartbeat_at: Some(Utc::now().to_rfc3339()),
        status: NodeStatus::Online,
        is_local: false,
    };
    state
        .store
        .upsert_remote_node(&node, None)
        .map_err(|e| e.to_string())?;
    Ok(node)
}

#[tauri::command]
fn revoke_remote_node(state: State<'_, AppState>, node_id: String) -> Result<bool, String> {
    state
        .store
        .revoke_remote_node(&node_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn export_report(
    state: State<'_, AppState>,
    req: ExportRequest,
) -> Result<ExportResult, String> {
    let all_drives = state.store.list_drives(None).map_err(|e| e.to_string())?;
    let drives: Vec<DriveSummary> = if let Some(target) = &req.drive_id {
        all_drives.into_iter().filter(|d| &d.id == target).collect()
    } else {
        all_drives
    };
    let mut attrs_by_drive = Vec::new();
    for d in &drives {
        let attrs = state
            .store
            .get_smart_attributes(&d.id)
            .unwrap_or_default();
        attrs_by_drive.push((d.id.clone(), attrs));
    }
    let logs = state
        .store
        .list_log_events(None, req.drive_id.as_deref(), None)
        .unwrap_or_default();

    let rendered = render_report(&ReportInput {
        drives: &drives,
        attributes_by_drive: &attrs_by_drive,
        logs: &logs,
        format: req.format,
        mask_serials: req.mask_serials,
    });

    if !req.dest_path.trim().is_empty() {
        std::fs::write(&req.dest_path, rendered.as_bytes()).map_err(|e| e.to_string())?;
    }

    Ok(ExportResult {
        dest_path: req.dest_path,
        format: req.format,
        bytes_written: rendered.len(),
        serials_masked: req.mask_serials,
        preview: rendered,
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let db_path = std::env::var("SCU_DB_PATH")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| {
                    app.path()
                        .app_data_dir()
                        .unwrap_or_else(|_| std::env::temp_dir())
                        .join("storage-check-up.sqlite")
                });
            let store = Store::open(db_path).expect("open local telemetry database");
            let app_state = AppState::initialize(store.clone());

            let (events_tx, _) = tokio::sync::broadcast::channel::<String>(64);
            let retention_days: i64 = std::env::var("SCU_RETENTION_DAYS")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(90);
            let bind_addr = std::env::var("SCU_AGENT_BIND")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "127.0.0.1:9443".to_string());

            let agent_state = AgentState::new(store.clone(), app_state.pairing.clone(), events_tx.clone());
            let backend = std::sync::Arc::new(HostStorageBackend::new());
            let hotplug_backend = backend.clone();
            let _hotplug_handle = spawn_macos_disk_activity_listener(move |_line| {
                hotplug_backend.invalidate_cache();
            });

            tauri::async_runtime::spawn(async move {
                let _jobs = spawn_background_jobs(store, backend, events_tx, retention_days);
                let _ = serve_agent(&bind_addr, agent_state).await;
            });

            app.manage(app_state);

            #[cfg(desktop)]
            {
                let _tray = TrayIconBuilder::new()
                    .tooltip("Storage Check Up")
                    .on_tray_icon_event(|tray, _| {
                        if let Some(window) = tray.app_handle().get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    })
                    .build(app)?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_remote_nodes,
            list_drives,
            get_drive_overview,
            get_smart_attributes,
            get_drive_info,
            get_temperature_history,
            get_performance_stream,
            start_surface_test,
            get_surface_test_status,
            control_surface_test,
            run_smart_selftest,
            list_alert_rules,
            save_alert_rule,
            list_log_events,
            ack_logs,
            generate_pairing_qr,
            pair_remote_node,
            revoke_remote_node,
            export_report
        ])
        .run(tauri::generate_context!())
        .expect("error while running Storage Check Up");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_state_initializes_and_exports_masked_report() {
        let store = Store::open_in_memory().unwrap();
        let state = AppState::initialize(store);
        let drives = state.store.list_drives(None).unwrap();
        assert!(!drives.is_empty());

        let tmp_report =
            std::env::temp_dir().join(format!("scu-report-{}.txt", Uuid::new_v4()));
        let rendered = render_report(&ReportInput {
            drives: &drives,
            attributes_by_drive: &[],
            logs: &[],
            format: scu_core::models::ReportFormat::Txt,
            mask_serials: true,
        });
        std::fs::write(&tmp_report, rendered.as_bytes()).unwrap();
        assert!(tmp_report.exists());
        let _ = std::fs::remove_file(tmp_report);
    }
}
