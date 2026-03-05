use axum::{extract::Path, routing::get, Json, Router};
use serde::Serialize;
use uuid::Uuid;

fn valid_ids(content_type: &str) -> Vec<Uuid> {
    let ids: Vec<&str> = match content_type {
        "post" => vec![
            "731b0395-4888-4822-b516-05b4b7bf2089",
            "9601c044-6130-4ee5-a155-96570e05a02f",
            "933dde0f-4744-4a66-9a38-bf5cb1f67553",
            "ea0f2020-0509-45fd-adb9-24b8843055ee",
            "bd27f926-0a00-41fd-b085-a7491e6d0902",
        ],
        "bonus_hunter" => vec![
            "c3d4e5f6-a7b8-9012-cdef-123456789012",
            "a1b2c3d4-e5f6-7890-abcd-ef1234567890",
            "b2c3d4e5-f6a7-8901-bcde-f12345678901",
            "d4e5f6a7-b8c9-0123-cdef-123456789012",
            "e5f6a7b8-c9d0-1234-def0-234567890123",
        ],
        "top_picks" => vec![
            "f6a7b8c9-d0e1-2345-ef01-345678901234",
            "a7b8c9d0-e1f2-3456-f012-456789012345",
            "b8c9d0e1-f2a3-4567-0123-567890123456",
            "c9d0e1f2-a3b4-5678-1234-678901234567",
            "d0e1f2a3-b4c5-6789-2345-789012345678",
        ],
        _ => return vec![],
    };
    ids.iter().filter_map(|s| s.parse().ok()).collect()
}

#[derive(Serialize)]
struct ContentItem {
    id: String,
    title: String,
    content_type: String,
}

#[derive(Serialize)]
struct ContentResponse {
    items: Vec<ContentItem>,
}

async fn get_content(
    Path((content_type, content_id)): Path<(String, String)>,
) -> Result<Json<ContentResponse>, axum::http::StatusCode> {
    let id: Uuid = content_id.parse().map_err(|_| axum::http::StatusCode::BAD_REQUEST)?;
    let ids = valid_ids(&content_type);
    if ids.contains(&id) {
        Ok(Json(ContentResponse {
            items: vec![ContentItem {
                id: id.to_string(),
                title: format!("Sample {} content", content_type),
                content_type: content_type.clone(),
            }],
        }))
    } else {
        Err(axum::http::StatusCode::NOT_FOUND)
    }
}

#[tokio::main]
async fn main() {
    let port: u16 = std::env::var("PORT")
        .unwrap_or_else(|_| "8081".to_string())
        .parse()
        .unwrap();

    let app = Router::new()
        .route("/v1/:content_type/:content_id", get(get_content))
        .route("/health", get(|| async { "ok" }));

    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", port))
        .await
        .unwrap();
    eprintln!("Content API mock listening on port {}", port);
    axum::serve(listener, app).await.unwrap();
}
