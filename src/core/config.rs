use std::env;
use std::path::PathBuf;
use std::time::Duration;

/// Provisional application identifier. The final reverse-domain namespace is
/// still pending according to the project specification.
pub const APP_ID: &str = "io.github.adriantaf.Clima";
pub const APP_NAME: &str = "Clima";

pub const GEOCODING_BASE_URL: &str = "https://geocoding-api.open-meteo.com/v1/search";
pub const GEOCODING_RESULT_COUNT: u8 = 6;
pub const GEOCODING_TIMEOUT: Duration = Duration::from_secs(10);
pub const GEOCODING_CACHE_TTL: Duration = Duration::from_secs(5 * 60);
pub const GEOCODING_CACHE_CAPACITY: usize = 50;

pub const FORECAST_CACHE_TTL: Duration = Duration::from_secs(30 * 60);

pub const SEARCH_DEBOUNCE: Duration = Duration::from_millis(350);
pub const MIN_SEARCH_CHARS: usize = 2;
pub const MAX_SEARCH_CHARS: usize = 100;

/// Directory used for persistent application data.
pub fn data_dir() -> PathBuf {
    match env::var_os("XDG_DATA_HOME") {
        Some(value) if !value.is_empty() => PathBuf::from(value),
        _ => home_dir().join(".local").join("share"),
    }
}

pub fn database_path() -> PathBuf {
    data_dir().join("clima").join("clima.db")
}

fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn database_path_lives_under_clima() {
        let path = database_path();
        assert_eq!(
            path.file_name().and_then(|name| name.to_str()),
            Some("clima.db")
        );
        assert!(path.to_string_lossy().contains("clima"));
    }
}
