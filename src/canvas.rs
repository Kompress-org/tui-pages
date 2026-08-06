// src/canvas.rs
//! Integration helpers for using the `canvas` crate with `tui-pages`.
//!
//! Enable the `canvas` feature and make your application action type implement
//! `From<CanvasAction>`. Then `.canvas_defaults()` on the builder installs the
//! standard `FormEditor` keybindings and typed-character action routing, while
//! [`PageSpec::canvas_editor`] keeps the active mode stack in sync with the
//! editor.

use crate::focus::{FocusIntent, FocusTarget};
use crate::input::{
    BindableActionInfo, BindingCatalog, BindingConflict, BindingInfo, BindingLayer, BindingSource,
    CanvasRoutingPrecedence, InputHint, KeyChord, KeyMap,
};
use crate::runtime::{
    ActionContext, ActionOutcome, CanvasHooks, InputLayerContext, KeyHook, KeyHookKind,
    KeyHookOutcome, KeyHookRouting, ModeId, PageSpec, TuiEffect, TuiPagesBuilder, TuiPagesStatus,
    modes,
};
use ::canvas::{InteractionIntent, InteractionMovement};
use crossterm::{
    event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    execute,
};
#[cfg(feature = "tui")]
use ratatui::style::Style;
use ratatui::{Frame, layout::Rect};
use std::io;
use std::marker::PhantomData;

// The `canvas` feature enables the standard canvas surfaces below. Additional
// validation diagnostics are exposed through their own feature.

// --- Base surface ---
pub use ::canvas::integration::focus_handoff::{
    BoundaryExit, HostActionOutcome, execute_action_for_host, execute_action_for_host_with_options,
};
pub use ::canvas::{
    ActionResult, AppMode, CanvasAction, CanvasStatus, DataProvider, EditorState, FieldSemantic,
    FieldSemanticDiagnostic, FieldSemanticDiagnosticSeverity, FieldSemanticInputCapacity,
    FieldVisibility, FieldVisibilityContext, TextFormEventOutcome, TextFormState,
};
/// Credit-card field semantics forwarded from Canvas.
///
/// Values are stored as digits exactly as entered. Valid values can be
/// presented in grouped form, and blank values are accepted.
#[cfg(feature = "credit-card")]
pub use ::canvas::{CreditCardDisplayMode, CreditCardField, CreditCardInputError};
/// Email-address field semantics forwarded from Canvas.
///
/// Values are preserved exactly and validated using the server-compatible
/// `email_address` rules. Blank values are accepted.
#[cfg(feature = "email-address")]
pub use ::canvas::{EmailAddressField, EmailAddressInputError};
/// GTIN field semantics forwarded from Canvas.
///
/// GTIN-8, GTIN-12, GTIN-13, and GTIN-14 values are preserved exactly and
/// validated against their declared length and check digit. Blanks are accepted.
#[cfg(feature = "gtin")]
pub use ::canvas::{GtinField, GtinFormat, GtinInputError};
/// IBAN field semantics forwarded from Canvas.
///
/// Valid input is stored in uppercase electronic form and can be presented in
/// electronic or grouped paper form.
#[cfg(feature = "iban")]
pub use ::canvas::{IbanDisplayMode, IbanField, IbanInputError};
/// Temporal field semantics forwarded from Canvas.
///
/// UserDateTime and Instant share the same local date-time presentation.
/// Instant is intended only for hosts that resolve its offset using the
/// authenticated user's trusted IANA timezone on the backend. Such hosts must
/// opt in through JiffFieldType::from_logical_type_with_authenticated_user_timezone.
#[cfg(feature = "jiff")]
pub use ::canvas::{JiffDateOrder, JiffField, JiffFieldType, JiffInputError};
/// Phone-number field semantics forwarded from Canvas.
///
/// A default country is required to accept national input. Without one, input
/// must carry an international calling code.
#[cfg(feature = "phonenumber")]
pub use ::canvas::{
    PhoneNumberCountry, PhoneNumberDisplayMode, PhoneNumberExtensionError,
    PhoneNumberExtensionField, PhoneNumberField, PhoneNumberFieldGroup, PhoneNumberInputError,
};

// --- Keymap-driven host handoff ---
pub use ::canvas::integration::focus_handoff::{
    HostKeyEventOutcome, boundary_from_key_outcome, handle_key_event_for_host,
    key_outcome_for_vertical_navigation, map_key_event_outcome_for_host,
};
pub use ::canvas::keybindings::{
    CanvasKeyAction, CanvasKeybindingPresetError, KeyStroke,
    try_parse_binding as try_parse_canvas_binding,
};
pub use ::canvas::{
    BuiltinCanvasKeybindingPreset, CanvasActionBinding, CanvasActionKeyBinding,
    CanvasKeyBindingEntry, CanvasKeyBindings, CanvasKeybindingConflictKind,
    CanvasKeybindingProfile, KeyEventOutcome, SequenceTimeout as CanvasSequenceTimeout,
    default_builtin_action_bindings, default_emacs_action_bindings, default_helix_action_bindings,
    default_vim_action_bindings, display_binding, preset,
};

// --- Cursor style ---
pub use ::canvas::CursorManager;

// --- Suggestions ---
pub use ::canvas::{
    SuggestionItem, SuggestionQuery, SuggestionTrigger, render_suggestions_dropdown,
};

// --- Validation ---
pub use ::canvas::validation::limits::{CountMode, LimitCheckResult};
pub use ::canvas::{
    AppliedValidation, CharacterFilter, CharacterLimits, CustomFormatter, DefaultPositionMapper,
    DisplayMask, FormattingResult, PatternFilters, PositionFilter, PositionMapper, PositionRange,
    ValidationConfig, ValidationConfigBuilder, ValidationError, ValidationResult, ValidationRule,
    ValidationSet, ValidationSettings, ValidationState, ValidationSummary,
};

#[cfg(feature = "validation-diagnostics")]
pub use ::canvas::{ValidationDiagnostic, ValidationSeverity};

// --- Computed fields ---
pub use ::canvas::{ComputedContext, ComputedProvider, ComputedState};

// --- GUI: renderers, themes, display options ---
pub use ::canvas::{CanvasDisplayOptions, CanvasTheme, DefaultCanvasTheme, OverflowMode};

#[cfg(feature = "tui")]
impl CanvasTheme for crate::ThemeStyles {
    fn background(&self) -> Style {
        self.background
    }
    fn label(&self) -> Style {
        self.muted
    }
    fn label_active(&self) -> Style {
        self.line_number_selected
    }
    fn input(&self) -> Style {
        self.text
    }
    fn input_active(&self) -> Style {
        self.text.patch(self.cursorline)
    }
    fn selection(&self) -> Style {
        self.selection
    }
    fn cursorline(&self) -> Style {
        self.cursorline
    }
    fn completion(&self) -> Style {
        self.text_inactive
    }
    fn cursor_normal(&self) -> Style {
        self.cursor_normal
    }
    fn cursor_insert(&self) -> Style {
        self.cursor_insert
    }
    fn cursor_select(&self) -> Style {
        self.cursor_select
    }
    fn suggestions(&self) -> Style {
        self.menu
    }
    fn suggestion_selected(&self) -> Style {
        self.menu_selected
    }
    fn warning(&self) -> Style {
        self.warning
    }
    fn error(&self) -> Style {
        self.error
    }
    fn border(&self) -> Style {
        self.window
    }
    fn border_active(&self) -> Style {
        self.text_focus.patch(self.cursor_normal)
    }
}

// Crossterm terminal-input session helpers (raw mode, bracketed paste, mouse
// capture) — the canvas-side complement to [`crate::terminal`] for apps wiring
// up text widgets that need paste support.
pub use ::canvas::integration::crossterm_input::{
    CrosstermInputGuard, CrosstermInputOptions, CrosstermInputSession,
};

// --- Text area ---
pub use ::canvas::textarea::{
    TextAreaCommandLineState, TextAreaEventOutcome, TextAreaLineNumberMode, TextAreaSearchMatch,
    TextOverflowMode,
};
pub use ::canvas::{TextArea, TextAreaDataProvider, TextAreaProvider, TextAreaState};

// --- Command line ---
pub use ::canvas::{
    CommandLine, CommandLineCommand, CommandLineCommandInvocation, CommandLineDispatchError,
    CommandLineEventOutcome, CommandLineMode, CommandLineParseError, CommandLineParsedCommand,
    CommandLinePlacement, CommandLineRegistrationError, CommandLineRegistry, CommandLineState,
    CommandLineSubmit, parse_command_args, parse_command_line,
};

// --- Text input ---
pub use ::canvas::{
    TextInput, TextInputDataProvider, TextInputEventOutcome, TextInputProvider, TextInputState,
};

pub type FormEditor<D> = TextFormState<D>;
pub type FormInputEventOutcome = TextFormEventOutcome;
pub type TextAreaEditor<P> = TextAreaState<P>;
pub type TextInputEditor<P> = TextInputState<P>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultCursorBehavior {
    Hidden,
    Active { mode: AppMode },
    InactiveUnderscore,
}

#[derive(Debug, Clone)]
pub enum CanvasDispatchOutcome<O = (), M = ()> {
    Applied(::canvas::ActionResult),
    Focus(FocusIntent<O, M>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CanvasKeyDispatchOutcome<O = (), M = ()> {
    Consumed(Option<String>),
    PendingSequence,
    NotHandled,
    Focus(FocusIntent<O, M>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CanvasTextWidgetOutcome<O = (), M = ()> {
    Handled,
    Submitted,
    NotHandled,
    Focus(FocusIntent<O, M>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CanvasMutation {
    FormEditor {
        id: usize,
        field_index: usize,
        content_changed: bool,
        field_changed: bool,
    },
}

impl<O, M> CanvasDispatchOutcome<O, M> {
    pub fn into_focus_intent(self) -> Option<FocusIntent<O, M>> {
        match self {
            CanvasDispatchOutcome::Applied(_) => None,
            CanvasDispatchOutcome::Focus(intent) => Some(intent),
        }
    }
}

impl<O, M> CanvasKeyDispatchOutcome<O, M> {
    pub fn into_focus_intent(self) -> Option<FocusIntent<O, M>> {
        match self {
            CanvasKeyDispatchOutcome::Focus(intent) => Some(intent),
            _ => None,
        }
    }
}

impl<O, M> CanvasTextWidgetOutcome<O, M> {
    pub fn into_focus_intent(self) -> Option<FocusIntent<O, M>> {
        match self {
            CanvasTextWidgetOutcome::Focus(intent) => Some(intent),
            _ => None,
        }
    }
}

pub trait CanvasFormEditorHost {
    fn mode(&self) -> AppMode;
    fn has_keybindings(&self) -> bool;
    fn use_keybinding_preset(&mut self, preset: BuiltinCanvasKeybindingPreset);
    fn install_keybindings(&mut self, bindings: CanvasKeyBindings);
    fn set_key_sequence_timeout(&mut self, _timeout: ::canvas::SequenceTimeout) {}
    /// Whether a multi-key command (sequence/count/operator) is mid-flight, so
    /// the runtime keeps routing keys here instead of letting the global keymap
    /// claim the next stroke. Defaults to `false` for hosts without modal state.
    fn is_sequence_pending(&self) -> bool {
        false
    }
    /// The keys that may follow the in-flight sequence, each with the action it
    /// leads to. Empty when nothing is pending, or when the widget is waiting on
    /// something with no fixed menu (a count, an operator's motion, a literal
    /// character). The runtime merges this with the global keymap's hints so a
    /// which-key menu can show both layers under a shared prefix.
    fn sequence_hints(&self) -> Vec<(KeyStroke, CanvasKeyAction)> {
        Vec::new()
    }
    /// Drop the in-flight sequence without running anything, because a different
    /// input layer resolved the keys this widget was still accumulating.
    fn abandon_sequence(&mut self) {}
    fn current_field(&self) -> usize;
    fn canvas_status(&self) -> CanvasStatus;
    fn capture_content(&self) -> Vec<String>;
    fn input_key(&mut self, key: KeyEvent) -> CanvasKeyDispatchOutcome;
    /// Insert pasted (bracketed-paste) text. Returns whether anything was
    /// inserted.
    fn paste(&mut self, text: &str) -> bool;
    fn dispatch_canvas_action(&mut self, action: CanvasAction) -> CanvasDispatchOutcome;
}

impl<D> CanvasFormEditorHost for FormEditor<D>
where
    D: DataProvider,
{
    fn mode(&self) -> AppMode {
        self.core().mode()
    }

    fn has_keybindings(&self) -> bool {
        self.core().has_keybindings()
    }

    fn use_keybinding_preset(&mut self, preset: BuiltinCanvasKeybindingPreset) {
        FormEditor::use_keybinding_preset(self, preset);
    }

    fn install_keybindings(&mut self, bindings: CanvasKeyBindings) {
        FormEditor::set_keybindings(self, bindings);
    }

    fn set_key_sequence_timeout(&mut self, timeout: ::canvas::SequenceTimeout) {
        FormEditor::set_key_sequence_timeout(self, timeout);
    }

    fn is_sequence_pending(&self) -> bool {
        FormEditor::is_sequence_pending(self)
    }

    fn sequence_hints(&self) -> Vec<(KeyStroke, CanvasKeyAction)> {
        FormEditor::sequence_hints(self)
    }

    fn abandon_sequence(&mut self) {
        FormEditor::abandon_sequence(self);
    }

    fn current_field(&self) -> usize {
        self.core().current_field()
    }

    fn canvas_status(&self) -> CanvasStatus {
        self.core().status()
    }

    fn capture_content(&self) -> Vec<String> {
        self.data_provider().capture_content()
    }

    fn input_key(&mut self, key: KeyEvent) -> CanvasKeyDispatchOutcome {
        dispatch_key_event(self, key)
    }

    fn paste(&mut self, text: &str) -> bool {
        matches!(FormEditor::paste(self, text), TextFormEventOutcome::Handled)
    }

    fn dispatch_canvas_action(&mut self, action: CanvasAction) -> CanvasDispatchOutcome {
        dispatch_action(self, action)
    }
}

pub fn canvas_status(editor: &dyn CanvasFormEditorHost) -> CanvasStatus {
    editor.canvas_status()
}

pub trait CanvasTextAreaHost {
    fn mode(&self) -> AppMode;
    fn has_keybindings(&self) -> bool;
    fn use_keybinding_preset(&mut self, preset: BuiltinCanvasKeybindingPreset);
    fn install_keybindings(&mut self, bindings: CanvasKeyBindings);
    fn set_key_sequence_timeout(&mut self, _timeout: ::canvas::SequenceTimeout) {}
    /// Whether a multi-key command (sequence/count/operator/literal-char capture)
    /// is mid-flight, so the runtime keeps routing keys here instead of letting
    /// the global keymap claim the next stroke.
    fn is_sequence_pending(&self) -> bool {
        false
    }
    /// See [`CanvasFormEditorHost::sequence_hints`].
    fn sequence_hints(&self) -> Vec<(KeyStroke, CanvasKeyAction)> {
        Vec::new()
    }
    /// See [`CanvasFormEditorHost::abandon_sequence`].
    fn abandon_sequence(&mut self) {}
    fn commandline_enabled(&self) -> bool {
        false
    }
    fn boundary_for_key(&self, key: &KeyEvent) -> Option<BoundaryExit>;
    fn input_key(&mut self, key: KeyEvent) -> TextAreaEventOutcome;
    /// Insert pasted (bracketed-paste) text. Returns whether anything was
    /// inserted.
    fn paste(&mut self, text: &str) -> bool;
    fn exit_edit_mode(&mut self);
    fn dispatch_canvas_action(&mut self, action: CanvasAction) -> HostActionOutcome;
}

impl<P> CanvasTextAreaHost for TextAreaState<P>
where
    P: TextAreaDataProvider,
{
    fn mode(&self) -> AppMode {
        self.mode()
    }

    fn has_keybindings(&self) -> bool {
        self.core().has_keybindings()
    }

    fn use_keybinding_preset(&mut self, preset: BuiltinCanvasKeybindingPreset) {
        TextAreaState::use_keybinding_preset(self, preset);
    }

    fn install_keybindings(&mut self, bindings: CanvasKeyBindings) {
        TextAreaState::set_keybindings(self, bindings);
    }

    fn set_key_sequence_timeout(&mut self, timeout: ::canvas::SequenceTimeout) {
        self.core_mut().set_key_sequence_timeout(timeout);
    }

    fn is_sequence_pending(&self) -> bool {
        TextAreaState::is_sequence_pending(self)
    }

    fn sequence_hints(&self) -> Vec<(KeyStroke, CanvasKeyAction)> {
        TextAreaState::sequence_hints(self)
    }

    fn abandon_sequence(&mut self) {
        TextAreaState::abandon_sequence(self);
    }

    fn commandline_enabled(&self) -> bool {
        self.commandline().is_some()
    }

    fn boundary_for_key(&self, key: &KeyEvent) -> Option<BoundaryExit> {
        text_area_boundary_for_key(self, key)
    }

    fn input_key(&mut self, key: KeyEvent) -> TextAreaEventOutcome {
        if self.core().has_keybindings() || self.commandline_enabled() {
            match self.handle_key_event(key) {
                KeyEventOutcome::Consumed(_)
                | KeyEventOutcome::Pending
                | KeyEventOutcome::ExitTop
                | KeyEventOutcome::ExitBottom => TextAreaEventOutcome::Handled,
                KeyEventOutcome::NotMatched => TextAreaEventOutcome::Ignored,
            }
        } else {
            self.input(key)
        }
    }

    fn paste(&mut self, text: &str) -> bool {
        matches!(
            TextAreaState::paste(self, text),
            TextAreaEventOutcome::Handled
        )
    }

    fn exit_edit_mode(&mut self) {
        let _ = self.core_mut().exit_edit_mode();
    }

    fn dispatch_canvas_action(&mut self, action: CanvasAction) -> HostActionOutcome {
        HostActionOutcome::Applied(self.core_mut().execute(action))
    }
}

/// A single-row text input. It is driven by the same keybinding engine as the
/// form editor (its inner [`TextFormState`] *is* a [`FormEditor`]), so it is
/// modal and the widget engine is the single decoder for its keys — the
/// textinput just adds inline-suggestion (ghost-suffix) glue on top.
pub trait CanvasTextInputHost {
    fn mode(&self) -> AppMode;
    fn text(&self) -> String;
    fn has_keybindings(&self) -> bool;
    fn install_keybindings(&mut self, bindings: CanvasKeyBindings);
    fn set_key_sequence_timeout(&mut self, _timeout: ::canvas::SequenceTimeout) {}
    /// Whether a multi-key command is mid-flight, so the runtime keeps routing
    /// keys here instead of letting the global keymap claim the next stroke.
    fn is_sequence_pending(&self) -> bool {
        false
    }
    /// See [`CanvasFormEditorHost::sequence_hints`].
    fn sequence_hints(&self) -> Vec<(KeyStroke, CanvasKeyAction)> {
        Vec::new()
    }
    /// See [`CanvasFormEditorHost::abandon_sequence`].
    fn abandon_sequence(&mut self) {}
    fn input_key(&mut self, key: KeyEvent) -> CanvasKeyDispatchOutcome;
    /// Accept the current inline-suggestion suffix (ghost text). Returns whether
    /// a non-empty suffix was inserted.
    fn accept_suggestion_suffix(&mut self) -> bool;
    /// Insert pasted (bracketed-paste) text. Returns whether anything was
    /// inserted.
    fn paste(&mut self, text: &str) -> bool;
    fn set_suggestion_suffix(&mut self, suffix: String);
    fn clear_suggestion_suffix(&mut self);
    fn exit_edit_mode(&mut self);
    fn dispatch_canvas_action(&mut self, action: CanvasAction) -> HostActionOutcome;
}

impl<P> CanvasTextInputHost for TextInputState<P>
where
    P: TextInputDataProvider,
{
    fn mode(&self) -> AppMode {
        self.mode()
    }

    fn text(&self) -> String {
        TextInputState::text(self)
    }

    fn has_keybindings(&self) -> bool {
        self.form().core().has_keybindings()
    }

    fn install_keybindings(&mut self, bindings: CanvasKeyBindings) {
        self.form_mut().set_keybindings(bindings);
    }

    fn set_key_sequence_timeout(&mut self, timeout: ::canvas::SequenceTimeout) {
        self.form_mut().set_key_sequence_timeout(timeout);
    }

    fn is_sequence_pending(&self) -> bool {
        self.form().is_sequence_pending()
    }

    fn sequence_hints(&self) -> Vec<(KeyStroke, CanvasKeyAction)> {
        self.form().sequence_hints()
    }

    fn abandon_sequence(&mut self) {
        self.form_mut().abandon_sequence();
    }

    fn input_key(&mut self, key: KeyEvent) -> CanvasKeyDispatchOutcome {
        dispatch_key_event(self.form_mut(), key)
    }

    fn accept_suggestion_suffix(&mut self) -> bool {
        matches!(
            TextInputState::accept_suggestion_suffix(self),
            TextInputEventOutcome::Handled
        )
    }

    fn paste(&mut self, text: &str) -> bool {
        matches!(
            TextInputState::paste(self, text),
            TextInputEventOutcome::Handled
        )
    }

    fn set_suggestion_suffix(&mut self, suffix: String) {
        TextInputState::set_suggestion_suffix(self, suffix);
    }

    fn clear_suggestion_suffix(&mut self) {
        TextInputState::clear_suggestion_suffix(self);
    }

    fn exit_edit_mode(&mut self) {
        let _ = self.form_mut().exit_edit_mode();
    }

    fn dispatch_canvas_action(&mut self, action: CanvasAction) -> HostActionOutcome {
        execute_action_for_host_with_options(self.form_mut(), action, false)
    }
}

pub trait CanvasWidgetState {
    fn canvas_form_editor_ref(&self, _id: usize) -> Option<&dyn CanvasFormEditorHost> {
        None
    }

    fn canvas_form_editor(&mut self, _id: usize) -> Option<&mut dyn CanvasFormEditorHost> {
        None
    }

    fn canvas_textarea_ref(&self, _focus_index: usize) -> Option<&dyn CanvasTextAreaHost> {
        None
    }

    fn canvas_textarea(&mut self, _focus_index: usize) -> Option<&mut dyn CanvasTextAreaHost> {
        None
    }

    fn canvas_textarea_entered_ref(&self, _focus_index: usize) -> Option<&bool> {
        None
    }

    fn canvas_textarea_entered(&mut self, _focus_index: usize) -> Option<&mut bool> {
        None
    }

    fn canvas_textinput_ref(&self, _focus_index: usize) -> Option<&dyn CanvasTextInputHost> {
        None
    }

    fn canvas_textinput(&mut self, _focus_index: usize) -> Option<&mut dyn CanvasTextInputHost> {
        None
    }

    fn canvas_textinput_entered_ref(&self, _focus_index: usize) -> Option<&bool> {
        None
    }

    fn canvas_textinput_entered(&mut self, _focus_index: usize) -> Option<&mut bool> {
        None
    }

    fn canvas_textinput_suggestion_suffix(
        &mut self,
        _focus_index: usize,
        _text: &str,
    ) -> Option<String> {
        None
    }
}

pub fn mode_for_app_mode(mode: AppMode) -> ModeId {
    match mode {
        AppMode::Ins => modes::INSERT,
        AppMode::Sel => modes::SELECT,
        AppMode::Command => modes::COMMAND,
        AppMode::General => modes::GENERAL,
        AppMode::Nor => modes::NORMAL,
    }
}

pub fn modes_for_app_mode(mode: AppMode) -> Vec<ModeId> {
    match mode {
        AppMode::Command => vec![modes::COMMAND],
        AppMode::General => vec![modes::GENERAL, modes::GLOBAL],
        mode => vec![mode_for_app_mode(mode), modes::COMMON, modes::GLOBAL],
    }
}

pub fn accepts_text_input(mode: AppMode) -> bool {
    matches!(mode, AppMode::Ins | AppMode::Command)
}

pub fn text_chord_to_canvas_action(chord: KeyChord) -> Option<CanvasAction> {
    let is_plain_char = chord.modifiers.is_empty() || chord.modifiers == KeyModifiers::SHIFT;
    match chord.code {
        KeyCode::Char(c) if is_plain_char => Some(CanvasAction::InsertChar(c)),
        _ => None,
    }
}

pub fn text_chord_to_action<A>(chord: KeyChord) -> Option<A>
where
    A: From<CanvasAction>,
{
    text_chord_to_canvas_action(chord).map(A::from)
}

/// Seed the shared canvas keybinding profile with `preset` only if nothing has
/// configured it yet (generation 0). This keeps a `keybindings_toml`/`config`
/// call from being clobbered by a later widget registration, and stops the
/// last-registered widget's preset from overwriting earlier ones — there is a
/// single shared profile, so the first writer wins and explicit config always
/// wins over a widget default.
#[cfg(feature = "canvas")]
fn seed_canvas_profile_if_unconfigured(
    handle: &crate::runtime::CanvasKeybindingProfileHandle,
    preset: BuiltinCanvasKeybindingPreset,
) {
    let mut state = handle.borrow_mut();
    if !state.profile_configured {
        state.replace(preset.profile());
    }
}

pub fn focus_intent_for_boundary<O, M>(boundary: BoundaryExit) -> FocusIntent<O, M> {
    match boundary {
        BoundaryExit::Top => FocusIntent::ExitCanvasBackward,
        BoundaryExit::Bottom => FocusIntent::ExitCanvasForward,
    }
}

pub fn dispatch_action<D, O, M>(
    editor: &mut FormEditor<D>,
    action: CanvasAction,
) -> CanvasDispatchOutcome<O, M>
where
    D: DataProvider,
{
    let before_field = editor.current_field();
    let at_boundary = action_boundary(editor, &action).is_some();
    match execute_action_for_host(editor, action) {
        HostActionOutcome::Applied(result) => CanvasDispatchOutcome::Applied(
            validation_aware_action_result(editor, before_field, at_boundary, result),
        ),
        HostActionOutcome::ExitCanvas(boundary) => {
            CanvasDispatchOutcome::Focus(focus_intent_for_boundary(boundary))
        }
    }
}

pub fn render_canvas<T, D>(
    frame: &mut Frame,
    area: Rect,
    editor: &FormEditor<D>,
    theme: &T,
) -> Option<Rect>
where
    T: CanvasTheme,
    D: DataProvider,
{
    ::canvas::render_canvas(frame, area, editor, theme)
}

pub fn render_canvas_unmanaged_cursor<T, D>(
    frame: &mut Frame,
    area: Rect,
    editor: &FormEditor<D>,
    theme: &T,
) -> Option<Rect>
where
    T: CanvasTheme,
    D: DataProvider,
{
    render_canvas_without_cursor(frame, area, editor, theme)
}

pub fn render_canvas_without_cursor<T, D>(
    frame: &mut Frame,
    area: Rect,
    editor: &FormEditor<D>,
    theme: &T,
) -> Option<Rect>
where
    T: CanvasTheme,
    D: DataProvider,
{
    ::canvas::render_canvas_without_cursor(frame, area, editor, theme)
}

pub fn render_canvas_with_options<T, D>(
    frame: &mut Frame,
    area: Rect,
    editor: &FormEditor<D>,
    theme: &T,
    opts: CanvasDisplayOptions,
) -> Option<Rect>
where
    T: CanvasTheme,
    D: DataProvider,
{
    ::canvas::render_canvas_with_options(frame, area, editor, theme, opts)
}

pub fn render_canvas_with_options_unmanaged_cursor<T, D>(
    frame: &mut Frame,
    area: Rect,
    editor: &FormEditor<D>,
    theme: &T,
    opts: CanvasDisplayOptions,
) -> Option<Rect>
where
    T: CanvasTheme,
    D: DataProvider,
{
    render_canvas_with_options_without_cursor(frame, area, editor, theme, opts)
}

pub fn render_canvas_with_options_without_cursor<T, D>(
    frame: &mut Frame,
    area: Rect,
    editor: &FormEditor<D>,
    theme: &T,
    opts: CanvasDisplayOptions,
) -> Option<Rect>
where
    T: CanvasTheme,
    D: DataProvider,
{
    ::canvas::render_canvas_with_options_without_cursor(frame, area, editor, theme, opts)
}

pub fn render_canvas_default<D>(
    frame: &mut Frame,
    area: Rect,
    editor: &FormEditor<D>,
) -> Option<Rect>
where
    D: DataProvider,
{
    let theme = DefaultCanvasTheme;
    render_canvas(frame, area, editor, &theme)
}

pub fn render_canvas_default_unmanaged_cursor<D>(
    frame: &mut Frame,
    area: Rect,
    editor: &FormEditor<D>,
) -> Option<Rect>
where
    D: DataProvider,
{
    let theme = DefaultCanvasTheme;
    render_canvas_unmanaged_cursor(frame, area, editor, &theme)
}

pub fn render_canvas_with_suggestions<T, D>(
    frame: &mut Frame,
    frame_area: Rect,
    canvas_area: Rect,
    editor: &FormEditor<D>,
    theme: &T,
) -> Option<Rect>
where
    T: CanvasTheme,
    D: DataProvider,
{
    let opts = CanvasDisplayOptions::default();
    render_canvas_with_suggestions_with_options(frame, frame_area, canvas_area, editor, theme, opts)
}

pub fn render_canvas_with_suggestions_with_options<T, D>(
    frame: &mut Frame,
    frame_area: Rect,
    canvas_area: Rect,
    editor: &FormEditor<D>,
    theme: &T,
    opts: CanvasDisplayOptions,
) -> Option<Rect>
where
    T: CanvasTheme,
    D: DataProvider,
{
    let input_rect = render_canvas_with_options(frame, canvas_area, editor, theme, opts);
    if let Some(input_rect) = input_rect {
        render_suggestions_dropdown(frame, frame_area, input_rect, theme, editor);
    }
    input_rect
}

pub fn render_canvas_with_suggestions_default<D>(
    frame: &mut Frame,
    frame_area: Rect,
    canvas_area: Rect,
    editor: &FormEditor<D>,
) -> Option<Rect>
where
    D: DataProvider,
{
    let theme = DefaultCanvasTheme;
    render_canvas_with_suggestions(frame, frame_area, canvas_area, editor, &theme)
}

pub fn render_canvas_with_suggestions_default_options<D>(
    frame: &mut Frame,
    frame_area: Rect,
    canvas_area: Rect,
    editor: &FormEditor<D>,
    opts: CanvasDisplayOptions,
) -> Option<Rect>
where
    D: DataProvider,
{
    let theme = DefaultCanvasTheme;
    render_canvas_with_suggestions_with_options(
        frame,
        frame_area,
        canvas_area,
        editor,
        &theme,
        opts,
    )
}

pub fn update_cursor_style_for_mode(mode: AppMode) -> std::io::Result<()> {
    CursorManager::update_for_mode(mode)
}

pub fn update_default_cursor_style(behavior: DefaultCursorBehavior) -> std::io::Result<()> {
    match behavior {
        DefaultCursorBehavior::Hidden => execute!(io::stdout(), crossterm::cursor::Hide),
        DefaultCursorBehavior::Active { mode: _ } => {
            execute!(io::stdout(), crossterm::cursor::Hide)
        }
        DefaultCursorBehavior::InactiveUnderscore => {
            execute!(io::stdout(), crossterm::cursor::Show)?;
            update_cursor_style_for_mode(AppMode::Command)
        }
    }
}

pub fn update_cursor_style_for_editor<D>(editor: &FormEditor<D>) -> std::io::Result<()>
where
    D: DataProvider,
{
    update_cursor_style_for_mode(editor.mode())
}

pub fn dispatch_key_event<D, O, M>(
    editor: &mut FormEditor<D>,
    event: KeyEvent,
) -> CanvasKeyDispatchOutcome<O, M>
where
    D: DataProvider,
{
    let before_field = editor.current_field();
    let before_boundary = key_boundary(editor, &event);
    let outcome = handle_key_event_for_host(editor, event);
    host_key_event_outcome(validation_aware_key_event_outcome(
        editor,
        before_field,
        before_boundary,
        outcome,
    ))
}

pub fn host_key_event_outcome<O, M>(
    outcome: HostKeyEventOutcome,
) -> CanvasKeyDispatchOutcome<O, M> {
    match outcome {
        HostKeyEventOutcome::Consumed(message) => CanvasKeyDispatchOutcome::Consumed(message),
        HostKeyEventOutcome::PendingSequence => CanvasKeyDispatchOutcome::PendingSequence,
        HostKeyEventOutcome::NotHandled => CanvasKeyDispatchOutcome::NotHandled,
        HostKeyEventOutcome::ExitCanvas(boundary) => {
            CanvasKeyDispatchOutcome::Focus(focus_intent_for_boundary(boundary))
        }
    }
}

fn validation_aware_action_result<D>(
    editor: &FormEditor<D>,
    before_field: usize,
    at_boundary: bool,
    result: ActionResult,
) -> ActionResult
where
    D: DataProvider,
{
    if editor.current_field() == before_field && !at_boundary {
        if let Some(reason) = editor.last_switch_block() {
            return ActionResult::Error(reason.to_string());
        }
    }
    result
}

fn validation_aware_key_event_outcome<D>(
    editor: &FormEditor<D>,
    before_field: usize,
    before_boundary: Option<BoundaryExit>,
    outcome: HostKeyEventOutcome,
) -> HostKeyEventOutcome
where
    D: DataProvider,
{
    if matches!(outcome, HostKeyEventOutcome::ExitCanvas(_))
        && editor.current_field() == before_field
        && before_boundary.is_none()
    {
        if let Some(reason) = editor.last_switch_block() {
            return HostKeyEventOutcome::Consumed(Some(reason.to_string()));
        }
    }
    outcome
}

fn action_boundary<D>(editor: &FormEditor<D>, action: &CanvasAction) -> Option<BoundaryExit>
where
    D: DataProvider,
{
    match action {
        CanvasAction::MoveUp | CanvasAction::PrevField
            if editor
                .first_navigable_field()
                .map_or(true, |first| editor.current_field() <= first) =>
        {
            Some(BoundaryExit::Top)
        }
        CanvasAction::MoveDown | CanvasAction::NextField
            if editor
                .last_navigable_field()
                .map_or(true, |last| editor.current_field() >= last) =>
        {
            Some(BoundaryExit::Bottom)
        }
        _ => None,
    }
}

fn key_boundary<D>(editor: &FormEditor<D>, event: &KeyEvent) -> Option<BoundaryExit>
where
    D: DataProvider,
{
    match event.code {
        KeyCode::Up | KeyCode::BackTab
            if editor
                .first_navigable_field()
                .map_or(true, |first| editor.current_field() <= first) =>
        {
            Some(BoundaryExit::Top)
        }
        KeyCode::Down | KeyCode::Tab
            if editor
                .last_navigable_field()
                .map_or(true, |last| editor.current_field() >= last) =>
        {
            Some(BoundaryExit::Bottom)
        }
        _ => None,
    }
}

pub fn key_dispatch_status<A, O, M>(
    outcome: &CanvasKeyDispatchOutcome<O, M>,
) -> Option<TuiPagesStatus<A>> {
    match outcome {
        CanvasKeyDispatchOutcome::Consumed(_) | CanvasKeyDispatchOutcome::Focus(_) => {
            Some(TuiPagesStatus::ActionHandled)
        }
        CanvasKeyDispatchOutcome::PendingSequence => Some(TuiPagesStatus::Waiting(Vec::new())),
        CanvasKeyDispatchOutcome::NotHandled => None,
    }
}

pub fn dispatch_text_input_key<P, O, M>(
    input: &mut TextInputState<P>,
    event: KeyEvent,
) -> CanvasTextWidgetOutcome<O, M>
where
    P: TextInputDataProvider,
{
    let boundary = text_input_boundary_for_key(&event);
    match input.input(event) {
        TextInputEventOutcome::Handled => CanvasTextWidgetOutcome::Handled,
        TextInputEventOutcome::Submitted => CanvasTextWidgetOutcome::Submitted,
        TextInputEventOutcome::Ignored => boundary
            .map(|boundary| CanvasTextWidgetOutcome::Focus(focus_intent_for_boundary(boundary)))
            .unwrap_or(CanvasTextWidgetOutcome::NotHandled),
    }
}

pub fn dispatch_text_area_key<P, O, M>(
    textarea: &mut TextAreaState<P>,
    event: KeyEvent,
) -> CanvasTextWidgetOutcome<O, M>
where
    P: TextAreaDataProvider,
{
    if let Some(boundary) = text_area_boundary_for_key(textarea, &event) {
        return CanvasTextWidgetOutcome::Focus(focus_intent_for_boundary(boundary));
    }

    if textarea.commandline().is_some() {
        match textarea.handle_key_event(event) {
            KeyEventOutcome::Consumed(_) | KeyEventOutcome::Pending => {
                CanvasTextWidgetOutcome::Handled
            }
            KeyEventOutcome::ExitTop => {
                CanvasTextWidgetOutcome::Focus(focus_intent_for_boundary(BoundaryExit::Top))
            }
            KeyEventOutcome::ExitBottom => {
                CanvasTextWidgetOutcome::Focus(focus_intent_for_boundary(BoundaryExit::Bottom))
            }
            KeyEventOutcome::NotMatched => CanvasTextWidgetOutcome::NotHandled,
        }
    } else {
        match textarea.input(event) {
            TextAreaEventOutcome::Handled => CanvasTextWidgetOutcome::Handled,
            TextAreaEventOutcome::Ignored => CanvasTextWidgetOutcome::NotHandled,
        }
    }
}

pub fn text_input_boundary_for_key(event: &KeyEvent) -> Option<BoundaryExit> {
    if event.kind != KeyEventKind::Press {
        return None;
    }

    match (event.code, event.modifiers) {
        (KeyCode::Up | KeyCode::BackTab, _) => Some(BoundaryExit::Top),
        (KeyCode::Down, _) => Some(BoundaryExit::Bottom),
        (KeyCode::Tab, modifiers) if modifiers.is_empty() => Some(BoundaryExit::Bottom),
        _ => None,
    }
}

pub fn text_area_boundary_for_key<P>(
    textarea: &TextAreaState<P>,
    event: &KeyEvent,
) -> Option<BoundaryExit>
where
    P: TextAreaDataProvider,
{
    if event.kind != KeyEventKind::Press {
        return None;
    }

    let current = textarea.current_field();
    let last = textarea.data_provider().field_count().saturating_sub(1);

    match event.code {
        KeyCode::Up | KeyCode::BackTab if current == 0 => Some(BoundaryExit::Top),
        KeyCode::Down if current >= last => Some(BoundaryExit::Bottom),
        _ => None,
    }
}

pub fn bind_default_keymaps<A>(
    normal: &mut KeyMap<A>,
    insert: &mut KeyMap<A>,
    select: &mut KeyMap<A>,
) where
    A: From<CanvasAction>,
{
    bind_builtin_keymaps(BuiltinCanvasKeybindingPreset::Vim, normal, insert, select);
}

pub fn bind_builtin_keymaps<A>(
    preset: BuiltinCanvasKeybindingPreset,
    normal: &mut KeyMap<A>,
    insert: &mut KeyMap<A>,
    select: &mut KeyMap<A>,
) where
    A: From<CanvasAction>,
{
    bind_builtin_defaults_for_mode(preset, normal, AppMode::Nor);
    bind_builtin_defaults_for_mode(preset, insert, AppMode::Ins);
    bind_builtin_defaults_for_mode(preset, select, AppMode::Sel);
}

pub fn bind_normal_defaults<A>(map: &mut KeyMap<A>)
where
    A: From<CanvasAction>,
{
    bind_builtin_defaults_for_mode(BuiltinCanvasKeybindingPreset::Vim, map, AppMode::Nor);
}

pub fn bind_insert_defaults<A>(map: &mut KeyMap<A>)
where
    A: From<CanvasAction>,
{
    bind_builtin_defaults_for_mode(BuiltinCanvasKeybindingPreset::Vim, map, AppMode::Ins);
}

pub fn bind_select_defaults<A>(map: &mut KeyMap<A>)
where
    A: From<CanvasAction>,
{
    bind_builtin_defaults_for_mode(BuiltinCanvasKeybindingPreset::Vim, map, AppMode::Sel);
}

fn bind_builtin_defaults_for_mode<A>(
    preset: BuiltinCanvasKeybindingPreset,
    map: &mut KeyMap<A>,
    mode: AppMode,
) where
    A: From<CanvasAction>,
{
    for binding in default_builtin_action_bindings(preset)
        .into_iter()
        .filter(|binding| binding.mode == mode)
    {
        let sequence = binding
            .sequence
            .into_iter()
            .map(|stroke| KeyChord::new(stroke.code, stroke.modifiers))
            .collect::<Vec<_>>();
        map.bind(sequence, A::from(binding.action));
    }
}

fn normalize_shift(mut key: KeyEvent) -> KeyEvent {
    if matches!(key.code, KeyCode::Char(_)) && key.modifiers == KeyModifiers::SHIFT {
        key.modifiers = KeyModifiers::NONE;
    }
    key
}

fn focused_canvas_field<V, O>(ctx: &ActionContext<V, O>, index: usize) -> bool {
    matches!(
        ctx.focus.as_ref(),
        Some(FocusTarget::CanvasField(field) | FocusTarget::InternalCanvasField(field))
            if *field == index
    )
}

fn input_layer_context_for_mode(mode: AppMode) -> InputLayerContext {
    match mode {
        AppMode::Ins => InputLayerContext::Text,
        AppMode::Sel => InputLayerContext::Select,
        AppMode::General | AppMode::Nor | AppMode::Command => InputLayerContext::Command,
    }
}

fn focus_intent_for_top_level_key<O, M>(key: KeyEvent) -> Option<FocusIntent<O, M>> {
    match (key.code, key.modifiers) {
        (KeyCode::Down | KeyCode::Tab, _) => Some(FocusIntent::ExitCanvasForward),
        (KeyCode::Char('j') | KeyCode::Char('l'), modifiers)
            if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT =>
        {
            Some(FocusIntent::ExitCanvasForward)
        }
        (KeyCode::Up | KeyCode::BackTab, _) => Some(FocusIntent::ExitCanvasBackward),
        (KeyCode::Char('k') | KeyCode::Char('h'), modifiers)
            if modifiers.is_empty() || modifiers == KeyModifiers::SHIFT =>
        {
            Some(FocusIntent::ExitCanvasBackward)
        }
        _ => None,
    }
}

fn hook_outcome<V, A, O, M>(
    status: TuiPagesStatus<A>,
    outcome: ActionOutcome<V, O, M>,
    routing: KeyHookRouting,
    canvas_mutation: Option<CanvasMutation>,
) -> Option<KeyHookOutcome<V, A, O, M>> {
    Some(KeyHookOutcome {
        status,
        outcome,
        routing,
        canvas_mutation,
    })
}

fn hook_focus_outcome<V, A, O, M>(intent: FocusIntent<O, M>) -> Option<KeyHookOutcome<V, A, O, M>> {
    hook_outcome(
        TuiPagesStatus::ActionHandled,
        ActionOutcome::effect(TuiEffect::Focus(intent)),
        KeyHookRouting::Handled,
        None,
    )
}

fn hook_status_outcome<V, A, O, M>(
    status: TuiPagesStatus<A>,
) -> Option<KeyHookOutcome<V, A, O, M>> {
    hook_outcome(status, ActionOutcome::none(), KeyHookRouting::Handled, None)
}

fn hook_pending_outcome<V, A, O, M>(
    status: TuiPagesStatus<A>,
) -> Option<KeyHookOutcome<V, A, O, M>> {
    hook_outcome(status, ActionOutcome::none(), KeyHookRouting::Pending, None)
}

/// Report a widget as mid-sequence, describing what it is waiting for.
///
/// The hints name canvas actions rather than host actions: the editor owns
/// motions the host's action type does not model, and naming them keeps every
/// continuation visible instead of silently dropping the ones that do not
/// convert. An empty hint list is normal — a pending count, operator, or
/// literal-char capture has no fixed menu — and simply shows no menu.
fn hook_waiting_outcome<V, A, O, M>(
    hints: Vec<(KeyStroke, CanvasKeyAction)>,
) -> Option<KeyHookOutcome<V, A, O, M>> {
    let hints = hints
        .into_iter()
        .map(|(stroke, action)| {
            InputHint::layer(
                KeyChord::new(stroke.code, stroke.modifiers),
                action.as_str(),
            )
        })
        .collect();
    hook_pending_outcome(TuiPagesStatus::Waiting(hints))
}

fn hook_status_outcome_with_mutation<V, A, O, M>(
    status: TuiPagesStatus<A>,
    canvas_mutation: Option<CanvasMutation>,
) -> Option<KeyHookOutcome<V, A, O, M>> {
    hook_outcome(
        status,
        ActionOutcome::none(),
        KeyHookRouting::Handled,
        canvas_mutation,
    )
}

fn refresh_textinput_suggestion_suffix<S>(state: &mut S, focus_index: usize)
where
    S: CanvasWidgetState + ?Sized,
{
    let Some(text) = state
        .canvas_textinput(focus_index)
        .map(|input| input.text())
    else {
        return;
    };
    let suffix = state.canvas_textinput_suggestion_suffix(focus_index, &text);
    let Some(input) = state.canvas_textinput(focus_index) else {
        return;
    };
    if let Some(suffix) = suffix {
        input.set_suggestion_suffix(suffix);
    } else {
        input.clear_suggestion_suffix();
    }
}

pub(crate) fn canvas_hook_context<V, S, O>(
    kind: &KeyHookKind,
    ctx: &ActionContext<V, O>,
    state: &S,
) -> Option<InputLayerContext>
where
    S: CanvasWidgetState + ?Sized,
{
    match kind {
        KeyHookKind::CanvasFormEditor { id, .. } => {
            if !ctx.focus.as_ref().is_some_and(FocusTarget::is_canvas) {
                return None;
            }
            state
                .canvas_form_editor_ref(*id)
                .map(|editor| input_layer_context_for_mode(editor.mode()))
        }
        KeyHookKind::CanvasTextArea { focus_index, .. } => {
            if !focused_canvas_field(ctx, *focus_index) {
                return None;
            }
            if !state
                .canvas_textarea_entered_ref(*focus_index)
                .is_some_and(|entered| *entered)
            {
                return Some(InputLayerContext::Command);
            }
            state
                .canvas_textarea_ref(*focus_index)
                .map(|textarea| input_layer_context_for_mode(textarea.mode()))
        }
        KeyHookKind::CanvasTextInput { focus_index, .. } => {
            if !focused_canvas_field(ctx, *focus_index) {
                return None;
            }
            if !state
                .canvas_textinput_entered_ref(*focus_index)
                .is_some_and(|entered| *entered)
            {
                return Some(InputLayerContext::Command);
            }
            state
                .canvas_textinput_ref(*focus_index)
                .map(|input| input_layer_context_for_mode(input.mode()))
        }
    }
}

pub(crate) fn canvas_hook_cursor_behavior<V, S, O>(
    kind: &KeyHookKind,
    ctx: &ActionContext<V, O>,
    state: &S,
) -> Option<DefaultCursorBehavior>
where
    S: CanvasWidgetState + ?Sized,
{
    match kind {
        KeyHookKind::CanvasFormEditor { id, .. } => {
            let editor = state.canvas_form_editor_ref(*id)?;
            if ctx.focus.as_ref().is_some_and(FocusTarget::is_canvas) {
                Some(DefaultCursorBehavior::Active {
                    mode: editor.mode(),
                })
            } else {
                Some(DefaultCursorBehavior::InactiveUnderscore)
            }
        }
        KeyHookKind::CanvasTextArea { focus_index, .. } => {
            let textarea = state.canvas_textarea_ref(*focus_index)?;
            if focused_canvas_field(ctx, *focus_index)
                && state
                    .canvas_textarea_entered_ref(*focus_index)
                    .is_some_and(|entered| *entered)
            {
                Some(DefaultCursorBehavior::Active {
                    mode: textarea.mode(),
                })
            } else {
                Some(DefaultCursorBehavior::InactiveUnderscore)
            }
        }
        KeyHookKind::CanvasTextInput { focus_index, .. } => {
            let input = state.canvas_textinput_ref(*focus_index)?;
            if focused_canvas_field(ctx, *focus_index)
                && state
                    .canvas_textinput_entered_ref(*focus_index)
                    .is_some_and(|entered| *entered)
            {
                Some(DefaultCursorBehavior::Active { mode: input.mode() })
            } else {
                Some(DefaultCursorBehavior::InactiveUnderscore)
            }
        }
    }
}

fn canvas_profile_generation_and_bindings(
    profile: &crate::runtime::CanvasKeybindingProfileHandle,
) -> (u64, CanvasKeyBindings, ::canvas::SequenceTimeout) {
    let profile = profile.borrow();
    (
        profile.generation,
        profile.profile.current().clone(),
        profile.sequence_timeout,
    )
}

fn install_form_editor_profile(
    editor: &mut dyn CanvasFormEditorHost,
    profile: &crate::runtime::CanvasKeybindingProfileHandle,
    installed_generation: &mut Option<u64>,
) {
    let (generation, bindings, sequence_timeout) = canvas_profile_generation_and_bindings(profile);
    if *installed_generation != Some(generation) || !editor.has_keybindings() {
        editor.install_keybindings(bindings);
        editor.set_key_sequence_timeout(sequence_timeout);
        *installed_generation = Some(generation);
    }
}

fn install_textarea_profile(
    textarea: &mut dyn CanvasTextAreaHost,
    profile: &crate::runtime::CanvasKeybindingProfileHandle,
    installed_generation: &mut Option<u64>,
) {
    let (generation, bindings, sequence_timeout) = canvas_profile_generation_and_bindings(profile);
    if *installed_generation != Some(generation) || !textarea.has_keybindings() {
        textarea.install_keybindings(bindings);
        textarea.set_key_sequence_timeout(sequence_timeout);
        *installed_generation = Some(generation);
    }
}

fn install_textinput_profile(
    input: &mut dyn CanvasTextInputHost,
    profile: &crate::runtime::CanvasKeybindingProfileHandle,
    installed_generation: &mut Option<u64>,
) {
    let (generation, bindings, sequence_timeout) = canvas_profile_generation_and_bindings(profile);
    if *installed_generation != Some(generation) || !input.has_keybindings() {
        input.install_keybindings(bindings);
        input.set_key_sequence_timeout(sequence_timeout);
        *installed_generation = Some(generation);
    }
}

pub(crate) fn dispatch_canvas_key_hook<V, A, S, O, M>(
    kind: &mut KeyHookKind,
    key: KeyEvent,
    ctx: ActionContext<V, O>,
    state: &mut S,
) -> Option<KeyHookOutcome<V, A, O, M>>
where
    S: CanvasWidgetState + ?Sized,
{
    match kind {
        KeyHookKind::CanvasFormEditor {
            id,
            profile,
            installed_generation,
        } => {
            if !ctx.focus.as_ref().is_some_and(FocusTarget::is_canvas) {
                return None;
            }

            let editor = state.canvas_form_editor(*id)?;
            install_form_editor_profile(editor, profile, installed_generation);

            let before_field = editor.current_field();
            let before_content = editor.capture_content();
            let outcome = editor.input_key(normalize_shift(key));
            let canvas_mutation = state.canvas_form_editor(*id).and_then(|editor| {
                let content_changed = editor.capture_content() != before_content;
                let field_changed = editor.current_field() != before_field;
                (content_changed || field_changed).then_some(CanvasMutation::FormEditor {
                    id: *id,
                    field_index: before_field,
                    content_changed,
                    field_changed,
                })
            });
            // A consumed key that left the editor mid-sequence (operator/count
            // awaiting more input) is reported as Waiting so the orchestrator
            // keeps this hook in the pending routing set for the keys that follow.
            let editor = state.canvas_form_editor(*id)?;
            let pending = editor.is_sequence_pending();
            // Empty unless a key sequence is genuinely in flight, so it is safe
            // to compute up front and hand to whichever pending arm runs.
            let hints = editor.sequence_hints();
            match outcome {
                CanvasKeyDispatchOutcome::Consumed(_) if pending => hook_waiting_outcome(hints),
                CanvasKeyDispatchOutcome::Consumed(_) => hook_status_outcome_with_mutation(
                    TuiPagesStatus::ActionHandled,
                    canvas_mutation,
                ),
                CanvasKeyDispatchOutcome::PendingSequence => hook_waiting_outcome(hints),
                CanvasKeyDispatchOutcome::NotHandled => None,
                CanvasKeyDispatchOutcome::Focus(FocusIntent::ExitCanvasForward) => {
                    hook_focus_outcome(FocusIntent::ExitCanvasForward)
                }
                CanvasKeyDispatchOutcome::Focus(FocusIntent::ExitCanvasBackward) => {
                    hook_focus_outcome(FocusIntent::ExitCanvasBackward)
                }
                CanvasKeyDispatchOutcome::Focus(_) => {
                    hook_status_outcome(TuiPagesStatus::ActionHandled)
                }
            }
        }
        KeyHookKind::CanvasTextArea {
            focus_index,
            profile,
            installed_generation,
        } => {
            if !focused_canvas_field(&ctx, *focus_index) {
                if let Some(entered) = state.canvas_textarea_entered(*focus_index) {
                    *entered = false;
                }
                return None;
            }

            let is_entered = state
                .canvas_textarea_entered(*focus_index)
                .is_some_and(|entered| *entered);
            if !is_entered {
                if key.kind != KeyEventKind::Press {
                    return None;
                }
                if matches!(key.code, KeyCode::Enter) {
                    if let Some(entered) = state.canvas_textarea_entered(*focus_index) {
                        *entered = true;
                    }
                    if let Some(textarea) = state.canvas_textarea(*focus_index) {
                        install_textarea_profile(textarea, profile, installed_generation);
                        textarea.exit_edit_mode();
                    }
                    return hook_status_outcome(TuiPagesStatus::ActionHandled);
                }
                return focus_intent_for_top_level_key(key).and_then(hook_focus_outcome);
            }

            if let Some(textarea) = state.canvas_textarea(*focus_index) {
                install_textarea_profile(textarea, profile, installed_generation);
            }

            let mode = state.canvas_textarea(*focus_index)?.mode();
            if mode == AppMode::Ins {
                return match (key.code, key.modifiers) {
                    (KeyCode::Char('c'), KeyModifiers::CONTROL) => None,
                    (KeyCode::Esc, _) => {
                        state.canvas_textarea(*focus_index)?.exit_edit_mode();
                        hook_status_outcome(TuiPagesStatus::ActionHandled)
                    }
                    _ => match state
                        .canvas_textarea(*focus_index)?
                        .input_key(normalize_shift(key))
                    {
                        TextAreaEventOutcome::Handled => {
                            hook_status_outcome(TuiPagesStatus::TextHandled)
                        }
                        TextAreaEventOutcome::Ignored => None,
                    },
                };
            }

            if matches!(
                (key.code, key.modifiers),
                (KeyCode::Char('g'), KeyModifiers::CONTROL)
            ) && key.kind == KeyEventKind::Press
            {
                if let Some(entered) = state.canvas_textarea_entered(*focus_index) {
                    *entered = false;
                }
                return hook_focus_outcome(FocusIntent::ExitCanvasForward);
            }

            if let Some(boundary) = state.canvas_textarea(*focus_index)?.boundary_for_key(&key) {
                return hook_focus_outcome(focus_intent_for_boundary(boundary));
            }

            let outcome = state
                .canvas_textarea(*focus_index)?
                .input_key(normalize_shift(key));
            // A consumed key that left the editor mid-sequence (operator/count or
            // an `f`/`r` literal-char capture) is reported as Waiting so the
            // orchestrator keeps this hook in the pending routing set.
            // A key the widget engine ignores is handed back (None) so the
            // orchestrator falls through to the keymap — the widget engine is the
            // single decoder for canvas keys.
            let textarea = state.canvas_textarea(*focus_index)?;
            let pending = textarea.is_sequence_pending();
            let hints = textarea.sequence_hints();
            match outcome {
                TextAreaEventOutcome::Handled if pending => hook_waiting_outcome(hints),
                TextAreaEventOutcome::Handled => hook_status_outcome(TuiPagesStatus::TextHandled),
                TextAreaEventOutcome::Ignored => None,
            }
        }
        KeyHookKind::CanvasTextInput {
            focus_index,
            profile,
            installed_generation,
        } => {
            if !focused_canvas_field(&ctx, *focus_index) {
                if let Some(entered) = state.canvas_textinput_entered(*focus_index) {
                    *entered = false;
                }
                return None;
            }

            let is_entered = state
                .canvas_textinput_entered(*focus_index)
                .is_some_and(|entered| *entered);
            if !is_entered {
                if key.kind != KeyEventKind::Press {
                    return None;
                }
                if matches!(key.code, KeyCode::Enter) {
                    if let Some(entered) = state.canvas_textinput_entered(*focus_index) {
                        *entered = true;
                    }
                    return hook_status_outcome(TuiPagesStatus::ActionHandled);
                }
                return focus_intent_for_top_level_key(key).and_then(hook_focus_outcome);
            }

            if let Some(input) = state.canvas_textinput(*focus_index) {
                install_textinput_profile(input, profile, installed_generation);
            }

            // Ctrl+C is never owned by the input — let the global keymap quit.
            if matches!(
                (key.code, key.modifiers),
                (KeyCode::Char('c'), KeyModifiers::CONTROL)
            ) {
                return None;
            }

            // Modal Esc: from INSERT drop to NORMAL (stay in the field); from
            // NORMAL leave the field back to the surrounding focus order.
            if matches!(key.code, KeyCode::Esc) && key.kind == KeyEventKind::Press {
                if state.canvas_textinput(*focus_index)?.mode() == AppMode::Ins {
                    state.canvas_textinput(*focus_index)?.exit_edit_mode();
                } else if let Some(entered) = state.canvas_textinput_entered(*focus_index) {
                    *entered = false;
                }
                return hook_status_outcome(TuiPagesStatus::ActionHandled);
            }

            // Enter submits the single-row input and hands focus forward — the
            // input has no second line to open, so Enter is always "done".
            if matches!(key.code, KeyCode::Enter) && key.kind == KeyEventKind::Press {
                if let Some(entered) = state.canvas_textinput_entered(*focus_index) {
                    *entered = false;
                }
                return hook_focus_outcome(FocusIntent::ExitCanvasForward);
            }

            // Tab accepts the inline ghost suffix when one is present; otherwise
            // it falls through to the form engine, which treats it as field
            // navigation and exits the single-row input.
            if matches!(
                (key.code, key.modifiers),
                (KeyCode::Tab, KeyModifiers::NONE)
            ) && key.kind == KeyEventKind::Press
                && state
                    .canvas_textinput(*focus_index)?
                    .accept_suggestion_suffix()
            {
                refresh_textinput_suggestion_suffix(state, *focus_index);
                return hook_status_outcome(TuiPagesStatus::TextHandled);
            }

            // Decode every other key through the inner form's keybinding engine —
            // the single decoder, exactly as the form editor does.
            let outcome = state
                .canvas_textinput(*focus_index)?
                .input_key(normalize_shift(key));
            let input = state.canvas_textinput(*focus_index)?;
            let pending = input.is_sequence_pending();
            let hints = input.sequence_hints();
            match outcome {
                CanvasKeyDispatchOutcome::Consumed(_) if pending => hook_waiting_outcome(hints),
                CanvasKeyDispatchOutcome::Consumed(_) => {
                    refresh_textinput_suggestion_suffix(state, *focus_index);
                    hook_status_outcome(TuiPagesStatus::TextHandled)
                }
                CanvasKeyDispatchOutcome::PendingSequence => hook_waiting_outcome(hints),
                CanvasKeyDispatchOutcome::NotHandled => None,
                CanvasKeyDispatchOutcome::Focus(FocusIntent::ExitCanvasBackward) => {
                    if let Some(entered) = state.canvas_textinput_entered(*focus_index) {
                        *entered = false;
                    }
                    hook_focus_outcome(FocusIntent::ExitCanvasBackward)
                }
                CanvasKeyDispatchOutcome::Focus(FocusIntent::ExitCanvasForward) => {
                    if let Some(entered) = state.canvas_textinput_entered(*focus_index) {
                        *entered = false;
                    }
                    hook_focus_outcome(FocusIntent::ExitCanvasForward)
                }
                CanvasKeyDispatchOutcome::Focus(_) => {
                    hook_status_outcome(TuiPagesStatus::ActionHandled)
                }
            }
        }
    }
}

/// Discard the partial key sequence this hook's widget is holding.
///
/// The runtime calls this when a competing input layer resolved the keys the
/// widget was also accumulating. Unlike dispatching, this needs no focus check:
/// a widget that lost focus mid-sequence is exactly one that must not keep the
/// prefix.
pub(crate) fn abandon_canvas_key_hook_sequence<S>(kind: &KeyHookKind, state: &mut S)
where
    S: CanvasWidgetState + ?Sized,
{
    match kind {
        KeyHookKind::CanvasFormEditor { id, .. } => {
            if let Some(editor) = state.canvas_form_editor(*id) {
                editor.abandon_sequence();
            }
        }
        KeyHookKind::CanvasTextArea { focus_index, .. } => {
            if let Some(textarea) = state.canvas_textarea(*focus_index) {
                textarea.abandon_sequence();
            }
        }
        KeyHookKind::CanvasTextInput { focus_index, .. } => {
            if let Some(input) = state.canvas_textinput(*focus_index) {
                input.abandon_sequence();
            }
        }
    }
}

/// Forward a bracketed-paste payload to whichever canvas widget this hook owns,
/// but only when that widget currently holds focus (and, for the text widgets,
/// has been entered for editing). Mirrors the focus gating in
/// [`dispatch_canvas_key_hook`] so paste routes exactly like typed input.
pub(crate) fn dispatch_canvas_paste_hook<V, A, S, O, M>(
    kind: &mut KeyHookKind,
    text: &str,
    ctx: ActionContext<V, O>,
    state: &mut S,
) -> Option<KeyHookOutcome<V, A, O, M>>
where
    S: CanvasWidgetState + ?Sized,
{
    let handled = match kind {
        KeyHookKind::CanvasFormEditor { id, .. } => {
            if !ctx.focus.as_ref().is_some_and(FocusTarget::is_canvas) {
                return None;
            }
            let editor = state.canvas_form_editor(*id)?;
            let before_field = editor.current_field();
            let before_content = editor.capture_content();
            let handled = editor.paste(text);
            let changed = state
                .canvas_form_editor(*id)
                .is_some_and(|editor| editor.capture_content() != before_content);
            if handled && changed {
                return hook_status_outcome_with_mutation(
                    TuiPagesStatus::TextHandled,
                    Some(CanvasMutation::FormEditor {
                        id: *id,
                        field_index: before_field,
                        content_changed: true,
                        field_changed: state
                            .canvas_form_editor(*id)
                            .is_some_and(|editor| editor.current_field() != before_field),
                    }),
                );
            }
            handled
        }
        KeyHookKind::CanvasTextArea { focus_index, .. } => {
            if !focused_canvas_field(&ctx, *focus_index)
                || !state
                    .canvas_textarea_entered(*focus_index)
                    .is_some_and(|entered| *entered)
            {
                return None;
            }
            state.canvas_textarea(*focus_index)?.paste(text)
        }
        KeyHookKind::CanvasTextInput { focus_index, .. } => {
            if !focused_canvas_field(&ctx, *focus_index)
                || !state
                    .canvas_textinput_entered(*focus_index)
                    .is_some_and(|entered| *entered)
            {
                return None;
            }
            state.canvas_textinput(*focus_index)?.paste(text)
        }
    };

    if handled {
        hook_status_outcome(TuiPagesStatus::TextHandled)
    } else {
        None
    }
}

impl<O> PageSpec<O> {
    pub fn canvas_mode(mut self, mode: AppMode) -> Self {
        self.modes = modes_for_app_mode(mode);
        self.accepts_text_input = accepts_text_input(mode);
        self
    }

    pub fn canvas_editor<D>(self, editor: &FormEditor<D>) -> Self
    where
        D: DataProvider,
    {
        self.canvas_mode(editor.mode())
    }
}

impl<V, A, O, M, Pages, Handler, Hooks> TuiPagesBuilder<V, A, O, M, Pages, Handler, Hooks>
where
    A: From<CanvasAction>,
{
    pub fn canvas_defaults(self) -> Self {
        self.canvas_keybindings().canvas_text_actions()
    }

    pub fn canvas_keybindings(mut self) -> Self {
        bind_normal_defaults(self.input_registry.map_mut(modes::NORMAL.as_str()));
        bind_insert_defaults(self.input_registry.map_mut(modes::INSERT.as_str()));
        bind_select_defaults(self.input_registry.map_mut(modes::SELECT.as_str()));
        self
    }

    pub fn canvas_text_actions(mut self) -> Self {
        self.text_input_mapper = Some(text_chord_to_action::<A>);
        self
    }
}

impl<V, A, O, M, Pages, Handler, Hooks> TuiPagesBuilder<V, A, O, M, Pages, Handler, Hooks> {
    /// Set the expiration policy used by canvas widget key sequences.
    pub fn canvas_sequence_timeout(self, timeout: ::canvas::SequenceTimeout) -> Self {
        let mut state = self.canvas_keybinding_profile.borrow_mut();
        if state.sequence_timeout != timeout {
            state.sequence_timeout = timeout;
            state.generation = state.generation.wrapping_add(1);
        }
        drop(state);
        self
    }

    /// Millisecond adapter for [`canvas_sequence_timeout`](Self::canvas_sequence_timeout).
    pub fn canvas_sequence_timeout_ms(self, timeout_ms: u64) -> Self {
        self.canvas_sequence_timeout(timeout_ms.into())
    }

    pub fn canvas_form_editor(
        self,
        id: usize,
    ) -> TuiPagesBuilder<V, A, O, M, Pages, Handler, CanvasHooks> {
        self.canvas_form_editor_with_preset(id, BuiltinCanvasKeybindingPreset::Vim)
    }

    pub fn canvas_form_editor_with_preset(
        mut self,
        id: usize,
        preset: BuiltinCanvasKeybindingPreset,
    ) -> TuiPagesBuilder<V, A, O, M, Pages, Handler, CanvasHooks> {
        seed_canvas_profile_if_unconfigured(&self.canvas_keybinding_profile, preset);
        self.key_hooks.push(KeyHook {
            kind: KeyHookKind::CanvasFormEditor {
                id,
                profile: self.canvas_keybinding_profile.clone(),
                installed_generation: None,
            },
            reset_sequence: false,
        });
        self.into_canvas_hooks()
    }

    pub fn canvas_textarea_widget(
        self,
        focus_index: usize,
    ) -> TuiPagesBuilder<V, A, O, M, Pages, Handler, CanvasHooks> {
        self.canvas_textarea_widget_with_preset(focus_index, BuiltinCanvasKeybindingPreset::Vim)
    }

    pub fn canvas_textarea_widget_with_preset(
        mut self,
        focus_index: usize,
        preset: BuiltinCanvasKeybindingPreset,
    ) -> TuiPagesBuilder<V, A, O, M, Pages, Handler, CanvasHooks> {
        seed_canvas_profile_if_unconfigured(&self.canvas_keybinding_profile, preset);
        self.key_hooks.push(KeyHook {
            kind: KeyHookKind::CanvasTextArea {
                focus_index,
                profile: self.canvas_keybinding_profile.clone(),
                installed_generation: None,
            },
            reset_sequence: false,
        });
        self.into_canvas_hooks()
    }

    pub fn canvas_textinput_widget(
        self,
        focus_index: usize,
    ) -> TuiPagesBuilder<V, A, O, M, Pages, Handler, CanvasHooks> {
        self.canvas_textinput_widget_with_preset(focus_index, BuiltinCanvasKeybindingPreset::Vim)
    }

    pub fn canvas_textinput_widget_with_preset(
        mut self,
        focus_index: usize,
        preset: BuiltinCanvasKeybindingPreset,
    ) -> TuiPagesBuilder<V, A, O, M, Pages, Handler, CanvasHooks> {
        seed_canvas_profile_if_unconfigured(&self.canvas_keybinding_profile, preset);
        self.key_hooks.push(KeyHook {
            kind: KeyHookKind::CanvasTextInput {
                focus_index,
                profile: self.canvas_keybinding_profile.clone(),
                installed_generation: None,
            },
            reset_sequence: false,
        });
        self.into_canvas_hooks()
    }

    fn into_canvas_hooks(self) -> TuiPagesBuilder<V, A, O, M, Pages, Handler, CanvasHooks> {
        TuiPagesBuilder {
            initial_view: self.initial_view,
            fallback_view: self.fallback_view,
            input_registry: self.input_registry,
            command_registry: self.command_registry,
            input_timeout: self.input_timeout,
            command_timeout_ms: self.command_timeout_ms,
            focus_wrap: self.focus_wrap,
            reserve_command_line: self.reserve_command_line,
            text_input_mapper: self.text_input_mapper,
            key_hooks: self.key_hooks,
            keybinding_store: self.keybinding_store,
            keybinding_report: self.keybinding_report,
            keybinding_inheritances: self.keybinding_inheritances,
            action_registry: self.action_registry,
            action_macros: self.action_macros,
            canvas_keybinding_profile: self.canvas_keybinding_profile,
            pages: self.pages,
            handler: self.handler,
            _overlay: PhantomData,
            _modal: PhantomData,
            _hooks: PhantomData,
        }
    }
}

// --- Binding introspection (catalogs, bindable-action metadata, overlap) ---
//
// These helpers expose the canvas keybinding *defaults* as a source-tagged
// [`BindingCatalog`], independent of whether they were mirrored into the global
// keymap. They feed help screens, `:bindings` panels, and conflict diagnostics;
// none of them are on the input hot path.

/// Modes a non-suggestion canvas action can be bound in.
const CANVAS_EDIT_MODES: &[&str] = &["nor", "ins", "sel"];
/// Modes the suggestion-dropdown actions are bound in.
const CANVAS_INTERACTION_MODES: &[&str] = &["ins", "sel"];

/// The config-facing name for a [`CanvasAction`], or `None` for the
/// parameterized variants ([`CanvasAction::InsertChar`],
/// [`CanvasAction::Custom`]) that can't be named statically.
pub fn canvas_action_name(action: &CanvasAction) -> Option<&'static str> {
    Some(match action {
        CanvasAction::MoveLeft => "move_left",
        CanvasAction::MoveRight => "move_right",
        CanvasAction::MoveUp => "move_up",
        CanvasAction::MoveDown => "move_down",
        CanvasAction::MoveWordNext => "move_word_next",
        CanvasAction::MoveWordPrev => "move_word_prev",
        CanvasAction::MoveWordEnd => "move_word_end",
        CanvasAction::MoveWordEndPrev => "move_word_end_prev",
        CanvasAction::MoveBigWordNext => "move_big_word_next",
        CanvasAction::MoveBigWordPrev => "move_big_word_prev",
        CanvasAction::MoveBigWordEnd => "move_big_word_end",
        CanvasAction::MoveBigWordEndPrev => "move_big_word_end_prev",
        CanvasAction::MoveLineStart => "move_line_start",
        CanvasAction::MoveLineEnd => "move_line_end",
        CanvasAction::NextField => "next_field",
        CanvasAction::PrevField => "prev_field",
        CanvasAction::MoveFirstLine => "move_first_line",
        CanvasAction::MoveLastLine => "move_last_line",
        CanvasAction::DeleteBackward => "delete_char_backward",
        CanvasAction::DeleteForward => "delete_char_forward",
        CanvasAction::Undo => "undo",
        CanvasAction::Redo => "redo",
        CanvasAction::TriggerSuggestions => "open_suggestions",
        CanvasAction::Intent(InteractionIntent::Move(InteractionMovement::Previous)) => {
            "move_previous"
        }
        CanvasAction::Intent(InteractionIntent::Move(InteractionMovement::Next)) => "move_next",
        CanvasAction::Intent(InteractionIntent::Move(InteractionMovement::First)) => "move_first",
        CanvasAction::Intent(InteractionIntent::Move(InteractionMovement::Last)) => "move_last",
        CanvasAction::Intent(InteractionIntent::Move(InteractionMovement::PageNext(_))) => {
            "move_page_next"
        }
        CanvasAction::Intent(InteractionIntent::Move(InteractionMovement::PagePrevious(_))) => {
            "move_page_previous"
        }
        CanvasAction::Intent(InteractionIntent::Select) => "select",
        CanvasAction::Intent(InteractionIntent::Exit) => "exit",
        CanvasAction::EnterEditMode => "enter_edit_mode_before",
        CanvasAction::EnterEditModeAfter => "enter_edit_mode_after",
        CanvasAction::ExitEditMode => "exit_edit_mode",
        CanvasAction::EnterHighlightMode => "enter_highlight_mode",
        CanvasAction::EnterHighlightModeLinewise => "enter_highlight_mode_linewise",
        CanvasAction::ExitHighlightMode => "exit_highlight_mode",
        CanvasAction::OpenLineBelow => "open_line_below",
        CanvasAction::OpenLineAbove => "open_line_above",
        CanvasAction::InsertChar(_) | CanvasAction::Custom(_) => return None,
        // `CanvasAction` is `#[non_exhaustive]`; unknown future variants have no
        // stable name yet.
        _ => return None,
    })
}

fn is_contextual_interaction(action: &CanvasAction) -> bool {
    matches!(
        action,
        CanvasAction::TriggerSuggestions | CanvasAction::Intent(_)
    )
}

/// The canvas actions that can be rebound, as [`BindableActionInfo`] lifted into
/// the application action type `A`. Contextual interaction actions are reported as
/// bindable in the text modes (`ins`/`sel`); the rest in all canvas modes.
pub fn canvas_bindable_actions<A>() -> Vec<BindableActionInfo<A>>
where
    A: From<CanvasAction>,
{
    let mut actions = CanvasAction::movement_actions();
    actions.extend([CanvasAction::DeleteBackward, CanvasAction::DeleteForward]);
    actions.extend([CanvasAction::Undo, CanvasAction::Redo]);
    actions.push(CanvasAction::TriggerSuggestions);
    actions.extend(CanvasAction::interaction_actions());
    actions.extend([
        CanvasAction::EnterEditMode,
        CanvasAction::EnterEditModeAfter,
        CanvasAction::ExitEditMode,
        CanvasAction::EnterHighlightMode,
        CanvasAction::EnterHighlightModeLinewise,
        CanvasAction::ExitHighlightMode,
        CanvasAction::OpenLineBelow,
        CanvasAction::OpenLineAbove,
    ]);

    actions
        .into_iter()
        .filter_map(|action| {
            let name = canvas_action_name(&action)?;
            let modes = if is_contextual_interaction(&action) {
                CANVAS_INTERACTION_MODES
            } else {
                CANVAS_EDIT_MODES
            };
            Some(BindableActionInfo {
                description: action.description(),
                action: A::from(action),
                name,
                modes,
            })
        })
        .collect()
}

fn key_strokes_to_chords(sequence: &[KeyStroke]) -> Vec<KeyChord> {
    sequence
        .iter()
        .map(|stroke| KeyChord::new(stroke.code, stroke.modifiers))
        .collect()
}

/// The canvas editing defaults for `preset` as a source-tagged catalog, *without*
/// requiring them to be mirrored into the global keymap. This lets a UI show
/// "canvas binds `u` to undo in normal mode" even though the runtime keeps those
/// bindings inside the canvas layer.
///
/// The contextual interaction defaults installed by [`canvas_keybindings`] are
/// reported separately — see [`canvas_interaction_default_bindings`].
pub fn canvas_default_binding_catalog<A>(preset: BuiltinCanvasKeybindingPreset) -> BindingCatalog<A>
where
    A: From<CanvasAction>,
{
    let bindings = default_builtin_action_bindings(preset)
        .into_iter()
        .map(|binding| BindingInfo {
            layer: BindingLayer::Canvas,
            mode: mode_for_app_mode(binding.mode).as_str().to_string(),
            sequence: key_strokes_to_chords(&binding.sequence),
            action: A::from(binding.action),
            source: BindingSource::CanvasBuiltin,
        })
        .collect();
    BindingCatalog { bindings }
}

/// The contextual interaction bindings from the built-in Vim canvas preset.
pub fn canvas_interaction_default_bindings<A>() -> Vec<BindingInfo<A>>
where
    A: From<CanvasAction>,
{
    default_builtin_action_bindings(BuiltinCanvasKeybindingPreset::Vim)
        .into_iter()
        .filter(|binding| is_contextual_interaction(&binding.action))
        .map(|binding| BindingInfo {
            layer: BindingLayer::Canvas,
            mode: mode_for_app_mode(binding.mode).as_str().to_string(),
            sequence: binding
                .sequence
                .into_iter()
                .map(|stroke| KeyChord::new(stroke.code, stroke.modifiers))
                .collect(),
            action: A::from(binding.action),
            source: BindingSource::CanvasBuiltin,
        })
        .collect()
}

/// Report keymap/canvas sequence overlaps as [`BindingConflict::CanvasOverlap`].
///
/// When a keymap binding and a canvas binding share a sequence in the same mode,
/// the routing for `context` decides which layer the runtime consults first:
/// `Command`-context keys go to the keymap first ([`CanvasRoutingPrecedence::KeymapFirst`]),
/// `Text`-context keys go to the canvas layer first
/// ([`CanvasRoutingPrecedence::CanvasFirst`]). These are informational — the
/// routing is deterministic — but surface surprises like a config binding that
/// will never fire while editing text.
pub fn analyze_canvas_overlaps<A>(
    keymap_catalog: &BindingCatalog<A>,
    canvas_catalog: &BindingCatalog<CanvasAction>,
    context: InputLayerContext,
) -> Vec<BindingConflict<A>>
where
    A: Clone,
{
    let routing = match context {
        InputLayerContext::Command => CanvasRoutingPrecedence::KeymapFirst,
        InputLayerContext::Select | InputLayerContext::Text => CanvasRoutingPrecedence::CanvasFirst,
    };

    let mut conflicts = Vec::new();
    for keymap_binding in &keymap_catalog.bindings {
        if keymap_binding.layer != BindingLayer::Keymap {
            continue;
        }
        for canvas_binding in &canvas_catalog.bindings {
            if canvas_binding.mode == keymap_binding.mode
                && canvas_binding.sequence == keymap_binding.sequence
            {
                conflicts.push(BindingConflict::CanvasOverlap {
                    mode: keymap_binding.mode.clone(),
                    sequence: keymap_binding.sequence.clone(),
                    keymap_action: keymap_binding.action.clone(),
                    canvas_action: canvas_binding.action.clone(),
                    routing,
                });
            }
        }
    }
    conflicts
}

#[cfg(test)]
mod report_tests {
    use super::*;
    use crate::input::InputRegistry;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum AppAction {
        Canvas(CanvasAction),
    }

    impl From<CanvasAction> for AppAction {
        fn from(action: CanvasAction) -> Self {
            AppAction::Canvas(action)
        }
    }

    #[test]
    fn default_catalog_carries_canvas_layer_and_source() {
        let catalog: BindingCatalog<AppAction> =
            canvas_default_binding_catalog(BuiltinCanvasKeybindingPreset::Vim);
        assert!(!catalog.bindings.is_empty());
        assert!(catalog.bindings.iter().all(|b| {
            b.layer == BindingLayer::Canvas && b.source == BindingSource::CanvasBuiltin
        }));
    }

    #[test]
    fn interaction_defaults_cover_ins_and_sel() {
        let bindings: Vec<BindingInfo<AppAction>> = canvas_interaction_default_bindings();
        assert_eq!(bindings.len(), 10);
        assert!(bindings.iter().any(|b| b.mode == "ins"));
        assert!(bindings.iter().any(|b| b.mode == "sel"));
    }

    #[test]
    fn bindable_actions_have_names() {
        let actions: Vec<BindableActionInfo<AppAction>> = canvas_bindable_actions();
        assert!(
            actions
                .iter()
                .any(|a| a.name == "move_next" && a.modes == CANVAS_INTERACTION_MODES)
        );
        assert!(actions.iter().all(|a| !a.name.is_empty()));
    }

    // Every action we advertise as bindable has to survive the round trip a
    // config file makes it take: action → name → `CanvasKeyAction` → action.
    // Names that cannot come back are names a user can write and never see
    // take effect.
    #[test]
    fn every_bindable_action_name_round_trips_through_the_key_action() {
        use ::canvas::keybindings::CanvasKeyAction;

        let actions: Vec<BindableActionInfo<AppAction>> = canvas_bindable_actions();
        let mut lost = Vec::new();

        for info in &actions {
            let parsed = CanvasKeyAction::from_name(info.name);
            match parsed.to_canvas_action() {
                Some(action) if canvas_action_name(&action) == Some(info.name) => {}
                Some(action) => lost.push(format!(
                    "{} → {:?} → {:?}",
                    info.name,
                    parsed,
                    canvas_action_name(&action)
                )),
                None => lost.push(format!("{} → {parsed:?} → (no canvas action)", info.name)),
            }
        }

        assert!(
            lost.is_empty(),
            "bindable names that do not round trip: {lost:#?}"
        );
    }

    #[test]
    fn overlap_routing_depends_on_context() {
        let mut registry = InputRegistry::<AppAction>::empty();
        // Bind `u` in `nor` in the keymap; canvas vim also binds `u` -> undo.
        registry.map_mut("nor").bind(
            vec![KeyChord::new(KeyCode::Char('u'), KeyModifiers::empty())],
            AppAction::Canvas(CanvasAction::Undo),
        );
        let keymap_catalog = BindingCatalog::from_registry(&registry, BindingSource::Config);
        let canvas_catalog: BindingCatalog<CanvasAction> =
            canvas_default_binding_catalog(BuiltinCanvasKeybindingPreset::Vim);

        let command =
            analyze_canvas_overlaps(&keymap_catalog, &canvas_catalog, InputLayerContext::Command);
        assert!(command.iter().any(|c| matches!(
            c,
            BindingConflict::CanvasOverlap {
                routing: CanvasRoutingPrecedence::KeymapFirst,
                ..
            }
        )));

        let text =
            analyze_canvas_overlaps(&keymap_catalog, &canvas_catalog, InputLayerContext::Text);
        assert!(text.iter().any(|c| matches!(
            c,
            BindingConflict::CanvasOverlap {
                routing: CanvasRoutingPrecedence::CanvasFirst,
                ..
            }
        )));
    }
}
