use axum::{
    body::Body,
    extract::Request,
    middleware::Next,
    response::{IntoResponse, Response},
    Extension,
};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use time::Duration;

use crate::{
    handlers::{
        pages::{self},
        token::{create_access_token, verify_token},
    },
    Database,
};

async fn check_tokens_and_update(db: &Database, jar: &CookieJar) -> Option<CookieJar> {
    if let Some(token) = jar
        .get("access_token")
        .map(|cookie| cookie.value().to_string())
    {
        if verify_token(&token, db).await.is_ok() {
            return None; // Valid access token found, no need to update
        }
    }

    if let Some(refresh_token) = jar
        .get("refresh_token")
        .map(|cookie| cookie.value().to_string())
    {
        if verify_token(&refresh_token, db).await.is_ok() {
            // Create a new access token using the refresh token
            if let Ok(new_access_token) = create_access_token(&refresh_token, db).await {
                let new_access_cookie = Cookie::build(("access_token", new_access_token))
                    .http_only(true)
                    .secure(true)
                    .same_site(SameSite::Strict)
                    .max_age(Duration::minutes(15))
                    .path("/");

                return Some(jar.clone().add(new_access_cookie)); // Return updated cookie jar
            }
        }
    }

    None
}

pub async fn auth(
    Extension(db): Extension<Database>,
    jar: CookieJar,
    mut req: Request,
    next: Next,
) -> Response {
    if let Some(updated_jar) = check_tokens_and_update(&db, &jar).await {
        req.extensions_mut().insert(updated_jar);
    } else {
        return pages::login().await.into_response();
    }

    next.run(req).await
}

pub async fn auth_redirect(
    Extension(db): Extension<Database>,
    jar: CookieJar,
    req: Request,
    next: Next,
) -> Response {
    if let Some(token) = jar
        .get("access_token")
        .map(|cookie| cookie.value().to_string())
    {
        if verify_token(&token, &db).await.is_ok() {
            return Response::builder()
                .status(302)
                .header("Location", "/dashboard")
                .body(Body::empty())
                .unwrap();
        }
    }

    if let Some(refresh_token) = jar
        .get("refresh_token")
        .map(|cookie| cookie.value().to_string())
    {
        if verify_token(&refresh_token, &db).await.is_ok() {
            return Response::builder()
                .status(302) // Redirect
                .header("Location", "/dashboard")
                .body(Body::empty())
                .unwrap();
        }
    }

    next.run(req).await
}
