// src/key_menu/mod.rs
//! A bottom-right label/value popup, inspired by Helix's prefix-key menu.
//!
//! Build [`KeyMenuData`] from label/value pairs, open it with
//! [`KeyMenuData::show_intent`], and render it with [`render_key_menu`]. The
//! labels and values are arbitrary display strings. The menu deliberately has
//! no selection state: any input interpretation remains application-owned.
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
pub use ui::{KeyMenuTheme, bottom_right_key_menu_area, render_key_menu};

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
