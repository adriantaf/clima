//! Preferences dialog: units, formats, automatic refresh and credits.

use std::rc::Rc;

use adw::prelude::*;

use crate::i18n::t;
use crate::ui::state::AppState;
use crate::ui::units::Units;

/// Available automatic refresh intervals, in minutes. Zero means manual only.
const REFRESH_MINUTES: [i32; 4] = [15, 30, 60, 0];

const TEMPERATURE_VALUES: [&str; 4] = ["auto", "celsius", "fahrenheit", "kelvin"];

const LANGUAGE_VALUES: [&str; 3] = ["system", "es", "en"];

/// Atmospheric pressure formats, stored value first and label second.
const PRESSURE_VALUES: [&str; 4] = ["atm", "hpa", "kpa", "pa"];

const TIME_VALUES: [&str; 3] = ["system", "24h", "12h"];

/// Builds the preferences dialog. The callback runs after a setting that
/// affects the dashboard changes.
pub fn build(state: Rc<AppState>, on_changed: Rc<dyn Fn()>) -> adw::PreferencesDialog {
    let dialog = adw::PreferencesDialog::builder()
        .title(t("preferences.title"))
        .search_enabled(false)
        .build();

    let page = adw::PreferencesPage::new();
    page.set_title(t("preferences.general"));
    page.set_icon_name(Some("preferences-system-symbolic"));

    let units_group = adw::PreferencesGroup::builder()
        .title(t("preferences.units"))
        .build();

    let language_row = adw::ComboRow::builder()
        .title(t("units.language"))
        .subtitle(t("preferences.language.subtitle"))
        .build();
    let language_labels: Vec<&str> = [
        t("units.language.system"),
        t("units.language.es"),
        t("units.language.en"),
    ]
    .to_vec();
    let language_model = gtk::StringList::new(&language_labels);
    language_row.set_model(Some(&language_model));
    language_row.set_selected(selected_index(&LANGUAGE_VALUES, &state.settings.language()));

    let dialog_for_language = dialog.clone();
    let state_for_language = Rc::clone(&state);
    language_row.connect_selected_notify(move |row| {
        let index = row.selected() as usize;
        let Some(language) = LANGUAGE_VALUES.get(index) else {
            return;
        };
        if let Err(error) = state_for_language.settings.set_language(language) {
            tracing::warn!(%error, "could not persist the language");
        } else {
            let code = crate::i18n::Language::from_setting(language)
                .resolved()
                .setting_value();
            state_for_language.relocalize_locations(code);
            dialog_for_language.add_toast(adw::Toast::new(t("preferences.note.restart")));
        }
    });
    units_group.add(&language_row);
    let units_row = adw::ComboRow::builder()
        .title(t("units.system.title"))
        .subtitle(t("units.system.subtitle"))
        .build();
    let units_labels: Vec<&str> = [t("units.metric"), t("units.imperial")].to_vec();
    let units_model = gtk::StringList::new(&units_labels);
    units_row.set_model(Some(&units_model));
    units_row.set_selected(match Units::from_setting(&state.settings.units()) {
        Units::Metric => 0,
        Units::Imperial => 1,
    });

    let state_for_units = Rc::clone(&state);
    let changed_for_units = Rc::clone(&on_changed);
    units_row.connect_selected_notify(move |row| {
        let units = if row.selected() == 1 {
            "imperial"
        } else {
            "metric"
        };
        if let Err(error) = state_for_units.settings.set_units(units) {
            tracing::warn!(%error, "could not persist the unit system");
            return;
        }
        (changed_for_units)();
    });
    units_group.add(&units_row);

    let temperature_row = adw::ComboRow::builder()
        .title(t("units.temperature"))
        .subtitle(t("units.temperature.auto"))
        .build();
    let temperature_labels: Vec<&str> = [
        t("units.temperature.auto"),
        t("units.temperature.celsius"),
        t("units.temperature.fahrenheit"),
        t("units.temperature.kelvin"),
    ]
    .to_vec();
    let temperature_model = gtk::StringList::new(&temperature_labels);
    temperature_row.set_model(Some(&temperature_model));
    temperature_row.set_selected(selected_index(
        &TEMPERATURE_VALUES,
        &state.settings.temperature_unit(),
    ));

    let state_for_temperature = Rc::clone(&state);
    let changed_for_temperature = Rc::clone(&on_changed);
    temperature_row.connect_selected_notify(move |row| {
        let index = row.selected() as usize;
        let Some(unit) = TEMPERATURE_VALUES.get(index) else {
            return;
        };
        if let Err(error) = state_for_temperature.settings.set_temperature_unit(unit) {
            tracing::warn!(%error, "could not persist the temperature unit");
            return;
        }
        (changed_for_temperature)();
    });
    units_group.add(&temperature_row);

    let format_group = adw::PreferencesGroup::builder()
        .title(t("preferences.format"))
        .build();

    let pressure_row = adw::ComboRow::builder()
        .title(t("units.pressure"))
        .subtitle(t("units.pressure.subtitle"))
        .build();
    let pressure_labels: Vec<&str> = [
        t("units.pressure.atm"),
        t("units.pressure.hpa"),
        t("units.pressure.kpa"),
        t("units.pressure.pa"),
    ]
    .to_vec();
    let pressure_model = gtk::StringList::new(&pressure_labels);
    pressure_row.set_model(Some(&pressure_model));
    pressure_row.set_selected(selected_index(
        &PRESSURE_VALUES,
        &state.settings.pressure_unit(),
    ));

    let state_for_pressure = Rc::clone(&state);
    let changed_for_pressure = Rc::clone(&on_changed);
    pressure_row.connect_selected_notify(move |row| {
        let index = row.selected() as usize;
        let Some(format) = PRESSURE_VALUES.get(index) else {
            return;
        };
        if let Err(error) = state_for_pressure.settings.set_pressure_unit(format) {
            tracing::warn!(%error, "could not persist the pressure format");
            return;
        }
        (changed_for_pressure)();
    });
    format_group.add(&pressure_row);

    let time_row = adw::ComboRow::builder()
        .title(t("units.time"))
        .subtitle(t("units.time.note"))
        .build();
    let time_labels: Vec<&str> = [
        t("units.time.system"),
        t("units.time.24h"),
        t("units.time.12h"),
    ]
    .to_vec();
    let time_model = gtk::StringList::new(&time_labels);
    time_row.set_model(Some(&time_model));
    time_row.set_selected(selected_index(&TIME_VALUES, &state.settings.time_format()));

    let state_for_time = Rc::clone(&state);
    let changed_for_time = Rc::clone(&on_changed);
    time_row.connect_selected_notify(move |row| {
        let index = row.selected() as usize;
        let Some(format) = TIME_VALUES.get(index) else {
            return;
        };
        if let Err(error) = state_for_time.settings.set_time_format(format) {
            tracing::warn!(%error, "could not persist the clock format");
            return;
        }
        (changed_for_time)();
    });
    format_group.add(&time_row);

    let refresh_group = adw::PreferencesGroup::builder()
        .title(t("preferences.refresh"))
        .description(t("preferences.refresh.description"))
        .build();
    let refresh_row = adw::ComboRow::builder()
        .title(t("preferences.refresh.auto"))
        .build();
    let refresh_labels: Vec<&str> = [
        t("preferences.refresh.15"),
        t("preferences.refresh.30"),
        t("preferences.refresh.60"),
        t("preferences.refresh.0"),
    ]
    .to_vec();
    let refresh_model = gtk::StringList::new(&refresh_labels);
    refresh_row.set_model(Some(&refresh_model));
    let current_minutes = state.settings.refresh_minutes();
    let current_index = REFRESH_MINUTES
        .iter()
        .position(|minutes| *minutes == current_minutes)
        .unwrap_or(1) as u32;
    refresh_row.set_selected(current_index);

    let state_for_refresh = Rc::clone(&state);
    let changed_for_refresh = Rc::clone(&on_changed);
    refresh_row.connect_selected_notify(move |row| {
        let index = row.selected() as usize;
        let Some(minutes) = REFRESH_MINUTES.get(index) else {
            return;
        };
        if let Err(error) = state_for_refresh.settings.set_refresh_minutes(*minutes) {
            tracing::warn!(%error, "could not persist the refresh interval");
            return;
        }
        (changed_for_refresh)();
    });
    refresh_group.add(&refresh_row);

    let credits_group = adw::PreferencesGroup::builder()
        .title(t("preferences.credits"))
        .build();
    let author_row = adw::ActionRow::builder()
        .title("Adrian Tafoya")
        .subtitle("github.com/adriantaf")
        .build();
    author_row.set_activatable(true);
    author_row.set_tooltip_text(Some(t("preferences.credits.github")));
    author_row.connect_activated(|_| {
        if let Err(error) = gtk::gio::AppInfo::launch_default_for_uri(
            "https://github.com/adriantaf",
            None::<&gtk::gio::AppLaunchContext>,
        ) {
            tracing::warn!(%error, "could not open the GitHub profile");
        }
    });
    let source_row = adw::ActionRow::builder()
        .title(t("preferences.credits.source"))
        .subtitle("Open-Meteo")
        .build();
    source_row.set_activatable(false);
    let icons_row = adw::ActionRow::builder()
        .title(t("preferences.credits.icons"))
        .subtitle(t("preferences.credits.icons.value"))
        .build();
    icons_row.set_activatable(false);
    credits_group.add(&author_row);
    credits_group.add(&source_row);
    credits_group.add(&icons_row);

    page.add(&units_group);
    page.add(&format_group);
    page.add(&refresh_group);
    page.add(&credits_group);
    dialog.add(&page);

    dialog
}

fn selected_index(options: &[&str], value: &str) -> u32 {
    options.iter().position(|key| *key == value).unwrap_or(0) as u32
}
