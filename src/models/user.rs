use serde::{Deserialize, Serialize};
use surrealdb::sql::{Id, Thing};

use super::time::Timestamp;

#[derive(Serialize, Deserialize)]
pub struct User {
    pub id: Thing,
    pub username: String,
    pub email: String,
    pub password: String,
    pub created: i64,
    pub updated: i64,
    pub last_login: Option<i64>,
}

impl User {
    pub fn new(username: String, email: String, password: String) -> Self {
        let now = Timestamp::now().now as i64;

        Self {
            id: Thing::from(("users", Id::uuid())),
            username,
            email,
            password,
            created: now,
            updated: now,
            last_login: None,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Credentials {
    pub email: String,
    pub password: String,
}
