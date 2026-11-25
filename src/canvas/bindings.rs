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

pub(crate) fn canvas_key_stroke_to_chord(stroke: &KeyStroke) -> KeyChord {
    let mut code = stroke.code.to_crossterm();
    let mut modifiers = stroke.modifiers.to_crossterm();
    if let KeyCode::Char(ch) = code {
        if ch.is_ascii_uppercase() {
            code = KeyCode::Char(ch.to_ascii_lowercase());
            modifiers.insert(KeyModifiers::SHIFT);
        } else if modifiers == KeyModifiers::SHIFT
            && !ch.is_whitespace()
            && !ch.is_ascii_alphanumeric()
        {
            modifiers.remove(KeyModifiers::SHIFT);
        }
    } else if code == KeyCode::BackTab {
        modifiers.remove(KeyModifiers::SHIFT);
    }
    KeyChord::new(code, modifiers)
}

pub(crate) fn canvas_key_strokes_to_chords(sequence: &[KeyStroke]) -> Vec<KeyChord> {
    sequence.iter().map(canvas_key_stroke_to_chord).collect()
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
            sequence: canvas_key_strokes_to_chords(&binding.sequence),
            action: A::from(binding.action),
            source: BindingSource::CanvasBuiltin,
        })
        .collect();
    BindingCatalog { bindings }
}

/// Every canvas key action bound by `preset`, including widget-specific actions.
pub fn canvas_key_default_binding_catalog(
    preset: BuiltinCanvasKeybindingPreset,
) -> BindingCatalog<CanvasKeyAction> {
    let bindings = CanvasKeyBindings::from_builtin_preset(preset)
        .entries()
        .into_iter()
        .map(|entry| BindingInfo {
            layer: BindingLayer::Canvas,
            mode: mode_for_app_mode(entry.mode).as_str().to_string(),
            sequence: canvas_key_strokes_to_chords(&entry.sequence),
            action: entry.action,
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
            sequence: canvas_key_strokes_to_chords(&binding.sequence),
            action: A::from(binding.action),
            source: BindingSource::CanvasBuiltin,
        })
        .collect()
}

/// Report keymap/canvas sequence overlaps as [`BindingConflict::CanvasOverlap`].
///
/// Equal sequences and prefixes overlap when their modes can be active together.
/// The routing for `context` decides which layer the runtime consults first.
/// `Command` context starts with the keymap ([`CanvasRoutingPrecedence::KeymapFirst`]).
/// `Select` and `Text` contexts start with the canvas layer
/// ([`CanvasRoutingPrecedence::CanvasFirst`]).
pub fn analyze_canvas_overlaps<A>(
    keymap_catalog: &BindingCatalog<A>,
    canvas_catalog: &BindingCatalog<CanvasAction>,
    context: InputLayerContext,
) -> Vec<BindingConflict<A>>
where
    A: Clone + PartialEq,
{
    let routing = match context {
        InputLayerContext::Command => CanvasRoutingPrecedence::KeymapFirst,
        InputLayerContext::Select | InputLayerContext::Text => CanvasRoutingPrecedence::CanvasFirst,
    };

    let mut conflicts = Vec::new();
    for keymap_binding in &keymap_catalog.bindings {
        if keymap_binding.layer != BindingLayer::Keymap || keymap_binding.sequence.is_empty() {
            continue;
        }
        for canvas_binding in &canvas_catalog.bindings {
            let canvas_mode = canvas_binding.mode.as_str();
            let modes_overlap = canvas_binding.mode == keymap_binding.mode
                || match keymap_binding.mode.as_str() {
                    "global" => true,
                    "common" => CANVAS_EDIT_MODES.contains(&canvas_mode),
                    "general" => canvas_mode == "nor" && context == InputLayerContext::Command,
                    _ => false,
                };
            if modes_overlap
                && !canvas_binding.sequence.is_empty()
                && (keymap_binding.sequence.starts_with(&canvas_binding.sequence)
                    || canvas_binding.sequence.starts_with(&keymap_binding.sequence))
            {
                let conflict = BindingConflict::CanvasOverlap {
                    mode: canvas_binding.mode.clone(),
                    sequence: keymap_binding.sequence.clone(),
                    keymap_action: keymap_binding.action.clone(),
                    canvas_action: canvas_binding.action.clone(),
                    routing,
                };
                if !conflicts.contains(&conflict) {
                    conflicts.push(conflict);
                }
            }
        }
    }
    conflicts
}
