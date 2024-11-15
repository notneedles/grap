use axum::{http::StatusCode, response::IntoResponse, Extension, Json};
use axum_extra::extract::{cookie::Cookie, CookieJar};
use std::env;
use time::Duration;
use tracing::error;

use crate::{
    models::{
        time::{Timestamp, XType},
        user::User,
        Claims, Response,
    },
    utils::jwt,
    Database, Error,
};

async fn get_user_by_claims(db: &Database, claims: &Claims) -> Result<Option<User>, Error> {
    match db
        .select((claims.sub.tb.clone(), claims.sub.id.to_raw()))
        .await
    {
        Ok(user) => Ok(user),
        Err(e) => {
            error!("User not found: {e}");
            Err("Couldn't get your account".into())
        }
    }
}

#[axum::debug_handler]
pub async fn refresh(jar: CookieJar, Extension(db): Extension<Database>) -> impl IntoResponse {
    if let Some(refresh_token) = jar.get("refresh_token") {
        let secret_key = env!("JWT_SECRET_KEY");

        match jwt::verify(refresh_token.value(), secret_key) {
            Ok(claims) => {
                let user = match get_user_by_claims(&db, &claims).await {
                    Ok(Some(user)) => user,
                    Ok(None) => {
                        return (
                            StatusCode::UNAUTHORIZED,
                            Json(Response {
                                success: false,
                                data: (),
                                message: "Account not found".to_string(),
                            }),
                        )
                            .into_response()
                    }
                    Err(e) => {
                        return (
                            StatusCode::UNAUTHORIZED,
                            Json(Response {
                                success: false,
                                data: (),
                                message: e.to_string(),
                            }),
                        )
                            .into_response()
                    }
                };

                let now = Timestamp::now();
                let exp = now.add(15, XType::Minute);

                let new_access_jwt = match jwt::create(user.id, &user.username, secret_key, exp) {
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

                let new_access_cookie = Cookie::build(("access_token", new_access_jwt))
                    .http_only(true)
                    .secure(true)
                    .max_age(Duration::minutes(15))
                    .path("/");

                (
                    jar.add(new_access_cookie),
                    Json(Response {
                        success: true,
                        data: (),
                        message: "Token refreshed successfully".to_string(),
                    }),
                )
                    .into_response()
            }
            Err(e) => {
                error!("Invalid refresh token: {e}");
                (
                    StatusCode::UNAUTHORIZED,
                    Json(Response {
                        success: false,
                        data: (),
                        message: "Invalid refresh token".to_string(),
                    }),
                )
                    .into_response()
            }
        }
    } else {
        (
            StatusCode::UNAUTHORIZED,
            Json(Response {
                success: false,
                data: (),
                message: "Refresh token missing.".to_string(),
            }),
        )
            .into_response()
    }
}
