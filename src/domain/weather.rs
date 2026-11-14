/// Weather domain models and Open-Meteo weather-code mappings.
///
/// The models are provider-independent. The Open-Meteo client maps its raw
/// response into these types before they reach the application layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WeatherCode {
    ClearSky,
    MainlyClear,
    PartlyCloudy,
    Overcast,
    Fog,
    DepositingRimeFog,
    DrizzleLight,
    DrizzleModerate,
    DrizzleDense,
    FreezingDrizzleLight,
    FreezingDrizzleDense,
    RainSlight,
    RainModerate,
    RainHeavy,
    FreezingRainLight,
    FreezingRainHeavy,
    SnowFallSlight,
    SnowFallModerate,
    SnowFallHeavy,
    SnowGrains,
    RainShowersSlight,
    RainShowersModerate,
    RainShowersViolent,
    SnowShowersSlight,
    SnowShowersHeavy,
    ThunderstormSlightOrModerate,
    ThunderstormWithSlightHail,
    ThunderstormWithHeavyHail,
    Unknown(i32),
}

impl WeatherCode {
    pub fn from_code(code: i32) -> Self {
        match code {
            0 => Self::ClearSky,
            1 => Self::MainlyClear,
            2 => Self::PartlyCloudy,
            3 => Self::Overcast,
            45 => Self::Fog,
            48 => Self::DepositingRimeFog,
            51 => Self::DrizzleLight,
            53 => Self::DrizzleModerate,
            55 => Self::DrizzleDense,
            56 => Self::FreezingDrizzleLight,
            57 => Self::FreezingDrizzleDense,
            61 => Self::RainSlight,
            63 => Self::RainModerate,
            65 => Self::RainHeavy,
            66 => Self::FreezingRainLight,
            67 => Self::FreezingRainHeavy,
            71 => Self::SnowFallSlight,
            73 => Self::SnowFallModerate,
            75 => Self::SnowFallHeavy,
            77 => Self::SnowGrains,
            80 => Self::RainShowersSlight,
            81 => Self::RainShowersModerate,
            82 => Self::RainShowersViolent,
            85 => Self::SnowShowersSlight,
            86 => Self::SnowShowersHeavy,
            95 => Self::ThunderstormSlightOrModerate,
            96 => Self::ThunderstormWithSlightHail,
            99 => Self::ThunderstormWithHeavyHail,
            other => Self::Unknown(other),
        }
    }

    pub fn code(self) -> i32 {
        match self {
            Self::ClearSky => 0,
            Self::MainlyClear => 1,
            Self::PartlyCloudy => 2,
            Self::Overcast => 3,
            Self::Fog => 45,
            Self::DepositingRimeFog => 48,
            Self::DrizzleLight => 51,
            Self::DrizzleModerate => 53,
            Self::DrizzleDense => 55,
            Self::FreezingDrizzleLight => 56,
            Self::FreezingDrizzleDense => 57,
            Self::RainSlight => 61,
            Self::RainModerate => 63,
            Self::RainHeavy => 65,
            Self::FreezingRainLight => 66,
            Self::FreezingRainHeavy => 67,
            Self::SnowFallSlight => 71,
            Self::SnowFallModerate => 73,
            Self::SnowFallHeavy => 75,
            Self::SnowGrains => 77,
            Self::RainShowersSlight => 80,
            Self::RainShowersModerate => 81,
            Self::RainShowersViolent => 82,
            Self::SnowShowersSlight => 85,
            Self::SnowShowersHeavy => 86,
            Self::ThunderstormSlightOrModerate => 95,
            Self::ThunderstormWithSlightHail => 96,
            Self::ThunderstormWithHeavyHail => 99,
            Self::Unknown(code) => code,
        }
    }

    /// Short description in the active interface language.
    pub fn description(self, _is_day: bool) -> &'static str {
        match self {
            Self::ClearSky => t("weather.clear_sky"),
            Self::MainlyClear => t("weather.mainly_clear"),
            Self::PartlyCloudy => t("weather.partly_cloudy"),
            Self::Overcast => t("weather.overcast"),
            Self::Fog => t("weather.fog"),
            Self::DepositingRimeFog => t("weather.rime_fog"),
            Self::DrizzleLight => t("weather.drizzle_light"),
            Self::DrizzleModerate => t("weather.drizzle_moderate"),
            Self::DrizzleDense => t("weather.drizzle_dense"),
            Self::FreezingDrizzleLight => t("weather.freezing_drizzle_light"),
            Self::FreezingDrizzleDense => t("weather.freezing_drizzle_dense"),
            Self::RainSlight => t("weather.rain_light"),
            Self::RainModerate => t("weather.rain_moderate"),
            Self::RainHeavy => t("weather.rain_heavy"),
            Self::FreezingRainLight => t("weather.freezing_rain_light"),
            Self::FreezingRainHeavy => t("weather.freezing_rain_heavy"),
            Self::SnowFallSlight => t("weather.snow_light"),
            Self::SnowFallModerate => t("weather.snow_moderate"),
            Self::SnowFallHeavy => t("weather.snow_heavy"),
            Self::SnowGrains => t("weather.snow_grains"),
            Self::RainShowersSlight => t("weather.showers_light"),
            Self::RainShowersModerate => t("weather.showers_moderate"),
            Self::RainShowersViolent => t("weather.showers_violent"),
            Self::SnowShowersSlight => t("weather.snow_showers_light"),
            Self::SnowShowersHeavy => t("weather.snow_showers_heavy"),
            Self::ThunderstormSlightOrModerate => t("weather.thunderstorm"),
            Self::ThunderstormWithSlightHail => t("weather.thunderstorm_hail"),
            Self::ThunderstormWithHeavyHail => t("weather.thunderstorm_hail_heavy"),
            Self::Unknown(_) => t("weather.unknown"),
        }
    }

    /// Adwaita icon name appropriate for the condition and time of day.
    pub fn icon_name(self, is_day: bool) -> &'static str {
        match self {
            Self::ClearSky => {
                if is_day {
                    "weather-clear-symbolic"
                } else {
                    "weather-clear-night-symbolic"
                }
            }
            Self::MainlyClear => {
                if is_day {
                    "weather-few-clouds-symbolic"
                } else {
                    "weather-few-clouds-night-symbolic"
                }
            }
            Self::PartlyCloudy | Self::Overcast => "weather-overcast-symbolic",
            Self::Fog | Self::DepositingRimeFog => "weather-fog-symbolic",
            Self::DrizzleLight
            | Self::DrizzleModerate
            | Self::DrizzleDense
            | Self::FreezingDrizzleLight
            | Self::FreezingDrizzleDense => "weather-showers-scattered-symbolic",
            Self::RainSlight
            | Self::RainModerate
            | Self::RainHeavy
            | Self::FreezingRainLight
            | Self::FreezingRainHeavy
            | Self::RainShowersSlight
            | Self::RainShowersModerate
            | Self::RainShowersViolent => "weather-showers-symbolic",
            Self::SnowFallSlight
            | Self::SnowFallModerate
            | Self::SnowFallHeavy
            | Self::SnowGrains
            | Self::SnowShowersSlight
            | Self::SnowShowersHeavy => "weather-snow-symbolic",
            Self::ThunderstormSlightOrModerate
            | Self::ThunderstormWithSlightHail
            | Self::ThunderstormWithHeavyHail => "weather-storm-symbolic",
            Self::Unknown(_) => "weather-severe-alert-symbolic",
        }
    }
}

use crate::i18n::t;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CurrentWeather {
    #[serde(default)]
    pub time: String,
    pub temperature: f64,
    pub apparent_temperature: f64,
    pub relative_humidity: f64,
    pub precipitation: f64,
    pub weather_code: WeatherCode,
    pub is_day: bool,
    pub cloud_cover: f64,
    pub pressure_msl: f64,
    pub wind_speed: f64,
    /// Direction the wind comes from, in degrees, when the provider reports it.
    pub wind_direction: Option<f64>,
    pub wind_gusts: f64,
}

impl CurrentWeather {
    pub fn condition(&self) -> &'static str {
        self.weather_code.description(self.is_day)
    }

    pub fn icon_name(&self) -> &'static str {
        self.weather_code.icon_name(self.is_day)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HourlyForecast {
    pub time: String,
    pub temperature: f64,
    pub apparent_temperature: f64,
    pub relative_humidity: f64,
    pub precipitation_probability: f64,
    pub precipitation: f64,
    pub rain: f64,
    pub showers: f64,
    pub weather_code: WeatherCode,
    pub is_day: bool,
    pub uv_index: f64,
    pub wind_speed: f64,
    /// Direction the wind comes from, in degrees, when the provider reports it.
    pub wind_direction: Option<f64>,
    pub wind_gusts: f64,
    pub cloud_cover: f64,
    pub visibility: f64,
}

impl HourlyForecast {
    pub fn condition(&self) -> &'static str {
        self.weather_code.description(self.is_day)
    }

    pub fn icon_name(&self) -> &'static str {
        self.weather_code.icon_name(self.is_day)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DailyForecast {
    pub date: String,
    pub weather_code: WeatherCode,
    pub is_day_reference: bool,
    pub temperature_max: f64,
    pub temperature_min: f64,
    pub apparent_temperature_max: f64,
    pub apparent_temperature_min: f64,
    pub sunrise: String,
    pub sunset: String,
    pub uv_index_max: f64,
    pub precipitation_sum: f64,
    pub precipitation_probability_max: f64,
    pub precipitation_hours: f64,
    pub wind_speed_max: f64,
    pub wind_gusts_max: f64,
    pub wind_direction_dominant: Option<f64>,
}

impl DailyForecast {
    pub fn condition(&self) -> &'static str {
        self.weather_code.description(true)
    }

    pub fn icon_name(&self) -> &'static str {
        self.weather_code.icon_name(true)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeatherForecast {
    pub location_id: i64,
    pub timezone: String,
    pub retrieved_at: i64,
    pub current: CurrentWeather,
    pub hourly: Vec<HourlyForecast>,
    pub daily: Vec<DailyForecast>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weather_code_round_trips() {
        for code in [0, 1, 2, 3, 45, 61, 63, 65, 71, 80, 95, 99, 1234] {
            assert_eq!(WeatherCode::from_code(code).code(), code);
        }
    }

    #[test]
    fn weather_code_descriptions_are_never_empty() {
        for code in [0, 3, 45, 61, 71, 80, 95, 999] {
            assert!(!WeatherCode::from_code(code).description(true).is_empty());
        }
    }

    #[test]
    fn descriptions_follow_the_active_language() {
        crate::i18n::set_language(crate::i18n::Language::Spanish);
        assert_eq!(WeatherCode::ClearSky.description(true), "Despejado");
        assert_eq!(
            WeatherCode::PartlyCloudy.description(true),
            "Parcialmente nublado"
        );

        crate::i18n::set_language(crate::i18n::Language::English);
        assert_eq!(WeatherCode::ClearSky.description(true), "Clear");
        assert_eq!(WeatherCode::PartlyCloudy.description(true), "Partly cloudy");

        crate::i18n::set_language(crate::i18n::Language::Spanish);
    }

    #[test]
    fn icon_names_are_adwaita_symbols() {
        assert_eq!(
            WeatherCode::ClearSky.icon_name(true),
            "weather-clear-symbolic"
        );
        assert_eq!(
            WeatherCode::ClearSky.icon_name(false),
            "weather-clear-night-symbolic"
        );
    }
}
