use std::sync::Arc;
use std::time::Duration;

use crate::core::config;
use crate::domain::location::Location;
use crate::domain::weather::WeatherForecast;
use crate::i18n::t;
use crate::infrastructure::api::forecast::{ForecastError, ForecastGateway};
use crate::infrastructure::database::forecast_cache::{CachedForecast, ForecastCacheRepository};

/// Result of loading a forecast, including cache status for the UI.
#[derive(Debug, Clone)]
pub struct ForecastResult {
    pub forecast: WeatherForecast,
    pub from_cache: bool,
    pub stale: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum WeatherError {
    #[error("network error: {0}")]
    Network(#[from] ForecastError),
    #[error("cache error: {0}")]
    Cache(#[from] crate::infrastructure::database::locations::RepositoryError),
    #[error("serialization error: {0}")]
    Serialize(#[from] serde_json::Error),
    #[error("a background task failed")]
    TaskFailed,
}

impl WeatherError {
    pub fn user_message(&self) -> String {
        match self {
            Self::Network(error) => error.user_message().to_string(),
            Self::Cache(_) => t("locations.error.cache").to_string(),
            Self::Serialize(_) => t("locations.error.prepare").to_string(),
            Self::TaskFailed => t("locations.error.operation").to_string(),
        }
    }
}

pub struct WeatherService {
    gateway: Arc<dyn ForecastGateway>,
    cache: Arc<dyn ForecastCacheRepository>,
    ttl: Duration,
}

impl WeatherService {
    pub fn new(gateway: Arc<dyn ForecastGateway>, cache: Arc<dyn ForecastCacheRepository>) -> Self {
        Self {
            gateway,
            cache,
            ttl: config::FORECAST_CACHE_TTL,
        }
    }

    pub async fn load(&self, location: &Location) -> Result<ForecastResult, WeatherError> {
        let cached = self.cache_get(location.id).await?;
        let now = now_unix();

        if let Some(cached) = cached.as_ref() {
            if cached.expires_at > now {
                if let Ok(forecast) = serde_json::from_str(&cached.payload) {
                    return Ok(ForecastResult {
                        forecast,
                        from_cache: true,
                        stale: false,
                    });
                }
            }
        }

        match self.fetch_and_store(location).await {
            Ok(forecast) => Ok(ForecastResult {
                forecast,
                from_cache: false,
                stale: false,
            }),
            Err(error) => {
                if let Some(cached) = cached {
                    if let Ok(forecast) = serde_json::from_str(&cached.payload) {
                        return Ok(ForecastResult {
                            forecast,
                            from_cache: true,
                            stale: true,
                        });
                    }
                }
                Err(error)
            }
        }
    }

    pub async fn refresh(&self, location: &Location) -> Result<WeatherForecast, WeatherError> {
        self.fetch_and_store(location).await
    }

    pub async fn cached(&self, location_id: i64) -> Result<Option<WeatherForecast>, WeatherError> {
        let cached = self.cache_get(location_id).await?;
        Ok(cached.and_then(|entry| serde_json::from_str(&entry.payload).ok()))
    }

    async fn fetch_and_store(&self, location: &Location) -> Result<WeatherForecast, WeatherError> {
        let forecast = self
            .gateway
            .fetch(
                location.id,
                location.coordinates,
                location.timezone.as_deref(),
            )
            .await
            .map_err(WeatherError::Network)?;

        let payload = serde_json::to_string(&forecast)?;
        let now = now_unix();
        let expires = now + self.ttl.as_secs() as i64;
        let cache = Arc::clone(&self.cache);
        let location_id = location.id;
        let provider = crate::infrastructure::api::forecast::PROVIDER.to_string();
        tokio::task::spawn_blocking(move || {
            cache.upsert(location_id, &provider, now, expires, &payload)
        })
        .await
        .map_err(|_| WeatherError::TaskFailed)?
        .map_err(WeatherError::Cache)?;

        Ok(forecast)
    }

    async fn cache_get(&self, location_id: i64) -> Result<Option<CachedForecast>, WeatherError> {
        let cache = Arc::clone(&self.cache);
        tokio::task::spawn_blocking(move || cache.get(location_id))
            .await
            .map_err(|_| WeatherError::TaskFailed)?
            .map_err(WeatherError::Cache)
    }
}

fn now_unix() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::location::Coordinates;
    use crate::infrastructure::api::forecast::{ForecastError, ForecastGateway};
    use crate::infrastructure::database::forecast_cache::SqliteForecastCacheRepository;

    use std::sync::atomic::{AtomicUsize, Ordering};

    struct FakeGateway {
        calls: AtomicUsize,
    }

    impl FakeGateway {
        fn new() -> Self {
            Self {
                calls: AtomicUsize::new(0),
            }
        }
    }

    impl ForecastGateway for FakeGateway {
        fn fetch<'a>(
            &'a self,
            location_id: i64,
            _coordinates: Coordinates,
            _timezone: Option<&'a str>,
        ) -> crate::infrastructure::api::forecast::BoxFuture<
            'a,
            Result<WeatherForecast, ForecastError>,
        > {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Box::pin(async move {
                Ok(WeatherForecast {
                    location_id,
                    timezone: "UTC".to_string(),
                    retrieved_at: 1,
                    current: crate::domain::weather::CurrentWeather {
                        time: String::new(),
                        temperature: 20.0,
                        apparent_temperature: 19.0,
                        relative_humidity: 50.0,
                        precipitation: 0.0,
                        weather_code: crate::domain::weather::WeatherCode::ClearSky,
                        is_day: true,
                        cloud_cover: 0.0,
                        pressure_msl: 1013.0,
                        wind_speed: 5.0,
                        wind_direction: Some(90.0),
                        wind_gusts: 8.0,
                    },
                    hourly: Vec::new(),
                    daily: Vec::new(),
                })
            })
        }
    }

    fn service() -> (WeatherService, Arc<FakeGateway>) {
        let gateway = Arc::new(FakeGateway::new());
        let cache = Arc::new(SqliteForecastCacheRepository::in_memory().expect("cache"));
        (WeatherService::new(gateway.clone(), cache), gateway)
    }

    #[tokio::test]
    async fn caches_the_first_forecast() {
        let (service, gateway) = service();
        let location = Location {
            id: 1,
            name: "Test".to_string(),
            coordinates: Coordinates::new(0.0, 0.0).expect("coords"),
            country: None,
            region: None,
            timezone: None,
            elevation: None,
            source: crate::domain::location::LocationSource::Coordinates,
            provider: None,
            provider_id: None,
            language: None,
            is_favorite: true,
        };

        let first = service.load(&location).await.expect("first load");
        assert!(!first.from_cache);
        let second = service.load(&location).await.expect("second load");
        assert!(second.from_cache);
        assert!(!second.stale);
        assert_eq!(gateway.calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn falls_back_to_stale_cache_on_failure() {
        struct FailingGateway;

        impl ForecastGateway for FailingGateway {
            fn fetch<'a>(
                &'a self,
                _location_id: i64,
                _coordinates: Coordinates,
                _timezone: Option<&'a str>,
            ) -> crate::infrastructure::api::forecast::BoxFuture<
                'a,
                Result<WeatherForecast, ForecastError>,
            > {
                Box::pin(async { Err(ForecastError::Network) })
            }
        }

        let gateway = Arc::new(FailingGateway);
        let cache_repo = Arc::new(SqliteForecastCacheRepository::in_memory().expect("cache"));

        // Seed an expired cache entry.
        let forecast = WeatherForecast {
            location_id: 1,
            timezone: "UTC".to_string(),
            retrieved_at: 0,
            current: crate::domain::weather::CurrentWeather {
                time: String::new(),
                temperature: 10.0,
                apparent_temperature: 9.0,
                relative_humidity: 60.0,
                precipitation: 0.0,
                weather_code: crate::domain::weather::WeatherCode::ClearSky,
                is_day: true,
                cloud_cover: 0.0,
                pressure_msl: 1013.0,
                wind_speed: 3.0,
                wind_direction: None,
                wind_gusts: 4.0,
            },
            hourly: Vec::new(),
            daily: Vec::new(),
        };
        let payload = serde_json::to_string(&forecast).expect("json");
        cache_repo
            .upsert(1, "open-meteo", 0, 0, &payload)
            .expect("seed");

        let service = WeatherService::new(gateway, cache_repo);
        let location = Location {
            id: 1,
            name: "Test".to_string(),
            coordinates: Coordinates::new(0.0, 0.0).expect("coords"),
            country: None,
            region: None,
            timezone: None,
            elevation: None,
            source: crate::domain::location::LocationSource::Coordinates,
            provider: None,
            provider_id: None,
            language: None,
            is_favorite: true,
        };

        let result = service.load(&location).await.expect("stale fallback");
        assert!(result.from_cache);
        assert!(result.stale);
        assert_eq!(result.forecast.current.temperature, 10.0);
    }
}
