use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;
use thiserror::Error;
use uuid::Uuid;

#[derive(Error, Debug)]
pub enum ApiError {
    #[error("Unauthorized: {0}")]
    Unauthorized(String),

    #[error("Content not found: {content_type}/{content_id}")]
    ContentNotFound {
        content_type: String,
        content_id: Uuid,
    },

    #[error("Unknown content type: {0}")]
    ContentTypeUnknown(String),

    #[error("Invalid content ID: {0}")]
    InvalidContentId(String),

    #[error("Batch too large: max 100 items")]
    BatchTooLarge,

    #[error("Invalid page token: {0}")]
    InvalidPageToken(String),

    #[error("Invalid window: {0}")]
    InvalidWindow(String),

    #[error("Rate limited")]
    RateLimited { retry_after: u64 },

    #[error("Dependency unavailable: {0}")]
    DependencyUnavailable(String),

    #[error("Internal error: {0}")]
    Internal(#[from] anyhow::Error),
}

#[derive(Serialize)]
pub struct ErrorResponse {
    pub error: ErrorDetail,
}

#[derive(Serialize)]
pub struct ErrorDetail {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}

impl ApiError {
    pub fn error_code(&self) -> &'static str {
        match self {
            ApiError::Unauthorized(_) => "UNAUTHORIZED",
            ApiError::ContentNotFound { .. } => "CONTENT_NOT_FOUND",
            ApiError::ContentTypeUnknown(_) => "CONTENT_TYPE_UNKNOWN",
            ApiError::InvalidContentId(_) => "INVALID_CONTENT_ID",
            ApiError::BatchTooLarge => "BATCH_TOO_LARGE",
            ApiError::InvalidPageToken(_) => "INVALID_PAGE_TOKEN",
            ApiError::InvalidWindow(_) => "INVALID_WINDOW",
            ApiError::RateLimited { .. } => "RATE_LIMITED",
            ApiError::DependencyUnavailable(_) => "DEPENDENCY_UNAVAILABLE",
            ApiError::Internal(_) => "INTERNAL_ERROR",
        }
    }

    pub fn status_code(&self) -> StatusCode {
        match self {
            ApiError::Unauthorized(_) => StatusCode::UNAUTHORIZED,
            ApiError::ContentNotFound { .. } => StatusCode::NOT_FOUND,
            ApiError::ContentTypeUnknown(_)
            | ApiError::InvalidContentId(_)
            | ApiError::BatchTooLarge
            | ApiError::InvalidPageToken(_)
            | ApiError::InvalidWindow(_) => StatusCode::BAD_REQUEST,
            ApiError::RateLimited { .. } => StatusCode::TOO_MANY_REQUESTS,
            ApiError::DependencyUnavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
            ApiError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    pub fn details(&self) -> Option<serde_json::Value> {
        match self {
            ApiError::ContentNotFound {
                content_type,
                content_id,
            } => Some(serde_json::json!({
                "content_type": content_type,
                "content_id": content_id.to_string()
            })),
            _ => None,
        }
    }

    pub fn retry_after(&self) -> Option<u64> {
        match self {
            ApiError::RateLimited { retry_after } => Some(*retry_after),
            _ => None,
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let request_id = Some(format!("req_{}", uuid::Uuid::new_v4().simple()));
        let retry_after = self.retry_after();
        let status = self.status_code();

        let body = ErrorResponse {
            error: ErrorDetail {
                code: self.error_code().to_string(),
                message: self.to_string(),
                request_id,
                details: self.details(),
            },
        };

        let mut response = (status, Json(body)).into_response();

        if let Some(secs) = retry_after {
            response
                .headers_mut()
                .insert("Retry-After", secs.to_string().parse().unwrap());
        }

        response
    }
}
