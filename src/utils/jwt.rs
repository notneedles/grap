use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use surrealdb::sql::Thing;

use crate::{models::Claims, Error};

pub fn create(
    user_id: Thing,
    username: &str,
    secret_key: &str,
    exp: usize,
) -> Result<String, Error> {
    let claims = Claims {
        sub: user_id,
        username: username.to_string(),
        exp,
    };

    Ok(encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret_key.as_ref()),
    )?)
}

pub fn verify(token: &str, secret_key: &str) -> Result<Claims, Error> {
    let token_data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret_key.as_ref()),
        &Validation::default(),
    )?;
    Ok(token_data.claims)
}
