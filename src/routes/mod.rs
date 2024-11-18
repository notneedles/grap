use axum::{middleware, routing::get, Extension, Router};
use std::sync::Arc;
use surrealdb::{engine::any::Any, Surreal};

use crate::{
    handlers::{
        auth,
        pages::{self},
        ping, serve_static,
    },
    middlewares::{auth as check_auth, auth_redirect},
};

pub fn main(db: Arc<Surreal<Any>>) -> Router {
    Router::new()
        .nest(
            "/dashboard",
            dashboard().layer(middleware::from_fn(check_auth)),
        )
        .nest("/", router())
        .nest_service("/public", get(serve_static))
        .fallback(pages::notfound)
        .layer(Extension(db))
}

pub fn dashboard() -> Router {
    Router::new().route("/", get(pages::home_dashboard))
}

pub fn router() -> Router {
    Router::new()
        .route("/login", get(pages::login).post(auth::login))
        .route("/register", get(pages::register).post(auth::register))
        .layer(middleware::from_fn(auth_redirect))
        .route("/", get(pages::home))
        .route("/ping", get(ping))
}
