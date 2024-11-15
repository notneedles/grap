use axum::{
    routing::{get, post},
    Extension, Router,
};
use std::sync::Arc;
use surrealdb::{engine::any::Any, Surreal};

use crate::handlers::{auth, pages, ping, serve_static, token};

pub fn main(db: Arc<Surreal<Any>>) -> Router {
    Router::new()
        .nest("/", templates_index())
        .nest("/api", api())
        .nest_service("/public", get(serve_static))
        .layer(Extension(db))
}

pub fn templates_index() -> Router {
    Router::new()
        .route("/", get(pages::home))
        .route("/login", get(pages::login))
        .route("/register", get(pages::register))
}

pub fn api() -> Router {
    Router::new()
        .route("/ping", get(ping))
        .nest("/auth", auth())
}

pub fn auth() -> Router {
    Router::new()
        .route("/login", post(auth::login))
        .nest("/token", auth_token())
}

pub fn auth_token() -> Router {
    Router::new().route("/refresh", post(token::refresh))
}
