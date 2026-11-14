use gtk::gio;
use gtk::gio::prelude::*;

use crate::core::config;
use crate::i18n::t;

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("no GSettings schema source is available")]
    Unavailable,
    #[error("the application GSettings schema is not installed")]
    MissingSchema,
    #[error("the setting could not be written")]
    WriteFailed,
}

impl SettingsError {
    /// A short, user-facing explanation in Spanish.
    pub fn user_message(&self) -> String {
        match self {
            Self::Unavailable | Self::MissingSchema => t("locations.error.settings").to_string(),
            Self::WriteFailed => t("locations.error.save_preference").to_string(),
        }
    }
}

/// Thin wrapper around the application GSettings.
#[derive(Clone)]
pub struct Settings {
    settings: gio::Settings,
}

impl Settings {
    pub fn new() -> Result<Self, SettingsError> {
        let source = gio::SettingsSchemaSource::default().ok_or(SettingsError::Unavailable)?;
        source
            .lookup(config::APP_ID, true)
            .ok_or(SettingsError::MissingSchema)?;

        Ok(Self {
            settings: gio::Settings::new(config::APP_ID),
        })
    }

    pub fn active_location_id(&self) -> Option<i64> {
        let id = self.settings.int64("active-location-id");
        (id >= 0).then_some(id)
    }

    pub fn set_active_location_id(&self, id: Option<i64>) -> Result<(), SettingsError> {
        self.settings
            .set_int64("active-location-id", id.unwrap_or(-1))
            .map_err(|error| {
                tracing::warn!(%error, "could not persist the active location");
                SettingsError::WriteFailed
            })
    }

    /// Preferred unit system, stored as `metric` or `imperial`.
    pub fn units(&self) -> String {
        self.settings.string("units").to_string()
    }

    pub fn set_units(&self, units: &str) -> Result<(), SettingsError> {
        self.settings.set_string("units", units).map_err(|error| {
            tracing::warn!(%error, "could not persist the unit system");
            SettingsError::WriteFailed
        })
    }

    /// Minutes between automatic refreshes, or zero when disabled.
    pub fn refresh_minutes(&self) -> i32 {
        self.settings.int("refresh-minutes").clamp(0, 180)
    }

    pub fn set_refresh_minutes(&self, minutes: i32) -> Result<(), SettingsError> {
        self.settings
            .set_int("refresh-minutes", minutes.clamp(0, 180))
            .map_err(|error| {
                tracing::warn!(%error, "could not persist the refresh interval");
                SettingsError::WriteFailed
            })
    }

    /// Preferred atmospheric pressure format, stored as a choice key.
    pub fn pressure_unit(&self) -> String {
        self.settings.string("pressure-unit").to_string()
    }

    pub fn set_pressure_unit(&self, unit: &str) -> Result<(), SettingsError> {
        self.settings
            .set_string("pressure-unit", unit)
            .map_err(|error| {
                tracing::warn!(%error, "could not persist the pressure format");
                SettingsError::WriteFailed
            })
    }

    /// Preferred temperature unit, stored as a choice key.
    pub fn temperature_unit(&self) -> String {
        self.settings.string("temperature-unit").to_string()
    }

    pub fn set_temperature_unit(&self, unit: &str) -> Result<(), SettingsError> {
        self.settings
            .set_string("temperature-unit", unit)
            .map_err(|error| {
                tracing::warn!(%error, "could not persist the temperature unit");
                SettingsError::WriteFailed
            })
    }

    /// Preferred interface language, stored as a choice key.
    pub fn language(&self) -> String {
        self.settings.string("language").to_string()
    }

    pub fn set_language(&self, language: &str) -> Result<(), SettingsError> {
        self.settings
            .set_string("language", language)
            .map_err(|error| {
                tracing::warn!(%error, "could not persist the language");
                SettingsError::WriteFailed
            })
    }

    /// Clock format: `system`, `24h` or `12h`.
    pub fn time_format(&self) -> String {
        self.settings.string("time-format").to_string()
    }

    pub fn set_time_format(&self, format: &str) -> Result<(), SettingsError> {
        self.settings
            .set_string("time-format", format)
            .map_err(|error| {
                tracing::warn!(%error, "could not persist the clock format");
                SettingsError::WriteFailed
            })
    }
}
