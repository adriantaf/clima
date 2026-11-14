//! Colorful weather artwork bundled with the application.
//!
//! The icons come from Meteocons (MIT, Bas Milius) and are embedded in the
//! binary through `include_bytes!`, so they work both from a source checkout
//! and from a packaged build without installing extra data files.

use gtk::gdk;
use gtk::glib;

use crate::domain::weather::WeatherCode;

/// All bundled icons. Slugs match the filenames in `data/icons/meteocons`.
const ASSETS: &[(&str, &[u8])] = &[
    (
        "barometer",
        include_bytes!("../../data/icons/meteocons/barometer.svg"),
    ),
    (
        "clear-day",
        include_bytes!("../../data/icons/meteocons/clear-day.svg"),
    ),
    (
        "clear-night",
        include_bytes!("../../data/icons/meteocons/clear-night.svg"),
    ),
    (
        "compass",
        include_bytes!("../../data/icons/meteocons/compass.svg"),
    ),
    (
        "drizzle",
        include_bytes!("../../data/icons/meteocons/drizzle.svg"),
    ),
    (
        "dust",
        include_bytes!("../../data/icons/meteocons/dust.svg"),
    ),
    ("fog", include_bytes!("../../data/icons/meteocons/fog.svg")),
    (
        "fog-day",
        include_bytes!("../../data/icons/meteocons/fog-day.svg"),
    ),
    (
        "fog-night",
        include_bytes!("../../data/icons/meteocons/fog-night.svg"),
    ),
    (
        "hail",
        include_bytes!("../../data/icons/meteocons/hail.svg"),
    ),
    (
        "haze",
        include_bytes!("../../data/icons/meteocons/haze.svg"),
    ),
    (
        "humidity",
        include_bytes!("../../data/icons/meteocons/humidity.svg"),
    ),
    (
        "mist",
        include_bytes!("../../data/icons/meteocons/mist.svg"),
    ),
    (
        "mostly-clear-day",
        include_bytes!("../../data/icons/meteocons/mostly-clear-day.svg"),
    ),
    (
        "mostly-clear-night",
        include_bytes!("../../data/icons/meteocons/mostly-clear-night.svg"),
    ),
    (
        "not-available",
        include_bytes!("../../data/icons/meteocons/not-available.svg"),
    ),
    (
        "overcast",
        include_bytes!("../../data/icons/meteocons/overcast.svg"),
    ),
    (
        "partly-cloudy-day",
        include_bytes!("../../data/icons/meteocons/partly-cloudy-day.svg"),
    ),
    (
        "partly-cloudy-day-rain",
        include_bytes!("../../data/icons/meteocons/partly-cloudy-day-rain.svg"),
    ),
    (
        "partly-cloudy-day-snow",
        include_bytes!("../../data/icons/meteocons/partly-cloudy-day-snow.svg"),
    ),
    (
        "partly-cloudy-night",
        include_bytes!("../../data/icons/meteocons/partly-cloudy-night.svg"),
    ),
    (
        "partly-cloudy-night-rain",
        include_bytes!("../../data/icons/meteocons/partly-cloudy-night-rain.svg"),
    ),
    (
        "partly-cloudy-night-snow",
        include_bytes!("../../data/icons/meteocons/partly-cloudy-night-snow.svg"),
    ),
    (
        "rain",
        include_bytes!("../../data/icons/meteocons/rain.svg"),
    ),
    (
        "raindrop",
        include_bytes!("../../data/icons/meteocons/raindrop.svg"),
    ),
    (
        "sleet",
        include_bytes!("../../data/icons/meteocons/sleet.svg"),
    ),
    (
        "smoke",
        include_bytes!("../../data/icons/meteocons/smoke.svg"),
    ),
    (
        "snow",
        include_bytes!("../../data/icons/meteocons/snow.svg"),
    ),
    (
        "sunrise",
        include_bytes!("../../data/icons/meteocons/sunrise.svg"),
    ),
    (
        "sunset",
        include_bytes!("../../data/icons/meteocons/sunset.svg"),
    ),
    (
        "thermometer",
        include_bytes!("../../data/icons/meteocons/thermometer.svg"),
    ),
    (
        "thunderstorms-day-hail",
        include_bytes!("../../data/icons/meteocons/thunderstorms-day-hail.svg"),
    ),
    (
        "thunderstorms-day-rain",
        include_bytes!("../../data/icons/meteocons/thunderstorms-day-rain.svg"),
    ),
    (
        "thunderstorms-night-hail",
        include_bytes!("../../data/icons/meteocons/thunderstorms-night-hail.svg"),
    ),
    (
        "thunderstorms-night-rain",
        include_bytes!("../../data/icons/meteocons/thunderstorms-night-rain.svg"),
    ),
    (
        "uv-index",
        include_bytes!("../../data/icons/meteocons/uv-index.svg"),
    ),
    (
        "wind",
        include_bytes!("../../data/icons/meteocons/wind.svg"),
    ),
];

fn bytes_for(slug: &str) -> Option<&'static [u8]> {
    ASSETS
        .iter()
        .find(|(name, _)| *name == slug)
        .map(|(_, bytes)| *bytes)
}

/// Decodes a bundled slug into a texture.
pub fn texture(slug: &str) -> Option<gdk::Texture> {
    let bytes = bytes_for(slug)?;
    gdk::Texture::from_bytes(&glib::Bytes::from_static(bytes)).ok()
}

/// Replaces the image contents with a colorful weather icon, falling back to
/// the Adwaita symbolic icon when the artwork is unavailable.
pub fn apply_weather(image: &gtk::Image, code: WeatherCode, is_day: bool, size: i32) {
    if let Some(texture) = texture(weather_slug(code, is_day)) {
        image.set_paintable(Some(&texture));
    } else {
        image.set_icon_name(Some(code.icon_name(is_day)));
    }
    image.set_pixel_size(size);
}

/// Builds a paintable image from a bundled slug, or a symbolic icon when the
/// asset cannot be decoded. Never panics: missing artwork degrades gracefully.
pub fn symbol_image(slug: &str, size: i32, fallback: &str) -> gtk::Image {
    if let Some(bytes) = bytes_for(slug) {
        if let Ok(texture) = gdk::Texture::from_bytes(&glib::Bytes::from_static(bytes)) {
            let image = gtk::Image::from_paintable(Some(&texture));
            image.set_pixel_size(size);
            return image;
        }
    }

    let image = gtk::Image::from_icon_name(fallback);
    image.set_pixel_size(size);
    image
}

/// Colorful icon for a weather code and time of day.
pub fn weather_image(code: WeatherCode, is_day: bool, size: i32) -> gtk::Image {
    symbol_image(weather_slug(code, is_day), size, code.icon_name(is_day))
}

/// Maps a WMO weather code to the closest Meteocons artwork.
pub fn weather_slug(code: WeatherCode, is_day: bool) -> &'static str {
    match code {
        WeatherCode::ClearSky => {
            if is_day {
                "clear-day"
            } else {
                "clear-night"
            }
        }
        WeatherCode::MainlyClear => {
            if is_day {
                "mostly-clear-day"
            } else {
                "mostly-clear-night"
            }
        }
        WeatherCode::PartlyCloudy => {
            if is_day {
                "partly-cloudy-day"
            } else {
                "partly-cloudy-night"
            }
        }
        WeatherCode::Overcast => "overcast",
        WeatherCode::Fog | WeatherCode::DepositingRimeFog => {
            if is_day {
                "fog-day"
            } else {
                "fog-night"
            }
        }
        WeatherCode::DrizzleLight | WeatherCode::DrizzleModerate | WeatherCode::DrizzleDense => {
            "drizzle"
        }
        WeatherCode::FreezingDrizzleLight
        | WeatherCode::FreezingDrizzleDense
        | WeatherCode::FreezingRainLight
        | WeatherCode::FreezingRainHeavy => "sleet",
        WeatherCode::RainSlight | WeatherCode::RainModerate | WeatherCode::RainHeavy => "rain",
        WeatherCode::SnowFallSlight
        | WeatherCode::SnowFallModerate
        | WeatherCode::SnowFallHeavy
        | WeatherCode::SnowGrains => "snow",
        WeatherCode::RainShowersSlight
        | WeatherCode::RainShowersModerate
        | WeatherCode::RainShowersViolent => {
            if is_day {
                "partly-cloudy-day-rain"
            } else {
                "partly-cloudy-night-rain"
            }
        }
        WeatherCode::SnowShowersSlight | WeatherCode::SnowShowersHeavy => {
            if is_day {
                "partly-cloudy-day-snow"
            } else {
                "partly-cloudy-night-snow"
            }
        }
        WeatherCode::ThunderstormSlightOrModerate => {
            if is_day {
                "thunderstorms-day-rain"
            } else {
                "thunderstorms-night-rain"
            }
        }
        WeatherCode::ThunderstormWithSlightHail | WeatherCode::ThunderstormWithHeavyHail => {
            if is_day {
                "thunderstorms-day-hail"
            } else {
                "thunderstorms-night-hail"
            }
        }
        WeatherCode::Unknown(_) => "not-available",
    }
}

/// CSS class that selects the hero gradient for a weather family.
pub fn hero_tone(code: WeatherCode) -> &'static str {
    match code {
        WeatherCode::ClearSky | WeatherCode::MainlyClear => "tone-clear",
        WeatherCode::PartlyCloudy | WeatherCode::Overcast => "tone-cloud",
        WeatherCode::Fog | WeatherCode::DepositingRimeFog => "tone-fog",
        WeatherCode::DrizzleLight
        | WeatherCode::DrizzleModerate
        | WeatherCode::DrizzleDense
        | WeatherCode::FreezingDrizzleLight
        | WeatherCode::FreezingDrizzleDense
        | WeatherCode::RainSlight
        | WeatherCode::RainModerate
        | WeatherCode::RainHeavy
        | WeatherCode::FreezingRainLight
        | WeatherCode::FreezingRainHeavy
        | WeatherCode::RainShowersSlight
        | WeatherCode::RainShowersModerate
        | WeatherCode::RainShowersViolent => "tone-rain",
        WeatherCode::SnowFallSlight
        | WeatherCode::SnowFallModerate
        | WeatherCode::SnowFallHeavy
        | WeatherCode::SnowGrains
        | WeatherCode::SnowShowersSlight
        | WeatherCode::SnowShowersHeavy => "tone-snow",
        WeatherCode::ThunderstormSlightOrModerate
        | WeatherCode::ThunderstormWithSlightHail
        | WeatherCode::ThunderstormWithHeavyHail => "tone-storm",
        WeatherCode::Unknown(_) => "tone-cloud",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_weather_code_has_an_asset() {
        for code in [0, 1, 2, 3, 45, 51, 56, 61, 66, 71, 77, 80, 85, 95, 96, 999] {
            let weather = WeatherCode::from_code(code);
            let slug = weather_slug(weather, true);
            assert!(bytes_for(slug).is_some(), "missing asset for {slug}");
            let slug = weather_slug(weather, false);
            assert!(bytes_for(slug).is_some(), "missing asset for {slug}");
        }
    }

    #[test]
    fn day_and_night_artwork_differ_for_clear_skies() {
        assert_eq!(weather_slug(WeatherCode::ClearSky, true), "clear-day");
        assert_eq!(weather_slug(WeatherCode::ClearSky, false), "clear-night");
    }
}
