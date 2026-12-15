use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use chrono::{Duration, Utc};
use scu_core::models::PairingQrPayload;
use sha2::{Digest, Sha256};
use uuid::Uuid;

#[derive(Clone)]
pub struct PairingManager {
    pending: Arc<Mutex<HashMap<String, PairingEntry>>>,
    public_key_fingerprint: String,
    endpoint_url: String,
}

#[derive(Clone)]
struct PairingEntry {
    expires_at: chrono::DateTime<Utc>,
}

impl PairingManager {
    pub fn new(endpoint_url: impl Into<String>, public_key_fingerprint: impl Into<String>) -> Self {
        Self {
            pending: Arc::new(Mutex::new(HashMap::new())),
            public_key_fingerprint: public_key_fingerprint.into(),
            endpoint_url: endpoint_url.into(),
        }
    }

    pub fn generate_qr(&self) -> PairingQrPayload {
        let code = format!(
            "SCU-{}",
            Uuid::new_v4()
                .simple()
                .to_string()
                .chars()
                .take(8)
                .collect::<String>()
                .to_ascii_uppercase()
        );
        let expires = Utc::now() + Duration::minutes(10);

        if let Ok(mut map) = self.pending.lock() {
            map.retain(|_, v| v.expires_at > Utc::now());
            map.insert(code.clone(), PairingEntry { expires_at: expires });
        }

        let qr_uri = format!(
            "scu://pair?code={}&endpoint={}&fp={}",
            code, self.endpoint_url, self.public_key_fingerprint
        );

        PairingQrPayload {
            pairing_code: code,
            endpoint_url: self.endpoint_url.clone(),
            qr_uri,
            expires_at: expires.to_rfc3339(),
            public_key_fingerprint: self.public_key_fingerprint.clone(),
        }
    }

    pub fn consume_pairing_code(&self, code: &str) -> bool {
        let normalized = code.trim().to_ascii_uppercase();
        if let Ok(mut map) = self.pending.lock() {
            if let Some(entry) = map.remove(&normalized) {
                return entry.expires_at > Utc::now();
            }
        }
        false
    }
}

pub fn hash_bearer_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn generate_bearer_token() -> String {
    format!("scu_tok_{}", Uuid::new_v4().simple())
}
