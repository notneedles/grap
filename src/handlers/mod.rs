use axum::{
    extract::Query,
    http::{HeaderMap, StatusCode},
    response::{self, IntoResponse},
    Json,
};
use std::path::Path as StdPath;
use tokio::fs::File;
use tokio::io::AsyncReadExt;
use tracing::debug;

use crate::models::{QueryServerDir, Response};

pub mod auth;
pub mod pages;
pub mod token;

#[axum::debug_handler]
pub async fn ping() -> impl IntoResponse {
    Json(Response {
        success: true,
        data: (),
        message: "pong!".to_string(),
    })
}

#[axum::debug_handler]
pub async fn serve_static(
    Query(q): Query<QueryServerDir>,
) -> Result<response::Response, (StatusCode, String)> {
    debug!("/public?path={}", q.path);

    let path = StdPath::new("public").join(q.path); // Construct the full path to the asset
    let mut file = match File::open(&path).await {
        Ok(file) => file,
        Err(_) => {
            return Err((
                StatusCode::NOT_FOUND,
                format!("File not found: {}", path.display()),
            ))
        }
    };

    let mut contents = vec![];
    if file.read_to_end(&mut contents).await.is_err() {
        return Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            "Error reading file".into(),
        ));
    }

    let content_type = match path.extension().and_then(|s| s.to_str()) {
        Some("css") => "text/css",
        Some("js") => "application/javascript",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("svg") => "image/svg+xml",
        Some("ico") => "image/x-icon",
        _ => "application/octet-stream",
    };

    let mut headers = HeaderMap::new();
    headers.insert("Content-Type", content_type.parse().unwrap());

    Ok((headers, contents).into_response())
}
