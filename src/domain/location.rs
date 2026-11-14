use std::fmt;

use crate::i18n::t;

/// A WGS84 geographic coordinate pair.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coordinates {
    latitude: f64,
    longitude: f64,
}

/// Errors produced while validating or parsing coordinates.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CoordinateError {
    #[error("coordinates cannot be empty")]
    Empty,
    #[error("invalid coordinate format")]
    InvalidFormat,
    #[error("latitude must be between -90 and 90 degrees")]
    LatitudeOutOfRange,
    #[error("longitude must be between -180 and 180 degrees")]
    LongitudeOutOfRange,
    #[error("coordinates must be finite numbers")]
    NotFinite,
}

impl CoordinateError {
    /// A short, user-facing explanation in Spanish.
    pub fn user_message(&self) -> &'static str {
        match self {
            Self::Empty => t("locations.coords.empty"),
            Self::InvalidFormat => t("locations.coords.invalid_format"),
            Self::LatitudeOutOfRange => t("locations.coords.lat_range"),
            Self::LongitudeOutOfRange => t("locations.coords.lon_range"),
            Self::NotFinite => t("locations.coords.finite"),
        }
    }
}

impl Coordinates {
    pub fn new(latitude: f64, longitude: f64) -> Result<Self, CoordinateError> {
        if !latitude.is_finite() || !longitude.is_finite() {
            return Err(CoordinateError::NotFinite);
        }
        if !(-90.0..=90.0).contains(&latitude) {
            return Err(CoordinateError::LatitudeOutOfRange);
        }
        if !(-180.0..=180.0).contains(&longitude) {
            return Err(CoordinateError::LongitudeOutOfRange);
        }
        Ok(Self {
            latitude,
            longitude,
        })
    }

    pub fn latitude(&self) -> f64 {
        self.latitude
    }

    pub fn longitude(&self) -> f64 {
        self.longitude
    }

    /// Stable key used to detect duplicate coordinate locations.
    ///
    /// Five decimal places are roughly one metre at the equator, which keeps
    /// nearby points distinct while avoiding accidental duplicates.
    pub fn rounded_key(&self) -> (i64, i64) {
        (
            (self.latitude * 100_000.0).round() as i64,
            (self.longitude * 100_000.0).round() as i64,
        )
    }

    /// Human readable form with cardinal directions, used as a fallback name.
    pub fn to_display_string(&self) -> String {
        let latitude_direction = if self.latitude >= 0.0 {
            t("cardinal.n")
        } else {
            t("cardinal.s")
        };
        let longitude_direction = if self.longitude >= 0.0 {
            t("cardinal.e")
        } else {
            t("cardinal.w")
        };
        format!(
            "{:.4}° {}, {:.4}° {}",
            self.latitude.abs(),
            latitude_direction,
            self.longitude.abs(),
            longitude_direction
        )
    }

    /// Plain decimal pair, used as a subtitle in lists.
    pub fn to_plain_string(&self) -> String {
        format!("{:.4}, {:.4}", self.latitude, self.longitude)
    }

    /// Parses a pair of coordinates from text.
    ///
    /// Accepted examples: `40.7128, -74.0060`, `40,7128; -74,0060`,
    /// `(40.7128, -74.0060)`, `40.7128 -74.0060`.
    pub fn parse_pair(input: &str) -> Result<Self, CoordinateError> {
        let input = normalize_pair_input(input);
        if input.is_empty() {
            return Err(CoordinateError::Empty);
        }

        let bytes = input.as_bytes();
        let mut index = 0;

        let latitude = scan_number(&input, &mut index).ok_or(CoordinateError::InvalidFormat)?;
        skip_whitespace(bytes, &mut index);

        if index >= bytes.len() {
            return Err(CoordinateError::InvalidFormat);
        }

        match bytes[index] {
            b',' | b';' => index += 1,
            b'+' | b'-' => {}
            character if character.is_ascii_digit() => {}
            _ => return Err(CoordinateError::InvalidFormat),
        }

        skip_whitespace(bytes, &mut index);

        let longitude = scan_number(&input, &mut index).ok_or(CoordinateError::InvalidFormat)?;
        skip_whitespace(bytes, &mut index);

        if index != bytes.len() {
            return Err(CoordinateError::InvalidFormat);
        }

        Self::new(latitude, longitude)
    }
}

impl fmt::Display for Coordinates {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.to_display_string())
    }
}

/// Parses a single coordinate component. Decimal commas are accepted.
pub fn parse_component(input: &str) -> Result<f64, CoordinateError> {
    let normalized = normalize_component_input(input);
    if normalized.is_empty() {
        return Err(CoordinateError::Empty);
    }
    let value: f64 = normalized
        .parse()
        .map_err(|_| CoordinateError::InvalidFormat)?;
    if !value.is_finite() {
        return Err(CoordinateError::NotFinite);
    }
    Ok(value)
}

fn normalize_pair_input(input: &str) -> String {
    let normalized: String = input
        .chars()
        .map(|character| match character {
            '\u{2212}' | '\u{2013}' | '\u{2014}' => '-',
            '\u{00a0}' | '\u{202f}' => ' ',
            '°' => ' ',
            other => other,
        })
        .collect();
    normalized
        .trim()
        .trim_matches(|character| character == '(' || character == ')')
        .trim()
        .to_string()
}

fn normalize_component_input(input: &str) -> String {
    input
        .chars()
        .map(|character| match character {
            '\u{2212}' | '\u{2013}' | '\u{2014}' => '-',
            '°' => ' ',
            ',' => '.',
            other => other,
        })
        .collect::<String>()
        .trim()
        .to_string()
}

fn skip_whitespace(bytes: &[u8], index: &mut usize) {
    while *index < bytes.len() && bytes[*index].is_ascii_whitespace() {
        *index += 1;
    }
}

/// Scans a decimal number, accepting `.` or `,` as the decimal separator.
///
/// A comma is only treated as a decimal separator when it is immediately
/// followed by a digit, which keeps `40,7128, -74,0060` unambiguous.
fn scan_number(input: &str, index: &mut usize) -> Option<f64> {
    let bytes = input.as_bytes();
    let start = *index;

    if *index < bytes.len() && (bytes[*index] == b'+' || bytes[*index] == b'-') {
        *index += 1;
    }

    let digits_start = *index;
    while *index < bytes.len() && bytes[*index].is_ascii_digit() {
        *index += 1;
    }
    if *index == digits_start {
        *index = start;
        return None;
    }

    if *index < bytes.len()
        && (bytes[*index] == b'.' || bytes[*index] == b',')
        && *index + 1 < bytes.len()
        && bytes[*index + 1].is_ascii_digit()
    {
        *index += 1;
        while *index < bytes.len() && bytes[*index].is_ascii_digit() {
            *index += 1;
        }
    }

    input
        .get(start..*index)?
        .replace(',', ".")
        .parse::<f64>()
        .ok()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocationSource {
    Geocoding,
    Coordinates,
}

impl LocationSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Geocoding => "geocoding",
            Self::Coordinates => "coordinates",
        }
    }

    pub fn from_db(value: &str) -> Option<Self> {
        match value {
            "geocoding" => Some(Self::Geocoding),
            "coordinates" => Some(Self::Coordinates),
            _ => None,
        }
    }
}

/// A saved location.
#[derive(Debug, Clone, PartialEq)]
pub struct Location {
    pub id: i64,
    pub name: String,
    pub coordinates: Coordinates,
    pub country: Option<String>,
    pub region: Option<String>,
    pub timezone: Option<String>,
    pub elevation: Option<f64>,
    pub source: LocationSource,
    pub provider: Option<String>,
    pub provider_id: Option<i64>,
    /// Language used by the provider for `name`, `country` and `region`.
    pub language: Option<String>,
    pub is_favorite: bool,
}

impl Location {
    pub fn region_country(&self) -> Option<String> {
        match (self.region.as_deref(), self.country.as_deref()) {
            (Some(region), Some(country)) => Some(format!("{region}, {country}")),
            (Some(region), None) => Some(region.to_string()),
            (None, Some(country)) => Some(country.to_string()),
            (None, None) => None,
        }
    }

    pub fn subtitle(&self) -> String {
        join_location_parts(self.region_country(), self.coordinates.to_plain_string())
    }

    pub fn to_new_location(&self) -> NewLocation {
        NewLocation {
            name: self.name.clone(),
            coordinates: self.coordinates,
            country: self.country.clone(),
            region: self.region.clone(),
            timezone: self.timezone.clone(),
            elevation: self.elevation,
            source: self.source,
            provider: self.provider.clone(),
            provider_id: self.provider_id,
            language: self.language.clone(),
        }
    }
}

/// A location returned by a geocoding provider, before it is saved.
#[derive(Debug, Clone, PartialEq)]
pub struct LocationCandidate {
    pub name: String,
    pub coordinates: Coordinates,
    pub country: Option<String>,
    pub region: Option<String>,
    pub timezone: Option<String>,
    pub elevation: Option<f64>,
    pub provider: String,
    pub provider_id: Option<i64>,
}

impl LocationCandidate {
    pub fn region_country(&self) -> Option<String> {
        match (self.region.as_deref(), self.country.as_deref()) {
            (Some(region), Some(country)) => Some(format!("{region}, {country}")),
            (Some(region), None) => Some(region.to_string()),
            (None, Some(country)) => Some(country.to_string()),
            (None, None) => None,
        }
    }

    pub fn subtitle(&self) -> String {
        join_location_parts(self.region_country(), self.coordinates.to_plain_string())
    }

    pub fn to_new_location(&self) -> NewLocation {
        NewLocation {
            name: self.name.clone(),
            coordinates: self.coordinates,
            country: self.country.clone(),
            region: self.region.clone(),
            timezone: self.timezone.clone(),
            elevation: self.elevation,
            source: LocationSource::Geocoding,
            provider: Some(self.provider.clone()),
            provider_id: self.provider_id,
            language: None,
        }
    }
}

/// A location ready to be persisted.
#[derive(Debug, Clone, PartialEq)]
pub struct NewLocation {
    pub name: String,
    pub coordinates: Coordinates,
    pub country: Option<String>,
    pub region: Option<String>,
    pub timezone: Option<String>,
    pub elevation: Option<f64>,
    pub source: LocationSource,
    pub provider: Option<String>,
    pub provider_id: Option<i64>,
    /// Language used by the provider for `name`, `country` and `region`.
    pub language: Option<String>,
}

fn join_location_parts(primary: Option<String>, secondary: String) -> String {
    match primary {
        Some(primary) if !primary.is_empty() => format!("{primary} · {secondary}"),
        _ => secondary,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinates_reject_invalid_ranges() {
        assert_eq!(
            Coordinates::new(91.0, 0.0).expect_err("latitude out of range"),
            CoordinateError::LatitudeOutOfRange
        );
        assert_eq!(
            Coordinates::new(0.0, -180.5).expect_err("longitude out of range"),
            CoordinateError::LongitudeOutOfRange
        );
        assert_eq!(
            Coordinates::new(f64::NAN, 0.0).expect_err("not finite"),
            CoordinateError::NotFinite
        );
    }

    #[test]
    fn parses_common_coordinate_pairs() {
        let cases = [
            "40.7128, -74.0060",
            "40.7128,-74.0060",
            "40,7128; -74,0060",
            "  40.7128   -74.0060  ",
            "(40.7128, -74.0060)",
            "40.7128° -74.0060°",
        ];

        for case in cases {
            let coordinates = Coordinates::parse_pair(case).expect(case);
            assert!(
                (coordinates.latitude() - 40.7128).abs() < 1e-9,
                "latitude for {case:?}"
            );
            assert!(
                (coordinates.longitude() + 74.0060).abs() < 1e-9,
                "longitude for {case:?}"
            );
        }
    }

    #[test]
    fn parses_decimal_commas() {
        let coordinates = Coordinates::parse_pair("40,7128; -74,0060").expect("valid pair");
        assert!((coordinates.latitude() - 40.7128).abs() < 1e-9);
        assert!((coordinates.longitude() + 74.0060).abs() < 1e-9);
    }

    #[test]
    fn rejects_malformed_pairs() {
        for case in [
            "",
            "   ",
            "40.7128",
            "40.7128,",
            "abc, def",
            "40.7128, -74.0060 extra",
        ] {
            assert!(
                Coordinates::parse_pair(case).is_err(),
                "expected error for {case:?}"
            );
        }
    }

    #[test]
    fn formats_display_string_with_cardinal_directions() {
        crate::i18n::set_language(crate::i18n::Language::Spanish);
        let coordinates = Coordinates::new(40.7128, -74.0060).expect("valid");
        assert_eq!(coordinates.to_display_string(), "40.7128° N, 74.0060° O");

        let southern = Coordinates::new(-33.4489, 70.6693).expect("valid");
        assert_eq!(southern.to_display_string(), "33.4489° S, 70.6693° E");

        crate::i18n::set_language(crate::i18n::Language::English);
        assert_eq!(coordinates.to_display_string(), "40.7128° N, 74.0060° W");
        crate::i18n::set_language(crate::i18n::Language::Spanish);
    }

    #[test]
    fn parse_component_accepts_decimal_commas_and_minus_signs() {
        assert!((parse_component("40,7128").expect("number") - 40.7128).abs() < 1e-9);
        assert!((parse_component("−74.0060").expect("number") + 74.0060).abs() < 1e-9);
        assert_eq!(
            parse_component("  ").expect_err("empty"),
            CoordinateError::Empty
        );
        assert_eq!(
            parse_component("north").expect_err("format"),
            CoordinateError::InvalidFormat
        );
    }

    #[test]
    fn rounded_key_groups_nearby_points() {
        let first = Coordinates::new(40.7128001, -74.0060001).expect("valid");
        let second = Coordinates::new(40.7128002, -74.0060002).expect("valid");
        assert_eq!(first.rounded_key(), second.rounded_key());

        let far = Coordinates::new(40.7129, -74.0060).expect("valid");
        assert_ne!(first.rounded_key(), far.rounded_key());
    }

    #[test]
    fn location_subtitle_joins_region_country_and_coordinates() {
        let location = Location {
            id: 1,
            name: "Madrid".to_string(),
            coordinates: Coordinates::new(40.4165, -3.70256).expect("valid"),
            country: Some("España".to_string()),
            region: Some("Comunidad de Madrid".to_string()),
            timezone: None,
            elevation: None,
            source: LocationSource::Geocoding,
            provider: Some("open-meteo".to_string()),
            provider_id: Some(3_117_735),
            language: Some("es".to_string()),
            is_favorite: true,
        };

        assert_eq!(
            location.subtitle(),
            "Comunidad de Madrid, España · 40.4165, -3.7026"
        );
    }
}
