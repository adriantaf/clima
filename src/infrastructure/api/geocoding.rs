use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use reqwest::StatusCode;
use serde::Deserialize;

use crate::core::config;
use crate::domain::location::{Coordinates, LocationCandidate};
use crate::i18n::t;

pub const PROVIDER: &str = "open-meteo";

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Query sent to a geocoding provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchQuery {
    pub text: String,
    pub language: String,
    pub count: u8,
}

impl SearchQuery {
    pub fn new(text: impl Into<String>, language: impl Into<String>, count: u8) -> Self {
        Self {
            text: text.into(),
            language: language.into(),
            count,
        }
    }
}

/// Provider-independent geocoding interface.
pub trait GeocodingGateway: Send + Sync {
    fn search<'a>(
        &'a self,
        query: SearchQuery,
    ) -> BoxFuture<'a, Result<Vec<LocationCandidate>, GeocodingError>>;
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GeocodingError {
    #[error("the geocoding service could not be reached")]
    Network,
    #[error("the geocoding request timed out")]
    Timeout,
    #[error("the geocoding service rate limit was reached")]
    RateLimited,
    #[error("invalid geocoding request: {0}")]
    BadRequest(String),
    #[error("the geocoding service failed with status {0}")]
    Server(u16),
    #[error("the geocoding response could not be decoded")]
    Decode,
}

impl GeocodingError {
    /// A short, user-facing explanation in Spanish.
    pub fn user_message(&self) -> &'static str {
        match self {
            Self::Network => t("locations.error.connect_search"),
            Self::Timeout => t("locations.error.search_timeout"),
            Self::RateLimited => t("locations.error.rate_limited"),
            Self::BadRequest(_) => t("locations.error.search_invalid"),
            Self::Server(_) => t("locations.error.search_unavailable"),
            Self::Decode => t("locations.error.search_decode"),
        }
    }
}

/// Open-Meteo geocoding client.
pub struct OpenMeteoGeocoding {
    http: reqwest::Client,
    base_url: String,
}

impl OpenMeteoGeocoding {
    pub fn new() -> Result<Self, GeocodingError> {
        let http = reqwest::Client::builder()
            .timeout(config::GEOCODING_TIMEOUT)
            .connect_timeout(Duration::from_secs(5))
            .user_agent(concat!("clima/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|error| {
                tracing::warn!(%error, "could not build the geocoding HTTP client");
                GeocodingError::Network
            })?;

        Ok(Self {
            http,
            base_url: config::GEOCODING_BASE_URL.to_string(),
        })
    }

    /// Executes a search request. Kept separate from the trait so it can be
    /// exercised directly by integration tests without boxing.
    pub async fn search_results(
        &self,
        query: &SearchQuery,
    ) -> Result<Vec<LocationCandidate>, GeocodingError> {
        let count = query.count.to_string();
        let response = self
            .http
            .get(&self.base_url)
            .query(&[
                ("name", query.text.as_str()),
                ("count", count.as_str()),
                ("language", query.language.as_str()),
                ("format", "json"),
            ])
            .send()
            .await
            .map_err(|error| map_request_error(&error))?;

        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|error| map_request_error(&error))?;

        parse_response(status, &body)
    }
}

impl GeocodingGateway for OpenMeteoGeocoding {
    fn search<'a>(
        &'a self,
        query: SearchQuery,
    ) -> BoxFuture<'a, Result<Vec<LocationCandidate>, GeocodingError>> {
        Box::pin(async move { self.search_results(&query).await })
    }
}

fn map_request_error(error: &reqwest::Error) -> GeocodingError {
    if error.is_timeout() {
        GeocodingError::Timeout
    } else {
        tracing::debug!(%error, "geocoding request failed");
        GeocodingError::Network
    }
}

fn parse_response(
    status: StatusCode,
    body: &str,
) -> Result<Vec<LocationCandidate>, GeocodingError> {
    if status == StatusCode::TOO_MANY_REQUESTS {
        return Err(GeocodingError::RateLimited);
    }

    if status.is_server_error() {
        return Err(GeocodingError::Server(status.as_u16()));
    }

    if status.is_client_error() {
        if let Ok(response) = serde_json::from_str::<GeocodingResponse>(body) {
            if let Some(reason) = response.reason {
                return Err(GeocodingError::BadRequest(reason));
            }
        }
        return Err(GeocodingError::BadRequest(format!(
            "HTTP status {}",
            status.as_u16()
        )));
    }

    let response: GeocodingResponse = serde_json::from_str(body).map_err(|error| {
        tracing::debug!(%error, "could not decode the geocoding response");
        GeocodingError::Decode
    })?;

    if response.error == Some(true) {
        return Err(GeocodingError::BadRequest(
            response
                .reason
                .unwrap_or_else(|| "invalid request".to_string()),
        ));
    }

    Ok(map_results(response.results.unwrap_or_default()))
}

fn map_results(results: Vec<GeocodingResult>) -> Vec<LocationCandidate> {
    results
        .into_iter()
        .filter_map(|result| {
            let name = non_empty(result.name)?;
            let coordinates = Coordinates::new(result.latitude?, result.longitude?).ok()?;
            Some(LocationCandidate {
                name,
                coordinates,
                country: non_empty(result.country),
                region: non_empty(result.admin1),
                timezone: non_empty(result.timezone),
                elevation: result.elevation.filter(|value| value.is_finite()),
                provider: PROVIDER.to_string(),
                provider_id: result.id.filter(|id| *id > 0),
            })
        })
        .collect()
}

fn non_empty(value: Option<String>) -> Option<String> {
    value.and_then(|value| {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

#[derive(Debug, Deserialize)]
struct GeocodingResponse {
    #[serde(default)]
    results: Option<Vec<GeocodingResult>>,
    #[serde(default)]
    error: Option<bool>,
    #[serde(default)]
    reason: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GeocodingResult {
    id: Option<i64>,
    name: Option<String>,
    latitude: Option<f64>,
    longitude: Option<f64>,
    elevation: Option<f64>,
    timezone: Option<String>,
    country: Option<String>,
    admin1: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = r#"{
        "results": [
            {
                "id": 3117735,
                "name": "Madrid",
                "latitude": 40.4165,
                "longitude": -3.70256,
                "elevation": 665.0,
                "timezone": "Europe/Madrid",
                "country": "España",
                "admin1": "Madrid"
            },
            {
                "id": 0,
                "name": "  ",
                "latitude": 0.0,
                "longitude": 0.0
            },
            {
                "id": 9,
                "name": "Fuera de rango",
                "latitude": 120.0,
                "longitude": 10.0
            }
        ]
    }"#;

    #[test]
    fn parses_and_filters_results() {
        let results = parse_response(StatusCode::OK, FIXTURE).expect("fixture should parse");
        assert_eq!(results.len(), 1);

        let madrid = &results[0];
        assert_eq!(madrid.name, "Madrid");
        assert_eq!(madrid.provider, PROVIDER);
        assert_eq!(madrid.provider_id, Some(3_117_735));
        assert_eq!(madrid.region.as_deref(), Some("Madrid"));
        assert_eq!(madrid.country.as_deref(), Some("España"));
        assert_eq!(madrid.timezone.as_deref(), Some("Europe/Madrid"));
        assert_eq!(madrid.coordinates.latitude(), 40.4165);
        assert_eq!(madrid.coordinates.longitude(), -3.70256);
    }

    #[test]
    fn missing_results_is_an_empty_list() {
        let results = parse_response(StatusCode::OK, "{}").expect("empty response should parse");
        assert!(results.is_empty());
    }

    #[test]
    fn empty_strings_become_none() {
        let body = r#"{
            "results": [{
                "id": 1,
                "name": "Lugar",
                "latitude": 1.0,
                "longitude": 2.0,
                "country": "",
                "admin1": "   ",
                "timezone": ""
            }]
        }"#;
        let results = parse_response(StatusCode::OK, body).expect("response should parse");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].country, None);
        assert_eq!(results[0].region, None);
        assert_eq!(results[0].timezone, None);
    }

    #[test]
    fn maps_rate_limits_and_server_errors() {
        assert_eq!(
            parse_response(StatusCode::TOO_MANY_REQUESTS, "{}"),
            Err(GeocodingError::RateLimited)
        );
        assert_eq!(
            parse_response(StatusCode::BAD_GATEWAY, "{}"),
            Err(GeocodingError::Server(502))
        );
    }

    #[test]
    fn maps_bad_requests_with_reason() {
        let body = r#"{"error": true, "reason": "Parameter count must be between 1 and 100."}"#;
        assert_eq!(
            parse_response(StatusCode::BAD_REQUEST, body),
            Err(GeocodingError::BadRequest(
                "Parameter count must be between 1 and 100.".to_string()
            ))
        );
    }

    #[test]
    fn invalid_json_is_a_decode_error() {
        assert_eq!(
            parse_response(StatusCode::OK, "not json"),
            Err(GeocodingError::Decode)
        );
    }

    #[test]
    fn user_messages_are_present_for_every_error() {
        let errors = [
            GeocodingError::Network,
            GeocodingError::Timeout,
            GeocodingError::RateLimited,
            GeocodingError::BadRequest("x".to_string()),
            GeocodingError::Server(500),
            GeocodingError::Decode,
        ];
        for error in errors {
            assert!(!error.user_message().is_empty());
        }
    }
}
