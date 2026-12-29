use std::collections::VecDeque;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, Query, State,
    },
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use chrono::Utc;
use scu_core::models::{
    AlertRule, AlertRuleInput, DriveHardwareInfo, DriveOverview, DriveSummary,
    DriveTelemetryBundle, ExportRequest, ExportResult, LogEvent, LogSeverity, NodeStatus,
    OsPlatform, PairingQrPayload, PerfSnapshot, RemoteNode, SelfTestKind, SelfTestState,
    SelfTestStatus, SmartAttribute, TempSeries,
};
use scu_core::report::{render_report, ReportInput};
use scu_store::{Store, StoreError};
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;
use tower_http::services::{ServeDir, ServeFile};
use uuid::Uuid;

use crate::pairing::{generate_bearer_token, hash_bearer_token, PairingManager};

#[derive(Clone)]
pub struct RateLimiter {
    hits: Arc<Mutex<VecDeque<Instant>>>,
    max_requests: usize,
    window: Duration,
}

impl RateLimiter {
    pub fn new(max_requests: usize, window: Duration) -> Self {
        Self {
            hits: Arc::new(Mutex::new(VecDeque::new())),
            max_requests,
            window,
        }
    }

    pub fn check_and_record(&self) -> bool {
        let now = Instant::now();
        let mut queue = self.hits.lock().expect("rate limiter lock");
        while let Some(&front) = queue.front() {
            if now.duration_since(front) >= self.window {
                queue.pop_front();
            } else {
                break;
            }
        }
        if queue.len() >= self.max_requests {
            return false;
        }
        queue.push_back(now);
        true
    }
}

#[derive(Clone)]
pub struct AgentState {
    pub store: Store,
    pub pairing: PairingManager,
    pub events_tx: broadcast::Sender<String>,
    pub pair_limiter: RateLimiter,
    pub web_dir: Option<PathBuf>,
    pub web_api_enabled: bool,
}

impl AgentState {
    pub fn new(store: Store, pairing: PairingManager, events_tx: broadcast::Sender<String>) -> Self {
        Self {
            store,
            pairing,
            events_tx,
            pair_limiter: RateLimiter::new(10, Duration::from_secs(60)),
            web_dir: None,
            web_api_enabled: true,
        }
    }

    pub fn with_web_dir(mut self, web_dir: Option<PathBuf>) -> Self {
        self.web_dir = web_dir;
        self
    }

    pub fn with_web_api_enabled(mut self, enabled: bool) -> Self {
        self.web_api_enabled = enabled;
        self
    }
}

#[derive(Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
    pub service: &'static str,
    pub version: &'static str,
    pub web_ui: bool,
    pub drives_count: usize,
}

#[derive(Deserialize)]
pub struct PairCompleteRequest {
    pub pairing_code: String,
    pub client_pubkey: String,
    pub device_name: String,
    pub os_platform: Option<OsPlatform>,
}

#[derive(Serialize)]
pub struct PairCompleteResponse {
    pub node_id: String,
    pub bearer_token: String,
}

#[derive(Deserialize)]
pub struct TelemetryQuery {
    pub range: Option<String>,
}

#[derive(Deserialize)]
pub struct NodeFilterQuery {
    pub node_id: Option<String>,
}

#[derive(Deserialize)]
pub struct LogsFilterQuery {
    pub node_id: Option<String>,
    pub drive_id: Option<String>,
    pub severity: Option<LogSeverity>,
}

#[derive(Deserialize)]
pub struct AckLogsRequest {
    pub ids: Vec<String>,
}

#[derive(Serialize)]
pub struct AckLogsResponse {
    pub updated: usize,
}

#[derive(Deserialize)]
pub struct SelfTestRequest {
    pub test_kind: SelfTestKind,
}

pub fn build_router(state: AgentState) -> Router {
    let web_dir = state.web_dir.clone();

    let mut router = Router::new()
        .route("/api/v1/health", get(health_check))
        .route("/api/v1/pair/complete", post(pair_complete))
        .route("/api/v1/nodes/self/drives", get(list_self_drives))
        .route("/api/v1/drives/:id/telemetry", get(get_drive_telemetry))
        .route("/api/v1/drives/:id/logs", get(get_drive_logs))
        .route("/api/v1/drives/:id/selftest", post(trigger_selftest))
        .route("/api/v1/stream", get(stream_ws))
        // Local Web Dashboard API (for CasaOS / LAN browser mode)
        .route("/api/web/nodes", get(web_list_nodes))
        .route("/api/web/drives", get(web_list_drives))
        .route("/api/web/drives/:id/overview", get(web_get_drive_overview))
        .route("/api/web/drives/:id/smart", get(web_get_smart_attributes))
        .route("/api/web/drives/:id/info", get(web_get_drive_info))
        .route(
            "/api/web/drives/:id/temperature",
            get(web_get_temperature_history),
        )
        .route(
            "/api/web/drives/:id/performance",
            get(web_get_performance_snapshot),
        )
        .route("/api/web/drives/:id/selftest", post(web_trigger_selftest))
        .route(
            "/api/web/alerts",
            get(web_list_alert_rules).post(web_save_alert_rule),
        )
        .route("/api/web/logs", get(web_list_logs))
        .route("/api/web/logs/ack", post(web_ack_logs))
        .route("/api/web/pairing/qr", post(web_generate_pairing_qr))
        .route("/api/web/export", post(web_export_report))
        .with_state(state);

    if let Some(dir) = web_dir {
        if dir.exists() {
            let index = dir.join("index.html");
            router = router.fallback_service(ServeDir::new(dir).not_found_service(ServeFile::new(index)));
        }
    }

    router
}

pub async fn serve_agent(bind_addr: &str, state: AgentState) -> Result<(), std::io::Error> {
    let listener = tokio::net::TcpListener::bind(bind_addr).await?;
    axum::serve(listener, build_router(state)).await
}

async fn health_check(State(state): State<AgentState>) -> Json<HealthResponse> {
    let drives_count = state
        .store
        .list_drives(None)
        .map(|d| d.len())
        .unwrap_or(0);
    Json(HealthResponse {
        status: "ok",
        service: "storage-check-up-agent",
        version: env!("CARGO_PKG_VERSION"),
        web_ui: state.web_dir.as_ref().map(|p| p.exists()).unwrap_or(false),
        drives_count,
    })
}

fn require_bearer(headers: &HeaderMap, store: &Store) -> Result<RemoteNode, StatusCode> {
    let auth = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .ok_or(StatusCode::UNAUTHORIZED)?;
    let token = auth.strip_prefix("Bearer ").ok_or(StatusCode::UNAUTHORIZED)?;
    let token_hash = hash_bearer_token(token.trim());
    store
        .verify_node_token_hash(&token_hash)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::UNAUTHORIZED)
}

fn require_web_api(state: &AgentState) -> Result<(), StatusCode> {
    if state.web_api_enabled {
        Ok(())
    } else {
        Err(StatusCode::NOT_FOUND)
    }
}

async fn pair_complete(
    State(state): State<AgentState>,
    Json(req): Json<PairCompleteRequest>,
) -> Result<Json<PairCompleteResponse>, StatusCode> {
    if !state.pair_limiter.check_and_record() {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    if req.device_name.trim().is_empty() || req.client_pubkey.trim().is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    if !state.pairing.consume_pairing_code(&req.pairing_code) {
        return Err(StatusCode::FORBIDDEN);
    }

    let node_id = format!("node-peer-{}", Uuid::new_v4().simple());
    let bearer_token = generate_bearer_token();
    let token_hash = hash_bearer_token(&bearer_token);

    let peer = RemoteNode {
        id: node_id.clone(),
        name: req.device_name,
        os_platform: req.os_platform.unwrap_or(OsPlatform::Ios),
        agent_version: env!("CARGO_PKG_VERSION").to_string(),
        endpoint_url: None,
        public_key_fingerprint: Some(req.client_pubkey),
        last_heartbeat_at: Some(Utc::now().to_rfc3339()),
        status: NodeStatus::Online,
        is_local: false,
    };

    state
        .store
        .upsert_remote_node(&peer, Some(&token_hash))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(PairCompleteResponse {
        node_id,
        bearer_token,
    }))
}

async fn list_self_drives(
    State(state): State<AgentState>,
    headers: HeaderMap,
) -> Result<Json<Vec<DriveSummary>>, StatusCode> {
    require_bearer(&headers, &state.store)?;
    let drives = state
        .store
        .list_drives(Some("node-local"))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(drives))
}

async fn get_drive_telemetry(
    State(state): State<AgentState>,
    headers: HeaderMap,
    Path(drive_id): Path<String>,
    Query(query): Query<TelemetryQuery>,
) -> Result<Json<DriveTelemetryBundle>, StatusCode> {
    require_bearer(&headers, &state.store)?;
    let range = query.range.unwrap_or_else(|| "24h".to_string());
    let overview = state
        .store
        .get_drive_overview(&drive_id)
        .map_err(|_| StatusCode::NOT_FOUND)?;
    let attributes = state
        .store
        .get_smart_attributes(&drive_id)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let hardware = state
        .store
        .get_drive_info(&drive_id)
        .map_err(|_| StatusCode::NOT_FOUND)?;
    let temperature = state
        .store
        .get_temperature_history(&drive_id, &range)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let logs = state
        .store
        .list_log_events(None, Some(&drive_id), None)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(DriveTelemetryBundle {
        overview,
        attributes,
        hardware,
        temperature,
        logs,
    }))
}

async fn get_drive_logs(
    State(state): State<AgentState>,
    headers: HeaderMap,
    Path(drive_id): Path<String>,
) -> Result<Json<Vec<LogEvent>>, StatusCode> {
    require_bearer(&headers, &state.store)?;
    let logs = state
        .store
        .list_log_events(None, Some(&drive_id), None)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(logs))
}

fn start_selftest_internal(
    store: &Store,
    drive_id: &str,
    test_kind: SelfTestKind,
) -> Result<SelfTestStatus, StatusCode> {
    let overview = store
        .get_drive_overview(drive_id)
        .map_err(|_| StatusCode::NOT_FOUND)?;
    let is_nvme = overview.drive.interface == scu_core::models::DriveInterface::NVMe;
    let est = match test_kind {
        SelfTestKind::Short => 120,
        SelfTestKind::Extended => 2400,
        SelfTestKind::Conveyance => 300,
    };

    // On Linux NAS hosts, trigger non-destructive firmware self-test via smartctl best-effort.
    #[cfg(target_os = "linux")]
    if !overview.drive.is_remote && overview.drive.supports_smart {
        let mode_arg = match test_kind {
            SelfTestKind::Short => "short",
            SelfTestKind::Extended => "long",
            SelfTestKind::Conveyance => "conveyance",
        };
        let _ = Command::new("smartctl")
            .args(["-t", mode_arg, &overview.drive.device_path])
            .output();
    }

    #[cfg(not(target_os = "linux"))]
    let _ = Command::new("true");

    Ok(SelfTestStatus {
        drive_id: drive_id.to_string(),
        test_kind,
        state: SelfTestState::Running,
        progress_pct: 5,
        estimated_seconds: est,
        started_at: Some(Utc::now().to_rfc3339()),
        completed_at: None,
        summary: if is_nvme {
            "Running NVMe Device Self-test safely without altering user data.".to_string()
        } else {
            "Running ATA S.M.A.R.T. diagnostic self-test.".to_string()
        },
        nvme_mapped: is_nvme,
    })
}

async fn trigger_selftest(
    State(state): State<AgentState>,
    headers: HeaderMap,
    Path(drive_id): Path<String>,
    Json(req): Json<SelfTestRequest>,
) -> Result<Json<SelfTestStatus>, StatusCode> {
    require_bearer(&headers, &state.store)?;
    Ok(Json(start_selftest_internal(
        &state.store,
        &drive_id,
        req.test_kind,
    )?))
}

async fn stream_ws(
    State(state): State<AgentState>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Result<impl IntoResponse, StatusCode> {
    require_bearer(&headers, &state.store)?;
    let rx = state.events_tx.subscribe();
    Ok(ws.on_upgrade(move |socket| handle_ws(socket, rx)))
}

async fn handle_ws(mut socket: WebSocket, mut rx: broadcast::Receiver<String>) {
    let _ = socket
        .send(Message::Text(
            serde_json::json!({ "type": "connected", "service": "storage-check-up" }).to_string(),
        ))
        .await;
    while let Ok(frame) = rx.recv().await {
        if socket.send(Message::Text(frame)).await.is_err() {
            break;
        }
    }
}

// --- Web Dashboard API handlers ---

async fn web_list_nodes(State(state): State<AgentState>) -> Result<Json<Vec<RemoteNode>>, StatusCode> {
    require_web_api(&state)?;
    state
        .store
        .list_remote_nodes()
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn web_list_drives(
    State(state): State<AgentState>,
    Query(query): Query<NodeFilterQuery>,
) -> Result<Json<Vec<DriveSummary>>, StatusCode> {
    require_web_api(&state)?;
    state
        .store
        .list_drives(query.node_id.as_deref())
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn web_get_drive_overview(
    State(state): State<AgentState>,
    Path(drive_id): Path<String>,
) -> Result<Json<DriveOverview>, StatusCode> {
    require_web_api(&state)?;
    state
        .store
        .get_drive_overview(&drive_id)
        .map(Json)
        .map_err(|_| StatusCode::NOT_FOUND)
}

async fn web_get_smart_attributes(
    State(state): State<AgentState>,
    Path(drive_id): Path<String>,
) -> Result<Json<Vec<SmartAttribute>>, StatusCode> {
    require_web_api(&state)?;
    state
        .store
        .get_smart_attributes(&drive_id)
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn web_get_drive_info(
    State(state): State<AgentState>,
    Path(drive_id): Path<String>,
) -> Result<Json<DriveHardwareInfo>, StatusCode> {
    require_web_api(&state)?;
    state
        .store
        .get_drive_info(&drive_id)
        .map(Json)
        .map_err(|_| StatusCode::NOT_FOUND)
}

async fn web_get_temperature_history(
    State(state): State<AgentState>,
    Path(drive_id): Path<String>,
    Query(query): Query<TelemetryQuery>,
) -> Result<Json<TempSeries>, StatusCode> {
    require_web_api(&state)?;
    let range = query.range.unwrap_or_else(|| "24h".to_string());
    state
        .store
        .get_temperature_history(&drive_id, &range)
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn web_get_performance_snapshot(
    State(state): State<AgentState>,
    Path(drive_id): Path<String>,
) -> Result<Json<PerfSnapshot>, StatusCode> {
    require_web_api(&state)?;
    state
        .store
        .get_performance_snapshot(&drive_id)
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn web_trigger_selftest(
    State(state): State<AgentState>,
    Path(drive_id): Path<String>,
    Json(req): Json<SelfTestRequest>,
) -> Result<Json<SelfTestStatus>, StatusCode> {
    require_web_api(&state)?;
    Ok(Json(start_selftest_internal(
        &state.store,
        &drive_id,
        req.test_kind,
    )?))
}

async fn web_list_alert_rules(
    State(state): State<AgentState>,
) -> Result<Json<Vec<AlertRule>>, StatusCode> {
    require_web_api(&state)?;
    state
        .store
        .list_alert_rules()
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn web_save_alert_rule(
    State(state): State<AgentState>,
    Json(input): Json<AlertRuleInput>,
) -> Result<Json<AlertRule>, (StatusCode, String)> {
    require_web_api(&state).map_err(|s| (s, "Web API disabled".to_string()))?;
    state
        .store
        .save_alert_rule(input)
        .map(Json)
        .map_err(|err| match err {
            StoreError::Validation(msg) => (StatusCode::BAD_REQUEST, msg),
            other => (StatusCode::INTERNAL_SERVER_ERROR, other.to_string()),
        })
}

async fn web_list_logs(
    State(state): State<AgentState>,
    Query(query): Query<LogsFilterQuery>,
) -> Result<Json<Vec<LogEvent>>, StatusCode> {
    require_web_api(&state)?;
    state
        .store
        .list_log_events(
            query.node_id.as_deref(),
            query.drive_id.as_deref(),
            query.severity,
        )
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn web_ack_logs(
    State(state): State<AgentState>,
    Json(req): Json<AckLogsRequest>,
) -> Result<Json<AckLogsResponse>, StatusCode> {
    require_web_api(&state)?;
    let updated = state
        .store
        .ack_logs(&req.ids)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(AckLogsResponse { updated }))
}

async fn web_generate_pairing_qr(
    State(state): State<AgentState>,
) -> Result<Json<PairingQrPayload>, StatusCode> {
    require_web_api(&state)?;
    Ok(Json(state.pairing.generate_qr()))
}

async fn web_export_report(
    State(state): State<AgentState>,
    Json(req): Json<ExportRequest>,
) -> Result<Json<ExportResult>, StatusCode> {
    require_web_api(&state)?;
    let drives = state
        .store
        .list_drives(None)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let filtered: Vec<DriveSummary> = match req.drive_id.as_deref() {
        Some(id) => drives.into_iter().filter(|d| d.id == id).collect(),
        None => drives,
    };
    let mut attrs_by_drive = Vec::new();
    for d in &filtered {
        let attrs = state.store.get_smart_attributes(&d.id).unwrap_or_default();
        attrs_by_drive.push((d.id.clone(), attrs));
    }
    let logs = state
        .store
        .list_log_events(None, req.drive_id.as_deref(), None)
        .unwrap_or_default();

    let preview = render_report(&ReportInput {
        drives: &filtered,
        attributes_by_drive: &attrs_by_drive,
        logs: &logs,
        format: req.format,
        mask_serials: req.mask_serials,
    });

    Ok(Json(ExportResult {
        dest_path: req.dest_path,
        format: req.format,
        bytes_written: preview.len(),
        serials_masked: req.mask_serials,
        preview,
    }))
}
