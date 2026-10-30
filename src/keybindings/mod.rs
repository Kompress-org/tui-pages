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
mod action_macro;
mod action_registry;
mod builtin;
mod config;
mod preset;

pub use action_macro::{ActionMacroError, ActionMacroRegistry, ActionMacroResume};
pub use action_registry::ActionRegistry;
// The routing target a keymap is keyed on, and the expanded macro inside it,
// are implementation details of how the runtime dispatches a binding.
// Applications only ever name their own action type.
pub(crate) use action_macro::BindingTarget;
pub(crate) use config::export_to_toml;

pub use action::{
    NavigationAction, NavigationActionInfo, ParseNavigationActionError, navigation_action_infos,
    navigation_action_outcome, try_standard_navigation_action,
};
pub use builtin::{
    BuiltinNavigationPreset, ParseBuiltinNavigationPresetError, VimAction,
    bind_builtin_general_defaults, bind_builtin_global_defaults, bind_builtin_navigation_defaults,
    bind_emacs_general_defaults, bind_emacs_global_defaults, bind_emacs_navigation_defaults,
    bind_helix_general_defaults, bind_helix_global_defaults, bind_helix_navigation_defaults,
    bind_vscode_general_defaults, bind_vscode_global_defaults, bind_vscode_navigation_defaults,
    bind_vim_general_defaults, bind_vim_global_defaults, bind_vim_navigation_defaults,
    emacs_preset_toml, helix_preset_toml, vscode_preset_toml, try_standard_vim_action, vim_action_outcome,
    vim_preset_toml,
};
pub use config::{
    BindingNotice, BindingStore, KeybindingConfig, KeybindingConfigError, KeybindingInheritance,
    KeybindingReport, RawKeymap, RawKeymapBinding, RawKeymapSection,
};
pub use preset::{
    NavigationConflictPolicy, NavigationPreset, NavigationPresetBinding, NavigationPresetError,
    NavigationPresetIssue, NavigationPresetSection, apply_navigation_preset_toml,
    remap_navigation_preset_toml,
};
