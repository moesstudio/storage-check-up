use std::sync::Arc;
use std::time::Duration;

use scu_core::backend::StorageBackend;
use scu_core::models::AlertChannel;
use scu_core::scoring::evaluate_drive_health;
use scu_store::Store;
use tokio::sync::broadcast;
use tokio::task::JoinHandle;
use tracing::{info, warn};

use crate::sampler::evaluate_drive_alerts;
use crate::webhooks::WebhookDispatcher;

/// Spawns wake-only telemetry sampling (15s active interval) and daily retention pruning.
pub fn spawn_background_jobs<B: StorageBackend + 'static>(
    store: Store,
    backend: Arc<B>,
    events_tx: broadcast::Sender<String>,
    retention_days: i64,
) -> (JoinHandle<()>, JoinHandle<()>) {
    spawn_background_jobs_with_config(store, backend, events_tx, 15, retention_days, None)
}

/// Configurable variant for headless NAS deployments (`scu-agent` binary).
pub fn spawn_background_jobs_with_config<B: StorageBackend + 'static>(
    store: Store,
    backend: Arc<B>,
    events_tx: broadcast::Sender<String>,
    poll_interval_secs: u64,
    retention_days: i64,
    dispatcher: Option<Arc<WebhookDispatcher>>,
) -> (JoinHandle<()>, JoinHandle<()>) {
    let sample_store = store.clone();
    let sample_backend = backend.clone();
    let sample_tx = events_tx.clone();
    let interval = Duration::from_secs(poll_interval_secs.max(5));

    let sampler_handle = tokio::spawn(async move {
        let mut ticker = tokio::time::interval(interval);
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
                    if let Some(wh) = &dispatcher {
                        if let Ok(rules) = sample_store.list_alert_rules() {
                            for rule in rules.into_iter().filter(|r| r.enabled) {
                                let matches_drive = rule
                                    .drive_id
                                    .as_deref()
                                    .map(|d| d == summary.id)
                                    .unwrap_or(true);
                                if !matches_drive {
                                    continue;
                                }
                                let Some(url) = rule
                                    .webhook_url
                                    .as_deref()
                                    .map(str::trim)
                                    .filter(|u| !u.is_empty())
                                else {
                                    continue;
                                };
                                for channel in rule.channels {
                                    if matches!(
                                        channel,
                                        AlertChannel::Discord
                                            | AlertChannel::Slack
                                            | AlertChannel::Telegram
                                            | AlertChannel::Ntfy
                                            | AlertChannel::Webhook
                                    ) {
                                        let key = format!("{}:{:?}:{}", rule.id, channel, summary.id);
                                        let wh_clone = wh.clone();
                                        let store_clone = sample_store.clone();
                                        let url_str = url.to_string();
                                        let evt_clone = evt.clone();
                                        tokio::spawn(async move {
                                            if let Err(err) = wh_clone
                                                .dispatch_with_retry(
                                                    &store_clone,
                                                    &key,
                                                    channel,
                                                    &url_str,
                                                    &evt_clone,
                                                )
                                                .await
                                            {
                                                warn!("Webhook delivery failed ({}): {}", key, err);
                                            }
                                        });
                                    }
                                }
                            }
                        }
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
