// src/lib.rs
//! Coordination runtime for keyboard-driven, page-based TUI applications.
//!
//! The crate is intentionally domain-agnostic: applications own their action
//! enum, view/page enum, and state. The library owns the coordination model —
//! input sequences, command resolution, focus, overlays, navigation, buffers,
//! and panes — and applies the [`TuiEffect`] values an application returns.
//!
//! [`TuiPages`] is the primary entry point. The submodules ([`input`],
//! [`command`], [`focus`], [`navigation`]) expose the same primitives for
//! advanced callers that want to wire the flow themselves.

pub use ux_config;

#[cfg(feature = "canvas")]
pub mod canvas;
#[cfg(feature = "default")]
pub mod command;
#[cfg(feature = "tui")]
pub mod completion_menu;
#[cfg(feature = "tui")]
pub mod dialog;
#[cfg(feature = "default")]
pub mod focus;
#[cfg(feature = "default")]
pub mod input;
#[cfg(feature = "default")]
pub mod interaction;
#[cfg(feature = "tui")]
pub mod key_menu;
#[cfg(feature = "keybindings")]
pub mod keybindings;
#[cfg(feature = "buffers")]
mod focus_wrap;
#[cfg(feature = "buffers")]
pub mod navigation;
#[cfg(feature = "tui")]
pub mod pane;
#[cfg(feature = "picker-query")]
pub mod picker;
#[cfg(feature = "tui")]
pub mod prompt;
#[cfg(feature = "default")]
pub mod runtime;
#[cfg(feature = "default")]
pub mod terminal;
#[cfg(feature = "tui")]
pub mod theme;

#[cfg(feature = "tui")]
pub use dialog::{
    DialogButtonRenderer, DialogData, DialogKey, DialogPurposeClass, DialogPurposeStyle,
    DialogResult, DialogTheme, ModalDialog, render_dialog, render_dialog_error,
    render_dialog_error_with_button_renderer, render_dialog_success,
    render_dialog_success_with_button_renderer, render_dialog_with_button_renderer,
};

#[cfg(feature = "tui")]
pub use completion_menu::{
    CompletionDescriptionTheme, CompletionEntry, CompletionMenuData, CompletionMenuTheme,
    completion_description_height, completion_menu_height, render_completion_description,
    render_completion_menu,
};

#[cfg(feature = "tui")]
pub use picker::{
    PickerData, PickerEntry, PickerField, PickerFieldWeights, PickerHead, PickerHeadColumn,
    PickerLayout, PickerScope, PickerTheme, centered_picker_area, render_picker,
    render_picker_with_custom_preview,
};

#[cfg(feature = "tui")]
pub use prompt::{ParsePromptActionError, PromptAction, PromptData, bind_prompt_defaults};

#[cfg(feature = "tui")]
pub use key_menu::{
    KeyMenuData, KeyMenuEntry, KeyMenuTheme, bottom_right_key_menu_area, render_key_menu,
};

#[cfg(feature = "tui")]
pub use theme::{Theme, ThemeError, ThemeLoader, ThemeManager, ThemeRole, ThemeStyles};

#[cfg(feature = "canvas")]
pub use crate::canvas::{
    BoundaryExit as CanvasBoundaryExit, CanvasAction, CanvasDispatchOutcome,
    CanvasKeyDispatchOutcome, CanvasStatus, CanvasTextWidgetOutcome,
    accepts_text_input as canvas_accepts_text_input, canvas_status,
    dispatch_action as dispatch_canvas_action, dispatch_key_event as dispatch_canvas_key_event,
    dispatch_text_area_key as dispatch_canvas_text_area_key,
    dispatch_text_input_key as dispatch_canvas_text_input_key,
    focus_intent_for_boundary as canvas_focus_intent_for_boundary,
    mode_for_app_mode as canvas_mode_for_app_mode, modes_for_app_mode as canvas_modes_for_app_mode,
    render_canvas_with_suggestions, render_canvas_with_suggestions_default,
    render_canvas_with_suggestions_default_options, render_canvas_with_suggestions_with_options,
    text_chord_to_action as canvas_text_chord_to_action, text_chord_to_canvas_action,
    update_cursor_style_for_editor, update_cursor_style_for_mode,
};
#[cfg(feature = "canvas")]
pub use crate::canvas::{
    analyze_canvas_overlaps, canvas_action_name, canvas_bindable_actions,
    canvas_default_binding_catalog, canvas_interaction_default_bindings,
    canvas_key_default_binding_catalog,
};
#[cfg(feature = "canvas")]
pub use ::canvas::{
    ChoiceLifecycle, ChoiceOutcome, ChoiceSurface, History, HistoryOutcome, InteractionIntent,
    InteractionMovement, RowBoundary, RowSelection, Rows, RowsBoundaryBehavior, RowsOutcome,
    RowsSelectionAfterChange, RowsUnchangedReason, RowsViewport,
};
#[cfg(feature = "default")]
pub use command::{CommandHint, CommandRegistry, CommandResolver, CommandResponse};
#[cfg(feature = "default")]
pub use focus::{
    ComponentId, FocusController, FocusIntent, FocusManager, FocusQuery, FocusTarget, Focusable,
    OverlayFocus, PageFocusBuilder, SectionId,
};
#[cfg(feature = "buffers")]
pub use focus_wrap::FocusWrap;
#[cfg(feature = "default")]
pub use input::{
    BindableActionInfo, BindingAnalysis, BindingCatalog, BindingConflict, BindingInfo,
    BindingLayer, BindingSource, CanvasRoutingPrecedence, ChordSequenceTracker, HintTarget,
    InputHint, InputPipeline, InputRegistry, KeyChord, KeyMap, PipelineResponse,
    analyze_keymap_bindings, navigation_bindable_actions, parse_binding, parse_key,
    try_parse_binding, try_parse_key,
};
#[cfg(feature = "default")]
pub use interaction::{ActionExecution, ActionRouting, ActionTicket, RoutingOutcome};
#[cfg(feature = "keybindings")]
pub use keybindings::{
    BuiltinNavigationPreset, Key, KeyStroke, NavigationAction, NavigationActionInfo,
    NavigationConflictPolicy, NavigationPreset, NavigationPresetBinding, NavigationPresetError,
    NavigationPresetIssue, NavigationPresetSection, ParseBuiltinNavigationPresetError,
    ParseKeyError, ParseNavigationActionError, VimAction, emacs_preset_toml, helix_preset_toml,
    navigation_action_infos, parse_key_sequence, parse_key_stroke, vim_preset_toml,
    vscode_preset_toml,
};
#[cfg(feature = "default")]
pub use keybindings::{
    ActionMacroError, ActionMacroRegistry, ActionMacroResume, ActionRegistry, BindingNotice,
    BindingStore, KeybindingConfig, KeybindingConfigError, KeybindingReport,
    apply_navigation_preset_toml, bind_builtin_general_defaults, bind_builtin_global_defaults,
    bind_builtin_navigation_defaults, bind_emacs_general_defaults, bind_emacs_global_defaults,
    bind_emacs_navigation_defaults, bind_helix_general_defaults, bind_helix_global_defaults,
    bind_helix_navigation_defaults, bind_vim_general_defaults, bind_vim_global_defaults,
    bind_vim_navigation_defaults, bind_vscode_general_defaults, bind_vscode_global_defaults,
    bind_vscode_navigation_defaults, navigation_action_outcome, remap_navigation_preset_toml,
    try_standard_navigation_action, try_standard_vim_action, vim_action_outcome,
};
#[cfg(feature = "buffers")]
pub use navigation::{BufferState, PaneId, PaneSession, PaneSplit, ViewBuffer, WorkspaceState};
#[cfg(feature = "default")]
pub use navigation::{NavigationCoordinator, NavigationEvent, NavigationResult, NavigationRouter};
#[cfg(feature = "tui")]
pub use pane::{
    PaneGroup, PaneGroupState, PaneLayoutAction, PaneLayoutContext, PaneLayoutOwner,
    PaneLayoutStore, PaneSpec,
};
#[cfg(feature = "tui")]
pub use picker::PickerEffect;
#[cfg(feature = "tui")]
pub use prompt::PromptEffect;
#[cfg(feature = "canvas")]
pub use runtime::CanvasHooks;
#[cfg(feature = "command-line")]
pub use runtime::CommandLineAreas;
#[cfg(feature = "default")]
pub use runtime::{
    ActionContext, ActionOutcome, InputLayerContext, LiveActionMacro, LiveBinding, LiveBindingTarget,
    ModeId, NoCanvasHooks, PageFn, PageProvider, PageSpec, RuntimeBindingNotice, RuntimeContext,
    RuntimeKeybindingReport, SplitPaneState, TuiActionHandler, TuiApplication, TuiEffect, TuiHooks, TuiPages,
    TuiPagesBuilder, TuiPagesError, TuiPagesOutput, TuiPagesResult, TuiPagesStatus, modes,
};
#[cfg(feature = "default")]
pub use terminal::{TerminalGuard, enter as enter_terminal};

/// Everything a typical application needs in one glob import.
///
/// ```ignore
/// use tui_pages::prelude::*;
/// ```
///
/// This pulls in the runtime, the focus types, and — crucially — the
/// [`FocusController`] trait, whose [`apply_focus_intent`](FocusController::apply_focus_intent)
/// method is otherwise invisible until the trait is in scope. With the
/// `tui` feature it also brings in the dialog and picker content, result,
/// theme, and renderer types, plus the `dialog::*` driver helpers.
#[cfg(feature = "default")]
pub mod prelude {
    #[cfg(feature = "canvas")]
    pub use crate::CanvasHooks;
    pub use crate::terminal;
    pub use crate::{
        ActionContext, ActionOutcome, ActionRegistry, ActionRouting, BindableActionInfo,
        BindingNotice, BindingStore, BuiltinNavigationPreset, ComponentId, FocusController,
        FocusIntent, FocusManager, FocusQuery, FocusTarget, FocusWrap, KeyChord, KeybindingConfig,
        KeybindingConfigError, KeybindingReport, ModeId, NavigationAction, NavigationActionInfo,
        NavigationConflictPolicy, NavigationPreset, NavigationPresetError, NavigationPresetIssue,
        NoCanvasHooks, PageFn, PageFocusBuilder, PageProvider, PageSpec,
        ParseBuiltinNavigationPresetError, ParseKeyError, RoutingOutcome, RuntimeContext,
        SectionId, TerminalGuard, TuiActionHandler, TuiApplication, TuiEffect, TuiHooks, TuiPages,
        TuiPagesOutput, TuiPagesResult, TuiPagesStatus, VimAction, define_buttons, modes,
        parse_binding, try_parse_binding,
    };
    pub use crate::{
        apply_navigation_preset_toml, emacs_preset_toml, helix_preset_toml, vscode_preset_toml,
        navigation_action_infos, navigation_action_outcome, remap_navigation_preset_toml,
        try_standard_navigation_action, try_standard_vim_action, vim_action_outcome,
        vim_preset_toml,
    };

    #[cfg(feature = "canvas")]
    pub use crate::canvas::{
        CanvasAction, CanvasDispatchOutcome, CanvasKeyDispatchOutcome, CanvasTextWidgetOutcome,
        dispatch_action as dispatch_canvas_action, dispatch_key_event as dispatch_canvas_key_event,
        dispatch_text_area_key as dispatch_canvas_text_area_key,
        dispatch_text_input_key as dispatch_canvas_text_input_key,
    };
    #[cfg(feature = "tui")]
    pub use crate::dialog::{
        self, DialogButtonRenderer, DialogData, DialogKey, DialogKeyBindings, DialogPurposeClass,
        DialogPurposeStyle, DialogResult, DialogTheme, ModalDialog, render_dialog_error,
        render_dialog_error_with_button_renderer, render_dialog_success,
        render_dialog_success_with_button_renderer, render_dialog_with_button_renderer,
    };
    #[cfg(feature = "tui")]
    pub use crate::render_dialog;
    #[cfg(feature = "canvas")]
    pub use crate::{
        ChoiceLifecycle, ChoiceOutcome, ChoiceSurface, History, HistoryOutcome, InteractionIntent,
        InteractionMovement, RowBoundary, RowSelection, Rows, RowsBoundaryBehavior, RowsOutcome,
        RowsSelectionAfterChange, RowsUnchangedReason, RowsViewport,
    };

    #[cfg(feature = "tui")]
    pub use crate::completion_menu::{
        CompletionDescriptionTheme, CompletionEntry, CompletionMenuData, CompletionMenuTheme,
        completion_description_height, completion_menu_height, render_completion_description,
        render_completion_menu,
    };

    #[cfg(feature = "tui")]
    pub use crate::picker::{
        PickerData, PickerEntry, PickerField, PickerFieldWeights, PickerHead, PickerHeadColumn,
        PickerLayout, PickerScope, PickerTheme, centered_picker_area, render_picker,
        render_picker_with_custom_preview,
    };

    #[cfg(feature = "tui")]
    pub use crate::prompt::{
        ParsePromptActionError, PromptAction, PromptData, bind_prompt_defaults,
    };

    #[cfg(feature = "tui")]
    pub use crate::key_menu::{
        KeyMenuData, KeyMenuEntry, KeyMenuTheme, bottom_right_key_menu_area, render_key_menu,
    };

    #[cfg(feature = "tui")]
    pub use crate::{Theme, ThemeError, ThemeLoader, ThemeManager, ThemeRole, ThemeStyles};
}
