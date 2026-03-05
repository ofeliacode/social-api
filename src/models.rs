use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateLikeRequest {
    pub content_type: String,
    pub content_id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateLikeResponse {
    pub liked: bool,
    pub already_existed: bool,
    pub count: u64,
    pub liked_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteLikeResponse {
    pub liked: bool,
    pub was_liked: bool,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LikeCountResponse {
    pub content_type: String,
    pub content_id: Uuid,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LikeStatusResponse {
    pub liked: bool,
    pub liked_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserLikeItem {
    pub content_type: String,
    pub content_id: Uuid,
    pub liked_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserLikesResponse {
    pub items: Vec<UserLikeItem>,
    pub next_page_token: Option<String>,
    pub has_more: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchCountItem {
    pub content_type: String,
    pub content_id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchCountsRequest {
    pub items: Vec<BatchCountItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchCountResult {
    pub content_type: String,
    pub content_id: Uuid,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchCountsResponse {
    pub results: Vec<BatchCountResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchStatusesRequest {
    pub items: Vec<BatchCountItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchStatusResult {
    pub content_type: String,
    pub content_id: Uuid,
    pub liked: bool,
    pub liked_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchStatusesResponse {
    pub results: Vec<BatchStatusResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopLikedItem {
    pub content_type: String,
    pub content_id: Uuid,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopLikedResponse {
    pub window: String,
    pub content_type: Option<String>,
    pub items: Vec<TopLikedItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SseLikeEvent {
    pub event: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<u64>,
    pub timestamp: DateTime<Utc>,
}
