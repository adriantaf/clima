use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use adw::prelude::*;

use crate::application::weather_service::ForecastResult;
use crate::core::config;
use crate::domain::location::Location;
use crate::i18n::t;
use crate::ui::async_bridge::BackgroundTask;
use crate::ui::dashboard::DashboardView;
use crate::ui::locations::dialog::LocationDialog;
use crate::ui::locations::ChangedCallback;
use crate::ui::preferences;
use crate::ui::sidebar::SidebarView;
use crate::ui::state::AppState;
use crate::ui::units::DisplayOptions;

#[derive(Clone, Copy, PartialEq, Eq)]
enum StatusAction {
    OpenDialog,
    Retry,
}

/// Main application window.
pub struct ClimaWindow {
    window: adw::ApplicationWindow,
    split: adw::OverlaySplitView,
    stack: gtk::Stack,
    toasts: adw::ToastOverlay,
    error_page: adw::StatusPage,
    dashboard: Rc<DashboardView>,
    sidebar: Rc<SidebarView>,
    location_label: adw::ButtonContent,
    state: Rc<AppState>,
    status_action: Cell<StatusAction>,
    weather_task: RefCell<Option<BackgroundTask>>,
    refresh_task: RefCell<Option<BackgroundTask>>,
    relocalize_task: RefCell<Option<BackgroundTask>>,
    dialog_slot: Rc<RefCell<Option<LocationDialog>>>,
    preferences_slot: RefCell<Option<adw::PreferencesDialog>>,
    active_location: RefCell<Option<Location>>,
    refresh_timer: RefCell<Option<gtk::glib::SourceId>>,
}

impl ClimaWindow {
    pub fn new(app: &adw::Application, state: Rc<AppState>) -> Rc<Self> {
        let view = Rc::new_cyclic(|weak: &std::rc::Weak<Self>| {
            let window = adw::ApplicationWindow::builder()
                .application(app)
                .title(config::APP_NAME)
                .default_width(1080)
                .default_height(780)
                .build();

            let location_label = adw::ButtonContent::new();
            location_label.set_icon_name("find-location-symbolic");
            location_label.set_label(t("window.location.select"));

            let location_button = gtk::Button::new();
            location_button.set_child(Some(&location_label));
            location_button.add_css_class("flat");
            location_button.add_css_class("location-button");
            location_button.set_tooltip_text(Some(t("window.location.select")));

            let sidebar_button = gtk::ToggleButton::new();
            sidebar_button.set_icon_name("sidebar-show-symbolic");
            sidebar_button.set_tooltip_text(Some(t("window.sidebar.toggle")));
            sidebar_button.add_css_class("flat");
            sidebar_button.set_active(true);

            let refresh_button = gtk::Button::from_icon_name("view-refresh-symbolic");
            refresh_button.set_tooltip_text(Some(t("window.refresh")));
            refresh_button.add_css_class("flat");

            let menu = gtk::gio::Menu::new();
            menu.append(Some(t("window.location.open")), Some("win.open-location"));
            menu.append(Some(t("window.menu.preferences")), Some("win.preferences"));
            menu.append(Some(t("window.menu.about")), Some("app.about"));
            menu.append(Some(t("window.menu.quit")), Some("app.quit"));

            let menu_button = gtk::MenuButton::new();
            menu_button.set_icon_name("open-menu-symbolic");
            menu_button.set_menu_model(Some(&menu));
            menu_button.set_tooltip_text(Some(t("window.menu.tooltip")));

            let header = adw::HeaderBar::new();
            header.set_title_widget(Some(&location_button));
            header.pack_start(&sidebar_button);
            header.pack_start(&refresh_button);
            header.pack_end(&menu_button);

            // Loading page
            let spinner = gtk::Spinner::new();
            spinner.start();
            let loading_label = gtk::Label::new(Some(t("window.loading")));
            loading_label.add_css_class("dim-label");
            let loading_box = gtk::Box::new(gtk::Orientation::Vertical, 12);
            loading_box.set_halign(gtk::Align::Center);
            loading_box.set_valign(gtk::Align::Center);
            loading_box.append(&spinner);
            loading_box.append(&loading_label);

            // Empty page
            let empty_button = gtk::Button::with_label(t("window.location.select"));
            empty_button.add_css_class("suggested-action");
            empty_button.add_css_class("pill");
            empty_button.set_halign(gtk::Align::Center);
            let empty_page = adw::StatusPage::new();
            empty_page.set_icon_name(Some("find-location-symbolic"));
            empty_page.set_title(t("window.location.empty.title"));
            empty_page.set_description(Some(t("window.empty.description")));
            empty_page.set_child(Some(&empty_button));

            // Error page
            let error_button = gtk::Button::with_label(t("locations.search.retry"));
            error_button.add_css_class("suggested-action");
            error_button.add_css_class("pill");
            error_button.set_halign(gtk::Align::Center);
            let error_page = adw::StatusPage::new();
            error_page.set_icon_name(Some("dialog-warning-symbolic"));
            error_page.set_title(t("window.error.title"));
            error_page.set_child(Some(&error_button));

            let dashboard = DashboardView::new();

            let stack = gtk::Stack::new();
            stack.set_vexpand(true);
            stack.set_transition_type(gtk::StackTransitionType::Crossfade);
            stack.set_transition_duration(150);
            stack.add_named(&loading_box, Some("loading"));
            stack.add_named(&empty_page, Some("empty"));
            stack.add_named(&error_page, Some("error"));
            stack.add_named(dashboard.widget(), Some("dashboard"));
            stack.set_visible_child_name("loading");

            let toasts = adw::ToastOverlay::new();
            toasts.set_child(Some(&stack));

            let weak_add = weak.clone();
            let weak_select = weak.clone();
            let sidebar = SidebarView::new(
                Rc::clone(&state),
                Rc::new(move || {
                    if let Some(view) = weak_add.upgrade() {
                        view.open_dialog();
                    }
                }),
                Rc::new(move |location| {
                    if let Some(view) = weak_select.upgrade() {
                        view.activate_location(location);
                    }
                }),
            );

            let toolbar = adw::ToolbarView::new();
            toolbar.add_top_bar(&header);
            toolbar.set_content(Some(&toasts));

            let split = adw::OverlaySplitView::new();
            split.set_sidebar(Some(sidebar.widget()));
            split.set_content(Some(&toolbar));
            split.set_min_sidebar_width(230.0);
            split.set_max_sidebar_width(330.0);
            split.set_enable_show_gesture(true);

            // The sidebar is shown by default on wide windows. Collapsing the
            // split view hides the overlay so the content keeps its width.
            split.connect_collapsed_notify(move |split| {
                if split.is_collapsed() {
                    split.set_show_sidebar(false);
                }
            });

            sidebar_button
                .bind_property("active", &split, "show-sidebar")
                .bidirectional()
                .build();

            window.set_content(Some(&split));

            // Signals that need the window handle.
            let window_weak = weak.clone();
            location_button.connect_clicked(move |_| {
                if let Some(view) = window_weak.upgrade() {
                    view.open_dialog();
                }
            });

            let window_weak = weak.clone();
            refresh_button.connect_clicked(move |_| {
                if let Some(view) = window_weak.upgrade() {
                    view.refresh_weather(true);
                }
            });

            let window_weak = weak.clone();
            empty_button.connect_clicked(move |_| {
                if let Some(view) = window_weak.upgrade() {
                    match view.status_action.get() {
                        StatusAction::OpenDialog => view.open_dialog(),
                        StatusAction::Retry => view.refresh_active(),
                    }
                }
            });

            let window_weak = weak.clone();
            error_button.connect_clicked(move |_| {
                if let Some(view) = window_weak.upgrade() {
                    view.refresh_active();
                }
            });

            Self {
                window,
                split,
                stack,
                toasts,
                error_page,
                dashboard,
                sidebar,
                location_label,
                state,
                status_action: Cell::new(StatusAction::OpenDialog),
                weather_task: RefCell::new(None),
                refresh_task: RefCell::new(None),
                relocalize_task: RefCell::new(None),
                dialog_slot: Rc::new(RefCell::new(None)),
                preferences_slot: RefCell::new(None),
                active_location: RefCell::new(None),
                refresh_timer: RefCell::new(None),
            }
        });

        view.connect_actions();
        view.schedule_auto_refresh();
        view.refresh_active();
        view.relocalize_saved_locations();
        view
    }

    pub fn present(&self) {
        self.window.present();
    }

    pub fn window(&self) -> &adw::ApplicationWindow {
        &self.window
    }

    fn connect_actions(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        let open_action = gtk::gio::SimpleAction::new("open-location", None);
        open_action.connect_activate(move |_, _| {
            if let Some(view) = weak.upgrade() {
                view.open_dialog();
            }
        });
        self.window.add_action(&open_action);

        let weak = Rc::downgrade(self);
        let preferences_action = gtk::gio::SimpleAction::new("preferences", None);
        preferences_action.connect_activate(move |_, _| {
            if let Some(view) = weak.upgrade() {
                view.open_preferences();
            }
        });
        self.window.add_action(&preferences_action);
    }

    fn refresh_active(self: &Rc<Self>) {
        self.weather_task.borrow_mut().take();
        self.refresh_task.borrow_mut().take();
        self.sidebar.reload();

        let Some(id) = self.state.settings.active_location_id() else {
            self.show_empty();
            return;
        };

        // Preferences and location changes reload from cache; keep the current
        // dashboard on screen instead of replacing it with a spinner.
        if self.stack.visible_child_name().as_deref() != Some("dashboard") {
            self.show_loading();
        }

        let service = Arc::clone(&self.state.locations);
        let weak = Rc::downgrade(self);
        let task = self
            .state
            .spawn(async move { service.get(id).await }, move |result| {
                if let Some(view) = weak.upgrade() {
                    match result {
                        Ok(Some(location)) => {
                            *view.active_location.borrow_mut() = Some(location.clone());
                            view.location_label.set_label(&location.name);
                            view.sidebar.set_active(Some(location.id));
                            view.refresh_weather(false);
                        }
                        Ok(None) => {
                            let _ = view.state.settings.set_active_location_id(None);
                            view.show_empty();
                        }
                        Err(error) => view.show_error(&error.user_message()),
                    }
                }
            });
        *self.refresh_task.borrow_mut() = Some(task);
    }

    /// Refreshes saved place names in the background when the stored language
    /// differs from the active one (for example after a database migration or
    /// a preference change).
    fn relocalize_saved_locations(self: &Rc<Self>) {
        let service = Arc::clone(&self.state.locations);
        let language = crate::i18n::language_code().to_string();
        let weak = Rc::downgrade(self);
        let task = self.state.spawn(
            async move { service.relocalize_all(&language).await },
            move |result| {
                let Some(view) = weak.upgrade() else {
                    return;
                };
                match result {
                    Ok(updated) if updated > 0 => {
                        view.refresh_active();
                    }
                    Ok(_) => {}
                    Err(error) => {
                        tracing::warn!(%error, "could not relocalize saved locations");
                    }
                }
            },
        );
        *self.relocalize_task.borrow_mut() = Some(task);
    }

    fn refresh_weather(self: &Rc<Self>, force: bool) {
        let Some(location) = self.active_location.borrow().clone() else {
            self.show_empty();
            return;
        };

        self.weather_task.borrow_mut().take();
        // Keep an existing dashboard on screen during manual refreshes instead
        // of flashing a full-page spinner.
        if self.stack.visible_child_name().as_deref() != Some("dashboard") {
            self.show_loading();
        }

        let display = DisplayOptions::from_settings(&self.state.settings);
        let service = Arc::clone(&self.state.weather);
        let location_for_fetch = location.clone();
        let location_name = location.name.clone();
        let weak = Rc::downgrade(self);
        let task = self.state.spawn(
            async move {
                if force {
                    service
                        .refresh(&location_for_fetch)
                        .await
                        .map(|forecast| ForecastResult {
                            forecast,
                            from_cache: false,
                            stale: false,
                        })
                } else {
                    service.load(&location_for_fetch).await
                }
            },
            move |result| {
                if let Some(view) = weak.upgrade() {
                    match result {
                        Ok(result) => {
                            view.dashboard.set_forecast(
                                &result.forecast,
                                result.from_cache,
                                result.stale,
                                &location_name,
                                display,
                            );
                            view.stack.set_visible_child_name("dashboard");
                        }
                        Err(error) => view.show_error(&error.user_message()),
                    }
                }
            },
        );
        *self.weather_task.borrow_mut() = Some(task);
    }

    /// Switches to a location selected in the sidebar.
    fn activate_location(self: &Rc<Self>, location: Location) {
        if let Err(error) = self
            .state
            .settings
            .set_active_location_id(Some(location.id))
        {
            self.show_toast(&error.user_message());
        }

        *self.active_location.borrow_mut() = Some(location.clone());
        self.location_label.set_label(&location.name);
        self.sidebar.set_active(Some(location.id));
        if self.split.is_collapsed() {
            self.split.set_show_sidebar(false);
        }
        self.refresh_weather(false);
    }

    fn show_empty(&self) {
        self.stack.set_visible_child_name("empty");
        self.location_label.set_label(t("window.location.select"));
        self.status_action.set(StatusAction::OpenDialog);
    }

    fn show_error(&self, message: &str) {
        self.error_page.set_description(Some(message));
        self.stack.set_visible_child_name("error");
        self.status_action.set(StatusAction::Retry);
    }

    fn show_loading(&self) {
        self.stack.set_visible_child_name("loading");
    }

    fn show_toast(&self, message: &str) {
        self.toasts.add_toast(adw::Toast::new(message));
    }

    fn schedule_auto_refresh(self: &Rc<Self>) {
        if let Some(source) = self.refresh_timer.borrow_mut().take() {
            source.remove();
        }

        let minutes = self.state.settings.refresh_minutes();
        if minutes <= 0 {
            return;
        }

        let weak = Rc::downgrade(self);
        let seconds = (minutes as u32).saturating_mul(60);
        let source = gtk::glib::timeout_add_seconds_local(seconds, move || {
            if let Some(view) = weak.upgrade() {
                if view.stack.visible_child_name().as_deref() == Some("dashboard") {
                    view.refresh_weather(true);
                }
            }
            gtk::glib::ControlFlow::Continue
        });
        *self.refresh_timer.borrow_mut() = Some(source);
    }

    fn open_dialog(self: &Rc<Self>) {
        if let Some(dialog) = self.dialog_slot.borrow().as_ref() {
            dialog.present(Some(&self.window));
            return;
        }

        let weak = Rc::downgrade(self);
        let on_changed: ChangedCallback = Rc::new(move || {
            if let Some(view) = weak.upgrade() {
                view.refresh_active();
            }
        });

        let dialog = LocationDialog::build(Rc::clone(&self.state), on_changed);

        let slot = Rc::downgrade(&self.dialog_slot);
        dialog.connect_closed(move |_| {
            if let Some(slot) = slot.upgrade() {
                let _ = slot.borrow_mut().take();
            }
        });

        *self.dialog_slot.borrow_mut() = Some(dialog);
        if let Some(dialog) = self.dialog_slot.borrow().as_ref() {
            dialog.present(Some(&self.window));
        }
    }

    fn open_preferences(self: &Rc<Self>) {
        if let Some(dialog) = self.preferences_slot.borrow().as_ref() {
            dialog.present(Some(&self.window));
            return;
        }

        let weak = Rc::downgrade(self);
        let on_changed: Rc<dyn Fn()> = Rc::new(move || {
            if let Some(view) = weak.upgrade() {
                view.schedule_auto_refresh();
                view.refresh_active();
            }
        });

        let dialog = preferences::build(Rc::clone(&self.state), on_changed);
        dialog.present(Some(&self.window));
        *self.preferences_slot.borrow_mut() = Some(dialog);
    }
}

impl Drop for ClimaWindow {
    fn drop(&mut self) {
        self.weather_task.borrow_mut().take();
        self.refresh_task.borrow_mut().take();
        self.dialog_slot.borrow_mut().take();
        self.preferences_slot.borrow_mut().take();
        if let Some(source) = self.refresh_timer.borrow_mut().take() {
            source.remove();
        }
    }
}
