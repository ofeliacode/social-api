mod config;
mod error;
mod handlers;
mod middleware;
mod models;
mod services;
mod state;

use std::time::Duration;

use axum::{
    routing::{delete, get, post},
    Router,
};
use state::AppState;
use tokio::signal;
use tower_http::trace::TraceLayer;
use tracing::{info, warn};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env().add_directive("social_api=info".parse()?),
        )
        .json()
        .init();

    let config = config::Config::from_env()?;
    info!(service = "social_api", "Starting Social API");

    run_migrations(&config.database_url).await?;
    let state = AppState::new(&config).await?;

    let app = Router::new()
        .route("/health/live", get(handlers::health::liveness))
        .route("/health/ready", get(handlers::health::readiness))
        .route("/metrics", get(handlers::metrics::metrics))
        .nest(
            "/v1/likes",
            Router::new()
                .route("/", post(handlers::likes::create_like))
                .route("/user", get(handlers::likes::get_user_likes))
                .route("/batch/counts", post(handlers::likes::batch_counts))
                .route("/batch/statuses", post(handlers::likes::batch_statuses))
                .route("/top", get(handlers::likes::get_top_liked))
                .route("/stream", get(handlers::likes::sse_stream))
                .route(
                    "/:content_type/:content_id",
                    delete(handlers::likes::delete_like),
                )
                .route(
                    "/:content_type/:content_id/count",
                    get(handlers::likes::get_like_count),
                )
                .route(
                    "/:content_type/:content_id/status",
                    get(handlers::likes::get_like_status),
                ),
        )
        .layer(TraceLayer::new_for_http())
        .layer(middleware::request_id::RequestIdLayer)
        .layer(middleware::rate_limit::rate_limit_layer(&config))
        .with_state(state.clone());

    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", config.http_port))
        .await?;
    info!(port = config.http_port, "Listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal(config.shutdown_timeout_secs))
        .await?;

    Ok(())
}

async fn run_migrations(database_url: &str) -> anyhow::Result<()> {
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect(database_url)
        .await?;
    sqlx::migrate!("migrations").run(&pool).await?;
    pool.close().await;
    Ok(())
}

async fn shutdown_signal(timeout_secs: u64) {
    let ctrl_c = async {
        signal::ctrl_c().await.expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => { info!("Received Ctrl+C"); }
        _ = terminate => { info!("Received SIGTERM"); }
    }

    warn!(timeout_secs, "Graceful shutdown initiated");
    tokio::time::sleep(Duration::from_secs(timeout_secs)).await;
}
