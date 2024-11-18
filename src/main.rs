mod db;
mod handlers;
mod middlewares;
mod models;
mod routes;
mod utils;

use std::env;
use std::sync::Arc;
use surrealdb::engine::any::Any;
use surrealdb::Surreal;
use tokio::net::TcpListener;
use tracing::info;

pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Database = Arc<Surreal<Any>>;

pub mod config {
    pub mod table {
        pub const USERS: &str = "users";
        pub const GOALS: &str = "goals";
        pub const SESSIONS: &str = "sessions";
    }
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .init();

    let port = env::var("PORT").unwrap_or_else(|_| "8080".to_owned());

    let db_endpoint = env::var("SURREALDB_ENDPOINT").unwrap();

    let db = db::connect(&db_endpoint).await?;

    let app = routes::main(db);

    let tcp_listener = TcpListener::bind(format!("0.0.0.0:{}", port))
        .await
        .unwrap();

    info!("Listening on: http://localhost:{}", port);
    Ok(axum::serve(tcp_listener, app.into_make_service()).await?)
}
