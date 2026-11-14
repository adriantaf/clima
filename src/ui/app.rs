use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use adw::prelude::*;
use gtk::gio;

use crate::core::config;
use crate::i18n::{self, t};
use crate::infrastructure::settings::Settings;
use crate::ui::state::AppState;
use crate::ui::window::ClimaWindow;

/// Entry point for the GTK application.
pub fn run() -> gtk::glib::ExitCode {
    configure_schema_dir();
    init_logging();
    configure_language();

    gtk::glib::set_application_name(config::APP_NAME);

    let app = adw::Application::builder()
        .application_id(config::APP_ID)
        .build();

    app.connect_startup(|_| {
        load_css();
        install_icon_path();
    });

    app.set_accels_for_action("win.open-location", &["<Control>l"]);
    app.set_accels_for_action("win.preferences", &["<Control>comma"]);

    add_actions(&app);

    // The GTK objects keep the window alive, but the Rust wrapper owns the
    // background tasks and callbacks. Store it for as long as the application
    // lives so its handlers are not dropped when `activate` returns.
    let main_window: Rc<RefCell<Option<Rc<ClimaWindow>>>> = Rc::new(RefCell::new(None));

    app.connect_activate(move |app| {
        if let Some(window) = main_window.borrow().as_ref() {
            window.present();
            return;
        }

        match AppState::new() {
            Ok(state) => {
                let window = ClimaWindow::new(app, state);
                window.present();
                app.add_window(window.window());
                *main_window.borrow_mut() = Some(window);
            }
            Err(error) => {
                tracing::error!(%error, "could not prepare the application services");
                present_startup_error(app, &error.user_message());
            }
        }
    });

    app.run()
}

/// Resolves the interface language and applies it to both our dictionary and
/// the process gettext locale, which is what GTK and libadwaita use.
///
/// This must run before any widget exists: the About dialog and other stock
/// strings are translated when they are built, and setting `LANGUAGE` later
/// would leave them in the system locale.
fn configure_language() {
    let language = Settings::new()
        .map(|settings| i18n::Language::from_setting(&settings.language()).resolved())
        .unwrap_or_else(|_| i18n::Language::System.resolved());

    i18n::set_language(language);
    i18n::install_process_locale();
    tracing::debug!(?language, "interface language resolved");
}

/// Loads the application stylesheet on top of the system Adwaita theme.
fn load_css() {
    let Some(display) = gtk::gdk::Display::default() else {
        tracing::warn!("no display available; skipping the application stylesheet");
        return;
    };

    let provider = gtk::CssProvider::new();
    provider.connect_parsing_error(|_, section, error| {
        tracing::warn!(
            %error,
            line = section.start_location().lines(),
            "the application stylesheet contains an invalid rule"
        );
    });
    provider.load_from_string(include_str!("../../data/styles/clima.css"));
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

/// Makes the source tree icon theme available to development builds.
///
/// Packaged builds install the icons in the system `hicolor` theme, but a
/// `cargo run` build would otherwise show a missing-image placeholder in the
/// About dialog.
fn install_icon_path() {
    let icon_dir = Path::new(env!("CLIMA_ICON_DIR"));
    if !icon_dir.is_dir() {
        return;
    }

    let Some(display) = gtk::gdk::Display::default() else {
        return;
    };
    gtk::IconTheme::for_display(&display).add_search_path(icon_dir);
}

fn add_actions(app: &adw::Application) {
    let about_action = gio::SimpleAction::new("about", None);
    let app_weak = app.downgrade();
    about_action.connect_activate(move |_, _| {
        if let Some(app) = app_weak.upgrade() {
            let dialog = adw::AboutDialog::builder()
                .application_name(config::APP_NAME)
                .application_icon("io.github.adriantaf.Clima")
                .developer_name("Adrian Tafoya")
                .developers(&["Adrian Tafoya"][..])
                .copyright("© 2026 Adrian Tafoya")
                .version(env!("CARGO_PKG_VERSION"))
                .website("https://github.com/adriantaf/clima")
                .issue_url("https://github.com/adriantaf/clima/issues")
                .license_type(gtk::License::Gpl30)
                .build();
            dialog.add_link(
                t("preferences.credits.source"),
                "https://github.com/adriantaf/clima",
            );

            let parent = app.active_window();
            dialog.present(parent.as_ref());
        }
    });
    app.add_action(&about_action);

    // App-level preferences action so desktop environments and the D-Bus
    // activation API can open the dialog directly.
    let preferences_action = gio::SimpleAction::new("preferences", None);
    let app_weak = app.downgrade();
    preferences_action.connect_activate(move |_, _| {
        if let Some(app) = app_weak.upgrade() {
            if let Some(window) = app.active_window() {
                if let Err(error) = window.activate_action("win.preferences", None) {
                    tracing::warn!(%error, "could not activate the preferences action");
                }
            }
        }
    });
    app.add_action(&preferences_action);

    let quit_action = gio::SimpleAction::new("quit", None);
    let app_weak = app.downgrade();
    quit_action.connect_activate(move |_, _| {
        if let Some(app) = app_weak.upgrade() {
            app.quit();
        }
    });
    app.add_action(&quit_action);
}

fn present_startup_error(app: &adw::Application, message: &str) {
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title(config::APP_NAME)
        .default_width(480)
        .default_height(360)
        .build();

    let page = adw::StatusPage::new();
    page.set_icon_name(Some("dialog-warning-symbolic"));
    page.set_title(t("app.startup.error.title"));
    page.set_description(Some(message));

    let close_button = gtk::Button::with_label(t("app.startup.error.close"));
    close_button.add_css_class("pill");
    let weak = window.downgrade();
    close_button.connect_clicked(move |_| {
        if let Some(window) = weak.upgrade() {
            window.close();
        }
    });
    page.set_child(Some(&close_button));

    window.set_content(Some(&page));
    window.present();
}

/// Makes the development schema available without installing the application.
///
/// Packaged builds install the schema system-wide and never take this path.
fn configure_schema_dir() {
    if std::env::var_os("GSETTINGS_SCHEMA_DIR").is_some() {
        return;
    }

    let schema_dir = Path::new(env!("CLIMA_SCHEMA_DIR"));
    if schema_dir.join("gschemas.compiled").is_file() {
        std::env::set_var("GSETTINGS_SCHEMA_DIR", schema_dir);
    }
}

fn init_logging() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("clima=info,warn"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();
}
