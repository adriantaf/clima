//! Display units and formats for the forecast.
//!
//! Forecast data is always stored in the metric units returned by Open-Meteo.
//! Conversion happens only when values are rendered, so switching the preferred
//! system never invalidates the cache.

use gtk::gio;
use gtk::gio::prelude::*;

use crate::infrastructure::settings::Settings;

/// Unit system selected by the user.
///
/// It controls wind, precipitation and visibility. Temperature has its own
/// preference so it can be shown in kelvin without changing the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Units {
    #[default]
    Metric,
    Imperial,
}

impl Units {
    /// Reads the value persisted in GSettings.
    pub fn from_setting(value: &str) -> Self {
        match value {
            "imperial" => Self::Imperial,
            _ => Self::Metric,
        }
    }

    /// Value written back to GSettings.
    pub fn setting_value(self) -> &'static str {
        match self {
            Self::Metric => "metric",
            Self::Imperial => "imperial",
        }
    }

    /// Converts a wind speed in km/h to the display unit.
    pub fn wind(self, kilometers_per_hour: f64) -> f64 {
        match self {
            Self::Metric => kilometers_per_hour,
            Self::Imperial => kilometers_per_hour * 0.621_371,
        }
    }

    pub fn wind_unit(self) -> &'static str {
        match self {
            Self::Metric => "km/h",
            Self::Imperial => "mph",
        }
    }

    /// A rounded wind speed with its unit, e.g. `18 km/h`.
    pub fn wind_text(self, kilometers_per_hour: f64) -> String {
        format!("{:.0} {}", self.wind(kilometers_per_hour), self.wind_unit())
    }

    /// Converts a precipitation amount in millimetres to the display unit.
    pub fn precipitation(self, millimetres: f64) -> f64 {
        match self {
            Self::Metric => millimetres,
            Self::Imperial => millimetres / 25.4,
        }
    }

    /// A precipitation amount with a sensible precision for its unit.
    pub fn precipitation_text(self, millimetres: f64) -> String {
        match self {
            Self::Metric => format!("{millimetres:.1} mm"),
            Self::Imperial => format!("{:.2} in", self.precipitation(millimetres)),
        }
    }

    /// Converts a visibility distance in kilometres to the display unit.
    pub fn visibility(self, kilometres: f64) -> f64 {
        match self {
            Self::Metric => kilometres,
            Self::Imperial => kilometres * 0.621_371,
        }
    }

    /// A visibility value with its unit.
    pub fn visibility_text(self, kilometres: f64) -> String {
        match self {
            Self::Metric => format!("{kilometres:.0} km"),
            Self::Imperial => format!("{:.1} mi", self.visibility(kilometres)),
        }
    }
}

/// Temperature unit selected by the user.
///
/// `System` follows [`Units`]; the other variants override it independently.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TemperatureUnit {
    #[default]
    System,
    Celsius,
    Fahrenheit,
    Kelvin,
}

impl TemperatureUnit {
    pub fn from_setting(value: &str) -> Self {
        match value {
            "celsius" => Self::Celsius,
            "fahrenheit" => Self::Fahrenheit,
            "kelvin" => Self::Kelvin,
            _ => Self::System,
        }
    }

    pub fn setting_value(self) -> &'static str {
        match self {
            Self::System => "auto",
            Self::Celsius => "celsius",
            Self::Fahrenheit => "fahrenheit",
            Self::Kelvin => "kelvin",
        }
    }

    fn resolved(self, units: Units) -> Self {
        match self {
            Self::System => match units {
                Units::Metric => Self::Celsius,
                Units::Imperial => Self::Fahrenheit,
            },
            explicit => explicit,
        }
    }
}

/// Preferred atmospheric pressure format.
///
/// Open-Meteo reports pressure in hectopascals, so every variant converts from
/// that value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PressureUnit {
    #[default]
    Atmospheres,
    Hectopascals,
    Kilopascals,
    Pascals,
}

impl PressureUnit {
    pub fn from_setting(value: &str) -> Self {
        match value {
            "hpa" => Self::Hectopascals,
            "kpa" => Self::Kilopascals,
            "pa" => Self::Pascals,
            _ => Self::Atmospheres,
        }
    }

    pub fn setting_value(self) -> &'static str {
        match self {
            Self::Atmospheres => "atm",
            Self::Hectopascals => "hpa",
            Self::Kilopascals => "kpa",
            Self::Pascals => "pa",
        }
    }

    /// Formats a pressure value given in hectopascals.
    pub fn text(self, hectopascals: f64) -> String {
        match self {
            Self::Atmospheres => format!("{:.3} atm", hectopascals / 1013.25),
            Self::Hectopascals => format!("{hectopascals:.0} hPa"),
            Self::Kilopascals => format!("{:.1} kPa", hectopascals / 10.0),
            Self::Pascals => format!("{:.0} Pa", hectopascals * 100.0),
        }
    }
}

/// Clock format selected by the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimeFormat {
    #[default]
    System,
    TwentyFour,
    Twelve,
}

impl TimeFormat {
    pub fn from_setting(value: &str) -> Self {
        match value {
            "24h" => Self::TwentyFour,
            "12h" => Self::Twelve,
            _ => Self::System,
        }
    }

    pub fn setting_value(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::TwentyFour => "24h",
            Self::Twelve => "12h",
        }
    }

    /// Turns the system preference into a concrete format once, so drawing code
    /// does not query GSettings on every frame.
    pub fn resolved(self) -> Self {
        match self {
            Self::System if system_uses_twelve_hours() => Self::Twelve,
            Self::System => Self::TwentyFour,
            explicit => explicit,
        }
    }

    /// Formats an ISO-like timestamp such as `2026-11-12T18:05`.
    ///
    /// Values that do not contain a valid time are returned unchanged.
    pub fn format(self, value: &str) -> String {
        if matches!(self.resolved(), Self::Twelve) {
            let hour = value.get(11..13).and_then(|part| part.parse::<u32>().ok());
            let minute = value.get(14..16).and_then(|part| part.parse::<u32>().ok());
            let (Some(hour), Some(minute)) = (hour, minute) else {
                return value.to_string();
            };
            if hour > 23 || minute > 59 {
                return value.to_string();
            }

            let suffix = if hour < 12 { "AM" } else { "PM" };
            let hour = match hour % 12 {
                0 => 12,
                other => other,
            };
            format!("{hour}:{minute:02} {suffix}")
        } else {
            value
                .get(11..16)
                .map(str::to_string)
                .unwrap_or_else(|| value.to_string())
        }
    }
}

/// Everything needed to render a forecast with the user's formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayOptions {
    pub units: Units,
    pub temperature: TemperatureUnit,
    pub pressure: PressureUnit,
    /// Always a concrete format; `System` is resolved when the options are built.
    pub time: TimeFormat,
}

impl Default for DisplayOptions {
    fn default() -> Self {
        Self {
            units: Units::Metric,
            temperature: TemperatureUnit::System,
            pressure: PressureUnit::Atmospheres,
            time: TimeFormat::TwentyFour,
        }
    }
}

impl DisplayOptions {
    pub fn from_settings(settings: &Settings) -> Self {
        Self {
            units: Units::from_setting(&settings.units()),
            temperature: TemperatureUnit::from_setting(&settings.temperature_unit()),
            pressure: PressureUnit::from_setting(&settings.pressure_unit()),
            time: TimeFormat::from_setting(&settings.time_format()).resolved(),
        }
    }

    fn resolved_temperature(self) -> TemperatureUnit {
        self.temperature.resolved(self.units)
    }

    /// Converts a temperature in degrees Celsius to the display unit.
    pub fn temperature(self, celsius: f64) -> f64 {
        match self.resolved_temperature() {
            TemperatureUnit::Fahrenheit => celsius * 9.0 / 5.0 + 32.0,
            TemperatureUnit::Kelvin => celsius + 273.15,
            TemperatureUnit::Celsius | TemperatureUnit::System => celsius,
        }
    }

    /// Suffix for the current temperature, e.g. `°C` or `K`.
    pub fn temperature_suffix(self) -> &'static str {
        match self.resolved_temperature() {
            TemperatureUnit::Fahrenheit => "°F",
            TemperatureUnit::Kelvin => "K",
            TemperatureUnit::Celsius | TemperatureUnit::System => "°C",
        }
    }

    /// A rounded temperature with its symbol, e.g. `16°` or `289 K`.
    pub fn temperature_text(self, celsius: f64) -> String {
        match self.resolved_temperature() {
            TemperatureUnit::Kelvin => format!("{:.0} K", celsius + 273.15),
            _ => format!("{:.0}°", self.temperature(celsius)),
        }
    }

    /// Compact temperature for chart axes, e.g. `16°` or `289K`.
    pub fn temperature_axis_text(self, celsius: f64) -> String {
        match self.resolved_temperature() {
            TemperatureUnit::Kelvin => format!("{:.0}K", celsius + 273.15),
            _ => format!("{:.0}°", self.temperature(celsius)),
        }
    }

    pub fn pressure_text(self, hectopascals: f64) -> String {
        self.pressure.text(hectopascals)
    }

    pub fn format_time(self, value: &str) -> String {
        self.time.format(value)
    }
}

/// Reads the GNOME clock preference without panicking when the schema is not
/// installed (for example in a minimal test environment).
fn system_uses_twelve_hours() -> bool {
    let Some(source) = gio::SettingsSchemaSource::default() else {
        return false;
    };
    let Some(schema) = source.lookup("org.gnome.desktop.interface", true) else {
        return false;
    };
    if !schema.has_key("clock-format") {
        return false;
    }

    let settings = gio::Settings::new_full(&schema, None::<&gio::SettingsBackend>, None);
    settings.string("clock-format") == "12h"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip() {
        assert_eq!(Units::from_setting("metric"), Units::Metric);
        assert_eq!(Units::from_setting("imperial"), Units::Imperial);
        assert_eq!(Units::from_setting("anything"), Units::Metric);
        assert_eq!(Units::Imperial.setting_value(), "imperial");

        assert_eq!(
            TemperatureUnit::from_setting("celsius"),
            TemperatureUnit::Celsius
        );
        assert_eq!(
            TemperatureUnit::from_setting("fahrenheit"),
            TemperatureUnit::Fahrenheit
        );
        assert_eq!(
            TemperatureUnit::from_setting("kelvin"),
            TemperatureUnit::Kelvin
        );
        assert_eq!(
            TemperatureUnit::from_setting("anything"),
            TemperatureUnit::System
        );
        assert_eq!(TemperatureUnit::Kelvin.setting_value(), "kelvin");

        assert_eq!(PressureUnit::from_setting("atm"), PressureUnit::Atmospheres);
        assert_eq!(
            PressureUnit::from_setting("hpa"),
            PressureUnit::Hectopascals
        );
        assert_eq!(PressureUnit::from_setting("kpa"), PressureUnit::Kilopascals);
        assert_eq!(PressureUnit::from_setting("pa"), PressureUnit::Pascals);
        assert_eq!(
            PressureUnit::from_setting("anything"),
            PressureUnit::Atmospheres
        );
        assert_eq!(PressureUnit::Pascals.setting_value(), "pa");

        assert_eq!(TimeFormat::from_setting("24h"), TimeFormat::TwentyFour);
        assert_eq!(TimeFormat::from_setting("12h"), TimeFormat::Twelve);
        assert_eq!(TimeFormat::from_setting("anything"), TimeFormat::System);
        assert_eq!(TimeFormat::Twelve.setting_value(), "12h");
    }

    #[test]
    fn temperatures_convert_to_fahrenheit_and_kelvin() {
        let metric = DisplayOptions::default();
        assert_eq!(metric.temperature(16.0), 16.0);
        assert_eq!(metric.temperature_text(16.4), "16°");

        let imperial = DisplayOptions {
            units: Units::Imperial,
            ..DisplayOptions::default()
        };
        assert!((imperial.temperature(0.0) - 32.0).abs() < f64::EPSILON);
        assert!((imperial.temperature(100.0) - 212.0).abs() < f64::EPSILON);
        assert_eq!(imperial.temperature_text(20.0), "68°");

        let kelvin = DisplayOptions {
            temperature: TemperatureUnit::Kelvin,
            ..DisplayOptions::default()
        };
        assert!((kelvin.temperature(0.0) - 273.15).abs() < 0.001);
        assert_eq!(kelvin.temperature_text(16.0), "289 K");
        assert_eq!(kelvin.temperature_axis_text(16.0), "289K");
        assert_eq!(kelvin.temperature_suffix(), "K");
    }

    #[test]
    fn temperature_override_ignores_the_unit_system() {
        let options = DisplayOptions {
            units: Units::Imperial,
            temperature: TemperatureUnit::Celsius,
            ..DisplayOptions::default()
        };
        assert_eq!(options.temperature(20.0), 20.0);
        assert_eq!(options.temperature_suffix(), "°C");
    }

    #[test]
    fn wind_and_visibility_convert() {
        assert!((Units::Imperial.wind(100.0) - 62.1371).abs() < 0.001);
        assert_eq!(Units::Metric.wind_text(18.0), "18 km/h");
        assert_eq!(Units::Imperial.wind_text(100.0), "62 mph");

        assert!((Units::Imperial.visibility(10.0) - 6.213_71).abs() < 0.001);
        assert_eq!(Units::Metric.visibility_text(23.4), "23 km");
        assert_eq!(Units::Imperial.visibility_text(10.0), "6.2 mi");
    }

    #[test]
    fn precipitation_uses_unit_specific_precision() {
        assert_eq!(Units::Metric.precipitation_text(2.54), "2.5 mm");
        assert_eq!(Units::Imperial.precipitation_text(25.4), "1.00 in");
        assert!((Units::Imperial.precipitation(25.4) - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn pressure_supports_the_four_common_formats() {
        assert_eq!(PressureUnit::Atmospheres.text(1013.25), "1.000 atm");
        assert_eq!(PressureUnit::Hectopascals.text(1013.25), "1013 hPa");
        assert_eq!(PressureUnit::Kilopascals.text(1013.25), "101.3 kPa");
        assert_eq!(PressureUnit::Pascals.text(1013.25), "101325 Pa");
        assert_eq!(PressureUnit::default(), PressureUnit::Atmospheres);
    }

    #[test]
    fn clock_formats_handle_midnight_and_noon() {
        assert_eq!(TimeFormat::TwentyFour.format("2026-11-12T18:05"), "18:05");
        assert_eq!(TimeFormat::Twelve.format("2026-11-12T18:05"), "6:05 PM");
        assert_eq!(TimeFormat::Twelve.format("2026-11-12T00:05"), "12:05 AM");
        assert_eq!(TimeFormat::Twelve.format("2026-11-12T12:00"), "12:00 PM");
        assert_eq!(TimeFormat::TwentyFour.format("07:30"), "07:30");
        assert_eq!(TimeFormat::Twelve.format("07:30"), "07:30");
    }
}
