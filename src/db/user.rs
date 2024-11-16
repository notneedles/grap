use crate::{
    models::{user::User, Claims},
    Database, Error,
};
use tracing::error;

pub async fn get_user_by_claims(db: &Database, claims: &Claims) -> Result<Option<User>, Error> {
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

pub async fn get_user_by_email(db: &Database, email: &str) -> Result<Option<User>, Error> {
    let query = "SELECT * FROM users WHERE email=$email";
    let user: Option<User> = db
        .query(query)
        .bind(("email", email.to_string()))
        .await?
        .take(0)?;
    Ok(user)
}
