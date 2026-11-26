# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- VS Code navigation preset with arrow-key focus, Ctrl+Q quit, and buffer/pane bindings.
- `[prompt]` keys in the Vim, Emacs, and VS Code preset files, matching Helix.
- `picker-query` feature: the picker's `%command` query parser without the terminal
  picker, for frontends that are not terminals. `tui` turns it on.
- `canvas_key_default_binding_catalog(preset)` to inspect all canvas key bindings for a
  preset, including widget-specific actions.
- `TuiPagesBuilder::canvas_defaults_with_preset` and `canvas_keybindings_with_preset` to
  install a chosen canvas preset into the application keymap.
- `live_bindings` and `live_bindings_in_mode` expose the effective keymap with
  binding sources and application, navigation, or macro targets. Mode-scoped
  key lookups, non-consuming binding reports, and canvas profile snapshots
  support help and keymap views.
- Typed, application-owned pane state lets panes showing the same view keep
  independent cursors, scroll offsets, or selections. A split can initialize
  the new pane from the source pane's view and state.

### Changed

- **Breaking:** `FocusManager::activate` now returns `bool` (`true` when it entered a
  non-empty section, `false` otherwise) instead of `()`.
- **Breaking:** `analyze_canvas_overlaps<A>` now requires `A: PartialEq` (in addition to
  `Clone`) to deduplicate reported overlaps.
- **Breaking:** `bind_helix_prompt_defaults(map)` is now `bind_prompt_defaults(preset, map)`.
- **Breaking:** the Vim and Emacs presets bind direction keys to `FocusUp`, `FocusDown`,
  `FocusLeft` and `FocusRight`, like Helix and VS Code. `FocusNext` and `FocusPrev` keep Tab.
- Dialogs treat direction actions as next and previous button.
- **Breaking:** `dialog::handle_key` takes `&mut DialogKeyBindings` and replaces
  `handle_key_with_bindings`. `DialogKeyBindings` has no `Default`: pick a preset with
  `DialogKeyBindings::builtin`.
- **Breaking:** the Helix preset's buffer and pane keys are `space+b+...` and `space+w+...`;
  `g+n` and `g+p` also switch buffers.
- **Breaking:** `c`, `m` and `s` are no longer short for `ctrl`, `alt` and `shift`, so `c+e`
  means press `c`, then `e`.
- A capital letter in a binding is its shifted key: `G` is `shift+g`. It used to mean `g`.
- With `default-features = false`, the new `keybindings` feature provides only the bundled
  presets and the key binding parser (`Key`, `KeyStroke`, `parse_key_sequence`), without
  crossterm. The rest of the framework is on by default.
- **Breaking:** declare application types once with `TuiApplication`.
  `TuiPages`, `TuiPagesBuilder`, `PageSpec`, `PageProvider`, `PageFn`,
  `TuiActionHandler`, `ActionContext`, `RuntimeContext`, `TuiEffect`, and
  `ActionOutcome` now take the application type. `PageProvider<C, S>`,
  `PageFn<C, S>`, and `TuiActionHandler<C, S>` also name their state type.
  `TuiPagesResult<C, S, T>` derives the error from the handler implementation for
  `S` and defaults to event output. The former `TuiApp` alias is removed.
  Construct with `TuiPages::<MyApp>::builder(view, pages, handler)`
  instead of the `.pages(...)` / `.page_fn(...)` / `.handler(...)` chain.
  State is selected per operation and remains externally owned; one runtime
  can accept different borrowed or unsized adapters for events and rendering.
  `CanvasHooks` requires the supplied state to implement `CanvasWidgetState`
  when used; ordinary applications use `NoCanvasHooks`.
- **Breaking:** `FocusTarget::Button` and `Custom` now carry the application's
  typed control ID, shared with `Overlay`. `NavigationRouter` declares its
  control type through `type Control`.
- Register button behavior with `.button(Control::Save, Action::Save)` on
  `PageSpec`. Activation dispatches through normal action layers and the handler;
  a navigation override runs first and can consume or defer activation.
  `tui.is_focused(Control::Save)` checks focus by identity, which survives
  reordering a page's named controls.

- **Breaking:** runtime navigation presets now execute focus, buffer, pane,
  activation, and quit effects directly. Application handlers no longer receive
  wrapped navigation actions from these presets. Register application-specific
  behavior with `.on_navigation(NavigationAction::Activate, Action::Activate)`
  or an override for another navigation action. A handled outcome replaces the
  default; `continue_routing()` requests it. Runtime preset/config methods no
  longer require `From<NavigationAction>` on the application action type.
- Built-in navigation key hints carry navigation metadata unless an application
  override is registered. `key_for_navigation` and `keys_for_navigation` expose
  live navigation bindings; application key lookups include override bindings.
- **Breaking:** `TuiApplication` implementations now specify `type PaneState`.
  Use `()` for applications without per-pane state.
- **Breaking:** exhaustive matches on `TuiEffect` must cover
  `ResetInputRouting`, which drops partial input sequences and paused action
  macros.
- **Breaking:** `NavigationCoordinator::navigate` takes three generic
  parameters, `<V, S, R>`. `S` is the pane state type.

### Fixed

- Non-`Press` key events (such as key releases) no longer trigger actions or disturb
  pending key sequences in `TuiPages::handle_key` and `InputPipeline`.
- Canvas keybinding overlap analysis now matches prefixes and shared modes (`global`,
  `common`, `general`), respects user/runtime overrides and removals, and normalizes
  shifted characters and `BackTab` consistently with `KeyChord::from_event`.
- Canvas `TextArea` widgets now use installed keybindings even without a command line,
  keep vertical keys inside insert/select/pending states, route pastes to an active
  command-line prompt, and handle line-level `CanvasAction` edits via the row model;
  `TextInput` lets `Esc` leave modes and cancel pending commands before exiting the field.
- Inherited keybindings report the source that supplied the effective binding,
  including when an inheritance keeps a default key or replaces an earlier
  inheritance.
- Changing the active pane clears pending input and paused macros, including
  when both panes show the same view. A routing reset during a key handler
  stops that key from reaching later input layers.
- Closing a buffer replaces it in every pane showing it. Pane stepping and
  buffer closing recover from out-of-range active indices.
- Resetting keybindings restores the selected canvas preset's defaults after
  runtime keymap and canvas rebinds.
- Enter leaves a dialog open when it has no selectable button.
- A text-input page keeps its insert cursor when its focused canvas hook has
  no widget on the page.

## [v0.8.46] — 2026-08-16

### Added

- **`place_form_cursor()`** — a new canvas helper that places a form cursor
  after a page-level data transition (loading another record, replacing page
  data) as one atomic operation. It takes a `CursorColumnPlacement` (`Start`,
  `End`, `Preserve`, or an explicit `Column`) and returns the resolved
  `CursorLocation` (field index and column). `CursorLocation` and
  `CursorColumnPlacement` are re-exported from the canvas crate alongside the
  existing editor types, so hosts no longer need to reach into `EditorCore`
  directly to position a cursor.

### Changed

- **`PromptData::set_completions_preserving_cycle()` is gone.** Replacing the
  candidates while a cycle was running meant Tab left the candidates it started
  with after a single step, so the siblings became unreachable. The completion
  menu belongs to the text the user typed: `set_completions()` is the only way
  to replace it, and it ends the cycle. Hosts that want the next level of
  candidates should refresh when the input changes.

- **The canvas cursor types are forwarded under their final names.** The page
  now re-exports `CursorColumnPlacement` and `CursorLocation` from canvas, and
  `place_form_cursor` accepts the placement enum.

## [v0.8.39] — 2026-08-08

### Removed

- **Key sequences no longer expire.** `SequenceTimeout` is gone, along with
  `TuiPagesBuilder::input_timeout`, `input_timeout_ms`, `canvas_sequence_timeout`,
  and `canvas_sequence_timeout_ms`; `InputPipeline::new(registry)` and
  `ChordSequenceTracker::new()` no longer take a timeout. Once a prefix starts it
  waits indefinitely for the chord that resolves it; a sequence ends by matching a
  binding, by matching nothing, or by being reset — never by elapsed time.
  This mattered more once a prefix could be held by several layers at once: the
  keymap and each canvas widget each ran their own independent clock over the
  *same* `g`, so they could disagree about whether the sequence was still alive,
  and `InputRouter` had no clock at all. One rule replaces three. Any key that
  completes no binding (Esc, Ctrl+G, anything unbound) cancels the sequence and is
  itself swallowed, and `reset_input_routing()` still drops everything wholesale.

### Fixed

- **A multi-key prefix is no longer owned by a single input layer.** `g` can open
  a keymap binding (`g d`) and a canvas motion (`g h`) at the same time; both
  layers now hold the prefix and the key that follows decides which resolves.
  Previously the first layer to claim a prefix became the sticky owner, so a
  host binding like `go_to_definition = ["g d"]` silently killed every `g…`
  motion in the Helix and Vim presets — the editor never saw the key.
  Losing layers are told to abandon the prefix, so it cannot leak into the next
  keystroke, and a sequence that resolves nowhere reports `Cancelled` — its
  final key is neither re-arbitrated as a fresh key nor typed as text.
  Arbitration follows the rule both engines already apply internally: an exact
  match beats a longer binding it prefixes, now across layers as well as within
  one.

### Changed

- **`InputHint::action` is now `HintTarget<A>`** rather than a bare `A`, so hints
  can come from layers whose actions the host's action type does not model.
  `HintTarget::Action(A)` is a host binding; `HintTarget::Layer { name,
  description }` is a foreign layer's action, both borrowed because a layer's
  action vocabulary is compile-time constant. Carrying the description means a
  which-key menu renders editor motions in the same prose as its own bindings
  instead of humanising a config name. Build them with
  `InputHint::action(..)` / `InputHint::layer(..)`. Canvas motions with no
  `CanvasAction` equivalent (`gs` → `goto_first_nonwhitespace`) are reported
  intact instead of being dropped.
- **Canvas hooks report what they are waiting for.** A mid-sequence widget used
  to return `Waiting(vec![])`, which rendered no menu; it now returns the
  editor's continuations. A pending count, operator, or literal-char capture
  still reports no hints — those have no fixed menu — and shows no menu.
- **A bracketed paste now cancels a pending key sequence.** `handle_paste`
  resets input routing before dispatching, so a paste arriving mid-`g` drops the
  prefix rather than being folded into it. Previously the sequence survived the
  paste. This is easier to reach now that a prefix no longer expires on its own.
- **Which layer wins an identical binding depends on the input context.** When
  the keymap and a canvas widget bind the *same* sequence, `InputLayerContext`
  decides: `Command` resolves in the keymap, `Select` and `Text` resolve in the
  widget. (A binding that merely *prefixes* another is unaffected — there the
  exact match wins regardless of layer.) `analyze_canvas_overlaps` already
  reports these overlaps with the winning side for a given context; this simply
  documents the rule it encodes.

### Added

- **`CanvasFormEditorHost` / `CanvasTextAreaHost` / `CanvasTextInputHost` gained
  `sequence_hints()` and `abandon_sequence()`**, both defaulted, so existing
  host implementations keep compiling.

## [v0.8.37] — 2026-08-03

### Added

- **New `prompt` module** — reusable state and semantic actions for command
  prompts. Exposes `PromptData` (text, input state, completion data, history and
  completion navigation) plus `PromptAction` / `PromptEffect`, and a
  `bind_helix_prompt_defaults` helper.
- **New `interaction` module** — a shared vocabulary for routing actions and
  bubbling: `ActionExecution`, `ActionRouting`, `ActionTicket`, `RoutingOutcome`,
  and the `route_choice` / `route_rows` helpers.
- **Ordered action macros** — keymaps can define named macro sequences
  (e.g. `saveandexit = ["save", "exit"]`) via `action_macros_toml`. Synchronous
  actions run in order; pending actions pause the macro until
  `resume_action_macro` is called; a failure cancels the remaining actions.
- **Keybinding reports** — a `RuntimeKeybindingReport` facade exposes notices
  (default overrides, conflicts, skipped bindings) produced by keymap loads and
  remaps, readable through `take_keybinding_report`.
- **Helix prompt keymap section** — the Helix preset now ships a `[prompt]`
  section binding `move_next`/`move_previous`, `completion_next`/`completion_previous`,
  `select`, and `exit`.
- **Interaction bubbling** — element interactions can bubble through a registered
  set of layers/contexts, routed by page/enum context, with runtime tests covering
  the bubbling behavior.

### Changed

- **Picker, suggestions, and command bar redesigned** — the picker, suggestion
  input, and command bar were reworked on top of the shared `prompt` /
  `interaction` architecture, generalizing movement handling across elements.
- **Aliases are now macros** — keybinding aliases were replaced by the ordered
  action-macro mechanism, and the runtime API was polished to hide the internal
  routing-target distinction behind the report facade.
- **Jiff local display** — local display of temporal values is now separated from
  their stored/canonical form.
- **Canvas keybindings moved** — canvas field-editing keybindings are now provided
  by the canvas crate (with `canvas_interaction_default_bindings`) rather than
  defined here.

### Fixed

- **Static typed-slice design** — the bubbling/runtime layering was refactored to
  a typed-slice/page-enum design, with the prior in-code test scaffolding removed
  and moved into `tests/runtime.rs`.

---

## [v0.8.31] — 2026-07-21

### Added

- **Bottom panel improvements** — the bottom panel subsystem received significant
  enhancements with more flexible layout, improved command line rendering, and better
  status line information hierarchy.
- **Keymap styling** — keymap display styling introduced for a cleaner, more readable
  presentation of keybinding information in the UI.
- **Max-width validation** — known input types now enforce maximum width validation,
  preventing data entry that exceeds backend field limits.
- **Picker textinput line break** — the picker's text input now properly handles line
  breaks, improving multi-line search query editing.
- **Benchmarking suite** — initial benchmark infrastructure (`benches/phonenumber.rs`)
  for performance testing of high-frequency rendering paths.

### Changed

- **Helix styling fixes** — resolved various styling inconsistencies when using Helix
  keybinding profiles, aligning UI colors and highlights with user expectations.
- **Completion menu UI polished** — the completion menu dropdown rendering was refined
  with improved item display, selection highlighting, and scroll behavior.
- **Dialog UI refined** — dialog rendering received visual polish for consistent
  border treatment, button alignment, and content spacing.
- **Key menu UI improved** — the keybinding reference menu rendering was polished with
  better category grouping and visual hierarchy.
- Picker UI rendering tuned for tighter spacing and better alignment within overlays.

### Fixed

- Helix-compatible styling now correctly applies to all UI surfaces (canvas, dialogs,
  picker, completion menus).

---

## [v0.8.30] — 2026-07-20

### Added

- **Command bar palette** — a searchable command palette for discovering and executing
  available commands by name, with fuzzy matching via nucleo. Implemented across 5
  refinement iterations with optimized layout and interaction.
- **Keymenu module** — a dedicated keybinding reference menu (`src/key_menu/`) showing
  all registered keybindings grouped by category, with search and navigation support.
- **Completion menu module** — a dedicated completion menu system (`src/completion_menu/`)
  providing autocomplete suggestions during text input, with state management and
  rendering.
- **Domain-specific diagnostic examples** — new example applications demonstrating
  form validation for commonly used data types:
  - **IBAN diagnostics** — International Bank Account Number input and validation.
  - **GTIN diagnostics** — Global Trade Item Number with 4 format variant support.
  - **Email diagnostics** — email address input with format validation.
  - **Phone number diagnostics** — phone number input with international format
    validation and formatting.
  - **Credit card diagnostics** — credit card number input with Luhn check.
  - **Jiff diagnostics** — timezone-aware datetime, date, and time editing with
    Jiff temporal types.
- **Dual visibility/non-visibility lists** — a new list system enabling dynamic
  show/hide toggling for UI elements (BREAKING CHANGE). Provides granular control
  over which fields, columns, and components are visible.
- **Jiff example theme** — a complete example application with Catppuccin Macchiato
  theme and Jiff temporal type integration.
- **Mouse support example** — basic mouse click support (select, scroll) demonstrated
  in an example application.
- **Catppuccin Helix theme license** — proper license attribution for the bundled
  Catppuccin theme files.
- **Phone number rendering optimized** — performance improvements for phone number
  row display in the picker and forms.
- **Picker suggestions style fixed** — corrected the suggestion popup styling in the
  picker overlay for better readability.

### Changed

- **Keymenu expanded** — the key menu system grew from a basic widget to a full module
  with state management, search, and categorized display.
- **Dual list system polished** — the visibility/non-visibility dual list system was
  refined through multiple iterations for stability and UX.
- **Picker improvements** — the picker overlay received multiple fixes for autocomplete
  behavior, scope parsing, and suggestion rendering.
- **Example infrastructure** — all diagnostic examples were organized under
  `examples/canvas/` with consistent structure and workspace integration.

---

## [v0.8.29] — 2026-07-19

### Added

- **Jiff TUI integration** — Jiff-based temporal types are now fully integrated into
  the canvas UI layer:
  - `UserDateTime` input handling with timezone conversion in form fields.
  - Timezone-aware display and editing across all temporal input surfaces.
  - Canvas integration for datetime, date, and time field types.
- **Jiff diagnostic example** — a complete example application demonstrating all
  temporal field types with timezone handling.
- **Picker suggestions style** — corrected styling for the picker suggestion popup,
  ensuring proper color contrast and alignment.
- **SEL mode disabling** — the SEL (selection) mode can now be properly disabled,
  giving applications explicit control over whether selection mode is available.

### Changed

- **Picker behavior refined** — the picker autocomplete and suggestion display were
  polished for better UX, with style corrections for the suggestions dropdown.
- **Test suite corrected** — integration tests updated to match the new temporal and
  picker behavior changes.

---

## [v0.8.20] — 2026-07-12

### Added

- **Error/warning underline rendering** — form fields with validation errors now
  display underlined highlights for error and warning states, providing clear visual
  feedback for invalid inputs.
- **Error dialog display** — improved error rendering in dialog components, with
  styled error messages and iconography.
- **Text wrapping in forms** — form text inputs now correctly wrap text within their
  allocated width, improving the editing experience for long content.

### Changed

- **Canvas error surface** — the canvas error rendering was enhanced to support
  underline-based error indicators alongside existing border color changes.
- **Theme default styles** — default theme styles updated to support error and warning
  underline colors.

---

## [v0.8.18] — 2026-07-04

### Added

- **Observable canvas form editor changes** — the canvas form editor now surfaces
  editor change events to the application layer, enabling apps to react to in-line
  edits in real time. This includes:
  - Change notifications when form field values are modified.
  - Dirty state tracking for individual field editors.
  - Callback hooks for applications to respond to edits without polling.

### Changed

- **Canvas runtime integration** — the runtime module was extended to propagate
  editor change events from the canvas form surface to the application's event
  handler pipeline.

---

## [0.8.12] - 2026-06-22

### Changed

- **Canvas render functions now render without cursor by default**: `render_canvas()` and
  `render_canvas_with_options()` no longer draw the canvas-owned cursor cell — they
  delegate to the new `_without_cursor` variants; callers that need cursor rendering
  should use the upstream `tui-canvas` functions directly or handle cursor management
  themselves
- Added `render_canvas_without_cursor()` and `render_canvas_with_options_without_cursor()`
  as explicit public wrappers for rendering without canvas cursor cells

---

## [0.8.11] - 2026-06-22

### Added
- `DialogTheme::error_styled()` and `DialogTheme::success_styled()` — semantic error/success
  dialog themes using the `error` and `success` role colors from `ThemeStyles`, with
  background and button-active colors falling back to built-in defaults
- `render_dialog_error()`, `render_dialog_success()`,
  `render_dialog_error_with_button_renderer()`,
  `render_dialog_success_with_button_renderer()` — convenience render functions for
  error- and success-styled dialogs, with and without custom button renderers
- `PickerCommandQuery`, `PickerCommandClause`, `PickerCommandArgument`,
  `PickerCommandSpec` — structured command-query types for the picker, splitting input
  into scoped commands with typed arguments and selection queries
- `parse_picker_command_query()` and `parse_picker_command_query_with_specs()` — public
  API for parsing picker command queries with optional command specs
- `PickerScope::with_suppressed_value_completion()` — suppress value autocompletion for
  scopes where the typed value is already a known identifier
- `PickerScope::with_value_replacement_completion()` — autocomplete replaces the freeform
  value text with the completion key value rather than appending as a suffix
- `PickerScope::with_command_argument()` — mark a scope as requiring a command argument
  for accurate scope-boundary detection

### Changed
- **Picker query parsing refactored**: picker command parsing, scope-based autocomplete,
  and query handling moved into a new `src/picker/query.rs` module, replacing ad-hoc
  string splitting with the structured `PickerCommandQuery` parser
- `ThemeRole::Selection` fallback chain now includes `ui.selection.primary` before
  `ui.selection` for improved Helix theme compatibility
- `CanvasTheme` for `ThemeStyles`: `input_active()` no longer patches `text_focus` on top
  of `cursorline` — uses only `cursorline` for cleaner input highlight
- `update_default_cursor_style()` for `Active` mode now hides the cursor instead of
  showing it, making cursor visibility terminal-agnostic
- Picker results list vertical margin reduced from 1 to 0 for tighter rendering
- Canvas dependency bumped to `0.8.11`
- Error/success dialog render functions re-exported from crate root and prelude
  (behind `tui` feature)

### Fixed
- Selection highlight (`ui.selection.primary`) and normal text highlight resolved
  correctly for Helix-compatible themes
- Cursor highlight on canvas input no longer double-patches with `text_focus`, fixing
  contrast issues
- Picker autocomplete correctly handles suppressed-value scopes with optional suffix
  completion after argument-space boundaries
- Picker value-replacement autocomplete preserves previous scope clauses in multi-scope
  queries
- Cursor behavior made terminal-agnostic, avoiding visibility inconsistencies across
  terminals

---

## [0.8.2]

### Changed
- Rust edition bumped to 2024

## [0.8.1]

### Added
- Canvas high-level API for forms, textareas, and bottom panels
- mdbook canvas documentation support
- Examples for high-level canvas API (`form_helix`, `form_vim`, `textarea_helix_minimal`,
  `textarea_vim_minimal`)
- Paste support in canvas textareas via clipboard integration
- Exit-pane now automatically shifts focus to the next available pane
- Dialog keybindings are now preset-driven (Vim, Emacs, Helix)
- Re-exported canvas keybinding profile APIs for downstream consumers

### Changed
- Canvas crate internals reworked to v0.8.0 with cleaner lifetime management
- General preset bindings reused across dialogs instead of per-preset duplicates

### Fixed
- Textarea high-level API line count not properly tracked on text operations

## [0.7.5] - 2026-06-05

### Added
- Customizable form row widths per row
- Customizable field widths per form field
- Bottom panel component built from the canvas crate
- Undo and redo support in canvas text areas
- Keybinding production version with default presets

### Changed
- Removed unnecessary lifetimes in core types
- Cleaned up keybinding integration with the canvas crate
- Examples now use default keybinding presets

## [0.7.4] - 2026-06-01

### Added
- First-class canvas crate support integrated into tui-pages
- Full canvas example with form, textarea, and suggestion surfaces
- Vim, Emacs, and Helix keybinding presets for page navigation
- Top-level `keybindings/` directory with TOML-based presets and README
- Textarea suggestion support via canvas input

### Changed
- Textarea migrated to new canvas API
- Removed deprecated box-based API in favor of canvas traits

## [0.7.3] - 2026-05-31

### Added
- Professional-grade README

### Fixed
- Production input issues
- KeyChord and sequence handling requiring `+` separator

## [0.7.2] - 2026-05-30

### Added
- mdbook documentation improvements
- Professional README with adjusted release tags

## [0.7.1] - 2026-05-30

### Fixed
- Examples and mdbook fixed for production use
- README typo corrected

## [0.7.0] - 2026-05-30

### Added
- New architecture with modular page system
- Minimal and full working examples
- Built-in dialog support rendering out of the box
- Buffer-based example and generalization
- Page function alias (`PageFn`) for improved UX
- Clamping and wrapping modes now configurable by the user
- KeyChord support with composable sequences
- mdbook documentation with Catppuccin theme

### Changed
- Dialog and picker components are no longer hardcoded
- Modes system adjusted for better ergonomics
- README rewritten with professional style
- License added (MIT)

## [0.1.1] - 2026-05-26

### Added
- Error handling improvements
- More generalization across components
- Demo example

### Fixed
- Shift+Tab not working in tab navigation

## [0.1.0] - 2026-05-25

### Added
- Initial port from the client library
- Core TUI multi-page navigation system

[v0.8.31]: https://gitlab.com/filipriec/tui-pages/-/compare/v0.8.30...v0.8.31
[v0.8.30]: https://gitlab.com/filipriec/tui-pages/-/compare/v0.8.29...v0.8.30
[v0.8.29]: https://gitlab.com/filipriec/tui-pages/-/compare/v0.8.20...v0.8.29
[v0.8.20]: https://gitlab.com/filipriec/tui-pages/-/compare/v0.8.18...v0.8.20
[v0.8.18]: https://gitlab.com/filipriec/tui-pages/-/compare/v0.8.12...v0.8.18
[Unreleased]: https://gitlab.com/filipriec/tui-pages/-/compare/v0.8.31...HEAD
[0.8.12]: https://gitlab.com/filipriec/tui-pages/-/compare/v0.8.11...v0.8.12
[0.8.11]: https://gitlab.com/filipriec/tui-pages/-/compare/v0.8.10...v0.8.11
[0.8.10]: https://gitlab.com/filipriec/tui-pages/-/compare/v0.8.9...v0.8.10
[0.8.9]: https://gitlab.com/filipriec/tui-pages/-/compare/v0.8.8...v0.8.9
[0.8.8]: https://gitlab.com/filipriec/tui-pages/-/compare/v0.8.6...v0.8.8
[0.8.6]: https://gitlab.com/filipriec/tui-pages/-/compare/v0.8.5...v0.8.6
[0.8.5]: https://gitlab.com/filipriec/tui-pages/-/compare/v0.8.4...v0.8.5
[0.8.4]: https://gitlab.com/filipriec/tui-pages/-/compare/v0.8.3...v0.8.4
[0.8.3]: https://gitlab.com/filipriec/tui-pages/-/compare/v0.8.2...v0.8.3
[0.8.2]: https://gitlab.com/filipriec/tui-pages/-/compare/v0.8.1...v0.8.2
[0.8.1]: https://gitlab.com/filipriec/tui-pages/-/compare/v0.7.5...v0.8.1
[0.7.5]: https://gitlab.com/filipriec/tui-pages/-/compare/v0.7.4...v0.7.5
[0.7.4]: https://gitlab.com/filipriec/tui-pages/-/compare/v0.7.3...v0.7.4
[0.7.3]: https://gitlab.com/filipriec/tui-pages/-/compare/v0.7.2...v0.7.3
[0.7.2]: https://gitlab.com/filipriec/tui-pages/-/compare/v0.7.1...v0.7.2
[0.7.1]: https://gitlab.com/filipriec/tui-pages/-/compare/v0.7.0...v0.7.1
[0.7.0]: https://gitlab.com/filipriec/tui-pages/-/compare/v0.1.1...v0.7.0
[0.1.1]: https://gitlab.com/filipriec/tui-pages/-/compare/v0.1.0...v0.1.1
[0.1.0]: https://gitlab.com/filipriec/tui-pages/-/tree/v0.1.0
