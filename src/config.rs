use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct Config {
    pub database_url: String,
    pub read_database_url: String,
    pub redis_url: String,
    pub http_port: u16,
    pub content_api_urls: HashMap<String, String>,
    pub profile_api_url: String,
    pub log_level: String,
    pub db_max_connections: u32,
    pub db_min_connections: u32,
    pub db_acquire_timeout_secs: u64,
    pub redis_pool_size: usize,
    pub rate_limit_write_per_minute: u32,
    pub rate_limit_read_per_minute: u32,
    pub cache_ttl_like_counts_secs: u64,
    pub cache_ttl_content_validation_secs: u64,
    pub cache_ttl_user_status_secs: u64,
    pub circuit_breaker_failure_threshold: u32,
    pub circuit_breaker_recovery_timeout_secs: u64,
    pub circuit_breaker_success_threshold: u32,
    pub shutdown_timeout_secs: u64,
    pub sse_heartbeat_interval_secs: u64,
    pub leaderboard_refresh_interval_secs: u64,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let database_url = std::env::var("DATABASE_URL")
            .map_err(|_| anyhow::anyhow!("DATABASE_URL is required"))?;
        let read_database_url = std::env::var("READ_DATABASE_URL")
            .unwrap_or_else(|_| database_url.clone());
        let redis_url =
            std::env::var("REDIS_URL").map_err(|_| anyhow::anyhow!("REDIS_URL is required"))?;
        let http_port: u16 = std::env::var("HTTP_PORT")
            .unwrap_or_else(|_| "8080".to_string())
            .parse()?;

        let content_api_urls = [
            ("post".to_string(), std::env::var("CONTENT_API_POST_URL").unwrap_or_else(|_| "http://mock-post-api:8081".to_string())),
            ("bonus_hunter".to_string(), std::env::var("CONTENT_API_BONUS_HUNTER_URL").unwrap_or_else(|_| "http://mock-bonus-hunter-api:8082".to_string())),
            ("top_picks".to_string(), std::env::var("CONTENT_API_TOP_PICKS_URL").unwrap_or_else(|_| "http://mock-top-picks-api:8083".to_string())),
        ]
        .into_iter()
        .collect();

        let profile_api_url = std::env::var("PROFILE_API_URL")
            .unwrap_or_else(|_| "http://mock-profile-api:8084".to_string());

        Ok(Self {
            database_url,
            read_database_url,
            redis_url,
            http_port,
            content_api_urls,
            profile_api_url,
            log_level: std::env::var("LOG_LEVEL").unwrap_or_else(|_| "info".to_string()),
            db_max_connections: std::env::var("DB_MAX_CONNECTIONS")
                .unwrap_or_else(|_| "20".to_string())
                .parse()
                .unwrap_or(20),
            db_min_connections: std::env::var("DB_MIN_CONNECTIONS")
                .unwrap_or_else(|_| "5".to_string())
                .parse()
                .unwrap_or(5),
            db_acquire_timeout_secs: std::env::var("DB_ACQUIRE_TIMEOUT_SECS")
                .unwrap_or_else(|_| "5".to_string())
                .parse()
                .unwrap_or(5),
            redis_pool_size: std::env::var("REDIS_POOL_SIZE")
                .unwrap_or_else(|_| "10".to_string())
                .parse()
                .unwrap_or(10),
            rate_limit_write_per_minute: std::env::var("RATE_LIMIT_WRITE_PER_MINUTE")
                .unwrap_or_else(|_| "30".to_string())
                .parse()
                .unwrap_or(30),
            rate_limit_read_per_minute: std::env::var("RATE_LIMIT_READ_PER_MINUTE")
                .unwrap_or_else(|_| "1000".to_string())
                .parse()
                .unwrap_or(1000),
            cache_ttl_like_counts_secs: std::env::var("CACHE_TTL_LIKE_COUNTS_SECS")
                .unwrap_or_else(|_| "300".to_string())
                .parse()
                .unwrap_or(300),
            cache_ttl_content_validation_secs: std::env::var("CACHE_TTL_CONTENT_VALIDATION_SECS")
                .unwrap_or_else(|_| "3600".to_string())
                .parse()
                .unwrap_or(3600),
            cache_ttl_user_status_secs: std::env::var("CACHE_TTL_USER_STATUS_SECS")
                .unwrap_or_else(|_| "60".to_string())
                .parse()
                .unwrap_or(60),
            circuit_breaker_failure_threshold: std::env::var("CIRCUIT_BREAKER_FAILURE_THRESHOLD")
                .unwrap_or_else(|_| "5".to_string())
                .parse()
                .unwrap_or(5),
            circuit_breaker_recovery_timeout_secs: std::env::var(
                "CIRCUIT_BREAKER_RECOVERY_TIMEOUT_SECS",
            )
            .unwrap_or_else(|_| "30".to_string())
            .parse()
            .unwrap_or(30),
            circuit_breaker_success_threshold: std::env::var("CIRCUIT_BREAKER_SUCCESS_THRESHOLD")
                .unwrap_or_else(|_| "3".to_string())
                .parse()
                .unwrap_or(3),
            shutdown_timeout_secs: std::env::var("SHUTDOWN_TIMEOUT_SECS")
                .unwrap_or_else(|_| "30".to_string())
                .parse()
                .unwrap_or(30),
            sse_heartbeat_interval_secs: std::env::var("SSE_HEARTBEAT_INTERVAL_SECS")
                .unwrap_or_else(|_| "15".to_string())
                .parse()
                .unwrap_or(15),
            leaderboard_refresh_interval_secs: std::env::var("LEADERBOARD_REFRESH_INTERVAL_SECS")
                .unwrap_or_else(|_| "60".to_string())
                .parse()
                .unwrap_or(60),
        })
    }

    pub fn get_content_api_url(&self, content_type: &str) -> Option<&String> {
        self.content_api_urls.get(content_type)
    }

    pub fn is_valid_content_type(&self, content_type: &str) -> bool {
        self.content_api_urls.contains_key(content_type)
    }
}
