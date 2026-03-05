use std::sync::Arc;

use deadpool_redis::Pool as RedisPool;
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use tokio::sync::broadcast;

use crate::config::Config;
use crate::services::content_validator::ContentValidator;
use crate::services::profile_client::ProfileClient;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub read_db: PgPool,
    pub redis: RedisPool,
    pub config: Arc<Config>,
    pub profile_client: ProfileClient,
    pub content_validator: ContentValidator,
    pub like_events: broadcast::Sender<LikeEvent>,
}

#[derive(Clone, Debug)]
pub struct LikeEvent {
    pub content_type: String,
    pub content_id: uuid::Uuid,
    pub user_id: String,
    pub event_type: LikeEventType,
    pub count: u64,
}

#[derive(Clone, Debug)]
pub enum LikeEventType {
    Like,
    Unlike,
}

impl AppState {
    pub async fn new(config: &Config) -> anyhow::Result<Self> {
        let db = PgPoolOptions::new()
            .max_connections(config.db_max_connections)
            .min_connections(config.db_min_connections)
            .acquire_timeout(std::time::Duration::from_secs(config.db_acquire_timeout_secs))
            .connect(&config.database_url)
            .await?;

        let read_db = PgPoolOptions::new()
            .max_connections(config.db_max_connections)
            .min_connections(config.db_min_connections)
            .acquire_timeout(std::time::Duration::from_secs(config.db_acquire_timeout_secs))
            .connect(&config.read_database_url)
            .await?;

        let redis_cfg = deadpool_redis::Config::from_url(config.redis_url.clone());
        let redis = redis_cfg
            .create_pool(Some(deadpool_redis::Runtime::Tokio1))?
            .get()
            .await
            .map_err(|e| anyhow::anyhow!("Redis connection failed: {}", e))?;
        drop(redis);

        let redis = redis_cfg.create_pool(Some(deadpool_redis::Runtime::Tokio1))?;

        let profile_client = ProfileClient::new(config.profile_api_url.clone());
        let content_validator = ContentValidator::new(
            config.content_api_urls.clone(),
            config.circuit_breaker_failure_threshold,
            config.circuit_breaker_recovery_timeout_secs,
            config.circuit_breaker_success_threshold,
        );

        let (like_events, _) = broadcast::channel(1000);

        Ok(Self {
            db,
            read_db,
            redis,
            config: Arc::new(config.clone()),
            profile_client,
            content_validator,
            like_events,
        })
    }
}
