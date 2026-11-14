use std::rc::Rc;

use adw::prelude::*;

use crate::domain::location::Location;
use crate::i18n::t;
use crate::ui::locations::coordinates_view::CoordinatesView;
use crate::ui::locations::search_view::SearchView;
use crate::ui::locations::{ActivateCallback, ChangedCallback, NotifyCallback};
use crate::ui::state::AppState;

/// The modal location selector and the view objects backing it.
///
/// The GTK widgets already keep their own state alive, but the `Rc` view
/// wrappers own the background tasks and the signal callbacks. Keeping them
/// next to the dialog ensures they outlive the `build` call without creating a
/// reference cycle back to the dialog.
pub struct LocationDialog {
    dialog: adw::Dialog,
    _search_view: Rc<SearchView>,
    _coordinates_view: Rc<CoordinatesView>,
}

impl LocationDialog {
    /// Builds the modal location selector.
    ///
    /// The dialog contains two views: place search and manual coordinates. Both
    /// views persist their selection through the application service and then
    /// invoke the supplied callback.
    pub fn build(state: Rc<AppState>, on_changed: ChangedCallback) -> Self {
        let dialog = adw::Dialog::new();
        dialog.set_title(t("locations.add"));
        dialog.set_content_width(560);
        dialog.set_content_height(620);

        let toasts = adw::ToastOverlay::new();
        let toasts_weak = toasts.downgrade();
        let notify: NotifyCallback = Rc::new(move |message: &str| {
            if let Some(toasts) = toasts_weak.upgrade() {
                toasts.add_toast(adw::Toast::new(message));
            }
        });

        let dialog_weak = dialog.downgrade();
        let settings_state = Rc::clone(&state);
        let activation_changed = Rc::clone(&on_changed);
        let activation_notify = Rc::clone(&notify);
        let activate: ActivateCallback = Rc::new(move |location: Location| {
            match settings_state
                .settings
                .set_active_location_id(Some(location.id))
            {
                Ok(()) => {
                    activation_changed();
                    if let Some(dialog) = dialog_weak.upgrade() {
                        let _ = dialog.close();
                    }
                }
                Err(error) => activation_notify(&error.user_message()),
            }
        });

        let search_view = SearchView::new(
            Rc::clone(&state),
            Rc::clone(&activate),
            Rc::clone(&notify),
            Rc::clone(&on_changed),
            dialog.downgrade(),
        );
        let coordinates_view =
            CoordinatesView::new(Rc::clone(&state), activate, Rc::clone(&notify));

        let stack = adw::ViewStack::new();
        stack.add_titled(
            search_view.widget(),
            Some("search"),
            t("locations.search.button"),
        );
        stack.add_titled(
            coordinates_view.widget(),
            Some("coordinates"),
            t("locations.coords.title"),
        );

        let switcher = adw::ViewSwitcher::new();
        switcher.set_stack(Some(&stack));
        switcher.set_policy(adw::ViewSwitcherPolicy::Wide);

        let header = adw::HeaderBar::new();
        header.set_title_widget(Some(&switcher));

        let close_button = gtk::Button::from_icon_name("window-close-symbolic");
        close_button.set_tooltip_text(Some(t("app.startup.error.close")));
        close_button.add_css_class("flat");
        let dialog_weak = dialog.downgrade();
        close_button.connect_clicked(move |_| {
            if let Some(dialog) = dialog_weak.upgrade() {
                let _ = dialog.close();
            }
        });
        header.pack_start(&close_button);

        let toolbar = adw::ToolbarView::new();
        toolbar.set_top_bar_style(adw::ToolbarStyle::Flat);
        toolbar.add_top_bar(&header);
        toolbar.set_content(Some(&stack));

        toasts.set_child(Some(&toolbar));
        dialog.set_child(Some(&toasts));

        Self {
            dialog,
            _search_view: search_view,
            _coordinates_view: coordinates_view,
        }
    }

    pub fn present(&self, parent: Option<&impl IsA<gtk::Widget>>) {
        self.dialog.present(parent);
    }

    pub fn connect_closed<F>(&self, callback: F) -> gtk::glib::SignalHandlerId
    where
        F: Fn(&adw::Dialog) + 'static,
    {
        self.dialog.connect_closed(callback)
    }
}
