fn hook_outcome<C: TuiApplication>(
    status: TuiPagesStatus<C::Action>,
    outcome: ActionOutcome<C>,
    routing: KeyHookRouting,
    canvas_mutation: Option<CanvasMutation>,
) -> Option<KeyHookOutcome<C>> {
    Some(KeyHookOutcome {
        status,
        outcome,
        routing,
        canvas_mutation,
    })
}

fn hook_focus_outcome<C: TuiApplication>(intent: FocusIntent<C::Control, C::Modal>) -> Option<KeyHookOutcome<C>> {
    hook_outcome(
        TuiPagesStatus::ActionHandled,
        ActionOutcome::effect(TuiEffect::Focus(intent)),
        KeyHookRouting::Handled,
        None,
    )
}

fn hook_status_outcome<C: TuiApplication>(
    status: TuiPagesStatus<C::Action>,
) -> Option<KeyHookOutcome<C>> {
    hook_outcome(status, ActionOutcome::none(), KeyHookRouting::Handled, None)
}

fn hook_pending_outcome<C: TuiApplication>(
    status: TuiPagesStatus<C::Action>,
) -> Option<KeyHookOutcome<C>> {
    hook_outcome(status, ActionOutcome::none(), KeyHookRouting::Pending, None)
}

/// Report a widget as mid-sequence, describing what it is waiting for.
///
/// The hints name canvas actions rather than host actions: the editor owns
/// motions the host's action type does not model, and naming them keeps every
/// continuation visible instead of silently dropping the ones that do not
/// convert. An empty hint list is normal — a pending count, operator, or
/// literal-char capture has no fixed menu — and simply shows no menu.
fn hook_waiting_outcome<C: TuiApplication>(
    hints: Vec<(KeyStroke, CanvasKeyAction)>,
) -> Option<KeyHookOutcome<C>> {
    let hints = hints
        .into_iter()
        .map(|(stroke, action)| {
            InputHint::layer(
                canvas_key_stroke_to_chord(&stroke),
                action.as_str(),
                action.description(),
            )
        })
        .collect();
    hook_pending_outcome(TuiPagesStatus::Waiting(hints))
}

fn hook_status_outcome_with_mutation<C: TuiApplication>(
    status: TuiPagesStatus<C::Action>,
    canvas_mutation: Option<CanvasMutation>,
) -> Option<KeyHookOutcome<C>> {
    hook_outcome(
        status,
        ActionOutcome::none(),
        KeyHookRouting::Handled,
        canvas_mutation,
    )
}

fn refresh_textinput_suggestion_suffix<S>(state: &mut S, focus_index: crate::ComponentId)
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

pub(crate) fn canvas_hook_context<C: TuiApplication, S: CanvasWidgetState + ?Sized>(
    kind: &KeyHookKind,
    ctx: &ActionContext<C>,
    state: &S,
) -> Option<InputLayerContext> {
    match kind {
        KeyHookKind::CanvasFormEditor { id, .. } => {
            if !focused_component(ctx, *id) {
                return None;
            }
            state
                .canvas_form_editor_ref(*id)
                .map(|editor| input_layer_context_for_mode(editor.mode()))
        }
        KeyHookKind::CanvasTextArea { focus_index, .. } => {
            if !focused_component(ctx, *focus_index) {
                return None;
            }
            if !state
                .canvas_textarea_entered_ref(*focus_index)
                .is_some_and(|entered| *entered)
            {
                return Some(InputLayerContext::Command);
            }
            // An open `:`/`/` prompt takes its keys before the keymap does.
            state.canvas_textarea_ref(*focus_index).map(|textarea| {
                if textarea.commandline_active() {
                    InputLayerContext::Text
                } else {
                    input_layer_context_for_mode(textarea.mode())
                }
            })
        }
        KeyHookKind::CanvasTextInput { focus_index, .. } => {
            if !focused_component(ctx, *focus_index) {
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

pub(crate) fn canvas_hook_cursor_behavior<C: TuiApplication, S: CanvasWidgetState + ?Sized>(
    kind: &KeyHookKind,
    ctx: &ActionContext<C>,
    state: &S,
) -> Option<DefaultCursorBehavior> {
    match kind {
        KeyHookKind::CanvasFormEditor { id, .. } => {
            let editor = state.canvas_form_editor_ref(*id)?;
            if focused_component(ctx, *id) {
                Some(DefaultCursorBehavior::Active {
                    mode: editor.mode(),
                })
            } else {
                Some(DefaultCursorBehavior::InactiveUnderscore)
            }
        }
        KeyHookKind::CanvasTextArea { focus_index, .. } => {
            let textarea = state.canvas_textarea_ref(*focus_index)?;
            if focused_component(ctx, *focus_index)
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
            if focused_component(ctx, *focus_index)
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
) -> (u64, CanvasKeyBindings) {
    let profile = profile.borrow();
    (profile.generation, profile.profile.current().clone())
}

fn install_form_editor_profile(
    editor: &mut dyn CanvasFormEditorHost,
    profile: &crate::runtime::CanvasKeybindingProfileHandle,
    installed_generation: &mut Option<u64>,
) {
    let (generation, bindings) = canvas_profile_generation_and_bindings(profile);
    if *installed_generation != Some(generation) || !editor.has_keybindings() {
        editor.install_keybindings(bindings);
        *installed_generation = Some(generation);
    }
}

fn install_textarea_profile(
    textarea: &mut dyn CanvasTextAreaHost,
    profile: &crate::runtime::CanvasKeybindingProfileHandle,
    installed_generation: &mut Option<u64>,
) {
    let (generation, bindings) = canvas_profile_generation_and_bindings(profile);
    if *installed_generation != Some(generation) || !textarea.has_keybindings() {
        textarea.install_keybindings(bindings);
        *installed_generation = Some(generation);
    }
}

fn install_textinput_profile(
    input: &mut dyn CanvasTextInputHost,
    profile: &crate::runtime::CanvasKeybindingProfileHandle,
    installed_generation: &mut Option<u64>,
) {
    let (generation, bindings) = canvas_profile_generation_and_bindings(profile);
    if *installed_generation != Some(generation) || !input.has_keybindings() {
        input.install_keybindings(bindings);
        *installed_generation = Some(generation);
    }
}

pub(crate) fn dispatch_canvas_key_hook<C: TuiApplication, S: CanvasWidgetState + ?Sized>(
    kind: &mut KeyHookKind,
    key: KeyEvent,
    ctx: ActionContext<C>,
    state: &mut S,
) -> Option<KeyHookOutcome<C>> {
    match kind {
        KeyHookKind::CanvasFormEditor {
            id,
            profile,
            installed_generation,
        } => {
            if !focused_component(&ctx, *id) {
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
            if !focused_component(&ctx, *focus_index) {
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

            if key.kind != KeyEventKind::Press {
                return None;
            }

            let textarea = state.canvas_textarea(*focus_index)?;
            if matches!(
                (key.code, key.modifiers),
                (KeyCode::Char('g'), KeyModifiers::CONTROL)
            ) && textarea.mode() != AppMode::Ins
                && !textarea.commandline_active()
                && !textarea.is_sequence_pending()
            {
                if let Some(entered) = state.canvas_textarea_entered(*focus_index) {
                    *entered = false;
                }
                return hook_focus_outcome(FocusIntent::ExitCanvasForward);
            }

            if let Some(boundary) = textarea.boundary_for_key(&key) {
                if let Some(entered) = state.canvas_textarea_entered(*focus_index) {
                    *entered = false;
                }
                return hook_focus_outcome(focus_intent_for_boundary(boundary));
            }

            let outcome = textarea.handle_key_dispatch(normalize_shift(key));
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
                CanvasKeyDispatchOutcome::Consumed(_) if pending => hook_waiting_outcome(hints),
                CanvasKeyDispatchOutcome::Consumed(_) => {
                    hook_status_outcome(TuiPagesStatus::TextHandled)
                }
                CanvasKeyDispatchOutcome::PendingSequence => hook_waiting_outcome(hints),
                CanvasKeyDispatchOutcome::NotHandled => None,
                CanvasKeyDispatchOutcome::Focus(FocusIntent::ExitCanvasBackward) => {
                    if let Some(entered) = state.canvas_textarea_entered(*focus_index) {
                        *entered = false;
                    }
                    hook_focus_outcome(FocusIntent::ExitCanvasBackward)
                }
                CanvasKeyDispatchOutcome::Focus(FocusIntent::ExitCanvasForward) => {
                    if let Some(entered) = state.canvas_textarea_entered(*focus_index) {
                        *entered = false;
                    }
                    hook_focus_outcome(FocusIntent::ExitCanvasForward)
                }
                CanvasKeyDispatchOutcome::Focus(_) => {
                    hook_status_outcome(TuiPagesStatus::ActionHandled)
                }
            }
        }
        KeyHookKind::CanvasTextInput {
            focus_index,
            profile,
            installed_generation,
        } => {
            if !focused_component(&ctx, *focus_index) {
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

            if key.kind != KeyEventKind::Press {
                return None;
            }

            // Modal Esc: the input handles it first (leaving insert or select,
            // dismissing suggestions, cancelling a pending command); an Esc it
            // has no use for leaves the field back to the surrounding focus order.
            let is_esc = matches!(key.code, KeyCode::Esc) && key.kind == KeyEventKind::Press;
            let was_pending = state.canvas_textinput(*focus_index)?.is_sequence_pending();

            // Enter submits the single-row input and hands focus forward — the
            // input has no second line to open, so Enter is "done" unless a
            // pending command (`r`, `f`, …) takes it as its argument.
            if matches!(key.code, KeyCode::Enter)
                && key.kind == KeyEventKind::Press
                && !was_pending
            {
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
                CanvasKeyDispatchOutcome::Consumed(_) if is_esc => {
                    refresh_textinput_suggestion_suffix(state, *focus_index);
                    hook_status_outcome(TuiPagesStatus::ActionHandled)
                }
                CanvasKeyDispatchOutcome::Consumed(_) => {
                    refresh_textinput_suggestion_suffix(state, *focus_index);
                    hook_status_outcome(TuiPagesStatus::TextHandled)
                }
                CanvasKeyDispatchOutcome::PendingSequence => hook_waiting_outcome(hints),
                // An unmatched Esc still cancels a half-typed command; only a
                // clean Esc leaves the field.
                CanvasKeyDispatchOutcome::NotHandled if is_esc => {
                    if !was_pending
                        && let Some(entered) = state.canvas_textinput_entered(*focus_index)
                    {
                        *entered = false;
                    }
                    hook_status_outcome(TuiPagesStatus::ActionHandled)
                }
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
pub(crate) fn dispatch_canvas_paste_hook<C: TuiApplication, S: CanvasWidgetState + ?Sized>(
    kind: &mut KeyHookKind,
    text: &str,
    ctx: ActionContext<C>,
    state: &mut S,
) -> Option<KeyHookOutcome<C>> {
    let handled = match kind {
        KeyHookKind::CanvasFormEditor { id, .. } => {
            if !focused_component(&ctx, *id) {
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
            if !focused_component(&ctx, *focus_index)
                || !state
                    .canvas_textarea_entered(*focus_index)
                    .is_some_and(|entered| *entered)
            {
                return None;
            }
            state.canvas_textarea(*focus_index)?.paste(text)
        }
        KeyHookKind::CanvasTextInput { focus_index, .. } => {
            if !focused_component(&ctx, *focus_index)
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
