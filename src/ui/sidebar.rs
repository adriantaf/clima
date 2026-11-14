//! Sidebar listing the saved locations.
//!
//! The sidebar owns the list widget and reloads it from the location service.
//! Selecting a row is reported through a callback so the window can switch the
//! active location without the sidebar knowing about weather loading.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use adw::prelude::*;

use crate::domain::location::Location;
use crate::i18n::t;
use crate::ui::async_bridge::BackgroundTask;
use crate::ui::state::AppState;

type SelectCallback = Rc<dyn Fn(Location)>;

pub struct SidebarView {
    root: adw::ToolbarView,
    list: gtk::ListBox,
    empty: gtk::Label,
    locations: RefCell<Vec<Location>>,
    updating: Cell<bool>,
    state: Rc<AppState>,
    on_select: SelectCallback,
    task: RefCell<Option<BackgroundTask>>,
}

impl SidebarView {
    pub fn new(state: Rc<AppState>, on_add: Rc<dyn Fn()>, on_select: SelectCallback) -> Rc<Self> {
        let header = adw::HeaderBar::new();
        header.set_show_start_title_buttons(false);
        header.set_show_end_title_buttons(false);

        let title = gtk::Label::new(Some(t("sidebar.title")));
        title.add_css_class("sidebar-title");
        header.set_title_widget(Some(&title));

        let add_button = gtk::Button::from_icon_name("list-add-symbolic");
        add_button.set_tooltip_text(Some(t("locations.add")));
        add_button.add_css_class("flat");
        header.pack_end(&add_button);

        let empty = gtk::Label::new(Some(t("sidebar.empty")));
        empty.add_css_class("sidebar-empty");
        empty.set_justify(gtk::Justification::Center);
        empty.set_wrap(true);
        empty.set_visible(false);

        let list = gtk::ListBox::new();
        list.add_css_class("navigation-sidebar");
        list.set_selection_mode(gtk::SelectionMode::Single);
        list.set_activate_on_single_click(true);
        list.set_margin_top(6);
        list.set_margin_bottom(6);
        list.set_margin_start(6);
        list.set_margin_end(6);

        let scrolled = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vscrollbar_policy(gtk::PolicyType::Automatic)
            .vexpand(true)
            .child(&list)
            .build();

        let footer = gtk::Label::new(Some(t("sidebar.footer")));
        footer.add_css_class("sidebar-footer");
        footer.set_wrap(true);
        footer.set_margin_bottom(12);
        footer.set_margin_start(12);
        footer.set_margin_end(12);

        let preferences = gtk::Button::builder()
            .label(t("sidebar.preferences"))
            .icon_name("emblem-system-symbolic")
            .halign(gtk::Align::Start)
            .build();
        preferences.add_css_class("flat");
        preferences.set_action_name(Some("win.preferences"));
        preferences.set_tooltip_text(Some(&format!("{} (Ctrl+,)", t("sidebar.preferences"))));
        preferences.set_margin_start(6);
        preferences.set_margin_end(6);
        preferences.set_margin_bottom(8);

        let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
        body.append(&empty);
        body.append(&scrolled);
        body.append(&footer);
        body.append(&preferences);

        let root = adw::ToolbarView::new();
        root.add_top_bar(&header);
        root.set_content(Some(&body));
        root.set_vexpand(true);

        let view = Rc::new(Self {
            root,
            list,
            empty,
            locations: RefCell::new(Vec::new()),
            updating: Cell::new(false),
            state,
            on_select,
            task: RefCell::new(None),
        });

        let on_add_for_button = Rc::clone(&on_add);
        add_button.connect_clicked(move |_| on_add_for_button());

        let weak = Rc::downgrade(&view);
        view.list.connect_row_selected(move |_, row| {
            let Some(view) = weak.upgrade() else {
                return;
            };
            if view.updating.get() {
                return;
            }
            let Some(row) = row else {
                return;
            };
            let index = row.index();
            if index < 0 {
                return;
            }
            let location = view.locations.borrow().get(index as usize).cloned();
            if let Some(location) = location {
                (view.on_select)(location);
            }
        });

        view
    }

    pub fn widget(&self) -> &gtk::Widget {
        self.root.upcast_ref()
    }

    /// Reloads the saved locations from the database.
    pub fn reload(self: &Rc<Self>) {
        self.task.borrow_mut().take();
        let service = Arc::clone(&self.state.locations);
        let weak = Rc::downgrade(self);
        let task = self
            .state
            .spawn(async move { service.list().await }, move |result| {
                let Some(view) = weak.upgrade() else {
                    return;
                };
                match result {
                    Ok(locations) => view.rebuild(locations),
                    Err(error) => {
                        tracing::warn!(%error, "could not list the saved locations");
                        view.empty.set_label(&error.user_message());
                        view.empty.set_visible(true);
                    }
                }
            });
        *self.task.borrow_mut() = Some(task);
    }

    /// Highlights the row that matches the active location.
    pub fn set_active(&self, id: Option<i64>) {
        let Some(id) = id else {
            return;
        };
        let index = self
            .locations
            .borrow()
            .iter()
            .position(|location| location.id == id);
        let Some(index) = index else {
            return;
        };
        let Some(row) = self.list.row_at_index(index as i32) else {
            return;
        };

        self.updating.set(true);
        self.list.select_row(Some(&row));
        self.updating.set(false);
    }

    fn rebuild(&self, locations: Vec<Location>) {
        self.updating.set(true);

        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }

        let active = self.state.settings.active_location_id();
        let mut selected = None;
        for location in &locations {
            let row = location_row(location);
            self.list.append(&row);
            if Some(location.id) == active {
                selected = Some(row);
            }
        }

        *self.locations.borrow_mut() = locations;
        self.empty.set_visible(self.locations.borrow().is_empty());
        if let Some(row) = selected {
            self.list.select_row(Some(&row));
        }

        self.updating.set(false);
    }
}

impl Drop for SidebarView {
    fn drop(&mut self) {
        self.task.borrow_mut().take();
    }
}

fn location_row(location: &Location) -> gtk::ListBoxRow {
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    content.set_margin_top(8);
    content.set_margin_bottom(8);
    content.set_margin_start(10);
    content.set_margin_end(10);

    let icon = gtk::Image::from_icon_name("find-location-symbolic");
    icon.set_pixel_size(16);
    icon.set_valign(gtk::Align::Center);
    content.append(&icon);

    let texts = gtk::Box::new(gtk::Orientation::Vertical, 1);
    texts.set_hexpand(true);
    texts.set_valign(gtk::Align::Center);

    let name = gtk::Label::new(Some(&location.name));
    name.add_css_class("sidebar-location-name");
    name.set_xalign(0.0);
    name.set_ellipsize(gtk::pango::EllipsizeMode::End);
    texts.append(&name);

    let subtitle = location
        .region_country()
        .unwrap_or_else(|| location.coordinates.to_plain_string());
    let subtitle_label = gtk::Label::new(Some(&subtitle));
    subtitle_label.add_css_class("sidebar-location-sub");
    subtitle_label.set_xalign(0.0);
    subtitle_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    texts.append(&subtitle_label);

    content.append(&texts);

    let row = gtk::ListBoxRow::new();
    row.set_child(Some(&content));
    row.set_tooltip_text(Some(&format!(
        "{} · {}",
        location.name,
        location.coordinates.to_plain_string()
    )));
    row
}
