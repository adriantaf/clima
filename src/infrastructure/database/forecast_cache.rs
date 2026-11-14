use std::sync::{Mutex, MutexGuard};

use rusqlite::{params, Connection};

use super::locations::RepositoryError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedForecast {
    pub location_id: i64,
    pub provider: String,
    pub retrieved_at: i64,
    pub expires_at: i64,
    pub payload: String,
}

pub trait ForecastCacheRepository: Send + Sync {
    fn get(&self, location_id: i64) -> Result<Option<CachedForecast>, RepositoryError>;
    fn upsert(
        &self,
        location_id: i64,
        provider: &str,
        retrieved_at: i64,
        expires_at: i64,
        payload: &str,
    ) -> Result<(), RepositoryError>;
    fn delete(&self, location_id: i64) -> Result<(), RepositoryError>;
}

pub struct SqliteForecastCacheRepository {
    connection: Mutex<Connection>,
}

impl SqliteForecastCacheRepository {
    pub fn new(connection: Connection) -> Self {
        Self {
            connection: Mutex::new(connection),
        }
    }

    pub fn open(path: &std::path::Path) -> Result<Self, RepositoryError> {
        Ok(Self::new(super::connection::open(path)?))
    }

    pub fn in_memory() -> Result<Self, RepositoryError> {
        Ok(Self::new(super::connection::in_memory()?))
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        self.connection
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl ForecastCacheRepository for SqliteForecastCacheRepository {
    fn get(&self, location_id: i64) -> Result<Option<CachedForecast>, RepositoryError> {
        let connection = self.lock();
        let mut statement = connection.prepare(
            "SELECT location_id, provider, retrieved_at, expires_at, payload \
             FROM forecast_cache WHERE location_id = ?1",
        )?;
        let mut rows = statement.query(params![location_id])?;

        match rows.next()? {
            Some(row) => Ok(Some(CachedForecast {
                location_id: row.get(0)?,
                provider: row.get(1)?,
                retrieved_at: row.get(2)?,
                expires_at: row.get(3)?,
                payload: row.get(4)?,
            })),
            None => Ok(None),
        }
    }

    fn upsert(
        &self,
        location_id: i64,
        provider: &str,
        retrieved_at: i64,
        expires_at: i64,
        payload: &str,
    ) -> Result<(), RepositoryError> {
        let connection = self.lock();
        connection.execute(
            "INSERT INTO forecast_cache (location_id, provider, retrieved_at, expires_at, payload) \
             VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT(location_id) DO UPDATE SET \
                provider = excluded.provider, \
                retrieved_at = excluded.retrieved_at, \
                expires_at = excluded.expires_at, \
                payload = excluded.payload",
            params![location_id, provider, retrieved_at, expires_at, payload],
        )?;
        Ok(())
    }

    fn delete(&self, location_id: i64) -> Result<(), RepositoryError> {
        let connection = self.lock();
        connection.execute(
            "DELETE FROM forecast_cache WHERE location_id = ?1",
            params![location_id],
        )?;
        Ok(())
    }
}
