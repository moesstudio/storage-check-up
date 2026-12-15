use std::sync::Arc;
use std::time::Duration;

use scu_core::backend::StorageBackend;
use scu_core::scoring::evaluate_drive_health;
use scu_store::Store;
use tokio::sync::broadcast;
use tokio::task::JoinHandle;
use tracing::{info, warn};

use crate::sampler::evaluate_drive_alerts;

/// Spawns wake-only telemetry sampling (15s active interval) and daily retention pruning.
pub fn spawn_background_jobs<B: StorageBackend + 'static>(
    store: Store,
    backend: Arc<B>,
    events_tx: broadcast::Sender<String>,
    retention_days: i64,
) -> (JoinHandle<()>, JoinHandle<()>) {
    let sample_store = store.clone();
    let sample_backend = backend.clone();
    let sample_tx = events_tx.clone();

    let sampler_handle = tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(15));
        loop {
            ticker.tick().await;
            let discovered = sample_backend.discover_drives();
            for (summary, hw, attrs) in discovered {
                let eval = evaluate_drive_health(
                    summary.interface,
                    summary.supports_smart,
                    &attrs,
                    summary.temp_current_c,
                    summary.power_on_hours,
                );
                let _ = sample_store.upsert_drive(&summary, &hw, &eval.deductions);
                let _ = sample_store.replace_smart_attributes(&summary.id, &attrs);
                if let Some(temp) = summary.temp_current_c {
                    let _ = sample_store.insert_temperature_sample(
                        &summary.id,
                        &summary.last_seen_at,
                        temp,
                    );
                }

                let triggered = evaluate_drive_alerts(&sample_store, &summary);
                for evt in triggered {
                    if let Ok(frame) = serde_json::to_string(&evt) {
                        let _ = sample_tx.send(frame);
                    }
                }
            }
        }
    });

    let pruner_handle = tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(24 * 3600));
        loop {
            ticker.tick().await;
            match store.prune_old_samples(retention_days) {
                Ok(removed) => {
                    if removed > 0 {
                        info!("Pruned {} historical telemetry sample(s)", removed);
                    }
                }
                Err(err) => warn!("Retention prune error: {}", err),
            }
        }
    });

    (sampler_handle, pruner_handle)
}
