// src/keybindings/mod.rs
//! Editor-style default keybinding presets (Vim, Emacs, Helix, VS Code, …).
//!
//! All preset sources live in this module directory. See [`README.md`](README.md) in this folder.
//!
//! # Usage
//!
//! ```ignore
//! use tui_pages::prelude::*;
//!
//! TuiPages::builder(view)
//!     .vim_defaults()?  // or .emacs_defaults() / .helix_defaults() / .vscode_defaults() — pick one
//!     .build();
//! ```
//!
//! # Choosing a configuration entry point
//!
//! Use `keybindings_toml` when the application stores tui-pages' generic
//! `[keymap.*]` / `[canvas]` TOML format. Use `keybindings_config` when another
//! layer has already parsed an application-specific format into a
//! [`KeybindingConfig`]. The structured path avoids serializing parsed data back
//! to TOML only for tui-pages to parse it again. Both paths produce the same
//! runtime configuration; neither API reads or writes files.

mod action;
#[cfg(feature = "default")]
mod action_macro;
#[cfg(feature = "default")]
mod action_registry;
#[cfg(feature = "default")]
mod binding;
mod builtin;
#[cfg(feature = "canvas-keybindings")]
mod canvas_keybindings;
#[cfg(feature = "default")]
mod config;
pub(crate) mod key;
mod preset;

#[cfg(feature = "default")]
pub use action_macro::{ActionMacroError, ActionMacroRegistry, ActionMacroResume};
#[cfg(feature = "default")]
pub use action_registry::ActionRegistry;
// The routing target a keymap is keyed on, and the expanded macro inside it,
// are implementation details of how the runtime dispatches a binding.
// Applications only ever name their own action type.
#[cfg(feature = "default")]
pub(crate) use action_macro::{ActionMacro, BindingTarget};
#[cfg(feature = "default")]
pub(crate) use config::{KeybindingSources, export_to_toml};

pub use action::{
    NavigationAction, NavigationActionInfo, ParseNavigationActionError, navigation_action_infos,
};
#[cfg(feature = "default")]
pub use binding::{
    apply_navigation_preset_toml, bind_builtin_general_defaults, bind_builtin_global_defaults,
    bind_builtin_navigation_defaults, bind_emacs_general_defaults, bind_emacs_global_defaults,
    bind_emacs_navigation_defaults, bind_helix_general_defaults, bind_helix_global_defaults,
    bind_helix_navigation_defaults, bind_vim_general_defaults, bind_vim_global_defaults,
    bind_vim_navigation_defaults, bind_vscode_general_defaults, bind_vscode_global_defaults,
    bind_vscode_navigation_defaults, navigation_action_outcome, remap_navigation_preset_toml,
    try_standard_navigation_action, try_standard_vim_action, vim_action_outcome,
};
pub use builtin::{
    BuiltinNavigationPreset, ParseBuiltinNavigationPresetError, VimAction, emacs_preset_toml,
    helix_preset_toml, vim_preset_toml, vscode_preset_toml,
};
#[cfg(feature = "default")]
pub use config::{
    BindingNotice, BindingStore, KeybindingConfig, KeybindingConfigError, KeybindingInheritance,
    KeybindingReport, RawKeymap, RawKeymapBinding, RawKeymapSection,
};
#[cfg(feature = "canvas-keybindings")]
pub use canvas_keybindings::canvas_profile_from_keymap;
pub use key::{Key, KeyStroke, ParseKeyError, parse_key_sequence, parse_key_stroke};
pub use preset::{
    NavigationConflictPolicy, NavigationPreset, NavigationPresetBinding, NavigationPresetError,
    NavigationPresetIssue, NavigationPresetSection,
};
