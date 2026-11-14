use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use adw::prelude::*;

use crate::domain::location::{parse_component, Coordinates};
use crate::i18n::t;
use crate::ui::async_bridge::BackgroundTask;
use crate::ui::locations::{ActivateCallback, NotifyCallback};
use crate::ui::state::AppState;

/// Form used to add a location from a latitude/longitude pair.
pub struct CoordinatesView {
    root: gtk::ScrolledWindow,
    latitude_row: adw::EntryRow,
    longitude_row: adw::EntryRow,
    name_row: adw::EntryRow,
    paste_row: adw::EntryRow,
    error_label: gtk::Label,
    add_button: gtk::Button,
    swap_button: gtk::Button,
    state: Rc<AppState>,
    activate: ActivateCallback,
    notify: NotifyCallback,
    save_task: Cell<Option<BackgroundTask>>,
    updating: Cell<bool>,
}

impl CoordinatesView {
    pub fn new(
        state: Rc<AppState>,
        activate: ActivateCallback,
        notify: NotifyCallback,
    ) -> Rc<Self> {
        let latitude_row = adw::EntryRow::new();
        latitude_row.set_title(t("locations.coords.lat"));
        latitude_row.set_tooltip_text(Some(t("locations.coords.lat.hint")));
        latitude_row.set_activates_default(true);

        let longitude_row = adw::EntryRow::new();
        longitude_row.set_title(t("locations.coords.lon"));
        longitude_row.set_tooltip_text(Some(t("locations.coords.lon.hint")));
        longitude_row.set_activates_default(true);

        let name_row = adw::EntryRow::new();
        name_row.set_title(t("locations.coords.name"));
        name_row.set_activates_default(true);

        let form_group = adw::PreferencesGroup::new();
        form_group.set_title(t("locations.coords.title"));
        form_group.set_description(Some(t("locations.coords.description")));
        form_group.add(&latitude_row);
        form_group.add(&longitude_row);
        form_group.add(&name_row);

        let paste_row = adw::EntryRow::new();
        paste_row.set_title(t("locations.coords.lat"));
        let paste_group = adw::PreferencesGroup::new();
        paste_group.set_title(t("locations.coords.paste"));
        paste_group.set_description(Some(t("locations.coords.paste.hint")));
        paste_group.add(&paste_row);

        let error_label = gtk::Label::new(None);
        error_label.set_wrap(true);
        error_label.set_xalign(0.0);
        error_label.set_visible(false);
        error_label.set_margin_start(12);
        error_label.set_margin_end(12);
        error_label.add_css_class("error");

        let swap_button = gtk::Button::with_label(t("locations.coords.swap"));
        swap_button.set_tooltip_text(Some(t("locations.coords.swap.tooltip")));

        let add_button = gtk::Button::with_label(t("locations.add"));
        add_button.add_css_class("suggested-action");
        add_button.set_receives_default(true);

        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        actions.set_halign(gtk::Align::End);
        actions.append(&swap_button);
        actions.append(&add_button);

        let content = gtk::Box::new(gtk::Orientation::Vertical, 18);
        content.set_margin_top(12);
        content.set_margin_bottom(18);
        content.set_margin_start(12);
        content.set_margin_end(12);
        content.append(&form_group);
        content.append(&paste_group);
        content.append(&error_label);
        content.append(&actions);

        let clamp = adw::Clamp::new();
        clamp.set_maximum_size(600);
        clamp.set_child(Some(&content));

        let root = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&clamp)
            .build();

        let view = Rc::new(Self {
            root,
            latitude_row,
            longitude_row,
            name_row,
            paste_row,
            error_label,
            add_button,
            swap_button,
            state,
            activate,
            notify,
            save_task: Cell::new(None),
            updating: Cell::new(false),
        });

        view.connect_signals();
        view
    }

    pub fn widget(&self) -> &gtk::Widget {
        self.root.upcast_ref()
    }

    fn connect_signals(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.paste_row.connect_changed(move |row| {
            if let Some(view) = weak.upgrade() {
                view.apply_pasted_pair(row.text().as_str());
            }
        });

        let weak = Rc::downgrade(self);
        self.latitude_row.connect_changed(move |_| {
            if let Some(view) = weak.upgrade() {
                view.clear_error();
            }
        });

        let weak = Rc::downgrade(self);
        self.longitude_row.connect_changed(move |_| {
            if let Some(view) = weak.upgrade() {
                view.clear_error();
            }
        });

        let weak = Rc::downgrade(self);
        self.paste_row.connect_entry_activated(move |_| {
            if let Some(view) = weak.upgrade() {
                view.submit();
            }
        });

        let weak = Rc::downgrade(self);
        self.latitude_row.connect_entry_activated(move |_| {
            if let Some(view) = weak.upgrade() {
                view.submit();
            }
        });

        let weak = Rc::downgrade(self);
        self.longitude_row.connect_entry_activated(move |_| {
            if let Some(view) = weak.upgrade() {
                view.submit();
            }
        });

        let weak = Rc::downgrade(self);
        self.name_row.connect_entry_activated(move |_| {
            if let Some(view) = weak.upgrade() {
                view.submit();
            }
        });

        let weak = Rc::downgrade(self);
        self.add_button.connect_clicked(move |_| {
            if let Some(view) = weak.upgrade() {
                view.submit();
            }
        });

        let weak = Rc::downgrade(self);
        self.swap_button.connect_clicked(move |_| {
            if let Some(view) = weak.upgrade() {
                view.swap_fields();
            }
        });
    }

    fn apply_pasted_pair(self: &Rc<Self>, text: &str) {
        if self.updating.get() {
            return;
        }

        let trimmed = text.trim();
        if !trimmed.contains(',') && !trimmed.contains(';') {
            return;
        }

        let Ok(coordinates) = Coordinates::parse_pair(trimmed) else {
            return;
        };

        self.updating.set(true);
        self.latitude_row
            .set_text(&format!("{:.6}", coordinates.latitude()));
        self.longitude_row
            .set_text(&format!("{:.6}", coordinates.longitude()));
        self.paste_row.set_text("");
        self.updating.set(false);
        self.clear_error();
    }

    fn swap_fields(&self) {
        let latitude = self.latitude_row.text();
        let longitude = self.longitude_row.text();
        self.latitude_row.set_text(&longitude);
        self.longitude_row.set_text(&latitude);
    }

    fn submit(self: &Rc<Self>) {
        self.clear_error();

        let latitude_text = self.latitude_row.text();
        let longitude_text = self.longitude_row.text();

        if latitude_text.trim().is_empty() && longitude_text.trim().is_empty() {
            self.show_error(t("locations.coords.invalid"));
            self.latitude_row.grab_focus();
            return;
        }

        let latitude = match parse_component(latitude_text.as_str()) {
            Ok(value) => value,
            Err(error) => {
                self.show_error(error.user_message());
                self.latitude_row.grab_focus();
                return;
            }
        };

        let longitude = match parse_component(longitude_text.as_str()) {
            Ok(value) => value,
            Err(error) => {
                self.show_error(error.user_message());
                self.longitude_row.grab_focus();
                return;
            }
        };

        let coordinates = match Coordinates::new(latitude, longitude) {
            Ok(coordinates) => coordinates,
            Err(error) => {
                self.show_error(error.user_message());
                return;
            }
        };

        let name = self.name_row.text().trim().to_string();
        let name = (!name.is_empty()).then_some(name);
        let service = Arc::clone(&self.state.locations);

        self.add_button.set_sensitive(false);

        let weak = Rc::downgrade(self);
        let task = self.state.spawn(
            async move {
                service
                    .add_by_coordinates(name.as_deref(), coordinates)
                    .await
            },
            move |result| {
                if let Some(view) = weak.upgrade() {
                    view.add_button.set_sensitive(true);
                    match result {
                        Ok(location) => (view.activate)(location),
                        Err(error) => (view.notify)(&error.user_message()),
                    }
                }
            },
        );
        self.save_task.set(Some(task));
    }

    fn show_error(&self, message: &str) {
        self.error_label.set_text(message);
        self.error_label.set_visible(true);
    }

    fn clear_error(&self) {
        self.error_label.set_visible(false);
        self.error_label.set_text("");
    }
}

impl Drop for CoordinatesView {
    fn drop(&mut self) {
        self.save_task.set(None);
    }
}
