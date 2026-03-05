use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    response::sse::{Event, Sse},
    Json,
};
use chrono::Utc;
use serde::Deserialize;
use uuid::Uuid;

use crate::error::ApiError;
use crate::models::*;
use crate::state::AppState;

const CACHE_PREFIX_LIKE_COUNT: &str = "like_count:";
const MAX_BATCH_SIZE: usize = 100;

pub async fn create_like(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<CreateLikeRequest>,
) -> Result<Json<CreateLikeResponse>, ApiError> {
    let user_id = get_user_id(&headers, &state).await?;
    let content_type = validate_content_type(&body.content_type, &state)?;
    validate_content_id(body.content_id)?;

    let content_exists = state
        .content_validator
        .validate(&content_type, body.content_id)
        .await
        .map_err(|e| ApiError::DependencyUnavailable(e.to_string()))?;

    if !content_exists {
        return Err(ApiError::ContentNotFound {
            content_type: content_type.clone(),
            content_id: body.content_id,
        });
    }

    let exists = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM likes WHERE user_id = $1 AND content_type = $2 AND content_id = $3)",
    )
    .bind(&user_id)
    .bind(&content_type)
    .bind(body.content_id)
    .fetch_one(&state.db)
    .await
    .map_err(|e| ApiError::Internal(e.into()))?;

    let (already_existed, liked_at, count) = if exists {
        let row: (chrono::DateTime<Utc>,) = sqlx::query_as(
            "SELECT created_at FROM likes WHERE user_id = $1 AND content_type = $2 AND content_id = $3",
        )
        .bind(&user_id)
        .bind(&content_type)
        .bind(body.content_id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| ApiError::Internal(e.into()))?;
        (true, row.0, get_count(&state, &content_type, body.content_id).await?)
    } else {
        let row = sqlx::query(
            "INSERT INTO likes (user_id, content_type, content_id, created_at) VALUES ($1, $2, $3, $4) RETURNING created_at",
        )
        .bind(&user_id)
        .bind(&content_type)
        .bind(body.content_id)
        .bind(Utc::now())
        .fetch_one(&state.db)
        .await
        .map_err(|e| ApiError::Internal(e.into()))?;

        let liked_at: chrono::DateTime<Utc> = row.get(0);
        let count = get_count(&state, &content_type, body.content_id).await?;
        invalidate_cache(&state, &content_type, body.content_id, &user_id, count).await;

        let _ = state.like_events.send(crate::state::LikeEvent {
            content_type: content_type.clone(),
            content_id: body.content_id,
            user_id: user_id.clone(),
            event_type: crate::state::LikeEventType::Like,
            count,
        });

        (false, liked_at, count)
    };

    Ok(Json(CreateLikeResponse {
        liked: true,
        already_existed,
        count,
        liked_at,
    }))
}

pub async fn delete_like(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((content_type, content_id_str)): Path<(String, String)>,
) -> Result<Json<DeleteLikeResponse>, ApiError> {
    let user_id = get_user_id(&headers, &state).await?;
    let content_type = validate_content_type(&content_type, &state)?;
    let content_id = content_id_str.parse().map_err(|_| {
        ApiError::InvalidContentId(content_id_str.clone())
    })?;

    let was_liked = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM likes WHERE user_id = $1 AND content_type = $2 AND content_id = $3)",
    )
    .bind(&user_id)
    .bind(&content_type)
    .bind(content_id)
    .fetch_one(&state.db)
    .await
    .map_err(|e| ApiError::Internal(e.into()))?;

    if was_liked {
        sqlx::query("DELETE FROM likes WHERE user_id = $1 AND content_type = $2 AND content_id = $3")
            .bind(&user_id)
            .bind(&content_type)
            .bind(content_id)
            .execute(&state.db)
            .await
            .map_err(|e| ApiError::Internal(e.into()))?;
    }

    let count = get_count(&state, &content_type, content_id).await?;
    if was_liked {
        invalidate_cache(&state, &content_type, content_id, &user_id, count).await;
        let _ = state.like_events.send(crate::state::LikeEvent {
            content_type: content_type.clone(),
            content_id,
            user_id: user_id.clone(),
            event_type: crate::state::LikeEventType::Unlike,
            count,
        });
    }

    Ok(Json(DeleteLikeResponse {
        liked: false,
        was_liked,
        count,
    }))
}

pub async fn get_like_count(
    State(state): State<AppState>,
    Path((content_type, content_id_str)): Path<(String, String)>,
) -> Result<Json<LikeCountResponse>, ApiError> {
    let content_type = validate_content_type(&content_type, &state)?;
    let content_id = content_id_str
        .parse()
        .map_err(|_| ApiError::InvalidContentId(content_id_str.clone()))?;

    let count = get_count(&state, &content_type, content_id).await?;

    Ok(Json(LikeCountResponse {
        content_type,
        content_id,
        count,
    }))
}

pub async fn get_like_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((content_type, content_id_str)): Path<(String, String)>,
) -> Result<Json<LikeStatusResponse>, ApiError> {
    let user_id = get_user_id(&headers, &state).await?;
    let content_type = validate_content_type(&content_type, &state)?;
    let content_id = content_id_str
        .parse()
        .map_err(|_| ApiError::InvalidContentId(content_id_str.clone()))?;

    let row: Option<(chrono::DateTime<Utc>,)> = sqlx::query_as(
        "SELECT created_at FROM likes WHERE user_id = $1 AND content_type = $2 AND content_id = $3",
    )
    .bind(&user_id)
    .bind(&content_type)
    .bind(content_id)
    .fetch_optional(&state.read_db)
    .await
    .map_err(|e| ApiError::Internal(e.into()))?;

    Ok(Json(LikeStatusResponse {
        liked: row.is_some(),
        liked_at: row.map(|r| r.0),
    }))
}

#[derive(Deserialize)]
pub struct UserLikesQuery {
    pub content_type: Option<String>,
    pub page_token: Option<String>,
    #[serde(default = "default_limit")]
    pub limit: usize,
}

fn default_limit() -> usize {
    20
}

pub async fn get_user_likes(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<UserLikesQuery>,
) -> Result<Json<UserLikesResponse>, ApiError> {
    let user_id = get_user_id(&headers, &state).await?;
    let limit = query.limit.min(50);

    if let Some(ref ct) = query.content_type {
        validate_content_type(ct, &state)?;
    }

    #[derive(sqlx::FromRow)]
    struct LikeRow {
        content_type: String,
        content_id: Uuid,
        created_at: chrono::DateTime<Utc>,
    }

    let (token_ts, token_id) = decode_page_token(query.page_token.as_deref())?;

    let rows: Vec<LikeRow> = if let Some(ref ct) = query.content_type {
        if let (Some(ts), Some(id)) = (token_ts, token_id) {
            sqlx::query_as(
                r#"SELECT content_type, content_id, created_at FROM likes 
                   WHERE user_id = $1 AND content_type = $2 AND (created_at, content_id::text) < ($3, $4)
                   ORDER BY created_at DESC, content_id LIMIT $5"#,
            )
            .bind(&user_id)
            .bind(ct)
            .bind(ts)
            .bind(id.to_string())
            .bind(limit as i64 + 1)
            .fetch_all(&state.read_db)
            .await
        } else {
            sqlx::query_as(
                r#"SELECT content_type, content_id, created_at FROM likes 
                   WHERE user_id = $1 AND content_type = $2 
                   ORDER BY created_at DESC, content_id LIMIT $3"#,
            )
            .bind(&user_id)
            .bind(ct)
            .bind(limit as i64 + 1)
            .fetch_all(&state.read_db)
            .await
        }
    } else {
        if let (Some(ts), Some(id)) = (token_ts, token_id) {
            sqlx::query_as(
                r#"SELECT content_type, content_id, created_at FROM likes 
                   WHERE user_id = $1 AND (created_at, content_id::text) < ($2, $3)
                   ORDER BY created_at DESC, content_id LIMIT $4"#,
            )
            .bind(&user_id)
            .bind(ts)
            .bind(id.to_string())
            .bind(limit as i64 + 1)
            .fetch_all(&state.read_db)
            .await
        } else {
            sqlx::query_as(
                r#"SELECT content_type, content_id, created_at FROM likes 
                   WHERE user_id = $1 ORDER BY created_at DESC, content_id LIMIT $2"#,
            )
            .bind(&user_id)
            .bind(limit as i64 + 1)
            .fetch_all(&state.read_db)
            .await
        }
    }
    .map_err(|e| ApiError::Internal(e.into()))?;

    let has_more = rows.len() > limit;
    let items: Vec<UserLikeItem> = rows
        .into_iter()
        .take(limit)
        .map(|r| UserLikeItem {
            content_type: r.content_type,
            content_id: r.content_id,
            liked_at: r.created_at,
        })
        .collect();

    let next_page_token = if has_more {
        items.last().map(|i| encode_page_token(i.liked_at, i.content_id))
    } else {
        None
    };

    Ok(Json(UserLikesResponse {
        items,
        next_page_token,
        has_more,
    }))
}

pub async fn batch_counts(
    State(state): State<AppState>,
    Json(body): Json<BatchCountsRequest>,
) -> Result<Json<BatchCountsResponse>, ApiError> {
    if body.items.len() > MAX_BATCH_SIZE {
        return Err(ApiError::BatchTooLarge);
    }

    let mut results = Vec::with_capacity(body.items.len());
    for item in &body.items {
        let content_type = validate_content_type(&item.content_type, &state)?;
        let count = get_count(&state, &content_type, item.content_id).await?;
        results.push(BatchCountResult {
            content_type,
            content_id: item.content_id,
            count,
        });
    }

    Ok(Json(BatchCountsResponse { results }))
}

pub async fn batch_statuses(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<BatchStatusesRequest>,
) -> Result<Json<BatchStatusesResponse>, ApiError> {
    let user_id = get_user_id(&headers, &state).await?;

    if body.items.len() > MAX_BATCH_SIZE {
        return Err(ApiError::BatchTooLarge);
    }

    let mut results = Vec::with_capacity(body.items.len());
    for item in &body.items {
        let content_type = validate_content_type(&item.content_type, &state)?;
        let row: Option<(chrono::DateTime<Utc>,)> = sqlx::query_as(
            "SELECT created_at FROM likes WHERE user_id = $1 AND content_type = $2 AND content_id = $3",
        )
        .bind(&user_id)
        .bind(&content_type)
        .bind(item.content_id)
        .fetch_optional(&state.read_db)
        .await
        .map_err(|e| ApiError::Internal(e.into()))?;

        results.push(BatchStatusResult {
            content_type,
            content_id: item.content_id,
            liked: row.is_some(),
            liked_at: row.map(|r| r.0),
        });
    }

    Ok(Json(BatchStatusesResponse { results }))
}

#[derive(Deserialize)]
pub struct TopLikedQuery {
    pub content_type: Option<String>,
    pub window: Option<String>,
    #[serde(default = "default_top_limit")]
    pub limit: usize,
}

fn default_top_limit() -> usize {
    10
}

pub async fn get_top_liked(
    State(state): State<AppState>,
    Query(query): Query<TopLikedQuery>,
) -> Result<Json<TopLikedResponse>, ApiError> {
    let window = query.window.as_deref().unwrap_or("7d");
    let limit = query.limit.min(50);

    if !["24h", "7d", "30d", "all"].contains(&window) {
        return Err(ApiError::InvalidWindow(window.to_string()));
    }

    let interval = match window {
        "24h" => "1 day",
        "7d" => "7 days",
        "30d" => "30 days",
        "all" => "100 years",
        _ => unreachable!(),
    };

    let items: Vec<(String, Uuid, i64)> = if let Some(ref ct) = query.content_type {
        validate_content_type(ct, &state)?;
        sqlx::query_as(
            r#"SELECT content_type, content_id, COUNT(*)::bigint as cnt 
               FROM likes 
               WHERE content_type = $1 AND created_at > NOW() - $2::interval 
               GROUP BY content_type, content_id 
               ORDER BY cnt DESC 
               LIMIT $3"#,
        )
        .bind(ct)
        .bind(interval)
        .bind(limit as i64)
        .fetch_all(&state.read_db)
        .await
    } else {
        sqlx::query_as(
            r#"SELECT content_type, content_id, COUNT(*)::bigint as cnt 
               FROM likes 
               WHERE created_at > NOW() - $1::interval 
               GROUP BY content_type, content_id 
               ORDER BY cnt DESC 
               LIMIT $2"#,
        )
        .bind(interval)
        .bind(limit as i64)
        .fetch_all(&state.read_db)
        .await
    }
    .map_err(|e| ApiError::Internal(e.into()))?;

    Ok(Json(TopLikedResponse {
        window: window.to_string(),
        content_type: query.content_type,
        items: items
            .into_iter()
            .map(|(ct, id, count)| TopLikedItem {
                content_type: ct,
                content_id: id,
                count: count as u64,
            })
            .collect(),
    }))
}

#[derive(Deserialize)]
pub struct StreamQuery {
    pub content_type: String,
    pub content_id: String,
}

pub async fn sse_stream(
    State(state): State<AppState>,
    Query(query): Query<StreamQuery>,
) -> Result<Sse<impl futures::Stream<Item = Result<Event, axum::Error>> + Send>, ApiError> {
    let content_type = validate_content_type(&query.content_type, &state)?;
    let content_id = query
        .content_id
        .parse()
        .map_err(|_| ApiError::InvalidContentId(query.content_id.clone()))?;

    let mut rx = state.like_events.subscribe();

    let stream = async_stream::stream! {
        loop {
            tokio::select! {
                ev = rx.recv() => {
                    match ev {
                        Ok(ev) if ev.content_type == content_type && ev.content_id == content_id => {
                            let event_type = match ev.event_type {
                                crate::state::LikeEventType::Like => "like",
                                crate::state::LikeEventType::Unlike => "unlike",
                            };
                            let data = serde_json::json!({
                                "event": event_type,
                                "user_id": ev.user_id,
                                "count": ev.count,
                                "timestamp": chrono::Utc::now().to_rfc3339()
                            });
                            yield Ok(Event::default().json_data(data).unwrap());
                        }
                        _ => {}
                    }
                }
                _ = tokio::time::sleep(std::time::Duration::from_secs(state.config.sse_heartbeat_interval_secs)) => {
                    let data = serde_json::json!({
                        "event": "heartbeat",
                        "timestamp": chrono::Utc::now().to_rfc3339()
                    });
                    yield Ok(Event::default().json_data(data).unwrap());
                }
            }
        }
    };

    Ok(Sse::new(stream))
}

async fn get_user_id(headers: &HeaderMap, state: &AppState) -> Result<String, ApiError> {
    let auth = headers
        .get("Authorization")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| ApiError::Unauthorized("Missing Authorization header".to_string()))?;

    let token = auth
        .strip_prefix("Bearer ")
        .ok_or_else(|| ApiError::Unauthorized("Invalid Authorization format".to_string()))?;

    state
        .profile_client
        .validate_token(token)
        .await
        .map_err(|e| ApiError::Internal(e.into()))?
        .ok_or_else(|| ApiError::Unauthorized("Invalid token".to_string()))
}

fn validate_content_type(content_type: &str, state: &AppState) -> Result<String, ApiError> {
    if state.config.is_valid_content_type(content_type) {
        Ok(content_type.to_string())
    } else {
        Err(ApiError::ContentTypeUnknown(content_type.to_string()))
    }
}

fn validate_content_id(content_id: Uuid) -> Result<(), ApiError> {
    if content_id.get_version() != Some(uuid::Version::Random) {
        return Err(ApiError::InvalidContentId(content_id.to_string()));
    }
    Ok(())
}

async fn get_count(state: &AppState, content_type: &str, content_id: Uuid) -> Result<u64, ApiError> {
    let cache_key = format!("{}{}:{}", CACHE_PREFIX_LIKE_COUNT, content_type, content_id);
    if let Ok(mut conn) = state.redis.get().await {
        if let Ok(Some(val)) = redis::cmd("GET").arg(&cache_key).query_async::<Option<String>>(&mut conn).await {
            if let Ok(c) = val.parse::<u64>() {
                return Ok(c);
            }
        }
    }

    let count: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM likes WHERE content_type = $1 AND content_id = $2",
    )
    .bind(content_type)
    .bind(content_id)
    .fetch_one(&state.read_db)
    .await
    .map_err(|e| ApiError::Internal(e.into()))?;

    let count = count.0 as u64;
    if let Ok(mut conn) = state.redis.get().await {
        let _: Result<(), _> = redis::cmd("SETEX")
            .arg(&cache_key)
            .arg(state.config.cache_ttl_like_counts_secs as u64)
            .arg(count.to_string())
            .query_async(&mut conn)
            .await;
    }

    Ok(count)
}

async fn invalidate_cache(
    state: &AppState,
    content_type: &str,
    content_id: Uuid,
    _user_id: &str,
    count: u64,
) {
    let cache_key = format!("{}{}:{}", CACHE_PREFIX_LIKE_COUNT, content_type, content_id);
    if let Ok(mut conn) = state.redis.get().await {
        let _: Result<(), _> = redis::cmd("SETEX")
            .arg(&cache_key)
            .arg(state.config.cache_ttl_like_counts_secs as u64)
            .arg(count.to_string())
            .query_async(&mut conn)
            .await;
    }
}

fn encode_page_token(ts: chrono::DateTime<Utc>, id: Uuid) -> String {
    let json = serde_json::json!({"t": ts.to_rfc3339(), "id": id.to_string()});
    base64::engine::general_purpose::STANDARD.encode(json.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_page_token_roundtrip() {
        let ts = chrono::Utc::now();
        let id = Uuid::new_v4();
        let encoded = encode_page_token(ts, id);
        let (dec_ts, dec_id) = decode_page_token(Some(&encoded)).unwrap();
        assert!(dec_ts.is_some());
        assert_eq!(dec_id, Some(id));
    }
}

fn decode_page_token(
    token: Option<&str>,
) -> Result<(Option<chrono::DateTime<Utc>>, Option<Uuid>), ApiError> {
    let token = match token {
        Some(t) if !t.is_empty() => t,
        _ => return Ok((None, None)),
    };

    let decoded = base64::engine::general_purpose::STANDARD.decode(token)
        .map_err(|_| ApiError::InvalidPageToken("Invalid base64".to_string()))?;
    let s = String::from_utf8(decoded).map_err(|_| ApiError::InvalidPageToken("Invalid UTF-8".to_string()))?;
    let v: serde_json::Value = serde_json::from_str(&s).map_err(|_| ApiError::InvalidPageToken("Invalid JSON".to_string()))?;
    let t = v.get("t").and_then(|t| t.as_str());
    let id = v.get("id").and_then(|id| id.as_str());
    let ts = t.and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok()).map(|t| t.with_timezone(&Utc));
    let uuid = id.and_then(|id| id.parse().ok());
    Ok((ts, uuid))
}
