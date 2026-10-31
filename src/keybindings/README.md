# Editor keybinding presets

WARNING - canvas crate keybindings are being used, not passed into this crate

Page-level default keymaps for **tui-pages** (focus, quit, buffers, panes).

## Layout

| File | Purpose |
|------|---------|
| `action.rs` | Shared [`NavigationAction`] enum and `try_standard_navigation_action` |
| `preset.rs` | TOML preset loader and validation |
| `builtin.rs` | Bundled editor presets |
| `key.rs` | Key binding parser |
| `binding.rs` | Binds presets into the runtime (default features only) |
| `presets/vim.toml` | Vim key data → `.vim_defaults()` |
| `presets/emacs.toml` | GNU Emacs key data → `.emacs_defaults()` |
| `presets/helix.toml` | Helix key data → `.helix_defaults()` |
| `presets/vscode.toml` | VS Code key data → `.vscode_defaults()` |

## Without a terminal

With `default-features = false` and the `keybindings` feature (no crossterm), a frontend
that is not a terminal gets the presets and the parser as plain data:
`BuiltinNavigationPreset::preset()`, `NavigationPreset`, `NavigationAction`, and
`parse_key_sequence`. Everything that binds keys into the runtime needs the default features.

## Runtime-owned navigation

Calling `.vim_defaults()`, `.emacs_defaults()`, `.helix_defaults()`, or `.vscode_defaults()` installs
navigation that the runtime executes directly. The application's action enum
does not need a `Nav` variant or `From<NavigationAction>` implementation.
A navigation-only app can use `std::convert::Infallible` as its action type and
declare `type Handler = ()`; pass `()` as the builder’s handler argument.
Workspace bindings remain opt-in through `.vim_navigation_defaults()` and the
corresponding Emacs/Helix/VS Code methods.

Register button actions on `PageSpec` with `.button(control, action)`. Use an
explicit override for custom section activation or quit handling:

```rust,ignore
TuiPages::<AppTypes>::builder(View::Home, page_spec, Handler)
    .vim_defaults()?
    .on_navigation(NavigationAction::Activate, Action::Activate)
    .on_navigation(NavigationAction::Quit, Action::ConfirmQuit)
    .build();
```

Overrides run through the normal application action layers and handler.
`ActionOutcome::none()` consumes the action, allowing a handler to veto Quit;
`ActionOutcome::continue_routing()` requests the built-in behavior. Return
`TuiEffect::Quit` after confirmation. Overrides follow the navigation action
across preset remaps and user keybindings. `key_for_navigation` and
`keys_for_navigation` expose its live keys; `key_for` and `keys_for` also include
navigation keys mapped to an application override.

Built-in navigation names are available automatically to `keybindings_toml`
and runtime configuration reloads. An application action registry only needs
application-specific entries. Low-level `InputRegistry`/preset helpers still
map navigation into the caller's chosen action type for manually driven input.

## Directional focus

Every preset binds its direction keys, such as Helix's `h/j/k/l` and the arrow
keys, to `FocusLeft`, `FocusDown`,
`FocusUp`, and `FocusRight`. Tab and Shift+Tab retain linear next/previous
focus. The runtime applies the linear fallback automatically: left/up become
previous, right/down become next. A page with spatial navigation can override
individual directions with `on_navigation(NavigationAction::FocusLeft,
Action::MoveLeft)`. A handled outcome replaces the default; a
`continue_routing()` outcome lets the runtime apply its linear fallback.

## Add another editor

1. Add `presets/kakoune.toml` using existing [`NavigationAction`] names.
2. Add a `BuiltinNavigationPreset` variant and wire its TOML in `builtin.rs`.
3. Add small compatibility helpers only if you want `.kakoune_defaults()`.
4. Re-export from `src/lib.rs` if you want `tui_pages::…` at the crate root.

For user-editable keymaps, load a TOML string with `NavigationPreset::from_toml`,
`apply_navigation_preset_toml`, `remap_navigation_preset_toml`, or the builder's
`.navigation_preset_toml(...)` / `.remap_navigation_preset_toml(...)`. The
`apply` functions add bindings; the `remap` functions first remove old bindings
for the actions named in the TOML. The public `vim_preset_toml()`,
`emacs_preset_toml()`, `helix_preset_toml()`, and `vscode_preset_toml()` helpers expose starter files
an app can write into a user config directory. Preset sections are mode-aware:

```toml
[general]
mode = "general"
focus_next = ["j", "down", "tab"]
focus_prev = ["k", "up", "shift+tab"]
activate = ["enter"]
leave_section = ["esc"]

[global]
mode = "global"
quit = ["ctrl+c"]
```

For runtime end-user settings, call `tui.remap_navigation_preset_toml(...)`
after reading the user's config. The method validates before mutating the live
keymap and resets any in-progress multi-key sequence after a successful remap.

## Ordered action macros

Applications can load ordered macros after supplying their action registry:

```toml
[macros]
saveandexit = ["save", "exit"]
```

Call `action_macros_toml` before `keybindings_toml`; the macro name can then be
used as an action in any keymap section. Synchronous actions run in order.
Actions that return `ActionExecution::Pending(ticket)` pause the macro until the
application calls `resume_action_macro(ticket, succeeded, state)`. A failure
cancels the remaining actions. An action that is not handled in the current
context does not fail the macro; execution continues with the next action.

If you use the built-in dialog helper, keep a `dialog::DialogKeyBindings` in
your app state and rebuild/remap it from the same TOML; dialogs reuse the
`[general]` focus, activate, and leave-section bindings.

Validation returns `NavigationPresetError::Issues(Vec<NavigationPresetIssue>)`
when the file has one or more problems. The user-facing TOML helpers also emit a
`tracing::warn!`. Issues include unknown actions, bad key strings, empty binding
lists, duplicate bindings inside the TOML, and conflicts with live bindings that
would remain after a remap.

Settings UIs can discover supported actions with `navigation_action_infos()` or
`NavigationAction::infos()`. Each item includes the TOML name, display label,
description, and category.

Pick **one** preset per app (do not combine `.vim_defaults()` and `.emacs_defaults()` on the same mode).

Canvas field editing lives in `src/canvas.rs`, not here.

### Declarative button activation

`PageSpec<AppTypes>::button(Control::Save, Action::Save)` registers a
focus target and its activation action. `Control` also identifies custom
controls and named overlays. The runtime dispatches the focused button's action
through normal action layers and the application handler. Registration order
sets navigation order; `tui.is_focused(Control::Save)` queries identity.

An `on_navigation(NavigationAction::Activate, ...)` override runs first. A handled
outcome consumes activation; `continue_routing()` defers to the button action,
then built-in focus activation if the action also continues. Overlay and modal
focus cannot activate a background button.
