use std::future::Future;
use std::rc::Rc;
use std::sync::Arc;

use tokio::runtime::Runtime;

use crate::application::location_service::LocationService;
use crate::application::weather_service::WeatherService;
use crate::core::config;
use crate::i18n::t;
use crate::infrastructure::api::forecast::{ForecastError, OpenMeteoForecast};
use crate::infrastructure::api::geocoding::{GeocodingError, OpenMeteoGeocoding};
use crate::infrastructure::database::forecast_cache::SqliteForecastCacheRepository;
use crate::infrastructure::database::locations::{RepositoryError, SqliteLocationRepository};
use crate::infrastructure::settings::{Settings, SettingsError};
use crate::ui::async_bridge::BackgroundTask;

/// Error produced while preparing the application services.
#[derive(Debug, thiserror::Error)]
pub enum AppStateError {
    #[error("could not open the database: {0}")]
    Database(#[from] RepositoryError),
    #[error("the application settings are unavailable: {0}")]
    Settings(#[from] SettingsError),
    #[error("could not create the geocoding client: {0}")]
    Geocoding(#[from] GeocodingError),
    #[error("could not create the forecast client: {0}")]
    Forecast(#[from] ForecastError),
    #[error("could not start the async runtime: {0}")]
    Runtime(#[from] std::io::Error),
}

impl AppStateError {
    /// A short, user-facing explanation in Spanish.
    pub fn user_message(&self) -> String {
        match self {
            Self::Database(_) => t("locations.error.db").to_string(),
            Self::Settings(_) => t("locations.error.settings").to_string(),
            Self::Geocoding(_) => t("locations.error.geocode").to_string(),
            Self::Forecast(_) => t("locations.error.forecast").to_string(),
            Self::Runtime(_) => t("locations.error.task").to_string(),
        }
    }
}

/// Long-lived services shared by the windows and dialogs.
pub struct AppState {
    pub locations: Arc<LocationService>,
    pub weather: Arc<WeatherService>,
    pub settings: Settings,
    runtime: Runtime,
}

impl AppState {
    pub fn new() -> Result<Rc<Self>, AppStateError> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("clima-worker")
            .enable_all()
            .build()?;

        let settings = Settings::new()?;
        // The interface language is resolved once in `app::run`, before GTK
        // starts, so the geocoding service and libadwaita agree with it.
        let language = crate::i18n::current().setting_value().to_string();
        let gateway = OpenMeteoGeocoding::new()?;
        let repository = SqliteLocationRepository::open(&config::database_path())?;

        let locations = Arc::new(LocationService::new(
            Arc::new(gateway),
            Arc::new(repository),
            language,
        ));

        let forecast_gateway = OpenMeteoForecast::new()?;
        let forecast_cache = SqliteForecastCacheRepository::open(&config::database_path())?;
        let weather = Arc::new(WeatherService::new(
            Arc::new(forecast_gateway),
            Arc::new(forecast_cache),
        ));

        Ok(Rc::new(Self {
            locations,
            weather,
            settings,
            runtime,
        }))
    }

    /// Runs a future on the Tokio runtime and delivers the result on the GTK
    /// main context.
    pub fn spawn<F, T, C>(&self, future: F, callback: C) -> BackgroundTask
    where
        F: Future<Output = T> + Send + 'static,
        T: Send + 'static,
        C: FnOnce(T) + 'static,
    {
        BackgroundTask::spawn(self.runtime.handle(), future, callback)
    }

    /// Refreshes the provider names of saved locations in the given language.
    ///
    /// The task is detached: the preferences dialog can close while it is
    /// still running, and failures only leave the previous names in place.
    pub fn relocalize_locations(&self, language: &str) {
        let locations = Arc::clone(&self.locations);
        let language = language.to_string();
        self.runtime.spawn(async move {
            match locations.relocalize_all(&language).await {
                Ok(updated) => {
                    tracing::debug!(updated, %language, "saved locations relocalized");
                }
                Err(error) => {
                    tracing::warn!(%error, %language, "could not relocalize saved locations");
                }
            }
        });
    }
}
