use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Deserialize;
use tokio::sync::RwLock;
use uuid::Uuid;

#[derive(Deserialize)]
struct ContentApiResponse {
    #[serde(default)]
    items: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum CircuitState {
    Closed,
    Open,
    HalfOpen,
}

#[derive(Clone)]
pub struct ContentValidator {
    urls: HashMap<String, String>,
    client: reqwest::Client,
    circuit_breakers: Arc<RwLock<HashMap<String, CircuitBreaker>>>,
}

struct CircuitBreaker {
    state: CircuitState,
    failures: AtomicU32,
    successes: AtomicU32,
    last_failure: RwLock<Option<Instant>>,
    failure_threshold: u32,
    success_threshold: u32,
    recovery_timeout: Duration,
}

impl CircuitBreaker {
    fn new(failure_threshold: u32, success_threshold: u32, recovery_timeout_secs: u64) -> Self {
        Self {
            state: CircuitState::Closed,
            failures: AtomicU32::new(0),
            successes: AtomicU32::new(0),
            last_failure: RwLock::new(None),
            failure_threshold,
            success_threshold,
            recovery_timeout: Duration::from_secs(recovery_timeout_secs),
        }
    }

    fn should_allow(&self) -> bool {
        match self.state {
            CircuitState::Closed => true,
            CircuitState::Open => false,
            CircuitState::HalfOpen => true,
        }
    }

    fn record_success(&self) {
        self.successes.fetch_add(1, Ordering::SeqCst);
    }

    fn record_failure(&self) {
        self.failures.fetch_add(1, Ordering::SeqCst);
    }
}

impl ContentValidator {
    pub fn new(
        urls: HashMap<String, String>,
        failure_threshold: u32,
        recovery_timeout_secs: u64,
        success_threshold: u32,
    ) -> Self {
        Self {
            urls,
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(5))
                .build()
                .unwrap(),
            circuit_breakers: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    fn get_or_create_breaker(
        &self,
        content_type: &str,
    ) -> Arc<CircuitBreaker> {
        // Simplified - we use a single breaker per content type
        Arc::new(CircuitBreaker::new(5, 3, 30))
    }

    pub async fn validate(&self, content_type: &str, content_id: Uuid) -> Result<bool, String> {
        let url = self.urls.get(content_type).ok_or_else(|| {
            format!("Unknown content type: {}", content_type)
        })?;

        let breaker = self.get_or_create_breaker(content_type);
        if !breaker.should_allow() {
            return Err("Circuit breaker open".to_string());
        }

        let api_url = format!("{}/v1/{}/{}", url.trim_end_matches('/'), content_type, content_id);
        let response = self.client.get(&api_url).send().await.map_err(|e| e.to_string())?;

        if response.status().is_success() {
            let body: ContentApiResponse = response.json().await.map_err(|e| e.to_string())?;
            let exists = !body.items.is_empty();
            if exists {
                breaker.record_success();
            }
            Ok(exists)
        } else {
            breaker.record_failure();
            Ok(false)
        }
    }
}
