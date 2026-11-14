//! Minimal internationalisation for Clima.
//!
//! Only Spanish and English are supported. The active language is resolved once
//! from the user's preference (or the system locale) and stored in a global cell
//! so every module can call [`t`] without threading a context through the whole
//! UI.

use std::cell::Cell;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    #[default]
    System,
    Spanish,
    English,
}

impl Language {
    pub fn from_setting(value: &str) -> Self {
        match value {
            "es" => Self::Spanish,
            "en" => Self::English,
            _ => Self::System,
        }
    }

    pub fn setting_value(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Spanish => "es",
            Self::English => "en",
        }
    }

    /// Resolves `System` into a concrete language using the system locale.
    pub fn resolved(self) -> Self {
        match self {
            Self::System if system_is_spanish() => Self::Spanish,
            Self::System => Self::English,
            explicit => explicit,
        }
    }
}

thread_local! {
    static CURRENT: Cell<Language> = const { Cell::new(Language::Spanish) };
}

/// Sets the active language. Call once at startup (and after a preference change
/// if live switching is ever implemented).
pub fn set_language(language: Language) {
    CURRENT.with(|cell| cell.set(language.resolved()));
}

/// Returns the active concrete language.
pub fn current() -> Language {
    CURRENT.with(|cell| cell.get())
}

pub fn is_spanish() -> bool {
    matches!(current(), Language::Spanish)
}

/// Two-letter code used by the Open-Meteo geocoding API.
pub fn language_code() -> &'static str {
    match current() {
        Language::Spanish => "es",
        _ => "en",
    }
}

/// Makes the process-wide gettext locale follow the active interface language.
///
/// Our own strings come from [`t`], but widgets provided by GTK and libadwaita
/// (the About dialog, stock tooltips and labels) are translated by gettext from
/// the process locale. Setting `LANGUAGE` before GTK initialises keeps both in
/// sync, so an English interface never shows Spanish library strings.
pub fn install_process_locale() {
    std::env::set_var("LANGUAGE", language_code());
}

/// Translates a key. Falls back to the key itself when it is unknown.
pub fn t(key: &str) -> &'static str {
    for (candidate, es, en) in TRANSLATIONS {
        if *candidate == key {
            return match current() {
                Language::Spanish => es,
                Language::English => en,
                Language::System => en,
            };
        }
    }
    // Leak is acceptable: this only happens for genuinely unknown keys and the
    // string is tiny.
    Box::leak(key.to_string().into_boxed_str())
}

fn system_is_spanish() -> bool {
    for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(value) = std::env::var(key) {
            let value = value.trim().to_ascii_lowercase();
            if value.is_empty() || value == "c" || value == "posix" {
                continue;
            }
            let code = value.split(['_', '.', '@']).next().unwrap_or_default();
            if code == "es" || code.starts_with("es") {
                return true;
            }
            // Any concrete non-Spanish locale means English.
            if !code.is_empty() {
                return false;
            }
        }
    }
    false
}
static TRANSLATIONS: &[(&str, &str, &str)] = &[
    // ---- Application / window ----
    ("app.name", "Clima", "Clima"),
    ("window.menu.preferences", "Preferencias", "Preferences"),
    ("window.menu.about", "Acerca de Clima", "About Clima"),
    ("window.menu.quit", "Salir", "Quit"),
    ("window.location.add", "Añadir ubicación", "Add location"),
    ("window.location.open", "Buscar ubicación", "Find location"),
    (
        "app.startup.error.title",
        "No se pudo iniciar Clima",
        "Could not start Clima",
    ),
    ("app.startup.error.close", "Cerrar", "Close"),
    ("window.location.preferences", "Preferencias", "Preferences"),
    // ---- Sidebar ----
    ("sidebar.title", "Ubicaciones", "Locations"),
    (
        "sidebar.empty",
        "Aún no hay ubicaciones guardadas.\nUsa + para añadir una.",
        "No saved locations yet.\nUse + to add one.",
    ),
    (
        "sidebar.footer",
        "Datos de Open-Meteo · Iconos Meteocons",
        "Open-Meteo data · Meteocons icons",
    ),
    ("sidebar.preferences", "Preferencias", "Preferences"),
    // ---- Dashboard ----
    ("dashboard.hero.feels", "Sensación {}", "Feels like {}"),
    (
        "dashboard.hero.range",
        "Máx {} · Mín {}",
        "High {} · Low {}",
    ),
    ("dashboard.hero.humidity", "Humedad", "Humidity"),
    (
        "dashboard.hero.humidity.note",
        "Humedad relativa",
        "Relative humidity",
    ),
    ("dashboard.hero.wind", "Viento", "Wind"),
    ("dashboard.hero.wind.gusts", "Rachas {}", "Gusts {}"),
    ("dashboard.hero.uv", "Índice UV", "UV index"),
    ("dashboard.hero.pressure", "Presión", "Pressure"),
    ("dashboard.hero.pressure.note", "Nivel del mar", "Sea level"),
    ("dashboard.hero.visibility", "Visibilidad", "Visibility"),
    (
        "dashboard.hero.visibility.note",
        "Distancia visible",
        "Visible distance",
    ),
    ("dashboard.hero.sun", "Sol", "Sun"),
    (
        "dashboard.hero.sun.note",
        "Amanecer · atardecer",
        "Sunrise · sunset",
    ),
    ("dashboard.status.fresh", "Actualizado ahora", "Updated now"),
    (
        "dashboard.status.cached",
        "Datos guardados en caché",
        "Cached data",
    ),
    (
        "dashboard.status.stale",
        "Datos guardados · sin conexión",
        "Saved data · offline",
    ),
    ("dashboard.hourly.title", "Previsión", "Forecast"),
    (
        "dashboard.hourly.subtitle",
        "Próximas 24 horas",
        "Next 24 hours",
    ),
    ("dashboard.hourly.tab", "Por hora", "Hourly"),
    ("dashboard.wind.tab", "Viento", "Wind"),
    (
        "dashboard.chart.title",
        "Temperatura y precipitación",
        "Temperature and precipitation",
    ),
    (
        "dashboard.chart.subtitle",
        "Evolución prevista para hoy y mañana",
        "Expected trend for today and tomorrow",
    ),
    ("dashboard.chart.legend.temp", "Temperatura", "Temperature"),
    (
        "dashboard.chart.legend.rain",
        "Precipitación",
        "Precipitation",
    ),
    ("dashboard.daily.title", "Próximos 7 días", "Next 7 days"),
    (
        "dashboard.daily.subtitle",
        "Máximas y mínimas",
        "Highs and lows",
    ),
    (
        "dashboard.footer.attribution",
        "Datos de Open-Meteo",
        "Open-Meteo data",
    ),
    ("dashboard.now", "Ahora", "Now"),
    ("dashboard.tomorrow", "Mañana", "Tomorrow"),
    // ---- Units / preferences ----
    ("units.metric", "Métrico (km/h, mm)", "Metric (km/h, mm)"),
    ("units.imperial", "Imperial (mph, in)", "Imperial (mph, in)"),
    ("units.temperature", "Temperatura", "Temperature"),
    (
        "units.temperature.auto",
        "Automático (según unidades)",
        "Automatic (by units)",
    ),
    ("units.temperature.celsius", "Celsius (°C)", "Celsius (°C)"),
    (
        "units.temperature.fahrenheit",
        "Fahrenheit (°F)",
        "Fahrenheit (°F)",
    ),
    ("units.temperature.kelvin", "Kelvin (K)", "Kelvin (K)"),
    (
        "units.pressure",
        "Presión atmosférica",
        "Atmospheric pressure",
    ),
    (
        "units.pressure.atm",
        "Atmósferas (atm)",
        "Atmospheres (atm)",
    ),
    (
        "units.pressure.hpa",
        "Hectopascals (hPa)",
        "Hectopascals (hPa)",
    ),
    (
        "units.pressure.kpa",
        "Kilopascals (kPa)",
        "Kilopascals (kPa)",
    ),
    ("units.pressure.pa", "Pascales (Pa)", "Pascals (Pa)"),
    ("units.time", "Formato de hora", "Clock format"),
    ("units.time.system", "Según el sistema", "Follow system"),
    ("units.time.24h", "24 horas (18:00)", "24-hour (18:00)"),
    ("units.time.12h", "12 horas (6:00 PM)", "12-hour (6:00 PM)"),
    ("units.language", "Idioma", "Language"),
    ("units.language.system", "Según el sistema", "Follow system"),
    ("units.language.es", "Español", "Spanish"),
    ("units.language.en", "English", "English"),
    ("preferences.title", "Preferencias", "Preferences"),
    ("preferences.general", "General", "General"),
    ("preferences.units", "Unidades", "Units"),
    ("preferences.format", "Formato", "Format"),
    ("preferences.refresh", "Actualización", "Refresh"),
    (
        "preferences.refresh.description",
        "Con qué frecuencia se consultan datos nuevos mientras la ventana está abierta.",
        "How often new data is fetched while the window is open.",
    ),
    (
        "preferences.refresh.15",
        "Cada 15 minutos",
        "Every 15 minutes",
    ),
    (
        "preferences.refresh.30",
        "Cada 30 minutos",
        "Every 30 minutes",
    ),
    ("preferences.refresh.60", "Cada hora", "Every hour"),
    ("preferences.refresh.0", "Solo manual", "Manual only"),
    ("preferences.credits", "Créditos", "Credits"),
    (
        "preferences.credits.author",
        "Adrian Tafoya",
        "Adrian Tafoya",
    ),
    (
        "preferences.credits.source",
        "Fuente meteorológica",
        "Weather source",
    ),
    ("preferences.credits.icons", "Iconos", "Icons"),
    (
        "preferences.credits.icons.value",
        "Meteocons, de Bas Milius (MIT)",
        "Meteocons by Bas Milius (MIT)",
    ),
    (
        "preferences.note.restart",
        "Reinicia la aplicación para aplicar el idioma.",
        "Restart the application to apply the language.",
    ),
    // ---- Locations dialog ----
    ("locations.add", "Añadir ubicación", "Add location"),
    (
        "locations.search.placeholder",
        "Busca una ciudad o localidad…",
        "Search for a city or place…",
    ),
    ("locations.search.button", "Buscar", "Search"),
    (
        "locations.search.searching",
        "Buscando lugares…",
        "Searching places…",
    ),
    ("locations.search.results", "Resultados", "Results"),
    (
        "locations.search.empty",
        "Busca una ciudad o añade unas coordenadas para empezar.",
        "Search for a city or add coordinates to get started.",
    ),
    ("locations.search.retry", "Reintentar", "Retry"),
    (
        "locations.search.failed",
        "No se pudo buscar",
        "Search failed",
    ),
    ("locations.coords.title", "Coordenadas", "Coordinates"),
    ("locations.coords.lat", "Latitud", "Latitude"),
    ("locations.coords.lon", "Longitud", "Longitude"),
    (
        "locations.coords.lat.hint",
        "Grados decimales entre -90 y 90. El sur es negativo.",
        "Decimal degrees between -90 and 90. South is negative.",
    ),
    (
        "locations.coords.lon.hint",
        "Grados decimales entre -180 y 180. El oeste es negativo.",
        "Decimal degrees between -180 and 180. West is negative.",
    ),
    (
        "locations.coords.name",
        "Nombre (opcional)",
        "Name (optional)",
    ),
    (
        "locations.coords.paste",
        "Pegar coordenadas",
        "Paste coordinates",
    ),
    (
        "locations.coords.paste.hint",
        "Pega un par como «40.7128, -74.0060» y se rellenarán los campos.",
        "Paste a pair like “40.7128, -74.0060” to fill the fields.",
    ),
    ("locations.coords.swap", "Intercambiar", "Swap"),
    (
        "locations.coords.swap.tooltip",
        "Intercambiar latitud y longitud",
        "Swap latitude and longitude",
    ),
    ("locations.coords.add", "Añadir", "Add"),
    ("locations.coords.cancel", "Cancelar", "Cancel"),
    (
        "locations.coords.invalid",
        "Introduce la latitud y la longitud.",
        "Enter latitude and longitude.",
    ),
    ("locations.saved", "Guardadas", "Saved"),
    ("locations.delete", "Eliminar", "Delete"),
    (
        "locations.delete.title",
        "¿Eliminar ubicación?",
        "Delete location?",
    ),
    (
        "locations.delete.body",
        "«{}» se quitará de las ubicaciones guardadas.",
        "“{}” will be removed from saved locations.",
    ),
    ("locations.delete.confirm", "Eliminar", "Delete"),
    ("locations.delete.cancel", "Cancelar", "Cancel"),
    (
        "locations.error.db",
        "No se pudo abrir la base de datos de ubicaciones.",
        "Could not open the locations database.",
    ),
    (
        "locations.error.search",
        "No se pudo buscar",
        "Search failed",
    ),
    (
        "locations.error.task",
        "No se pudo iniciar el servicio de tareas en segundo plano.",
        "Could not start the background task service.",
    ),
    (
        "locations.error.geocode",
        "No se pudo preparar la conexión con el servicio de búsqueda.",
        "Could not prepare the geocoding service connection.",
    ),
    (
        "locations.error.forecast",
        "No se pudo preparar la conexión con el servicio meteorológico.",
        "Could not prepare the weather service connection.",
    ),
    (
        "locations.error.invalid",
        "a stored location contains invalid data",
        "a stored location contains invalid data",
    ),
    // ---- Weather codes (short) ----
    ("weather.unknown", "Desconocido", "Unknown"),
    // ---- Units ----
    ("units.hpa", "hPa", "hPa"),
    ("units.kpa", "kPa", "kPa"),
    ("units.pa", "Pa", "Pa"),
    ("units.atm", "atm", "atm"),
    ("units.kmh", "km/h", "km/h"),
    ("units.mph", "mph", "mph"),
    ("units.mm", "mm", "mm"),
    ("units.in", "in", "in"),
    ("units.km", "km", "km"),
    ("units.mi", "mi", "mi"),
    ("units.celsius", "°C", "°C"),
    ("units.fahrenheit", "°F", "°F"),
    ("units.kelvin", "K", "K"),
    // ---- Weekdays ----
    ("weekday.today", "Hoy", "Today"),
    ("weekday.tomorrow", "Mañana", "Tomorrow"),
    // ---- Errors generic ----
    (
        "error.network",
        "Sin conexión a internet",
        "No internet connection",
    ),
    (
        "error.timeout",
        "La solicitud tardó demasiado",
        "Request timed out",
    ),
    (
        "error.rate",
        "Demasiadas solicitudes. Inténtalo más tarde.",
        "Too many requests. Try again later.",
    ),
    ("error.server", "Error del servidor", "Server error"),
    (
        "error.decode",
        "No se pudo leer la respuesta",
        "Could not read the response",
    ),
    (
        "error.missing",
        "Faltan datos en la respuesta",
        "Missing data in the response",
    ),
    ("units.system.title", "Sistema de unidades", "Unit system"),
    (
        "preferences.refresh.auto",
        "Actualización automática",
        "Automatic refresh",
    ),
    (
        "preferences.language.subtitle",
        "Según el sistema: español si el sistema está en español",
        "Follow system: Spanish for Spanish locales",
    ),
    (
        "locations.search.no_results",
        "Sin resultados",
        "No results",
    ),
    ("locations.active", "Ubicación activa", "Active location"),
    ("locations.error.settings", "No se pudo acceder a la configuración de la aplicación. Comprueba que el esquema de GSettings esté instalado.", "Could not access application settings. Check that the GSettings schema is installed."),
    ("units.system.subtitle", "Viento, precipitación y visibilidad", "Wind, precipitation and visibility"),
    ("units.time.note", "Se aplica a la previsión, el gráfico y el sol", "Applies to the forecast, chart and sun"),
    ("units.pressure.subtitle", "Elige la unidad, independientemente del sistema", "Choose the unit, independently of the system"),
    ("window.location.select", "Seleccionar ubicación", "Select location"),
    ("window.location.empty.title", "Sin ubicación", "No location"),
    ("window.menu.tooltip", "Menú principal", "Main menu"),
    ("weekday.short.0", "Dom", "Sun"),
    ("weekday.short.1", "Lun", "Mon"),
    ("weekday.short.2", "Mar", "Tue"),
    ("weekday.short.3", "Mié", "Wed"),
    ("weekday.short.4", "Jue", "Thu"),
    ("weekday.short.5", "Vie", "Fri"),
    ("weekday.short.6", "Sáb", "Sat"),
    ("dashboard.chart.tooltip", "Temperatura y precipitación por hora. Haz clic para inspeccionar una hora.", "Hourly temperature and precipitation. Click to inspect an hour."),
    ("locations.error.cache", "No se pudo acceder a la caché meteorológica.", "Could not access the weather cache."),
    ("locations.error.prepare", "No se pudo preparar los datos meteorológicos.", "Could not prepare the weather data."),
    ("locations.error.operation", "La operación no se pudo completar.", "The operation could not be completed."),
    ("locations.error.connect_search", "No se pudo conectar con el servicio de búsqueda.", "Could not connect to the search service."),
    ("locations.error.search_timeout", "La búsqueda tardó demasiado. Inténtalo de nuevo.", "The search took too long. Try again."),
    ("locations.error.rate_limited", "Demasiadas búsquedas seguidas. Espera unos segundos.", "Too many searches in a row. Wait a few seconds."),
    ("locations.error.search_invalid", "La búsqueda no es válida.", "The search is not valid."),
    ("locations.error.search_unavailable", "El servicio de búsqueda no está disponible. Inténtalo más tarde.", "The search service is unavailable. Try again later."),
    ("locations.error.search_decode", "El servicio de búsqueda devolvió una respuesta inesperada.", "The search service returned an unexpected response."),
    ("locations.error.connect_forecast", "No se pudo conectar con el servicio meteorológico.", "Could not connect to the weather service."),
    ("locations.error.forecast_timeout", "La consulta meteorológica tardó demasiado. Inténtalo de nuevo.", "The weather request took too long. Try again."),
    ("locations.error.forecast_invalid", "La consulta meteorológica no es válida.", "The weather request is not valid."),
    ("locations.error.forecast_unavailable", "El servicio meteorológico no está disponible. Inténtalo más tarde.", "The weather service is unavailable. Try again later."),
    ("locations.error.forecast_decode", "El servicio devolvió una respuesta inesperada.", "The service returned an unexpected response."),
    ("locations.error.forecast_missing", "Faltan datos meteorológicos para esta ubicación.", "Missing weather data for this location."),
    ("locations.error.save_preference", "No se pudo guardar la preferencia de la aplicación.", "Could not save the application preference."),
    ("locations.search.length", "La búsqueda no puede superar los {} caracteres.", "The search cannot exceed {} characters."),
    ("locations.search.invalid", "La búsqueda no es válida.", "The search is not valid."),
    ("locations.search.unexpected", "El servicio de búsqueda devolvió una respuesta inesperada.", "The search service returned an unexpected response."),
    ("locations.coords.invalid_format", "Formato no válido. Usa números decimales, por ejemplo: 40.7128, -74.0060.", "Invalid format. Use decimal numbers, for example: 40.7128, -74.0060."),
    ("locations.coords.finite", "Las coordenadas deben ser números finitos.", "Coordinates must be finite numbers."),
    ("locations.service.unexpected", "El servicio devolvió una respuesta inesperada.", "The service returned an unexpected response."),
    ("locations.service.unavailable", "El servicio meteorológico no está disponible. Inténtalo más tarde.", "The weather service is unavailable. Try again later."),
    ("locations.search.too_short", "Escribe al menos {} caracteres para buscar.", "Type at least {} characters to search."),
    ("locations.search.too_long", "La búsqueda no puede superar los {} caracteres.", "The search cannot exceed {} characters."),
    ("locations.repository", "No se pudo acceder a las ubicaciones guardadas.", "Could not access saved locations."),
    ("locations.coords.empty", "Introduce la latitud y la longitud.", "Enter latitude and longitude."),
    ("locations.coords.lat_range", "La latitud debe estar entre -90 y 90.", "Latitude must be between -90 and 90."),
    ("locations.coords.lon_range", "La longitud debe estar entre -180 y 180.", "Longitude must be between -180 and 180."),
    ("locations.geocoding", "Geocodificación:", "Geocoding:"),
    ("locations.deleted", "Ubicación eliminada", "Location removed"),
    ("window.refresh", "Actualizar", "Refresh"),
    // ---- Weather conditions ----
    ("weather.clear_sky", "Despejado", "Clear"),
    ("weather.mainly_clear", "Mayormente despejado", "Mostly clear"),
    ("weather.partly_cloudy", "Parcialmente nublado", "Partly cloudy"),
    ("weather.overcast", "Nublado", "Overcast"),
    ("weather.fog", "Niebla", "Fog"),
    ("weather.rime_fog", "Niebla con escarcha", "Freezing fog"),
    ("weather.drizzle_light", "Llovizna ligera", "Light drizzle"),
    ("weather.drizzle_moderate", "Llovizna moderada", "Moderate drizzle"),
    ("weather.drizzle_dense", "Llovizna densa", "Dense drizzle"),
    (
        "weather.freezing_drizzle_light",
        "Llovizna helada ligera",
        "Light freezing drizzle",
    ),
    (
        "weather.freezing_drizzle_dense",
        "Llovizna helada densa",
        "Dense freezing drizzle",
    ),
    ("weather.rain_light", "Lluvia ligera", "Light rain"),
    ("weather.rain_moderate", "Lluvia moderada", "Moderate rain"),
    ("weather.rain_heavy", "Lluvia intensa", "Heavy rain"),
    (
        "weather.freezing_rain_light",
        "Lluvia helada ligera",
        "Light freezing rain",
    ),
    (
        "weather.freezing_rain_heavy",
        "Lluvia helada intensa",
        "Heavy freezing rain",
    ),
    ("weather.snow_light", "Nieve ligera", "Light snow"),
    ("weather.snow_moderate", "Nieve moderada", "Moderate snow"),
    ("weather.snow_heavy", "Nieve intensa", "Heavy snow"),
    ("weather.snow_grains", "Granos de nieve", "Snow grains"),
    ("weather.showers_light", "Chubascos ligeros", "Light showers"),
    ("weather.showers_moderate", "Chubascos moderados", "Moderate showers"),
    ("weather.showers_violent", "Chubascos intensos", "Violent showers"),
    (
        "weather.snow_showers_light",
        "Chubascos de nieve ligeros",
        "Light snow showers",
    ),
    (
        "weather.snow_showers_heavy",
        "Chubascos de nieve intensos",
        "Heavy snow showers",
    ),
    ("weather.thunderstorm", "Tormenta", "Thunderstorm"),
    (
        "weather.thunderstorm_hail",
        "Tormenta con granizo",
        "Thunderstorm with hail",
    ),
    (
        "weather.thunderstorm_hail_heavy",
        "Tormenta con granizo intenso",
        "Thunderstorm with heavy hail",
    ),
    // ---- UV index categories ----
    ("uv.low", "Bajo", "Low"),
    ("uv.moderate", "Moderado", "Moderate"),
    ("uv.high", "Alto", "High"),
    ("uv.very_high", "Muy alto", "Very high"),
    ("uv.extreme", "Extremo", "Extreme"),
    // ---- Compass points ----
    ("cardinal.n", "N", "N"),
    ("cardinal.ne", "NE", "NE"),
    ("cardinal.e", "E", "E"),
    ("cardinal.se", "SE", "SE"),
    ("cardinal.s", "S", "S"),
    ("cardinal.sw", "SO", "SW"),
    ("cardinal.w", "O", "W"),
    ("cardinal.nw", "NO", "NW"),
    // ---- Window states and remaining labels ----
    (
        "window.empty.description",
        "Busca una ciudad o introduce coordenadas para empezar.",
        "Search for a city or enter coordinates to get started.",
    ),
    ("window.loading", "Cargando…", "Loading…"),
    (
        "window.error.title",
        "No se pudo cargar el tiempo",
        "Could not load the weather",
    ),
    (
        "window.sidebar.toggle",
        "Mostrar u ocultar ubicaciones",
        "Show or hide locations",
    ),
    (
        "preferences.credits.github",
        "Abrir el perfil de GitHub",
        "Open GitHub profile",
    ),
    ("dashboard.daily.range", "{}° a {}°", "{}° to {}°"),
    (
        "locations.error.forecast_rate_limited",
        "Demasiadas consultas seguidas. Espera unos segundos.",
        "Too many requests in a row. Wait a few seconds.",
    ),
    (
        "locations.search.no_results.description",
        "No encontramos lugares con ese nombre. Revisa la ortografía o prueba con coordenadas.",
        "We couldn't find places with that name. Check the spelling or try coordinates.",
    ),
    (
        "locations.coords.description",
        "Introduce la latitud y la longitud en grados decimales. Si el nombre queda vacío se mostrarán las coordenadas.",
        "Enter latitude and longitude in decimal degrees. If the name is left empty, the coordinates will be shown.",
    ),
];
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_keys_translate() {
        set_language(Language::Spanish);
        assert_eq!(t("sidebar.title"), "Ubicaciones");
        set_language(Language::English);
        assert_eq!(t("sidebar.title"), "Locations");
    }

    #[test]
    fn unknown_key_falls_back_to_itself() {
        set_language(Language::English);
        assert_eq!(t("does.not.exist"), "does.not.exist");
    }

    #[test]
    fn language_code_follows_the_active_language() {
        set_language(Language::Spanish);
        assert_eq!(language_code(), "es");
        set_language(Language::English);
        assert_eq!(language_code(), "en");
        set_language(Language::Spanish);
    }

    #[test]
    fn system_resolution_picks_spanish_for_es_locale() {
        // Force the environment for this test only.
        std::env::set_var("LANG", "es_MX.UTF-8");
        std::env::remove_var("LC_ALL");
        std::env::remove_var("LC_MESSAGES");
        assert!(system_is_spanish());
        assert_eq!(Language::System.resolved(), Language::Spanish);

        std::env::set_var("LANG", "en_US.UTF-8");
        assert!(!system_is_spanish());
        assert_eq!(Language::System.resolved(), Language::English);
    }
}
