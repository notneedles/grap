use thiserror::Error;

/// Errors returned by `grap-core`.
#[derive(Debug, Error)]
pub enum Error {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Input that can't be saved, with a message for the user.
    #[error("{0}")]
    Invalid(&'static str),

    /// A backup file that can't be imported, with a message for the user.
    #[error("{0}")]
    InvalidBackup(String),

    #[error("not found")]
    NotFound,

    #[error(
        "the database was created by a newer version of G.R.A.P. (schema {found}, this version knows up to {known})"
    )]
    SchemaTooNew { found: i64, known: i64 },
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
