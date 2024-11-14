use axum::{routing::get, Extension, Router};
use std::sync::Arc;
use surrealdb::{engine::any::Any, Surreal};

use crate::handlers::{
    pages::{home, login, register},
    ping, serve_static,
};

pub fn main(db: Arc<Surreal<Any>>) -> Router {
    Router::new()
        .nest("/", templates_index())
        .nest("/api", api())
        .nest_service("/assets", get(serve_static))
        .layer(Extension(db))
}

pub fn templates_index() -> Router {
    Router::new()
        .route("/", get(home))
        .route("/login", get(login))
        .route("/register", get(register))
}

pub fn api() -> Router {
    Router::new().route("/ping", get(ping))
}
