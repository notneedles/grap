use axum::{
    extract::Request,
    middleware::Next,
    response::{IntoResponse, Response},
    Extension,
};
use axum_extra::extract::cookie::{Cookie, CookieJar};
use time::Duration;
use tracing::error;

use crate::{
    handlers::{
        pages::{self},
        token::{create_access_token, verify_token},
    },
    Database,
};

pub async fn auth(
    Extension(db): Extension<Database>,
    jar: CookieJar,
    mut req: Request,
    next: Next,
) -> Response {
    let access_token = if let Some(token) = jar
        .get("access_token")
        .map(|cookie| cookie.value().to_string())
    {
        match verify_token(&token, &db).await {
            Ok(_) => token,
            Err(_) => {
                return pages::login().await.into_response();
            }
        }
    } else {
        let refresh_token = match jar
            .get("refresh_token")
            .map(|cookie| cookie.value().to_string())
        {
            Some(token) => token,
            None => {
                return pages::login().await.into_response();
            }
        };

        match create_access_token(&refresh_token, &db).await {
            Ok(token) => token,
            Err(e) => {
                error!("Couldn't create access token: {e}");
                return pages::login().await.into_response();
            }
        }
    };

    let new_access_cookie = Cookie::build(("access_token", access_token))
        .http_only(true)
        .secure(true)
        .max_age(Duration::minutes(15))
        .path("/");

    let updated_jar = jar.add(new_access_cookie);
    req.extensions_mut().insert(updated_jar);

    next.run(req).await
}
