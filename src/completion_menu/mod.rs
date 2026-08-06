// src/completion_menu/mod.rs
//! Compact, selectable completions for inputs such as a command line.
//!
//! Applications own filtering and what accepting an entry means. This module
//! owns only generic completion content, selection, scrolling, and rendering.

mod state;
mod ui;

pub use state::{CompletionEntry, CompletionMenuData};
pub use ui::{
    CompletionDescriptionTheme, CompletionMenuTheme, completion_description_height,
    completion_menu_height, render_completion_description, render_completion_menu,
};
