//! Where the database lives: a file on a computer, the page's own storage
//! in a browser.

use grap_core::Store;

#[cfg(not(target_arch = "wasm32"))]
pub use native::{open, save};
#[cfg(target_arch = "wasm32")]
pub use web::{open, save};

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::path::PathBuf;

    use super::Store;

    /// Opens the database file, creating it on first run.
    pub fn open() -> Result<Store, String> {
        let path = database_path()?;
        Store::open(&path).map_err(|e| format!("{e} ({})", path.display()))
    }

    /// Nothing to do: SQLite writes every change to the file itself.
    pub fn save(_store: &mut Store) -> Result<(), String> {
        Ok(())
    }

    /// `GRAP_DB` if set, otherwise the OS data folder (for example
    /// `%APPDATA%\grap\data` on Windows).
    fn database_path() -> Result<PathBuf, String> {
        if let Some(path) = std::env::var_os("GRAP_DB") {
            return Ok(PathBuf::from(path));
        }
        directories::ProjectDirs::from("", "", "grap")
            .map(|dirs| dirs.data_dir().join(grap_core::DB_FILE_NAME))
            .ok_or_else(|| "could not find a home folder to store your data in".to_owned())
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;

    use super::Store;

    /// The key the database is kept under in the page's local storage.
    const KEY: &str = "grap.sqlite3";

    fn local_storage() -> Result<eframe::web_sys::Storage, String> {
        eframe::web_sys::window()
            .and_then(|window| window.local_storage().ok().flatten())
            .ok_or_else(|| "this browser does not let the page store data".to_owned())
    }

    /// Opens the database saved by an earlier visit, or a new one.
    pub fn open() -> Result<Store, String> {
        let saved = local_storage()?
            .get_item(KEY)
            .map_err(|_| "could not read the page's storage".to_owned())?;
        match saved {
            None => Store::open_in_memory().map_err(|e| e.to_string()),
            Some(text) => {
                let bytes = STANDARD
                    .decode(text)
                    .map_err(|_| "the saved data is damaged".to_owned())?;
                Store::from_bytes(&bytes).map_err(|e| e.to_string())
            }
        }
    }

    /// Writes the whole database to the page's local storage.
    pub fn save(store: &mut Store) -> Result<(), String> {
        let bytes = store.to_bytes().map_err(|e| e.to_string())?;
        local_storage()?
            .set_item(KEY, &STANDARD.encode(bytes))
            .map_err(|_| "Could not save: the browser's storage for this page is full.".to_owned())
    }
}
