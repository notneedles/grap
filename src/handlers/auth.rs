use axum::{http::StatusCode, response::IntoResponse, Extension, Json};
use axum_extra::extract::{cookie::Cookie, CookieJar};
use std::env;
use time::Duration;
use tracing::error;

use crate::{
    models::{
        time::{Timestamp, XType},
        user::{Credentials, User},
        Response,
    },
    utils::{jwt, password::verify},
    Database, Error,
};

use super::token::refresh;

async fn get_user_by_email(db: &Database, email: String) -> Result<Option<User>, Error> {
    let query = "SELECT * FROM users WHERE email=$email";
    let user: Option<User> = db.query(query).bind(("email", email)).await?.take(0)?;
    Ok(user)
}

#[axum::debug_handler]
pub async fn login(
    Extension(db): Extension<Database>,
    jar: CookieJar,
    Json(payload): Json<Credentials>,
) -> impl IntoResponse {
    let user = match get_user_by_email(&db, payload.email).await {
        Ok(result) => match result {
            Some(user) => user,
            None => {
                return (
                    StatusCode::UNAUTHORIZED,
                    Json(Response {
                        success: false,
                        data: (),
                        message: "Account not found with this email address".to_string(),
                    }),
                )
                    .into_response();
            }
        },
        Err(e) => {
            error!("Couldn't retrieve user data by email: {e}");
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(Response {
                    success: false,
                    data: (),
                    message: "Couldn't retrieve user data by email".to_string(),
                }),
            )
                .into_response();
        }
    };

    if verify(&user.password, &payload.password).is_err() {
        return (
            StatusCode::UNAUTHORIZED,
            Json(Response {
                success: false,
                data: (),
                message: "An error has occurred during password verification".to_string(),
            }),
        )
            .into_response();
    }

    let secret_key = env!("JWT_SECRET_KEY");

    let now = Timestamp::now();
    let exp = now.add(30, XType::Day);

    let refresh_jwt = match jwt::create(user.id, &user.username, secret_key, exp) {
        Ok(jwt) => jwt,
        Err(e) => {
            error!("JWT login internal error: {e}");
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(Response {
                    success: false,
                    data: (),
                    message: "An error has occurred, please try again".to_string(),
                }),
            )
                .into_response();
        }
    };

    let refresh_cookie = Cookie::build(("refresh_token", refresh_jwt))
        .http_only(true)
        .secure(true)
        .max_age(Duration::days(30))
        .path("/");

    refresh(jar.add(refresh_cookie), Extension(db))
        .await
        .into_response()
}
