use std::path::Path;

use rusqlite::Connection;

use super::locations::RepositoryError;

/// Opens (and creates if needed) the SQLite database and applies migrations.
pub fn open(path: &Path) -> Result<Connection, RepositoryError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let connection = Connection::open(path)?;
    super::migrations::run(&connection)?;
    Ok(connection)
}

/// Creates a migrated in-memory database. Used by tests.
pub fn in_memory() -> Result<Connection, RepositoryError> {
    let connection = Connection::open_in_memory()?;
    super::migrations::run(&connection)?;
    Ok(connection)
}
