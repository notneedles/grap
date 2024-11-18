use axum::response::IntoResponse;

use crate::models::templates::{Home, HomeDashboard, Login, NotFound, Register};

#[axum::debug_handler]
pub async fn home() -> impl IntoResponse {
    Home {
        title: String::from("Home"),
        from_protected: false,
    }
}

#[axum::debug_handler]
pub async fn login() -> impl IntoResponse {
    Login {
        title: String::from("Sign In"),
        from_protected: false,
    }
}

#[axum::debug_handler]
pub async fn register() -> impl IntoResponse {
    Register {
        title: String::from("Sign Up"),
        from_protected: false,
    }
}

#[axum::debug_handler]
pub async fn notfound() -> impl IntoResponse {
    NotFound {
        title: String::from("404 Not Found"),
        from_protected: false,
    }
}

#[axum::debug_handler]
pub async fn home_dashboard() -> impl IntoResponse {
    HomeDashboard {
        title: String::from("Home"),
        from_protected: true,
    }
}
