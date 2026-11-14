use std::rc::Rc;
use std::sync::Arc;

use adw::prelude::*;

use crate::application::location_service::LocationError;
use crate::core::config;
use crate::domain::location::{Location, LocationCandidate, LocationSource};
use crate::i18n::t;
use crate::ui::async_bridge::BackgroundTask;
use crate::ui::locations::{ActivateCallback, ChangedCallback, NotifyCallback};
use crate::ui::state::AppState;

/// The debounced search interface, including the list of saved locations.
pub struct SearchView {
    root: gtk::Box,
    entry: gtk::SearchEntry,
    stack: gtk::Stack,
    saved_group: adw::PreferencesGroup,
    saved_list: gtk::ListBox,
    saved_empty: adw::StatusPage,
    results_list: gtk::ListBox,
    error_page: adw::StatusPage,
    state: Rc<AppState>,
    activate: ActivateCallback,
    notify: NotifyCallback,
    on_changed: ChangedCallback,
    parent: gtk::glib::WeakRef<adw::Dialog>,
    search_task: std::cell::RefCell<Option<BackgroundTask>>,
    saved_task: std::cell::RefCell<Option<BackgroundTask>>,
    delete_task: std::cell::RefCell<Option<BackgroundTask>>,
    save_task: std::cell::RefCell<Option<BackgroundTask>>,
    debounce: Debouncer,
    generation: std::cell::Cell<u64>,
}

impl SearchView {
    pub fn new(
        state: Rc<AppState>,
        activate: ActivateCallback,
        notify: NotifyCallback,
        on_changed: ChangedCallback,
        parent: gtk::glib::WeakRef<adw::Dialog>,
    ) -> Rc<Self> {
        let entry = gtk::SearchEntry::new();
        entry.set_placeholder_text(Some(t("locations.search.placeholder")));
        entry.set_margin_top(12);
        entry.set_margin_bottom(12);
        entry.set_margin_start(12);
        entry.set_margin_end(12);

        let stack = gtk::Stack::new();
        stack.set_vexpand(true);
        stack.set_transition_type(gtk::StackTransitionType::Crossfade);
        stack.set_transition_duration(150);

        let saved_list = gtk::ListBox::new();
        saved_list.set_selection_mode(gtk::SelectionMode::None);
        saved_list.set_show_separators(true);
        saved_list.add_css_class("boxed-list");

        let saved_group = adw::PreferencesGroup::new();
        saved_group.set_title(t("locations.saved"));
        saved_group.set_description(Some(t("locations.search.empty")));
        saved_group.add(&saved_list);
        saved_group.set_visible(false);

        let saved_empty = adw::StatusPage::new();
        saved_empty.set_icon_name(Some("bookmark-new-symbolic"));
        saved_empty.set_title(t("locations.search.no_results"));
        saved_empty.set_description(Some(t("locations.search.empty")));
        saved_empty.set_vexpand(true);

        let idle_box = gtk::Box::new(gtk::Orientation::Vertical, 18);
        idle_box.set_margin_top(6);
        idle_box.set_margin_bottom(18);
        idle_box.set_margin_start(12);
        idle_box.set_margin_end(12);
        idle_box.append(&saved_group);
        idle_box.append(&saved_empty);

        let idle_page = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&idle_box)
            .build();

        let spinner = gtk::Spinner::new();
        spinner.start();
        let loading_page = adw::StatusPage::new();
        loading_page.set_title(t("locations.search.searching"));
        loading_page.set_child(Some(&spinner));

        let results_list = gtk::ListBox::new();
        results_list.set_selection_mode(gtk::SelectionMode::None);
        results_list.set_show_separators(true);
        results_list.add_css_class("boxed-list");

        let results_group = adw::PreferencesGroup::new();
        results_group.set_title(t("locations.search.results"));
        results_group.add(&results_list);

        let results_box = gtk::Box::new(gtk::Orientation::Vertical, 12);
        results_box.set_margin_top(6);
        results_box.set_margin_bottom(18);
        results_box.set_margin_start(12);
        results_box.set_margin_end(12);
        results_box.append(&results_group);

        let results_page = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&results_box)
            .build();

        let empty_page = adw::StatusPage::new();
        empty_page.set_icon_name(Some("system-search-symbolic"));
        empty_page.set_title(t("locations.search.no_results"));
        empty_page.set_description(Some(t("locations.search.no_results.description")));

        let retry_button = gtk::Button::with_label(t("locations.search.retry"));
        retry_button.add_css_class("pill");
        retry_button.set_halign(gtk::Align::Center);

        let error_page = adw::StatusPage::new();
        error_page.set_icon_name(Some("dialog-warning-symbolic"));
        error_page.set_title(t("locations.search.failed"));
        error_page.set_child(Some(&retry_button));

        stack.add_named(&idle_page, Some("idle"));
        stack.add_named(&loading_page, Some("loading"));
        stack.add_named(&results_page, Some("results"));
        stack.add_named(&empty_page, Some("empty"));
        stack.add_named(&error_page, Some("error"));
        stack.set_visible_child_name("idle");

        let footer = build_attribution();

        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.append(&entry);
        root.append(&stack);
        root.append(&footer);

        let view = Rc::new(Self {
            root,
            entry,
            stack,
            saved_group,
            saved_list,
            saved_empty,
            results_list,
            error_page,
            state,
            activate,
            notify,
            on_changed,
            parent,
            search_task: std::cell::RefCell::new(None),
            saved_task: std::cell::RefCell::new(None),
            delete_task: std::cell::RefCell::new(None),
            save_task: std::cell::RefCell::new(None),
            debounce: Debouncer::new(),
            generation: std::cell::Cell::new(0),
        });

        view.connect_signals();
        view.reload_saved();
        view
    }

    pub fn widget(&self) -> &gtk::Widget {
        self.root.upcast_ref()
    }

    fn connect_signals(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.entry.connect_search_changed(move |entry| {
            if let Some(view) = weak.upgrade() {
                view.on_search_changed(entry.text().as_str());
            }
        });

        let weak = Rc::downgrade(self);
        self.entry.connect_activate(move |_| {
            if let Some(view) = weak.upgrade() {
                view.start_search();
            }
        });

        let weak = Rc::downgrade(self);
        if let Some(button) = self.error_page.child().and_downcast::<gtk::Button>() {
            button.connect_clicked(move |_| {
                if let Some(view) = weak.upgrade() {
                    view.start_search();
                }
            });
        }
    }

    fn on_search_changed(self: &Rc<Self>, text: &str) {
        if text.chars().count() > config::MAX_SEARCH_CHARS {
            let truncated: String = text.chars().take(config::MAX_SEARCH_CHARS).collect();
            self.entry.set_text(&truncated);
            self.entry.set_position(-1);
            return;
        }

        self.generation.set(self.generation.get().wrapping_add(1));
        self.debounce.cancel();
        self.search_task.borrow_mut().take();

        let query = text.trim();
        if query.chars().count() < config::MIN_SEARCH_CHARS {
            self.show_idle();
            return;
        }

        self.show_loading();

        let weak = Rc::downgrade(self);
        self.debounce.schedule(config::SEARCH_DEBOUNCE, move || {
            if let Some(view) = weak.upgrade() {
                view.start_search();
            }
        });
    }

    fn start_search(self: &Rc<Self>) {
        let query = self.entry.text().trim().to_string();
        if query.chars().count() < config::MIN_SEARCH_CHARS {
            self.show_idle();
            return;
        }

        self.generation.set(self.generation.get().wrapping_add(1));
        let generation = self.generation.get();
        self.debounce.cancel();
        self.show_loading();

        let service = Arc::clone(&self.state.locations);
        let weak = Rc::downgrade(self);
        let task = self
            .state
            .spawn(async move { service.search(&query).await }, move |result| {
                if let Some(view) = weak.upgrade() {
                    if view.generation.get() == generation {
                        view.apply_search(result);
                    }
                }
            });
        *self.search_task.borrow_mut() = Some(task);
    }

    fn apply_search(self: &Rc<Self>, result: Result<Vec<LocationCandidate>, LocationError>) {
        match result {
            Ok(candidates) if candidates.is_empty() => {
                self.results_list.remove_all();
                self.stack.set_visible_child_name("empty");
            }
            Ok(candidates) => {
                self.results_list.remove_all();
                for candidate in candidates {
                    self.results_list.append(&self.result_row(&candidate));
                }
                self.stack.set_visible_child_name("results");
            }
            Err(error) => {
                self.error_page.set_description(Some(&error.user_message()));
                self.stack.set_visible_child_name("error");
            }
        }
    }

    fn result_row(self: &Rc<Self>, candidate: &LocationCandidate) -> adw::ActionRow {
        let row = adw::ActionRow::new();
        row.set_title(&candidate.name);
        row.set_subtitle(&candidate.subtitle());
        let icon = gtk::Image::from_icon_name("find-location-symbolic");
        row.add_prefix(&icon);
        row.set_activatable(true);

        let chevron = gtk::Image::from_icon_name("go-next-symbolic");
        row.add_suffix(&chevron);

        let weak = Rc::downgrade(self);
        let candidate = candidate.clone();
        row.connect_activated(move |_| {
            if let Some(view) = weak.upgrade() {
                view.pick_candidate(&candidate);
            }
        });

        row
    }

    fn pick_candidate(self: &Rc<Self>, candidate: &LocationCandidate) {
        let service = Arc::clone(&self.state.locations);
        let candidate = candidate.clone();
        let weak = Rc::downgrade(self);

        let task = self.state.spawn(
            async move { service.save_candidate(&candidate).await },
            move |result| {
                if let Some(view) = weak.upgrade() {
                    match result {
                        Ok(location) => (view.activate)(location),
                        Err(error) => (view.notify)(&error.user_message()),
                    }
                }
            },
        );
        *self.save_task.borrow_mut() = Some(task);
    }

    fn reload_saved(self: &Rc<Self>) {
        let service = Arc::clone(&self.state.locations);
        let weak = Rc::downgrade(self);

        let task = self
            .state
            .spawn(async move { service.list().await }, move |result| {
                if let Some(view) = weak.upgrade() {
                    view.apply_saved(result);
                }
            });
        *self.saved_task.borrow_mut() = Some(task);
    }

    fn apply_saved(self: &Rc<Self>, result: Result<Vec<Location>, LocationError>) {
        match result {
            Ok(locations) => {
                self.saved_list.remove_all();
                let active = self.state.settings.active_location_id();

                for location in &locations {
                    self.saved_list
                        .append(&self.saved_row(location, active == Some(location.id)));
                }

                self.saved_group.set_visible(!locations.is_empty());
                self.saved_empty.set_visible(locations.is_empty());
            }
            Err(error) => {
                (self.notify)(&error.user_message());
                self.saved_group.set_visible(false);
                self.saved_empty.set_visible(true);
            }
        }
    }

    fn saved_row(self: &Rc<Self>, location: &Location, is_active: bool) -> adw::ActionRow {
        let row = adw::ActionRow::new();
        row.set_title(&location.name);
        row.set_subtitle(&location.subtitle());

        let icon_name = match location.source {
            LocationSource::Geocoding => "find-location-symbolic",
            LocationSource::Coordinates => "mark-location-symbolic",
        };
        let icon = gtk::Image::from_icon_name(icon_name);
        row.add_prefix(&icon);
        row.set_activatable(true);

        if is_active {
            let check = gtk::Image::from_icon_name("object-select-symbolic");
            check.set_tooltip_text(Some(t("locations.active")));
            row.add_suffix(&check);
        }

        let delete_button = gtk::Button::from_icon_name("user-trash-symbolic");
        delete_button.set_has_frame(false);
        delete_button.set_valign(gtk::Align::Center);
        delete_button.set_tooltip_text(Some(t("locations.delete")));
        row.add_suffix(&delete_button);

        let weak = Rc::downgrade(self);
        let location_for_activation = location.clone();
        row.connect_activated(move |_| {
            if let Some(view) = weak.upgrade() {
                (view.activate)(location_for_activation.clone());
            }
        });

        let weak = Rc::downgrade(self);
        let location_for_delete = location.clone();
        delete_button.connect_clicked(move |_| {
            if let Some(view) = weak.upgrade() {
                view.confirm_delete(&location_for_delete);
            }
        });

        row
    }

    fn confirm_delete(self: &Rc<Self>, location: &Location) {
        let heading = t("locations.delete.title");
        let body = t("locations.delete.body").replace("{}", &location.name);
        let alert = adw::AlertDialog::new(Some(heading), Some(&body));
        alert.add_response("cancel", t("locations.delete.cancel"));
        alert.add_response("delete", t("locations.delete.confirm"));
        alert.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
        alert.set_default_response(Some("cancel"));
        alert.set_close_response("cancel");

        let weak = Rc::downgrade(self);
        let location = location.clone();
        let parent = self.parent.upgrade();
        alert.choose(
            parent.as_ref(),
            None::<&gtk::gio::Cancellable>,
            move |response| {
                if response == "delete" {
                    if let Some(view) = weak.upgrade() {
                        view.delete_location(&location);
                    }
                }
            },
        );
    }

    fn delete_location(self: &Rc<Self>, location: &Location) {
        let service = Arc::clone(&self.state.locations);
        let id = location.id;
        let was_active = self.state.settings.active_location_id() == Some(id);
        let weak = Rc::downgrade(self);

        let task = self
            .state
            .spawn(async move { service.delete(id).await }, move |result| {
                if let Some(view) = weak.upgrade() {
                    match result {
                        Ok(()) => {
                            if was_active {
                                if let Err(error) = view.state.settings.set_active_location_id(None)
                                {
                                    (view.notify)(&error.user_message());
                                }
                                (view.on_changed)();
                            }
                            (view.notify)(t("locations.deleted"));
                            view.reload_saved();
                            view.show_idle();
                        }
                        Err(error) => (view.notify)(&error.user_message()),
                    }
                }
            });
        *self.delete_task.borrow_mut() = Some(task);
    }

    fn show_idle(&self) {
        self.stack.set_visible_child_name("idle");
    }

    fn show_loading(&self) {
        self.stack.set_visible_child_name("loading");
    }
}

struct Debouncer {
    source: Rc<std::cell::RefCell<Option<gtk::glib::SourceId>>>,
}

impl Drop for SearchView {
    fn drop(&mut self) {
        self.search_task.borrow_mut().take();
        self.saved_task.borrow_mut().take();
        self.delete_task.borrow_mut().take();
        self.save_task.borrow_mut().take();
        self.debounce.cancel();
    }
}

impl Debouncer {
    fn new() -> Self {
        Self {
            source: Rc::new(std::cell::RefCell::new(None)),
        }
    }

    fn schedule<F>(&self, delay: std::time::Duration, callback: F)
    where
        F: FnOnce() + 'static,
    {
        self.cancel();

        let source = Rc::clone(&self.source);
        let id = gtk::glib::timeout_add_local_once(delay, move || {
            let _ = source.borrow_mut().take();
            callback();
        });
        *self.source.borrow_mut() = Some(id);
    }

    fn cancel(&self) {
        if let Some(id) = self.source.borrow_mut().take() {
            id.remove();
        }
    }
}

fn build_attribution() -> gtk::Box {
    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    footer.set_halign(gtk::Align::Center);
    footer.set_margin_top(10);
    footer.set_margin_bottom(12);

    let prefix = gtk::Label::new(Some(t("locations.geocoding")));
    prefix.add_css_class("dim-label");
    prefix.add_css_class("caption");

    let separator = gtk::Label::new(Some("·"));
    separator.add_css_class("dim-label");
    separator.add_css_class("caption");

    let geonames = gtk::LinkButton::with_label("https://www.geonames.org/", "GEONAMES");
    geonames.add_css_class("caption");

    let open_meteo = gtk::LinkButton::with_label("https://open-meteo.com/", "Open-Meteo");
    open_meteo.add_css_class("caption");

    footer.append(&prefix);
    footer.append(&geonames);
    footer.append(&separator);
    footer.append(&open_meteo);
    footer
}
