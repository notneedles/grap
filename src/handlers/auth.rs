use axum::{
    http::StatusCode,
    response::{IntoResponse, Redirect},
    Extension, Json,
};
use axum_extra::extract::{cookie::Cookie, CookieJar};
use std::env;
use time::Duration;
use tracing::error;

use crate::{
    db::user::get_user_by_email,
    models::{
        time::{Timestamp, XType},
        user::{Credentials, RegisterBody, User},
        Response,
    },
    utils::{
        jwt,
        password::{self, verify},
    },
    Database,
};

#[axum::debug_handler]
pub async fn login(
    Extension(db): Extension<Database>,
    jar: CookieJar,
    Json(payload): Json<Credentials>,
) -> impl IntoResponse {
    let user = match get_user_by_email(&db, &payload.email).await {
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

    let updated_jar = jar.add(refresh_cookie);

    (updated_jar, Redirect::to("/dashboard")).into_response()
}

pub async fn register(
    Extension(db): Extension<Database>,
    jar: CookieJar,
    Json(payload): Json<RegisterBody>,
) -> impl IntoResponse {
    match get_user_by_email(&db, &payload.email).await {
        Ok(Some(_)) => (
            StatusCode::BAD_REQUEST,
            Json(Response {
                success: false,
                data: (),
                message: "Your email adress is already used".to_string(),
            }),
        )
            .into_response(),
        Ok(None) => {
            let hashed_password = match password::hash(&payload.password) {
                Ok(hash) => hash,
                Err(e) => {
                    error!("Hash password error: {e}");
                    return (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        Json(Response {
                            success: false,
                            data: (),
                            message: "Could not create your account, retry later".to_string(),
                        }),
                    )
                        .into_response();
                }
            };

            let user = User::new(payload.username, payload.email, hashed_password);

            if let Err(e) = user.create(&db).await {
                error!("User create error: {e}");

                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(Response {
                        success: false,
                        data: (),
                        message: "Could not create your account, retry later".to_string(),
                    }),
                )
                    .into_response();
            }

            (jar, Redirect::to("/login")).into_response()
        }
        Err(e) => {
            error!("Get user by email error: {e}");

            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(Response {
                    success: false,
                    data: (),
                    message: "Retry later".to_string(),
                }),
            )
                .into_response()
        }
    }
}
