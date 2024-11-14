use serde::{Deserialize, Serialize};
use surrealdb::sql::{Id, Thing};

#[derive(Serialize, Deserialize)]
pub struct User {
    pub id: Thing,
    pub username: String,
    pub email: String,
    pub password: String,
}

impl User {
    pub fn new(username: String, email: String, password: String) -> Self {
        Self {
            id: Thing::from(("users", Id::uuid())),
            username,
            email,
            password,
        }
    }
}

pub struct Credentials {
    pub email: String,
    pub password: String,
}
