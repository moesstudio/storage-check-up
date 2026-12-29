pub mod jobs;
pub mod pairing;
pub mod sampler;
pub mod server;
pub mod webhooks;

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use chrono::Utc;
    use http_body_util::BodyExt;
    use scu_core::models::{AlertChannel, LogEvent, LogSeverity};
    use scu_store::Store;
    use tokio::sync::broadcast;
    use tower::ServiceExt;

    use crate::pairing::PairingManager;
    use crate::server::{build_router, AgentState};
    use crate::webhooks::WebhookDispatcher;

    #[tokio::test]
    async fn pairing_revocation_and_rate_limit_work() {
        let store = Store::open_in_memory().unwrap();
        store.seed_demo_if_empty().unwrap();
        let pairing = PairingManager::new("https://127.0.0.1:9443", "ed25519:test");
        let qr = pairing.generate_qr();
        let (tx, _) = broadcast::channel(16);
        let state = AgentState::new(store.clone(), pairing, tx);
        let app = build_router(state);

        // Unauthenticated drive list returns 401
        let unauth = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/nodes/self/drives")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        // Complete QR pairing (request 1 of 10)
        let pair_body = serde_json::json!({
            "pairing_code": qr.pairing_code,
            "client_pubkey": "ed25519:client-xyz",
            "device_name": "Test-iPhone",
            "os_platform": "ios"
        });
        let pair_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/pair/complete")
                    .header("content-type", "application/json")
                    .body(Body::from(pair_body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pair_res.status(), StatusCode::OK);
        let bytes = pair_res.into_body().collect().await.unwrap().to_bytes();
        let parsed: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let node_id = parsed["node_id"].as_str().unwrap().to_string();
        let token = parsed["bearer_token"].as_str().unwrap().to_string();

        // Authenticated drive fetch returns 200
        let auth_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/nodes/self/drives")
                    .header("authorization", format!("Bearer {}", token))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(auth_res.status(), StatusCode::OK);

        // Revoking peer immediately rejects its bearer token with 401
        assert!(store.revoke_remote_node(&node_id).unwrap());
        let revoked_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/nodes/self/drives")
                    .header("authorization", format!("Bearer {}", token))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(revoked_res.status(), StatusCode::UNAUTHORIZED);

        // Exhaust pairing rate limit (requests 2..10 return 403 invalid code, 11th returns 429)
        for idx in 2..=11 {
            let r = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/api/v1/pair/complete")
                        .header("content-type", "application/json")
                        .body(Body::from(pair_body.to_string()))
                        .unwrap(),
                )
                .await
                .unwrap();
            if idx <= 10 {
                assert_eq!(r.status(), StatusCode::FORBIDDEN);
            } else {
                assert_eq!(r.status(), StatusCode::TOO_MANY_REQUESTS);
            }
        }
    }

    #[test]
    fn webhook_signs_formats_resend_and_enforces_cooldown() {
        let dispatcher = WebhookDispatcher::new("secret-key");
        let evt = LogEvent {
            id: "e1".into(),
            drive_id: None,
            drive_model: None,
            node_id: "node-local".into(),
            occurred_at: Utc::now().to_rfc3339(),
            severity: LogSeverity::Warn,
            code: "TEMP_WARN".into(),
            message: "49 °C".into(),
            acknowledged: false,
        };
        let payload = dispatcher.format_payload(AlertChannel::Discord, &evt);
        assert!(payload["embeds"].is_array());
        let email = dispatcher.format_resend_email("alerts@example.com", "admin@example.com", &evt);
        assert_eq!(email["from"], "alerts@example.com");
        assert!(email["subject"].as_str().unwrap().contains("TEMP_WARN"));
        let sig = dispatcher.sign_payload(b"hello");
        assert!(sig.starts_with("sha256="));

        assert!(dispatcher.allow_dispatch("rule-1"));
        assert!(!dispatcher.allow_dispatch("rule-1"));
    }

    #[tokio::test]
    async fn web_dashboard_api_and_health_endpoint_work() {
        let store = Store::open_in_memory().unwrap();
        store.seed_demo_if_empty().unwrap();
        let pairing = PairingManager::new("http://192.168.1.10:7420", "ed25519:nas");
        let (tx, _) = broadcast::channel(16);
        let state = AgentState::new(store, pairing, tx);
        let app = build_router(state);

        // 1. Public healthcheck for Docker/CasaOS & UI auto-detection
        let health = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(health.status(), StatusCode::OK);
        let health_bytes = health.into_body().collect().await.unwrap().to_bytes();
        let health_json: serde_json::Value = serde_json::from_slice(&health_bytes).unwrap();
        assert_eq!(health_json["service"], "storage-check-up-agent");
        assert_eq!(health_json["drives_count"], 4);

        // 2. Web drive listing
        let drives_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/web/drives")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(drives_res.status(), StatusCode::OK);
        let drives_bytes = drives_res.into_body().collect().await.unwrap().to_bytes();
        let drives_json: serde_json::Value = serde_json::from_slice(&drives_bytes).unwrap();
        assert_eq!(drives_json.as_array().unwrap().len(), 4);

        // 3. Invalid alert threshold returns 400
        let bad_rule = serde_json::json!({
            "metric": "temp",
            "warn_threshold": 65.0,
            "critical_threshold": 55.0,
            "channels": ["os_notify"],
            "enabled": true
        });
        let bad_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/web/alerts")
                    .header("content-type", "application/json")
                    .body(Body::from(bad_rule.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_res.status(), StatusCode::BAD_REQUEST);

        // 4. Pairing QR generation
        let qr_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/web/pairing/qr")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(qr_res.status(), StatusCode::OK);

        // 5. Masked report export preview
        let export_body = serde_json::json!({
            "drive_id": null,
            "format": "json",
            "mask_serials": true,
            "dest_path": "nas-report.json"
        });
        let exp_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/web/export")
                    .header("content-type", "application/json")
                    .body(Body::from(export_body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(exp_res.status(), StatusCode::OK);
        let exp_bytes = exp_res.into_body().collect().await.unwrap().to_bytes();
        let exp_json: serde_json::Value = serde_json::from_slice(&exp_bytes).unwrap();
        assert_eq!(exp_json["serials_masked"], true);
        assert!(exp_json["preview"].as_str().unwrap().contains("****"));
    }
}
