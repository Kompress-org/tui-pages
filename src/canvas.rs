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
    ActionContext, ActionOutcome, TuiApplication, CanvasHooks, InputLayerContext, KeyHook, KeyHookKind,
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
    ActionResult, AppMode, CanvasAction, CanvasStatus, CursorColumnPlacement, CursorLocation,
    DataProvider, EditorState, FieldSemantic, FieldSemanticDiagnostic,
    FieldSemanticDiagnosticSeverity, FieldSemanticInputCapacity, FieldVisibility,
    FieldVisibilityContext, TextFormEventOutcome, TextFormState,
};

/// Atomically place a form cursor after a page-level data transition.
pub fn place_form_cursor<D>(
    editor: &mut FormEditor<D>,
    field_index: usize,
    placement: CursorColumnPlacement,
) -> Option<CursorLocation>
where
    D: DataProvider,
{
    editor.place_cursor(field_index, placement)
}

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
    ALL_CANVAS_KEY_ACTIONS, BuiltinCanvasKeybindingPreset, CanvasActionBinding, CanvasActionKeyBinding,
    CanvasKeyBindingEntry, CanvasKeyBindings, CanvasKeybindingConflictKind,
    CanvasKeybindingProfile, KeyEventOutcome,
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
    DisplayMask, FormattingResult, MaskStorageMode, PatternFilters, PositionFilter, PositionMapper,
    PositionRange, ValidationConfig, ValidationConfigBuilder, ValidationError, ValidationResult,
    ValidationRule, ValidationSet, ValidationSettings, ValidationState, ValidationSummary,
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
        self.text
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

include!("canvas/hosts.rs");
include!("canvas/dispatch.rs");
include!("canvas/hooks.rs");
include!("canvas/builder.rs");
include!("canvas/bindings.rs");

#[cfg(test)]
include!("canvas/tests.rs");
