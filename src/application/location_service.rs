use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::core::config;
use crate::domain::location::{
    CoordinateError, Coordinates, Location, LocationCandidate, LocationSource, NewLocation,
};
use crate::i18n::t;
use crate::infrastructure::api::geocoding::{GeocodingError, GeocodingGateway, SearchQuery};
use crate::infrastructure::database::locations::{LocationRepository, RepositoryError};

/// Errors returned by the location application service.
#[derive(Debug, thiserror::Error)]
pub enum LocationError {
    #[error("the search query is too short")]
    QueryTooShort,
    #[error("the search query is too long")]
    QueryTooLong,
    #[error("invalid coordinates: {0}")]
    Coordinates(#[from] CoordinateError),
    #[error("geocoding failed: {0}")]
    Geocoding(#[from] GeocodingError),
    #[error("database operation failed: {0}")]
    Repository(#[from] RepositoryError),
    #[error("a background task failed")]
    TaskFailed,
}

impl LocationError {
    /// A short, user-facing explanation in Spanish.
    pub fn user_message(&self) -> String {
        match self {
            Self::QueryTooShort => {
                t("locations.search.too_short").replace("{}", &config::MIN_SEARCH_CHARS.to_string())
            }
            Self::QueryTooLong => {
                t("locations.search.too_long").replace("{}", &config::MAX_SEARCH_CHARS.to_string())
            }
            Self::Coordinates(error) => error.user_message().to_string(),
            Self::Geocoding(error) => error.user_message().to_string(),
            Self::Repository(_) => t("locations.repository").to_string(),
            Self::TaskFailed => t("locations.error.operation").to_string(),
        }
    }
}

/// Location use cases shared by the user interface.
///
/// The service owns the provider client and the local repository. Both are
/// thread-safe, and every blocking database operation is moved off the async
/// executor with [`tokio::task::spawn_blocking`].
pub struct LocationService {
    gateway: Arc<dyn GeocodingGateway>,
    repository: Arc<dyn LocationRepository>,
    language: String,
    cache: Mutex<SearchCache>,
}

impl LocationService {
    pub fn new(
        gateway: Arc<dyn GeocodingGateway>,
        repository: Arc<dyn LocationRepository>,
        language: impl Into<String>,
    ) -> Self {
        Self {
            gateway,
            repository,
            language: language.into(),
            cache: Mutex::new(SearchCache::new(
                config::GEOCODING_CACHE_TTL,
                config::GEOCODING_CACHE_CAPACITY,
            )),
        }
    }

    /// Searches for places matching `text`.
    ///
    /// Results are cached in memory for a short period to avoid repeated
    /// requests while the user types and deletes characters.
    pub async fn search(&self, text: &str) -> Result<Vec<LocationCandidate>, LocationError> {
        let query = normalize_query(text);
        let length = query.chars().count();

        if length < config::MIN_SEARCH_CHARS {
            return Err(LocationError::QueryTooShort);
        }
        if length > config::MAX_SEARCH_CHARS {
            return Err(LocationError::QueryTooLong);
        }

        let key = format!("{}|{}", self.language, query.to_lowercase());
        if let Some(results) = self.cache().get(&key, Instant::now()) {
            tracing::trace!(query = %query, "geocoding cache hit");
            return Ok(results);
        }

        let request = SearchQuery::new(
            query.clone(),
            self.language.clone(),
            config::GEOCODING_RESULT_COUNT,
        );
        let results = self.gateway.search(request).await?;

        self.cache().insert(key, results.clone(), Instant::now());
        Ok(results)
    }

    /// Persists a geocoding result, reusing an existing row when the provider
    /// identifier is already known.
    pub async fn save_candidate(
        &self,
        candidate: &LocationCandidate,
    ) -> Result<Location, LocationError> {
        let repository = Arc::clone(&self.repository);
        let candidate = candidate.clone();
        let mut new_location = candidate.to_new_location();
        new_location.language = Some(self.language.clone());
        let provider = candidate.provider;
        let provider_id = candidate.provider_id;
        let coordinates = candidate.coordinates;

        self.run_blocking(move || {
            let find_existing = |repository: &dyn LocationRepository| match provider_id {
                Some(id) => repository.find_by_provider_id(&provider, id),
                None => repository.find_by_coordinates(coordinates),
            };

            if let Some(existing) = find_existing(repository.as_ref())? {
                return Ok(existing);
            }

            match repository.insert(new_location) {
                Ok(location) => Ok(location),
                // A concurrent request may have inserted the same place after
                // our lookup. Reuse it instead of surfacing a database error.
                Err(insert_error) => match find_existing(repository.as_ref()) {
                    Ok(Some(existing)) => Ok(existing),
                    _ => Err(insert_error.into()),
                },
            }
        })
        .await
    }

    /// Creates (or reuses) a location defined by raw coordinates.
    ///
    /// When `name` is empty the formatted coordinates become the display name.
    pub async fn add_by_coordinates(
        &self,
        name: Option<&str>,
        coordinates: Coordinates,
    ) -> Result<Location, LocationError> {
        let display_name = name
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| coordinates.to_display_string());

        let repository = Arc::clone(&self.repository);
        let new_location = NewLocation {
            name: display_name,
            coordinates,
            country: None,
            region: None,
            timezone: None,
            elevation: None,
            source: LocationSource::Coordinates,
            provider: None,
            provider_id: None,
            language: None,
        };

        self.run_blocking(move || {
            if let Some(existing) = repository.find_by_coordinates(coordinates)? {
                return Ok(existing);
            }

            match repository.insert(new_location) {
                Ok(location) => Ok(location),
                // Two quick submissions can race here. Keep the row that won.
                Err(insert_error) => match repository.find_by_coordinates(coordinates) {
                    Ok(Some(existing)) => Ok(existing),
                    _ => Err(insert_error.into()),
                },
            }
        })
        .await
    }

    pub async fn list(&self) -> Result<Vec<Location>, LocationError> {
        let repository = Arc::clone(&self.repository);
        self.run_blocking(move || Ok(repository.list()?)).await
    }

    pub async fn get(&self, id: i64) -> Result<Option<Location>, LocationError> {
        let repository = Arc::clone(&self.repository);
        self.run_blocking(move || Ok(repository.find_by_id(id)?))
            .await
    }

    /// Re-fetches provider names for saved geocoding locations so they match
    /// the requested language. Failures are skipped: an offline device keeps
    /// the names it already had.
    pub async fn relocalize_all(&self, language: &str) -> Result<usize, LocationError> {
        let target = language.to_string();
        let repository = Arc::clone(&self.repository);
        let locations = self.run_blocking(move || Ok(repository.list()?)).await?;

        let mut updated = 0;
        for location in locations {
            if location.source != LocationSource::Geocoding {
                continue;
            }
            let Some(provider_id) = location.provider_id else {
                continue;
            };
            if location.language.as_deref() == Some(target.as_str()) {
                continue;
            }

            let query = SearchQuery::new(location.name.clone(), target.clone(), 5);
            let Ok(results) = self.gateway.search(query).await else {
                tracing::debug!(location = %location.name, "could not relocalize a saved location");
                continue;
            };
            let Some(candidate) = results
                .into_iter()
                .find(|candidate| candidate.provider_id == Some(provider_id))
            else {
                continue;
            };

            let repository = Arc::clone(&self.repository);
            let id = location.id;
            let name = candidate.name;
            let country = candidate.country;
            let region = candidate.region;
            let language = target.clone();
            let result = self
                .run_blocking(move || {
                    repository.update_localization(
                        id,
                        &name,
                        country.as_deref(),
                        region.as_deref(),
                        &language,
                    )?;
                    Ok(())
                })
                .await;

            if result.is_ok() {
                updated += 1;
            }
        }

        tracing::debug!(updated, "relocalized saved locations");
        Ok(updated)
    }

    pub async fn delete(&self, id: i64) -> Result<(), LocationError> {
        let repository = Arc::clone(&self.repository);
        self.run_blocking(move || Ok(repository.delete(id)?)).await
    }

    fn cache(&self) -> MutexGuard<'_, SearchCache> {
        self.cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    async fn run_blocking<T, F>(&self, function: F) -> Result<T, LocationError>
    where
        T: Send + 'static,
        F: FnOnce() -> Result<T, LocationError> + Send + 'static,
    {
        tokio::task::spawn_blocking(function)
            .await
            .map_err(|error| {
                tracing::warn!(%error, "blocking location task failed");
                LocationError::TaskFailed
            })?
    }
}

fn normalize_query(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

struct SearchCache {
    entries: HashMap<String, CacheEntry>,
    order: VecDeque<String>,
    ttl: Duration,
    capacity: usize,
}

struct CacheEntry {
    results: Vec<LocationCandidate>,
    inserted_at: Instant,
}

impl SearchCache {
    fn new(ttl: Duration, capacity: usize) -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
            ttl,
            capacity: capacity.max(1),
        }
    }

    fn get(&mut self, key: &str, now: Instant) -> Option<Vec<LocationCandidate>> {
        let entry = self.entries.get(key)?;
        let age = now
            .checked_duration_since(entry.inserted_at)
            .unwrap_or_default();

        if age <= self.ttl {
            Some(entry.results.clone())
        } else {
            self.entries.remove(key);
            self.order.retain(|stored| stored != key);
            None
        }
    }

    fn insert(&mut self, key: String, results: Vec<LocationCandidate>, now: Instant) {
        self.entries.insert(
            key.clone(),
            CacheEntry {
                results,
                inserted_at: now,
            },
        );

        self.order.retain(|stored| stored != &key);
        self.order.push_back(key);

        while self.order.len() > self.capacity {
            if let Some(evicted) = self.order.pop_front() {
                self.entries.remove(&evicted);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::api::geocoding::BoxFuture;
    use crate::infrastructure::database::locations::SqliteLocationRepository;

    use std::sync::atomic::{AtomicUsize, Ordering};

    struct FakeGateway {
        calls: AtomicUsize,
        last_language: Mutex<Option<String>>,
    }

    impl FakeGateway {
        fn new() -> Self {
            Self {
                calls: AtomicUsize::new(0),
                last_language: Mutex::new(None),
            }
        }

        fn last_language(&self) -> Option<String> {
            self.last_language
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone()
        }
    }

    impl GeocodingGateway for FakeGateway {
        fn search<'a>(
            &'a self,
            query: SearchQuery,
        ) -> BoxFuture<'a, Result<Vec<LocationCandidate>, GeocodingError>> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            *self
                .last_language
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(query.language.clone());
            Box::pin(async move {
                Ok(vec![LocationCandidate {
                    name: format!("Resultado para {}", query.text),
                    coordinates: Coordinates::new(40.4165, -3.70256)
                        .map_err(|_| GeocodingError::Decode)?,
                    country: Some("España".to_string()),
                    region: Some("Madrid".to_string()),
                    timezone: Some("Europe/Madrid".to_string()),
                    elevation: Some(665.0),
                    provider: "open-meteo".to_string(),
                    provider_id: Some(3_117_735),
                }])
            })
        }
    }

    fn service() -> (LocationService, Arc<FakeGateway>) {
        let gateway = Arc::new(FakeGateway::new());
        let repository =
            Arc::new(SqliteLocationRepository::in_memory().expect("in-memory database"));
        (
            LocationService::new(gateway.clone(), repository, "es"),
            gateway,
        )
    }

    #[tokio::test]
    async fn search_rejects_short_queries() {
        let (service, gateway) = service();
        let error = service.search("a").await.expect_err("query must fail");
        assert!(matches!(error, LocationError::QueryTooShort));
        assert_eq!(gateway.calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn search_caches_results() {
        let (service, gateway) = service();
        let first = service.search("madrid").await.expect("first search");
        let second = service.search("  Madrid  ").await.expect("cached search");

        assert_eq!(first, second);
        assert_eq!(gateway.calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn search_uses_the_service_language() {
        let gateway = Arc::new(FakeGateway::new());
        let repository =
            Arc::new(SqliteLocationRepository::in_memory().expect("in-memory database"));
        let service = LocationService::new(gateway.clone(), repository, "en");

        service.search("madrid").await.expect("search");
        assert_eq!(gateway.last_language().as_deref(), Some("en"));
    }

    #[tokio::test]
    async fn saving_the_same_candidate_reuses_the_row() {
        let (service, _) = service();
        let candidates = service.search("madrid").await.expect("search");
        let candidate = &candidates[0];

        let first = service.save_candidate(candidate).await.expect("first save");
        let second = service
            .save_candidate(candidate)
            .await
            .expect("second save");

        assert_eq!(first.id, second.id);
        assert_eq!(first.language.as_deref(), Some("es"));
        assert_eq!(service.list().await.expect("list").len(), 1);
    }

    #[tokio::test]
    async fn relocalizes_saved_locations_when_the_language_changes() {
        let (service, _) = service();
        let candidates = service.search("madrid").await.expect("search");
        let saved = service.save_candidate(&candidates[0]).await.expect("save");
        assert_eq!(saved.language.as_deref(), Some("es"));

        let updated = service.relocalize_all("en").await.expect("relocalize");
        assert_eq!(updated, 1);

        let refreshed = service
            .get(saved.id)
            .await
            .expect("get")
            .expect("the location is still present");
        assert_eq!(refreshed.language.as_deref(), Some("en"));
    }

    #[tokio::test]
    async fn coordinate_locations_use_a_formatted_default_name() {
        let (service, _) = service();
        let coordinates = Coordinates::new(40.7128, -74.0060).expect("valid coordinates");
        let location = service
            .add_by_coordinates(None, coordinates)
            .await
            .expect("location");

        assert_eq!(location.name, "40.7128° N, 74.0060° O");
        assert_eq!(location.source, LocationSource::Coordinates);

        let again = service
            .add_by_coordinates(Some("  "), coordinates)
            .await
            .expect("deduplicated location");
        assert_eq!(location.id, again.id);
        assert_eq!(service.list().await.expect("list").len(), 1);
    }

    #[tokio::test]
    async fn coordinate_locations_keep_a_custom_name() {
        let (service, _) = service();
        let coordinates = Coordinates::new(-33.4489, -70.6693).expect("valid coordinates");
        let location = service
            .add_by_coordinates(Some("  Santiago centro  "), coordinates)
            .await
            .expect("location");

        assert_eq!(location.name, "Santiago centro");
        assert_eq!(location.coordinates, coordinates);
    }

    #[tokio::test]
    async fn deleting_a_location_removes_it() {
        let (service, _) = service();
        let coordinates = Coordinates::new(10.0, 20.0).expect("valid coordinates");
        let location = service
            .add_by_coordinates(Some("Prueba"), coordinates)
            .await
            .expect("location");

        service.delete(location.id).await.expect("delete");
        assert!(service.get(location.id).await.expect("get").is_none());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn concurrent_coordinate_saves_reuse_a_single_row() {
        let (service, _) = service();
        let coordinates = Coordinates::new(1.5, 2.5).expect("valid coordinates");

        let (first, second) = tokio::join!(
            service.add_by_coordinates(Some("Primera"), coordinates),
            service.add_by_coordinates(Some("Segunda"), coordinates),
        );

        let first = first.expect("first save");
        let second = second.expect("second save");
        assert_eq!(first.id, second.id);
        assert_eq!(service.list().await.expect("list").len(), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn concurrent_candidate_saves_reuse_a_single_row() {
        let (service, _) = service();
        let candidate = LocationCandidate {
            name: "Madrid".to_string(),
            coordinates: Coordinates::new(40.4165, -3.70256).expect("valid coordinates"),
            country: Some("España".to_string()),
            region: Some("Madrid".to_string()),
            timezone: Some("Europe/Madrid".to_string()),
            elevation: Some(665.0),
            provider: "open-meteo".to_string(),
            provider_id: Some(3_117_735),
        };

        let (first, second) = tokio::join!(
            service.save_candidate(&candidate),
            service.save_candidate(&candidate),
        );

        let first = first.expect("first save");
        let second = second.expect("second save");
        assert_eq!(first.id, second.id);
        assert_eq!(service.list().await.expect("list").len(), 1);
    }

    #[test]
    fn cache_expires_entries() {
        let mut cache = SearchCache::new(Duration::from_secs(10), 2);
        let now = Instant::now();
        cache.insert("first".to_string(), Vec::new(), now);

        assert!(cache.get("first", now + Duration::from_secs(5)).is_some());
        assert!(cache.get("first", now + Duration::from_secs(11)).is_none());
    }

    #[test]
    fn cache_evicts_the_oldest_entry() {
        let mut cache = SearchCache::new(Duration::from_secs(60), 2);
        let now = Instant::now();
        cache.insert("first".to_string(), Vec::new(), now);
        cache.insert("second".to_string(), Vec::new(), now);
        cache.insert("third".to_string(), Vec::new(), now);

        assert!(cache.get("first", now).is_none());
        assert!(cache.get("second", now).is_some());
        assert!(cache.get("third", now).is_some());
    }
}
