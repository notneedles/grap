use std::env;
use tracing::error;

use crate::{
    db::user::get_user_by_claims,
    models::{
        time::{Timestamp, XType},
        user::User,
    },
    utils::jwt,
    Database, Error,
};

pub async fn verify_token(token: &str, db: &Database) -> Result<User, Error> {
    let secret_key = env!("JWT_SECRET_KEY");

    let claims = match jwt::verify(token, secret_key) {
        Ok(claims) => claims,
        Err(e) => {
            error!("Invalid refresh token: {e}");
            return Err("Invalid refresh token".into());
        }
    };

    let user = match get_user_by_claims(db, &claims).await {
        Ok(Some(user)) => user,
        Ok(None) => return Err("Account not found".into()),
        Err(e) => {
            error!("Database error: {e}");
            return Err("Couldn't retrieve your account".into());
        }
    };

    Ok(user)
}

pub async fn create_access_token(refresh_token: &str, db: &Database) -> Result<String, Error> {
    let secret_key = env!("JWT_SECRET_KEY");

    let user = match verify_token(refresh_token, db).await {
        Ok(user) => user,
        Err(e) => {
            error!("Verify token error: {e}");
            return Err(e);
        }
    };

    let now = Timestamp::now();
    let exp = now.add(30, XType::Day);

    let access_token = match jwt::create(user.id, &user.username, secret_key, exp) {
        Ok(token) => token,
        Err(e) => {
            error!("JWT error: {e}");
            return Err("Couldn't create access token".into());
        }
    };

    Ok(access_token)
}
