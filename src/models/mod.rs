pub mod templates;
pub mod time;
pub mod user;

use serde::{Deserialize, Serialize};
use surrealdb::sql::Thing;

#[derive(Debug, Serialize, Deserialize)]
pub struct Response<T> {
    pub success: bool,
    pub data: T,
    pub message: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: Thing,
    pub username: String,
    pub exp: usize,
}

#[derive(Debug, Deserialize)]
pub struct QueryServerDir {
    pub path: String,
}
