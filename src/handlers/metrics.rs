use axum::response::IntoResponse;
use prometheus::{Encoder, TextEncoder};

lazy_static::lazy_static! {
    pub static ref HTTP_REQUESTS_TOTAL: prometheus::IntCounterVec = prometheus::register_int_counter_vec!(
        "social_api_http_requests_total",
        "Total HTTP requests",
        &["method", "path", "status"]
    ).unwrap();
    pub static ref HTTP_REQUEST_DURATION: prometheus::HistogramVec = prometheus::register_histogram_vec!(
        "social_api_http_request_duration_seconds",
        "HTTP request duration",
        &["method", "path"]
    ).unwrap();
    pub static ref CACHE_OPERATIONS_TOTAL: prometheus::IntCounterVec = prometheus::register_int_counter_vec!(
        "social_api_cache_operations_total",
        "Cache operations",
        &["operation", "result"]
    ).unwrap();
    pub static ref LIKES_TOTAL: prometheus::IntCounterVec = prometheus::register_int_counter_vec!(
        "social_api_likes_total",
        "Like/unlike operations",
        &["content_type", "operation"]
    ).unwrap();
}

pub async fn metrics() -> impl IntoResponse {
    let encoder = TextEncoder::new();
    let metric_families = prometheus::gather();
    let mut buffer = Vec::new();
    encoder.encode(&metric_families, &mut buffer).unwrap();
    (
        [(
            axum::http::header::CONTENT_TYPE,
            "text/plain; charset=utf-8",
        )],
        buffer,
    )
}
