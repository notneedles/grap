use argon2::{
    password_hash::{rand_core::OsRng, PasswordHasher, SaltString},
    Argon2, PasswordHash, PasswordVerifier,
};

use crate::Error;

pub async fn verify(hashed_password: &str, input_password: &str) -> Result<(), Error> {
    let parsed_hash = PasswordHash::new(hashed_password)?;

    Argon2::default().verify_password(input_password.as_bytes(), &parsed_hash)?;

    Ok(())
}

pub async fn hash(password: &str) -> Result<String, Error> {
    let argon2 = Argon2::default();
    let salt = SaltString::generate(&mut OsRng);

    let password_hash = argon2
        .hash_password(password.as_bytes(), &salt)?
        .to_string();

    Ok(password_hash)
}
