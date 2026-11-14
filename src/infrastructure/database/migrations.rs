use rusqlite::Connection;

use super::locations::RepositoryError;

const SCHEMA_V1: &str = r#"
CREATE TABLE IF NOT EXISTS locations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    latitude REAL NOT NULL,
    longitude REAL NOT NULL,
    country TEXT,
    region TEXT,
    timezone TEXT,
    elevation REAL,
    source TEXT NOT NULL,
    provider TEXT,
    provider_id INTEGER,
    is_favorite INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE UNIQUE INDEX IF NOT EXISTS locations_provider_id
    ON locations(provider, provider_id)
    WHERE provider IS NOT NULL AND provider_id IS NOT NULL;

CREATE UNIQUE INDEX IF NOT EXISTS locations_coordinate_point
    ON locations(round(latitude, 5), round(longitude, 5))
    WHERE source = 'coordinates';

PRAGMA user_version = 1;
"#;

const SCHEMA_V2: &str = r#"
CREATE TABLE IF NOT EXISTS forecast_cache (
    location_id INTEGER PRIMARY KEY,
    provider TEXT NOT NULL,
    retrieved_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL,
    payload TEXT NOT NULL
);

PRAGMA user_version = 2;
"#;

const SCHEMA_V3: &str = r#"
ALTER TABLE locations ADD COLUMN language TEXT;

PRAGMA user_version = 3;
"#;

pub fn run(connection: &Connection) -> Result<(), RepositoryError> {
    let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;

    if version < 1 {
        connection.execute_batch(SCHEMA_V1)?;
        tracing::debug!("applied database migration 1");
    }

    let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version < 2 {
        connection.execute_batch(SCHEMA_V2)?;
        tracing::debug!("applied database migration 2");
    }

    let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version < 3 {
        connection.execute_batch(SCHEMA_V3)?;
        tracing::debug!("applied database migration 3");
    }

    Ok(())
}
