use axum::Json;
use serde::Serialize;

use crate::state::AppState;

#[derive(Serialize)]
pub struct LivenessResponse {
    pub status: &'static str,
}

pub async fn liveness() -> Json<LivenessResponse> {
    Json(LivenessResponse { status: "ok" })
}

#[derive(Serialize)]
pub struct ReadinessResponse {
    pub status: &'static str,
}

#[derive(Serialize)]
pub struct ReadinessError {
    pub status: &'static str,
    pub details: ReadinessDetails,
}

#[derive(Serialize)]
pub struct ReadinessDetails {
    pub database: bool,
    pub redis: bool,
    pub content_api: bool,
}

pub async fn readiness(axum::extract::State(state): axum::extract::State<AppState>) -> Result<Json<ReadinessResponse>, (axum::http::StatusCode, Json<ReadinessError>)> {
    let mut details = ReadinessDetails {
        database: false,
        redis: false,
        content_api: false,
    };

    if sqlx::query("SELECT 1").execute(&state.db).await.is_ok() {
        details.database = true;
    }

    if state.redis.get().await.is_ok() {
        details.redis = true;
    }

    if let Some(url) = state.config.content_api_urls.get("post") {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(2))
            .build()
            .unwrap();
        let res = client
            .get(format!("{}/v1/post/731b0395-4888-4822-b516-05b4b7bf2089", url.trim_end_matches('/')))
            .send()
            .await;
        details.content_api = res.is_ok();
    } else {
        details.content_api = true;
    }

    if details.database && details.redis && details.content_api {
        Ok(Json(ReadinessResponse { status: "ok" }))
    } else {
        Err((
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            Json(ReadinessError {
                status: "degraded",
                details,
            }),
        ))
    }
}
