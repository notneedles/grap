use axum::response::IntoResponse;

use crate::models::templates::{Home, Login, Register};

pub async fn home() -> impl IntoResponse {
    Home {
        title: String::from("Home"),
    }
}

pub async fn login() -> impl IntoResponse {
    Login {
        title: String::from("Sign In"),
    }
}

pub async fn register() -> impl IntoResponse {
    Register {
        title: String::from("Sign Up"),
    }
}
