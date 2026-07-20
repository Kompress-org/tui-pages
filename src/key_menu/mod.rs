//! A Helix-style popup for commands available after a prefix key.
//!
//! Build [`KeyMenuData`] from key/description pairs, open it with
//! [`KeyMenuData::show_intent`], and render it with [`render_key_menu`]. The
//! menu deliberately has no selection state: the application handles the next
//! key as usual and clears or replaces the overlay.
//!
//! ```ignore
//! let menu = KeyMenuData::new("goto", [
//!     ("g", "go to first line"),
//!     ("e", "go to last line"),
//! ]);
//! return TuiEffect::Focus(menu.show_intent());
//! ```

mod state;
mod ui;

pub use state::{KeyMenuData, KeyMenuEntry};
pub use ui::{KeyMenuTheme, centered_key_menu_area, render_key_menu};

use crate::focus::{FocusIntent, FocusManager, OverlayFocus};

impl KeyMenuData {
    /// The focus intent that opens this key menu as a non-selectable modal.
    pub fn show_intent<O>(self) -> FocusIntent<O, KeyMenuData> {
        FocusIntent::ShowModal {
            data: self,
            count: 0,
        }
    }
}

/// The key menu currently shown by the focus manager, if any.
pub fn current_key_menu<O>(focus: &FocusManager<O, KeyMenuData>) -> Option<&KeyMenuData> {
    match focus.overlay() {
        Some(OverlayFocus::Modal { data, .. }) => Some(data),
        _ => None,
    }
}
