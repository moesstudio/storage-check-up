use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::Utc;
use hmac::{Hmac, Mac};
use scu_core::models::{AlertChannel, LogEvent, LogSeverity};
use scu_store::Store;
use sha2::Sha256;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

#[derive(Clone)]
pub struct WebhookDispatcher {
    cooldowns: Arc<Mutex<HashMap<String, Instant>>>,
    cooldown_window: Duration,
    signing_secret: String,
    client: reqwest::Client,
}

impl WebhookDispatcher {
    pub fn new(signing_secret: impl Into<String>) -> Self {
        Self {
            cooldowns: Arc::new(Mutex::new(HashMap::new())),
            cooldown_window: Duration::from_secs(15 * 60),
            signing_secret: signing_secret.into(),
            client: reqwest::Client::new(),
        }
    }

    pub fn allow_dispatch(&self, rule_key: &str) -> bool {
        let mut map = self.cooldowns.lock().expect("cooldown lock");
        if let Some(last) = map.get(rule_key) {
            if last.elapsed() < self.cooldown_window {
                return false;
            }
        }
        map.insert(rule_key.to_string(), Instant::now());
        true
    }

    pub fn sign_payload(&self, body: &[u8]) -> String {
        let mut mac = HmacSha256::new_from_slice(self.signing_secret.as_bytes())
            .expect("HMAC accepts any key length");
        mac.update(body);
        format!("sha256={}", hex::encode(mac.finalize().into_bytes()))
    }

    pub fn format_payload(&self, channel: AlertChannel, event: &LogEvent) -> serde_json::Value {
        let summary = format!(
            "[Storage Check Up • {}] {}",
            event.severity.as_str().to_ascii_uppercase(),
            event.message
        );
        match channel {
            AlertChannel::Discord => serde_json::json!({
                "username": "Storage Check Up",
                "content": summary,
                "embeds": [{
                    "title": event.code,
                    "description": event.message,
                    "timestamp": event.occurred_at,
                }]
            }),
            AlertChannel::Slack => serde_json::json!({
                "text": summary,
                "blocks": [{
                    "type": "section",
                    "text": { "type": "mrkdwn", "text": format!("*{}*\n{}", event.code, event.message) }
                }]
            }),
            AlertChannel::Telegram => serde_json::json!({
                "text": summary,
                "disable_notification": false
            }),
            AlertChannel::Ntfy => serde_json::json!({
                "title": format!("Storage Check Up: {}", event.code),
                "message": event.message,
                "priority": match event.severity {
                    scu_core::models::LogSeverity::Critical => 5,
                    scu_core::models::LogSeverity::Warn => 4,
                    scu_core::models::LogSeverity::Info => 3,
                }
            }),
            _ => serde_json::json!({
                "source": "storage-check-up",
                "event": event
            }),
        }
    }

    pub async fn send_webhook(
        &self,
        rule_key: &str,
        channel: AlertChannel,
        url: &str,
        event: &LogEvent,
    ) -> Result<bool, String> {
        if !self.allow_dispatch(rule_key) {
            return Ok(false);
        }
        let body = serde_json::to_vec(&self.format_payload(channel, event))
            .map_err(|e| e.to_string())?;
        let signature = self.sign_payload(&body);

        let resp = self
            .client
            .post(url)
            .header("Content-Type", "application/json")
            .header("X-SCU-Signature", signature)
            .body(body)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if resp.status().is_success() {
            Ok(true)
        } else {
            Err(format!("Webhook HTTP {}", resp.status()))
        }
    }

    pub fn format_resend_email(&self, from: &str, to: &str, event: &LogEvent) -> serde_json::Value {
        let sev = event.severity.as_str().to_ascii_uppercase();
        let subject = format!("[Storage Check Up • {}] {}", sev, event.code);
        let text = format!(
            "Storage Check Up Alert ({})\n\nCode: {}\nTime: {}\nDetails: {}\n",
            sev, event.code, event.occurred_at, event.message
        );
        serde_json::json!({
            "from": from,
            "to": [to],
            "subject": subject,
            "text": text,
        })
    }

    /// Sends an alert email using the official Resend REST API with the user's own API key.
    pub async fn send_resend_email(
        &self,
        rule_key: &str,
        api_key: &str,
        from: &str,
        to: &str,
        event: &LogEvent,
    ) -> Result<bool, String> {
        if !self.allow_dispatch(rule_key) {
            return Ok(false);
        }
        let body = self.format_resend_email(from, to, event);
        let resp = self
            .client
            .post("https://api.resend.com/emails")
            .bearer_auth(api_key)
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if resp.status().is_success() {
            Ok(true)
        } else {
            Err(format!("Resend HTTP {}", resp.status()))
        }
    }

    /// Retries outbound webhook delivery up to 3 times with exponential backoff and logs
    /// dead-letter failures into `log_events` if all attempts fail.
    pub async fn dispatch_with_retry(
        &self,
        store: &Store,
        rule_key: &str,
        channel: AlertChannel,
        url: &str,
        event: &LogEvent,
    ) -> Result<bool, String> {
        let body = serde_json::to_vec(&self.format_payload(channel, event))
            .map_err(|e| e.to_string())?;
        let signature = self.sign_payload(&body);

        if !self.allow_dispatch(rule_key) {
            return Ok(false);
        }

        let mut last_err = String::new();
        for attempt in 0..3u64 {
            match self
                .client
                .post(url)
                .header("Content-Type", "application/json")
                .header("X-SCU-Signature", &signature)
                .body(body.clone())
                .send()
                .await
            {
                Ok(resp) if resp.status().is_success() => return Ok(true),
                Ok(resp) => last_err = format!("HTTP {}", resp.status()),
                Err(e) => last_err = e.to_string(),
            }
            tokio::time::sleep(Duration::from_millis(200 * (1 << attempt))).await;
        }

        let _ = store.insert_log_event(&LogEvent {
            id: format!("deadletter-{}", Uuid::new_v4()),
            drive_id: event.drive_id.clone(),
            drive_model: event.drive_model.clone(),
            node_id: event.node_id.clone(),
            occurred_at: Utc::now().to_rfc3339(),
            severity: LogSeverity::Warn,
            code: "ALERT_DELIVERY_FAILED".to_string(),
            message: format!("Failed to deliver outbound alert after 3 attempts: {}", last_err),
            acknowledged: false,
        });

        Err(last_err)
    }
}
