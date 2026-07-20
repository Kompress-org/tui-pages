//! Compact, selectable completions for inputs such as a command line.
//!
//! Applications own filtering and what accepting an entry means. This module
//! owns only generic completion content, selection, scrolling, and rendering.

mod state;
mod ui;

pub use state::{CompletionEntry, CompletionMenuData};
pub use ui::{CompletionMenuTheme, completion_menu_height, render_completion_menu};
