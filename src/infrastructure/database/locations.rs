use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use rusqlite::{params, Connection, Row};

use crate::domain::location::{Coordinates, Location, LocationSource, NewLocation};

use super::connection as db;

#[derive(Debug, thiserror::Error)]
pub enum RepositoryError {
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("filesystem error: {0}")]
    Io(#[from] std::io::Error),
    #[error("a stored location contains invalid data")]
    CorruptData,
}

pub trait LocationRepository: Send + Sync {
    fn list(&self) -> Result<Vec<Location>, RepositoryError>;
    fn find_by_id(&self, id: i64) -> Result<Option<Location>, RepositoryError>;
    fn find_by_provider_id(
        &self,
        provider: &str,
        provider_location_id: i64,
    ) -> Result<Option<Location>, RepositoryError>;
    fn find_by_coordinates(
        &self,
        coordinates: Coordinates,
    ) -> Result<Option<Location>, RepositoryError>;
    fn insert(&self, location: NewLocation) -> Result<Location, RepositoryError>;
    fn update_localization(
        &self,
        id: i64,
        name: &str,
        country: Option<&str>,
        region: Option<&str>,
        language: &str,
    ) -> Result<(), RepositoryError>;
    fn delete(&self, id: i64) -> Result<(), RepositoryError>;
}

pub struct SqliteLocationRepository {
    connection: Mutex<Connection>,
}

impl SqliteLocationRepository {
    pub fn new(connection: Connection) -> Self {
        Self {
            connection: Mutex::new(connection),
        }
    }

    pub fn open(path: &Path) -> Result<Self, RepositoryError> {
        Ok(Self::new(db::open(path)?))
    }

    pub fn in_memory() -> Result<Self, RepositoryError> {
        Ok(Self::new(db::in_memory()?))
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        self.connection
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl LocationRepository for SqliteLocationRepository {
    fn list(&self) -> Result<Vec<Location>, RepositoryError> {
        let connection = self.lock();
        let mut statement = connection.prepare(&format!(
            "SELECT {COLUMNS} FROM locations ORDER BY name COLLATE NOCASE, id"
        ))?;
        let rows = statement.query_map([], StoredLocation::from_row)?;

        let mut locations = Vec::new();
        for row in rows {
            locations.push(row?.into_location()?);
        }
        Ok(locations)
    }

    fn find_by_id(&self, id: i64) -> Result<Option<Location>, RepositoryError> {
        let connection = self.lock();
        let mut statement =
            connection.prepare(&format!("SELECT {COLUMNS} FROM locations WHERE id = ?1"))?;
        let mut rows = statement.query(params![id])?;

        match rows.next()? {
            Some(row) => Ok(Some(StoredLocation::from_row(row)?.into_location()?)),
            None => Ok(None),
        }
    }

    fn find_by_provider_id(
        &self,
        provider: &str,
        provider_location_id: i64,
    ) -> Result<Option<Location>, RepositoryError> {
        let connection = self.lock();
        let mut statement = connection.prepare(&format!(
            "SELECT {COLUMNS} FROM locations \
             WHERE provider = ?1 AND provider_id = ?2 LIMIT 1"
        ))?;
        let mut rows = statement.query(params![provider, provider_location_id])?;

        match rows.next()? {
            Some(row) => Ok(Some(StoredLocation::from_row(row)?.into_location()?)),
            None => Ok(None),
        }
    }

    fn find_by_coordinates(
        &self,
        coordinates: Coordinates,
    ) -> Result<Option<Location>, RepositoryError> {
        let connection = self.lock();
        let mut statement = connection.prepare(&format!(
            "SELECT {COLUMNS} FROM locations \
             WHERE round(latitude, 5) = round(?1, 5) \
             AND round(longitude, 5) = round(?2, 5) \
             LIMIT 1"
        ))?;
        let mut rows = statement.query(params![coordinates.latitude(), coordinates.longitude()])?;

        match rows.next()? {
            Some(row) => Ok(Some(StoredLocation::from_row(row)?.into_location()?)),
            None => Ok(None),
        }
    }

    fn insert(&self, location: NewLocation) -> Result<Location, RepositoryError> {
        let NewLocation {
            name,
            coordinates,
            country,
            region,
            timezone,
            elevation,
            source,
            provider,
            provider_id,
            language,
        } = location;

        let connection = self.lock();
        connection.execute(
            "INSERT INTO locations \
             (name, latitude, longitude, country, region, timezone, elevation, source, provider, provider_id, language, is_favorite) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 1)",
            params![
                name,
                coordinates.latitude(),
                coordinates.longitude(),
                country,
                region,
                timezone,
                elevation,
                source.as_str(),
                provider,
                provider_id,
                language,
            ],
        )?;

        Ok(Location {
            id: connection.last_insert_rowid(),
            name,
            coordinates,
            country,
            region,
            timezone,
            elevation,
            source,
            provider,
            provider_id,
            language,
            is_favorite: true,
        })
    }

    fn update_localization(
        &self,
        id: i64,
        name: &str,
        country: Option<&str>,
        region: Option<&str>,
        language: &str,
    ) -> Result<(), RepositoryError> {
        let connection = self.lock();
        connection.execute(
            "UPDATE locations SET name = ?1, country = ?2, region = ?3, language = ?4, \
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?5",
            params![name, country, region, language, id],
        )?;
        Ok(())
    }

    fn delete(&self, id: i64) -> Result<(), RepositoryError> {
        let connection = self.lock();
        connection.execute("DELETE FROM locations WHERE id = ?1", params![id])?;
        Ok(())
    }
}

const COLUMNS: &str = "id, name, latitude, longitude, country, region, timezone, elevation, \
                       source, provider, provider_id, language, is_favorite";

struct StoredLocation {
    id: i64,
    name: String,
    latitude: f64,
    longitude: f64,
    country: Option<String>,
    region: Option<String>,
    timezone: Option<String>,
    elevation: Option<f64>,
    source: String,
    provider: Option<String>,
    provider_id: Option<i64>,
    language: Option<String>,
    is_favorite: bool,
}

impl StoredLocation {
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            name: row.get(1)?,
            latitude: row.get(2)?,
            longitude: row.get(3)?,
            country: row.get(4)?,
            region: row.get(5)?,
            timezone: row.get(6)?,
            elevation: row.get(7)?,
            source: row.get(8)?,
            provider: row.get(9)?,
            provider_id: row.get(10)?,
            language: row.get(11)?,
            is_favorite: row.get::<_, i64>(12)? != 0,
        })
    }

    fn into_location(self) -> Result<Location, RepositoryError> {
        let coordinates = Coordinates::new(self.latitude, self.longitude)
            .map_err(|_| RepositoryError::CorruptData)?;
        let source = LocationSource::from_db(&self.source).ok_or(RepositoryError::CorruptData)?;

        Ok(Location {
            id: self.id,
            name: self.name,
            coordinates,
            country: self.country,
            region: self.region,
            timezone: self.timezone,
            elevation: self.elevation,
            source,
            provider: self.provider,
            provider_id: self.provider_id,
            language: self.language,
            is_favorite: self.is_favorite,
        })
    }
}
