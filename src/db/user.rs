use crate::{config::table::USERS, models::user::User, Database, Error};
use surrealdb::sql::Thing;
use tracing::error;

pub async fn get_user_by_id(db: &Database, id: Thing) -> Result<Option<User>, Error> {
    match db.select((id.tb, id.id.to_raw())).await {
        Ok(user) => Ok(user),
        Err(e) => {
            error!("Error retrieving user by ID {}: {e}", id.id.to_raw());
            Err("Couldn't get your account".into())
        }
    }
}

pub async fn get_user_by_email(db: &Database, email: &str) -> Result<Option<User>, Error> {
    let query = format!("SELECT * FROM {} WHERE email = $email", USERS);
    match db.query(query).bind(("email", email.to_string())).await {
        Ok(mut result) => match result.take(0) {
            Ok(user) => Ok(user),
            Err(e) => {
                error!(
                    "Error retrieving user by email (result.take(0)) {}: {e}",
                    email
                );
                Err("Couldn't get your account".into())
            }
        },
        Err(e) => {
            error!("Error retrieving user by email {}: {e}", email);
            Err("Couldn't get your account".into())
        }
    }
}
