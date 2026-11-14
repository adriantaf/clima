# Clima

A native weather application for the GNOME desktop, built with Rust, GTK 4 and
libadwaita.

> **Status:** functional preview. Location management, Open-Meteo forecasts,
> caching, the full weather dashboard and preferences are implemented.
> Installation packages are not published yet.

## Features

- Search for places using the [Open-Meteo geocoding API](https://open-meteo.com/en/docs/geocoding-api).
- Add a location manually using latitude and longitude, including smart paste
  of pairs such as `40.7128, -74.0060`.
- Save locations in SQLite and remember the active location with GSettings.
- Current conditions, 24-hour forecast, combined temperature/precipitation
  chart, seven-day outlook and weather details.
- Current-condition details (humidity, wind, UV, pressure, visibility and sun
  times) shown as large tiles inside the condition-aware hero card.
- Metric or imperial units for wind, precipitation and visibility, switchable
  at runtime from Preferences (`Ctrl+,`). Cached forecasts stay metric, so
  changing units never forces a network request.
- Temperature in Celsius, Fahrenheit or Kelvin, independently of the unit
  system, or in automatic mode.
- Atmospheric pressure in atm, hPa, kPa or Pa.
- 24-hour, 12-hour or system clock format.
- Automatic refresh every 15, 30 or 60 minutes, or manual refresh only.
- A wind-direction section with directional icons, shown only when data is
  available.
- A Preferences button at the bottom of the sidebar.
- Colorful condition artwork from [Meteocons](https://meteocons.com/), with
  Adwaita symbolic icons as a graceful fallback.
- SQLite forecast cache with stale-data fallback when the network is offline.
- Native libadwaita widgets, keyboard support and light/dark theme support.
- Spanish or English interface, resolved from the system locale and
  configurable in Preferences (changes apply on the next launch, with a restart
  notice).

Place-name search results are based on GeoNames data provided through
Open-Meteo. Weather data is also provided by Open-Meteo.

## Installation

Both installation packages are still **not published**. They can be built and
tested locally on the same machine where the sources live.

### Debian or Ubuntu

The binary in the package is built against GTK 4.18 and libadwaita 1.7; the
reported runtime dependencies of the generated package are GTK 4.12+ and
libadwaita 1.5+.

To build and install the Debian package locally:

```sh
cargo install cargo-deb
cargo deb
sudo apt install ./target/debian/clima_0.1.0-1_amd64.deb
clima
sudo apt remove clima
```

### Flatpak

The Flatpak build is not submitted to Flathub yet. The manifest is kept in the
sources as `io.github.adriantaf.Clima.yml`.

To build the Flatpak locally (no root required):

```sh
flatpak install -y flathub org.flatpak.Builder
flatpak install --user -y flathub org.gnome.Platform//51 org.gnome.Sdk//51 org.freedesktop.Sdk.Extension.rust-stable
flatpak run --command= flathub-build org.flatpak.Builder --install \
  io.github.adriantaf.Clima.yml
flatpak run io.github.adriantaf.Clima
```

See [PACKAGING.md](PACKAGING.md) for the full local build, lint and Flathub
submission instructions.

### From source

```sh
cargo build
cargo run
```

During development the application automatically uses the compiled GSettings
schema from `data/schemas`, so no system-wide installation is required.

To run an isolated copy with its own database and settings:

```sh
XDG_DATA_HOME=/tmp/clima-data \
XDG_CONFIG_HOME=/tmp/clima-config \
GSETTINGS_BACKEND=keyfile \
cargo run
```

## Usage

- Press `Ctrl+L` or use the add-location action to search for a place.
- Press `Ctrl+,` to open Preferences.
- Pick a saved location from the sidebar, or search for a new one and save it.
- Adjust units, pressure format, clock format and refresh behaviour in
  Preferences; change the interface language and restart the application.

## Keyboard shortcuts

- `Ctrl+L` — search or add a location.
- `Ctrl+,` — open Preferences.

## Data, privacy and attribution

- No user accounts, tracking, advertisements or telemetry. Preferences and
  saved locations are stored locally (GSettings and SQLite).
- Weather and geocoding data: [Open-Meteo](https://open-meteo.com/).
- Weather artwork: [Meteocons](https://meteocons.com/) by Bas Milius, MIT
  license (see `data/icons/meteocons/NOTICE.md`).

## Development

Requirements:

- Rust 1.85 or newer.
- GTK 4.18 development files.
- libadwaita 1.7 development files.
- `glib-compile-schemas` from the GLib development tools.
- A C compiler and `pkg-config`.

On Debian and Ubuntu:

```sh
sudo apt install build-essential pkg-config libgtk-4-dev libadwaita-1-dev libglib2.0-dev
```

On Fedora:

```sh
sudo dnf install gcc pkgconf gtk4-devel libadwaita-devel glib2-devel
```

Quality checks:

```sh
cargo fmt --check
cargo clippy --all-targets --all-features
cargo test
```

## Packaging

The project carries a Debian package manifest in `Cargo.toml` and a Flatpak
manifest at the repository root. Both are prepared but not yet published.

See [PACKAGING.md](PACKAGING.md) for build, validation, local packaging and
Flathub submission instructions.

## Project layout

```text
data/
├── icons/meteocons/        Colorful weather artwork (MIT)
├── schemas/                GSettings schema
└── styles/clima.css        Application stylesheet
src/
├── main.rs                 Application entry point
├── lib.rs                  Library root used by tests
├── i18n.rs                 Spanish/English translation dictionary
├── core/                   Configuration and shared helpers
├── domain/                 Locations, coordinates and weather models
├── application/            Location and weather use cases
├── infrastructure/
│   ├── api/                Open-Meteo geocoding and forecast clients
│   ├── database/           SQLite connection, migrations and repositories
│   └── settings.rs         GSettings wrapper
└── ui/                     GTK4/libadwaita windows, dashboard and dialogs
tests/
└── repository.rs           Infrastructure tests
```

## Credits and attribution

- Developed by Adrian Tafoya.
- Weather and geocoding data: [Open-Meteo](https://open-meteo.com/).
- Weather icons: [Meteocons](https://meteocons.com/) by Bas Milius, MIT license.

## License

GNU General Public License v3.0 or later.
