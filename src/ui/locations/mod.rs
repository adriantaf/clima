pub mod coordinates_view;
pub mod dialog;
pub mod search_view;

use std::rc::Rc;

use crate::domain::location::Location;

/// Called when the user chooses a location. Implementations persist the
/// selection and close the dialog.
pub type ActivateCallback = Rc<dyn Fn(Location)>;
/// Shows a transient message inside the locations dialog.
pub type NotifyCallback = Rc<dyn Fn(&str)>;
/// Called when the set of saved locations or the active location changes.
pub type ChangedCallback = Rc<dyn Fn()>;
