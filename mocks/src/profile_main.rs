use axum::{extract::Request, http::StatusCode, routing::get, Json, Router};
use serde::Serialize;

#[derive(Serialize)]
struct ValidateResponse {
    valid: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    user_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    display_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

fn valid_tokens() -> std::collections::HashMap<&'static str, (&'static str, &'static str)> {
    [
        (
            "tok_user_1",
            ("usr_550e8400-e29b-41d4-a716-446655440001", "Test User 1"),
        ),
        (
            "tok_user_2",
            ("usr_550e8400-e29b-41d4-a716-446655440002", "Test User 2"),
        ),
        (
            "tok_user_3",
            ("usr_550e8400-e29b-41d4-a716-446655440003", "Test User 3"),
        ),
        (
            "tok_user_4",
            ("usr_550e8400-e29b-41d4-a716-446655440004", "Test User 4"),
        ),
        (
            "tok_user_5",
            ("usr_550e8400-e29b-41d4-a716-446655440005", "Test User 5"),
        ),
    ]
    .into_iter()
    .collect()
}

async fn validate(Request(req): Request) -> (StatusCode, Json<ValidateResponse>) {
    let token = req
        .headers()
        .get("Authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));

    let tokens = valid_tokens();
    if let Some(token) = token {
        if let Some((user_id, display_name)) = tokens.get(token) {
            return (
                StatusCode::OK,
                Json(ValidateResponse {
                    valid: true,
                    user_id: Some((*user_id).to_string()),
                    display_name: Some((*display_name).to_string()),
                    error: None,
                }),
            );
        }
    }

    (
        StatusCode::UNAUTHORIZED,
        Json(ValidateResponse {
            valid: false,
            user_id: None,
            display_name: None,
            error: Some("invalid_token".to_string()),
        }),
    )
}

#[tokio::main]
async fn main() {
    let port: u16 = std::env::var("PORT")
        .unwrap_or_else(|_| "8084".to_string())
        .parse()
        .unwrap();

    let app = Router::new()
        .route("/v1/auth/validate", get(validate))
        .route("/health", get(|| async { "ok" }));

    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", port))
        .await
        .unwrap();
    eprintln!("Profile API mock listening on port {}", port);
    axum::serve(listener, app).await.unwrap();
}
