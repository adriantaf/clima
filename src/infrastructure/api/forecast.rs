use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use reqwest::StatusCode;
use serde::Deserialize;

use crate::domain::location::Coordinates;
use crate::domain::weather::{
    CurrentWeather, DailyForecast, HourlyForecast, WeatherCode, WeatherForecast,
};
use crate::i18n::t;

pub const PROVIDER: &str = "open-meteo";

pub const FORECAST_BASE_URL: &str = "https://api.open-meteo.com/v1/forecast";

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ForecastError {
    #[error("the forecast service could not be reached")]
    Network,
    #[error("the forecast request timed out")]
    Timeout,
    #[error("the forecast service rate limit was reached")]
    RateLimited,
    #[error("invalid forecast request: {0}")]
    BadRequest(String),
    #[error("the forecast service failed with status {0}")]
    Server(u16),
    #[error("the forecast response could not be decoded")]
    Decode,
    #[error("the forecast response is missing required data")]
    MissingData,
}

impl ForecastError {
    pub fn user_message(&self) -> &'static str {
        match self {
            Self::Network => t("locations.error.connect_forecast"),
            Self::Timeout => t("locations.error.forecast_timeout"),
            Self::RateLimited => t("locations.error.forecast_rate_limited"),
            Self::BadRequest(_) => t("locations.error.forecast_invalid"),
            Self::Server(_) => t("locations.error.forecast_unavailable"),
            Self::Decode => t("locations.error.forecast_decode"),
            Self::MissingData => t("locations.error.forecast_missing"),
        }
    }
}

pub trait ForecastGateway: Send + Sync {
    fn fetch<'a>(
        &'a self,
        location_id: i64,
        coordinates: Coordinates,
        timezone: Option<&'a str>,
    ) -> BoxFuture<'a, Result<WeatherForecast, ForecastError>>;
}

pub struct OpenMeteoForecast {
    http: reqwest::Client,
    base_url: String,
}

impl OpenMeteoForecast {
    pub fn new() -> Result<Self, ForecastError> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .connect_timeout(Duration::from_secs(5))
            .user_agent(concat!("clima/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|error| {
                tracing::warn!(%error, "could not build the forecast HTTP client");
                ForecastError::Network
            })?;

        Ok(Self {
            http,
            base_url: FORECAST_BASE_URL.to_string(),
        })
    }

    pub async fn fetch_results(
        &self,
        location_id: i64,
        coordinates: Coordinates,
        timezone: Option<&str>,
    ) -> Result<WeatherForecast, ForecastError> {
        let latitude = coordinates.latitude().to_string();
        let longitude = coordinates.longitude().to_string();
        let current = [
            "temperature_2m",
            "relative_humidity_2m",
            "apparent_temperature",
            "is_day",
            "precipitation",
            "weather_code",
            "cloud_cover",
            "pressure_msl",
            "wind_speed_10m",
            "wind_direction_10m",
            "wind_gusts_10m",
        ]
        .join(",");
        let hourly = [
            "temperature_2m",
            "relative_humidity_2m",
            "apparent_temperature",
            "precipitation_probability",
            "precipitation",
            "rain",
            "showers",
            "weather_code",
            "uv_index",
            "wind_speed_10m",
            "wind_direction_10m",
            "wind_gusts_10m",
            "cloud_cover",
            "visibility",
        ]
        .join(",");
        let daily = [
            "weather_code",
            "temperature_2m_max",
            "temperature_2m_min",
            "apparent_temperature_max",
            "apparent_temperature_min",
            "sunrise",
            "sunset",
            "uv_index_max",
            "precipitation_sum",
            "precipitation_probability_max",
            "precipitation_hours",
            "wind_speed_10m_max",
            "wind_gusts_10m_max",
            "wind_direction_10m_dominant",
        ]
        .join(",");

        let timezone = timezone.unwrap_or("auto");

        let response = self
            .http
            .get(&self.base_url)
            .query(&[
                ("latitude", latitude.as_str()),
                ("longitude", longitude.as_str()),
                ("current", current.as_str()),
                ("hourly", hourly.as_str()),
                ("daily", daily.as_str()),
                ("timezone", timezone),
                ("forecast_days", "7"),
                ("temperature_unit", "celsius"),
                ("wind_speed_unit", "kmh"),
                ("precipitation_unit", "mm"),
            ])
            .send()
            .await
            .map_err(map_request_error)?;

        let status = response.status();
        let body = response.text().await.map_err(map_request_error)?;

        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(ForecastError::RateLimited);
        }
        if status.is_server_error() {
            return Err(ForecastError::Server(status.as_u16()));
        }
        if status.is_client_error() {
            if let Ok(response) = serde_json::from_str::<ForecastResponse>(body.as_str()) {
                if let Some(reason) = response.reason {
                    return Err(ForecastError::BadRequest(reason));
                }
            }
            return Err(ForecastError::BadRequest(format!(
                "HTTP {}",
                status.as_u16()
            )));
        }

        let response: ForecastResponse = serde_json::from_str(&body).map_err(|error| {
            tracing::debug!(%error, "could not decode the forecast response");
            ForecastError::Decode
        })?;

        if response.error == Some(true) {
            return Err(ForecastError::BadRequest(
                response
                    .reason
                    .unwrap_or_else(|| "invalid request".to_string()),
            ));
        }

        map_response(location_id, response)
    }
}

impl ForecastGateway for OpenMeteoForecast {
    fn fetch<'a>(
        &'a self,
        location_id: i64,
        coordinates: Coordinates,
        timezone: Option<&'a str>,
    ) -> BoxFuture<'a, Result<WeatherForecast, ForecastError>> {
        Box::pin(async move { self.fetch_results(location_id, coordinates, timezone).await })
    }
}

fn map_request_error(error: reqwest::Error) -> ForecastError {
    if error.is_timeout() {
        ForecastError::Timeout
    } else {
        tracing::debug!(%error, "forecast request failed");
        ForecastError::Network
    }
}

fn map_response(
    location_id: i64,
    response: ForecastResponse,
) -> Result<WeatherForecast, ForecastError> {
    let timezone = response.timezone.unwrap_or_else(|| "auto".to_string());
    let retrieved_at = chrono_free_now();

    let current_raw = response.current.ok_or(ForecastError::MissingData)?;
    let current = CurrentWeather {
        time: current_raw.time.unwrap_or_default(),
        temperature: current_raw
            .temperature_2m
            .ok_or(ForecastError::MissingData)?,
        apparent_temperature: current_raw
            .apparent_temperature
            .unwrap_or(current_raw.temperature_2m.unwrap_or(0.0)),
        relative_humidity: current_raw.relative_humidity_2m.unwrap_or(0.0),
        precipitation: current_raw.precipitation.unwrap_or(0.0),
        weather_code: WeatherCode::from_code(current_raw.weather_code.unwrap_or(0)),
        is_day: current_raw.is_day.unwrap_or(1) == 1,
        cloud_cover: current_raw.cloud_cover.unwrap_or(0.0),
        pressure_msl: current_raw.pressure_msl.unwrap_or(0.0),
        wind_speed: current_raw.wind_speed_10m.unwrap_or(0.0),
        wind_direction: current_raw.wind_direction_10m,
        wind_gusts: current_raw.wind_gusts_10m.unwrap_or(0.0),
    };

    let hourly_raw = response.hourly.ok_or(ForecastError::MissingData)?;
    let times = hourly_raw.time;
    let temperatures = hourly_raw.temperature_2m.unwrap_or_default();
    let apparent = hourly_raw.apparent_temperature.unwrap_or_default();
    let humidity = hourly_raw.relative_humidity_2m.unwrap_or_default();
    let prob = hourly_raw.precipitation_probability.unwrap_or_default();
    let precip = hourly_raw.precipitation.unwrap_or_default();
    let rain = hourly_raw.rain.unwrap_or_default();
    let showers = hourly_raw.showers.unwrap_or_default();
    let codes = hourly_raw.weather_code.unwrap_or_default();
    let uv = hourly_raw.uv_index.unwrap_or_default();
    let wind = hourly_raw.wind_speed_10m.unwrap_or_default();
    let wind_dir = hourly_raw.wind_direction_10m.unwrap_or_default();
    let gusts = hourly_raw.wind_gusts_10m.unwrap_or_default();
    let cloud = hourly_raw.cloud_cover.unwrap_or_default();
    let visibility = hourly_raw.visibility.unwrap_or_default();

    let mut hourly = Vec::with_capacity(times.len());
    for (index, time) in times.into_iter().enumerate() {
        let code = codes.get(index).copied().unwrap_or(0);
        let hour: u8 = time
            .get(11..13)
            .and_then(|value| value.parse().ok())
            .unwrap_or(12);
        let is_day = (6..20).contains(&hour);
        hourly.push(HourlyForecast {
            time,
            temperature: temperatures.get(index).copied().unwrap_or(0.0),
            apparent_temperature: apparent.get(index).copied().unwrap_or(0.0),
            relative_humidity: humidity.get(index).copied().unwrap_or(0.0),
            precipitation_probability: prob.get(index).copied().unwrap_or(0.0),
            precipitation: precip.get(index).copied().unwrap_or(0.0),
            rain: rain.get(index).copied().unwrap_or(0.0),
            showers: showers.get(index).copied().unwrap_or(0.0),
            weather_code: WeatherCode::from_code(code),
            is_day,
            uv_index: uv.get(index).copied().unwrap_or(0.0),
            wind_speed: wind.get(index).copied().unwrap_or(0.0),
            wind_direction: wind_dir.get(index).copied(),
            wind_gusts: gusts.get(index).copied().unwrap_or(0.0),
            cloud_cover: cloud.get(index).copied().unwrap_or(0.0),
            visibility: visibility.get(index).copied().unwrap_or(0.0),
        });
    }

    let daily_raw = response.daily.ok_or(ForecastError::MissingData)?;
    let dates = daily_raw.time;
    let codes = daily_raw.weather_code.unwrap_or_default();
    let tmax = daily_raw.temperature_2m_max.unwrap_or_default();
    let tmin = daily_raw.temperature_2m_min.unwrap_or_default();
    let amax = daily_raw.apparent_temperature_max.unwrap_or_default();
    let amin = daily_raw.apparent_temperature_min.unwrap_or_default();
    let sunrise = daily_raw.sunrise.unwrap_or_default();
    let sunset = daily_raw.sunset.unwrap_or_default();
    let uvmax = daily_raw.uv_index_max.unwrap_or_default();
    let psum = daily_raw.precipitation_sum.unwrap_or_default();
    let pprob = daily_raw.precipitation_probability_max.unwrap_or_default();
    let phours = daily_raw.precipitation_hours.unwrap_or_default();
    let wmax = daily_raw.wind_speed_10m_max.unwrap_or_default();
    let wgmax = daily_raw.wind_gusts_10m_max.unwrap_or_default();
    let wdir = daily_raw.wind_direction_10m_dominant.unwrap_or_default();

    let mut daily = Vec::with_capacity(dates.len());
    for (index, date) in dates.into_iter().enumerate() {
        daily.push(DailyForecast {
            date,
            weather_code: WeatherCode::from_code(codes.get(index).copied().unwrap_or(0)),
            is_day_reference: true,
            temperature_max: tmax.get(index).copied().unwrap_or(0.0),
            temperature_min: tmin.get(index).copied().unwrap_or(0.0),
            apparent_temperature_max: amax.get(index).copied().unwrap_or(0.0),
            apparent_temperature_min: amin.get(index).copied().unwrap_or(0.0),
            sunrise: sunrise.get(index).cloned().unwrap_or_default(),
            sunset: sunset.get(index).cloned().unwrap_or_default(),
            uv_index_max: uvmax.get(index).copied().unwrap_or(0.0),
            precipitation_sum: psum.get(index).copied().unwrap_or(0.0),
            precipitation_probability_max: pprob.get(index).copied().unwrap_or(0.0),
            precipitation_hours: phours.get(index).copied().unwrap_or(0.0),
            wind_speed_max: wmax.get(index).copied().unwrap_or(0.0),
            wind_gusts_max: wgmax.get(index).copied().unwrap_or(0.0),
            wind_direction_dominant: wdir.get(index).copied(),
        });
    }

    Ok(WeatherForecast {
        location_id,
        timezone,
        retrieved_at,
        current,
        hourly,
        daily,
    })
}

fn chrono_free_now() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

// ---- DTOs ----

#[derive(Debug, Deserialize)]
struct ForecastResponse {
    timezone: Option<String>,
    current: Option<CurrentDto>,
    hourly: Option<HourlyDto>,
    daily: Option<DailyDto>,
    error: Option<bool>,
    reason: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CurrentDto {
    time: Option<String>,
    #[serde(rename = "temperature_2m")]
    temperature_2m: Option<f64>,
    #[serde(rename = "relative_humidity_2m")]
    relative_humidity_2m: Option<f64>,
    #[serde(rename = "apparent_temperature")]
    apparent_temperature: Option<f64>,
    #[serde(rename = "is_day")]
    is_day: Option<i64>,
    precipitation: Option<f64>,
    #[serde(rename = "weather_code")]
    weather_code: Option<i32>,
    #[serde(rename = "cloud_cover")]
    cloud_cover: Option<f64>,
    #[serde(rename = "pressure_msl")]
    pressure_msl: Option<f64>,
    #[serde(rename = "wind_speed_10m")]
    wind_speed_10m: Option<f64>,
    #[serde(rename = "wind_direction_10m")]
    wind_direction_10m: Option<f64>,
    #[serde(rename = "wind_gusts_10m")]
    wind_gusts_10m: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct HourlyDto {
    time: Vec<String>,
    #[serde(rename = "temperature_2m")]
    temperature_2m: Option<Vec<f64>>,
    #[serde(rename = "relative_humidity_2m")]
    relative_humidity_2m: Option<Vec<f64>>,
    #[serde(rename = "apparent_temperature")]
    apparent_temperature: Option<Vec<f64>>,
    #[serde(rename = "precipitation_probability")]
    precipitation_probability: Option<Vec<f64>>,
    precipitation: Option<Vec<f64>>,
    rain: Option<Vec<f64>>,
    showers: Option<Vec<f64>>,
    #[serde(rename = "weather_code")]
    weather_code: Option<Vec<i32>>,
    #[serde(rename = "uv_index")]
    uv_index: Option<Vec<f64>>,
    #[serde(rename = "wind_speed_10m")]
    wind_speed_10m: Option<Vec<f64>>,
    #[serde(rename = "wind_direction_10m")]
    wind_direction_10m: Option<Vec<f64>>,
    #[serde(rename = "wind_gusts_10m")]
    wind_gusts_10m: Option<Vec<f64>>,
    #[serde(rename = "cloud_cover")]
    cloud_cover: Option<Vec<f64>>,
    visibility: Option<Vec<f64>>,
}

#[derive(Debug, Deserialize)]
struct DailyDto {
    time: Vec<String>,
    #[serde(rename = "weather_code")]
    weather_code: Option<Vec<i32>>,
    #[serde(rename = "temperature_2m_max")]
    temperature_2m_max: Option<Vec<f64>>,
    #[serde(rename = "temperature_2m_min")]
    temperature_2m_min: Option<Vec<f64>>,
    #[serde(rename = "apparent_temperature_max")]
    apparent_temperature_max: Option<Vec<f64>>,
    #[serde(rename = "apparent_temperature_min")]
    apparent_temperature_min: Option<Vec<f64>>,
    sunrise: Option<Vec<String>>,
    sunset: Option<Vec<String>>,
    #[serde(rename = "uv_index_max")]
    uv_index_max: Option<Vec<f64>>,
    #[serde(rename = "precipitation_sum")]
    precipitation_sum: Option<Vec<f64>>,
    #[serde(rename = "precipitation_probability_max")]
    precipitation_probability_max: Option<Vec<f64>>,
    #[serde(rename = "precipitation_hours")]
    precipitation_hours: Option<Vec<f64>>,
    #[serde(rename = "wind_speed_10m_max")]
    wind_speed_10m_max: Option<Vec<f64>>,
    #[serde(rename = "wind_gusts_10m_max")]
    wind_gusts_10m_max: Option<Vec<f64>>,
    #[serde(rename = "wind_direction_10m_dominant")]
    wind_direction_10m_dominant: Option<Vec<f64>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = r#"{
        "timezone": "Europe/Madrid",
        "current": {
            "time": "2026-11-10T10:15",
            "temperature_2m": 21.3,
            "relative_humidity_2m": 45,
            "apparent_temperature": 20.1,
            "is_day": 1,
            "precipitation": 0.0,
            "weather_code": 2,
            "cloud_cover": 25,
            "pressure_msl": 1012.4,
            "wind_speed_10m": 12.0,
            "wind_direction_10m": 210,
            "wind_gusts_10m": 18.0
        },
        "hourly": {
            "time": ["2026-11-10T10:00", "2026-11-10T11:00"],
            "temperature_2m": [21.3, 22.1],
            "apparent_temperature": [20.1, 21.0],
            "precipitation_probability": [10, 20],
            "precipitation": [0.0, 0.2],
            "rain": [0.0, 0.2],
            "showers": [0.0, 0.0],
            "weather_code": [2, 61],
            "uv_index": [3.0, 4.0],
            "wind_speed_10m": [12.0, 13.0],
            "wind_direction_10m": [210, 200],
            "wind_gusts_10m": [18.0, 19.0],
            "cloud_cover": [25, 40],
            "visibility": [10000, 9000]
        },
        "daily": {
            "time": ["2026-11-10", "2026-11-11"],
            "weather_code": [2, 61],
            "temperature_2m_max": [23.0, 20.0],
            "temperature_2m_min": [12.0, 11.0],
            "apparent_temperature_max": [22.0, 19.0],
            "apparent_temperature_min": [11.0, 10.0],
            "sunrise": ["2026-11-10T07:30", "2026-11-11T07:31"],
            "sunset": ["2026-11-10T17:45", "2026-11-11T17:44"],
            "uv_index_max": [4.0, 3.0],
            "precipitation_sum": [0.2, 5.0],
            "precipitation_probability_max": [20, 80],
            "precipitation_hours": [1, 4],
            "wind_speed_10m_max": [15.0, 22.0],
            "wind_gusts_10m_max": [25.0, 35.0],
            "wind_direction_10m_dominant": [210, 180]
        }
    }"#;

    #[test]
    fn parses_forecast_fixture() {
        let response: ForecastResponse = serde_json::from_str(FIXTURE).expect("fixture");
        let forecast = map_response(7, response).expect("mapped");
        assert_eq!(forecast.location_id, 7);
        assert_eq!(forecast.timezone, "Europe/Madrid");
        assert_eq!(forecast.current.temperature, 21.3);
        assert_eq!(forecast.current.time, "2026-11-10T10:15");
        assert_eq!(forecast.current.weather_code, WeatherCode::PartlyCloudy);
        assert_eq!(forecast.hourly.len(), 2);
        assert_eq!(forecast.hourly[1].weather_code, WeatherCode::RainSlight);
        assert_eq!(forecast.hourly[1].precipitation, 0.2);
        assert_eq!(forecast.daily.len(), 2);
        assert_eq!(forecast.daily[1].precipitation_sum, 5.0);
    }

    #[test]
    fn missing_current_is_an_error() {
        let body = r#"{"timezone":"UTC","hourly":{"time":[]},"daily":{"time":[]}}"#;
        let response: ForecastResponse = serde_json::from_str(body).expect("json");
        assert!(matches!(
            map_response(1, response),
            Err(ForecastError::MissingData)
        ));
    }

    #[test]
    fn user_messages_are_present_for_every_error() {
        let errors = [
            ForecastError::Network,
            ForecastError::Timeout,
            ForecastError::RateLimited,
            ForecastError::BadRequest("x".to_string()),
            ForecastError::Server(500),
            ForecastError::Decode,
            ForecastError::MissingData,
        ];
        for error in errors {
            assert!(!error.user_message().is_empty());
        }
    }
}
