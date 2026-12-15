use std::collections::VecDeque;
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
    DriveTelemetryBundle, NodeStatus, OsPlatform, RemoteNode, SelfTestKind, SelfTestState,
    SelfTestStatus,
};
use scu_store::Store;
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;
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
}

impl AgentState {
    pub fn new(store: Store, pairing: PairingManager, events_tx: broadcast::Sender<String>) -> Self {
        Self {
            store,
            pairing,
            events_tx,
            pair_limiter: RateLimiter::new(10, Duration::from_secs(60)),
        }
    }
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
pub struct SelfTestRequest {
    pub test_kind: SelfTestKind,
}

pub fn build_router(state: AgentState) -> Router {
    Router::new()
        .route("/api/v1/pair/complete", post(pair_complete))
        .route("/api/v1/nodes/self/drives", get(list_self_drives))
        .route("/api/v1/drives/:id/telemetry", get(get_drive_telemetry))
        .route("/api/v1/drives/:id/logs", get(get_drive_logs))
        .route("/api/v1/drives/:id/selftest", post(trigger_selftest))
        .route("/api/v1/stream", get(stream_ws))
        .with_state(state)
}

pub async fn serve_agent(bind_addr: &str, state: AgentState) -> Result<(), std::io::Error> {
    let listener = tokio::net::TcpListener::bind(bind_addr).await?;
    axum::serve(listener, build_router(state)).await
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
) -> Result<Json<Vec<scu_core::models::DriveSummary>>, StatusCode> {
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
) -> Result<Json<Vec<scu_core::models::LogEvent>>, StatusCode> {
    require_bearer(&headers, &state.store)?;
    let logs = state
        .store
        .list_log_events(None, Some(&drive_id), None)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(logs))
}

async fn trigger_selftest(
    State(state): State<AgentState>,
    headers: HeaderMap,
    Path(drive_id): Path<String>,
    Json(req): Json<SelfTestRequest>,
) -> Result<Json<SelfTestStatus>, StatusCode> {
    require_bearer(&headers, &state.store)?;
    let overview = state
        .store
        .get_drive_overview(&drive_id)
        .map_err(|_| StatusCode::NOT_FOUND)?;
    let is_nvme = overview.drive.interface == scu_core::models::DriveInterface::NVMe;
    let est = match req.test_kind {
        SelfTestKind::Short => 120,
        SelfTestKind::Extended => 2400,
        SelfTestKind::Conveyance => 300,
    };

    Ok(Json(SelfTestStatus {
        drive_id,
        test_kind: req.test_kind,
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
    }))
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
