use std::path::PathBuf;
use std::sync::Arc;

use scu_agent::jobs::spawn_background_jobs_with_config;
use scu_agent::pairing::PairingManager;
use scu_agent::server::{serve_agent, AgentState};
use scu_agent::webhooks::WebhookDispatcher;
use scu_core::backend::StorageBackend;
use scu_core::scoring::evaluate_drive_health;
use scu_platform::HostStorageBackend;
use scu_store::Store;
use tokio::sync::broadcast;

#[tokio::main]
async fn main() {
    let bind_addr =
        std::env::var("SCU_BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:7420".to_string());
    let db_path = resolve_db_path();
    let web_dir = resolve_web_dir();
    let poll_secs: u64 = std::env::var("SCU_POLL_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(30)
        .max(5);
    let retention_days: i64 = std::env::var("SCU_RETENTION_DAYS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(90)
        .max(1);
    let endpoint_url = std::env::var("SCU_ENDPOINT_URL")
        .unwrap_or_else(|_| format!("http://{}", bind_addr));
    let webhook_secret = std::env::var("SCU_WEBHOOK_SECRET")
        .unwrap_or_else(|_| "storage-check-up-local".to_string());

    let store = Store::open(&db_path).expect("Failed to open Storage Check Up SQLite database");
    let backend = Arc::new(HostStorageBackend::new());
    let local_node = backend.discover_local_node();
    let _ = store.upsert_remote_node(&local_node, None);

    // Run initial discovery synchronously so Web Dashboard has real data immediately on boot.
    let discovered = backend.discover_drives();
    let discovered_count = discovered.len();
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

    let (events_tx, _) = broadcast::channel(64);
    let dispatcher = Arc::new(WebhookDispatcher::new(webhook_secret));
    let (_sampler, _pruner) = spawn_background_jobs_with_config(
        store.clone(),
        backend,
        events_tx.clone(),
        poll_secs,
        retention_days,
        Some(dispatcher),
    );

    let pairing = PairingManager::new(
        endpoint_url,
        local_node
            .public_key_fingerprint
            .unwrap_or_else(|| "ed25519:local-host".to_string()),
    );
    let state = AgentState::new(store, pairing, events_tx).with_web_dir(web_dir.clone());

    println!("Storage Check Up Agent v{}", env!("CARGO_PKG_VERSION"));
    println!("  Listening: http://{}", bind_addr);
    println!("  Database:  {}", db_path.display());
    println!(
        "  Web UI:    {}",
        web_dir
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "disabled (API only)".to_string())
    );
    println!("  Drives:    {} discovered (poll {}s)", discovered_count, poll_secs);

    if let Err(err) = serve_agent(&bind_addr, state).await {
        eprintln!("scu-agent server error: {}", err);
        std::process::exit(1);
    }
}

fn resolve_db_path() -> PathBuf {
    if let Ok(custom) = std::env::var("SCU_DB_PATH") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    let default_path = PathBuf::from("/var/lib/storage-check-up/scu.db");
    if let Some(parent) = default_path.parent() {
        if std::fs::create_dir_all(parent).is_ok() {
            return default_path;
        }
    }
    PathBuf::from("./scu.db")
}

fn resolve_web_dir() -> Option<PathBuf> {
    if let Ok(custom) = std::env::var("SCU_WEB_DIR") {
        let p = PathBuf::from(custom.trim());
        if p.exists() {
            return Some(p);
        }
    }
    let default_ui = PathBuf::from("/app/ui");
    if default_ui.exists() {
        return Some(default_ui);
    }
    None
}
