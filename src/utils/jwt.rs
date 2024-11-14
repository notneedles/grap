use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};

use crate::{
    models::{
        time::{Timestamp, XType},
        Claims,
    },
    Error,
};

pub fn create(user_id: &str, username: &str, secret_key: &str) -> Result<String, Error> {
    let now = Timestamp::now();
    let exp = now.add(15, XType::Day);

    let claims = Claims {
        sub: user_id.to_string(),
        username: username.to_string(),
        exp,
    };

    Ok(encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret_key.as_ref()),
    )?)
}

pub fn validate(token: &str, secret_key: &str) -> Result<Claims, Error> {
    let token_data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret_key.as_ref()),
        &Validation::default(),
    )?;
    Ok(token_data.claims)
}
