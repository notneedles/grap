use axum::response::IntoResponse;

use crate::models::templates::{Home, Login, Register};

#[axum::debug_handler]
pub async fn home() -> impl IntoResponse {
    Home {
        title: String::from("Home"),
    }
}

#[axum::debug_handler]
pub async fn login() -> impl IntoResponse {
    Login {
        title: String::from("Sign In"),
    }
}

#[axum::debug_handler]
pub async fn register() -> impl IntoResponse {
    Register {
        title: String::from("Sign Up"),
    }
}
