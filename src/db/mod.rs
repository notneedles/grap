pub mod user;

use crate::{Database, Error};

use std::sync::Arc;
use surrealdb::Surreal;
use tracing::info;

const NS: &str = "grapspace";
const NDB: &str = "grapbase_main";

pub async fn connect(address: &str) -> Result<Database, Error> {
    let db: Database = Arc::new(Surreal::init());

    db.connect(address).await?;
    db.use_ns(NS).use_db(NDB).await?;

    let db_version = db.version().await?;

    info!(
        "Surrealdb connected. NS:{},DB:{},VERSION:{}",
        NS, NDB, db_version
    );

    Ok(db)
}
