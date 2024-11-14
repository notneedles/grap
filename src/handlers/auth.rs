use axum::{response::IntoResponse, Extension};

use crate::Database;

pub async fn signup(Extension(db): Extension<Database>) -> impl IntoResponse {}
