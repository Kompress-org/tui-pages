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
        id: crate::ComponentId,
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
    /// Whether a `:`/`/` prompt is open and owns the keys and pastes.
    fn commandline_active(&self) -> bool {
        false
    }
    fn boundary_for_key(&self, key: &KeyEvent) -> Option<BoundaryExit>;
    fn input_key(&mut self, key: KeyEvent) -> TextAreaEventOutcome;
    /// Like [`Self::input_key`], but keeps pending sequences and boundary exits
    /// apart instead of folding them into `Handled`.
    fn handle_key_dispatch(&mut self, key: KeyEvent) -> CanvasKeyDispatchOutcome {
        match self.input_key(key) {
            TextAreaEventOutcome::Handled => CanvasKeyDispatchOutcome::Consumed(None),
            TextAreaEventOutcome::Ignored => CanvasKeyDispatchOutcome::NotHandled,
        }
    }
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

    fn commandline_active(&self) -> bool {
        self.commandline().is_some_and(|cl| cl.state().is_active())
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

    fn handle_key_dispatch(&mut self, key: KeyEvent) -> CanvasKeyDispatchOutcome {
        if !self.core().has_keybindings() && !self.commandline_enabled() {
            return match self.input(key) {
                TextAreaEventOutcome::Handled => CanvasKeyDispatchOutcome::Consumed(None),
                TextAreaEventOutcome::Ignored => CanvasKeyDispatchOutcome::NotHandled,
            };
        }
        match self.handle_key_event(key) {
            KeyEventOutcome::Consumed(message) => CanvasKeyDispatchOutcome::Consumed(message),
            KeyEventOutcome::Pending => CanvasKeyDispatchOutcome::PendingSequence,
            KeyEventOutcome::ExitTop => {
                CanvasKeyDispatchOutcome::Focus(focus_intent_for_boundary(BoundaryExit::Top))
            }
            KeyEventOutcome::ExitBottom => {
                CanvasKeyDispatchOutcome::Focus(focus_intent_for_boundary(BoundaryExit::Bottom))
            }
            KeyEventOutcome::NotMatched => CanvasKeyDispatchOutcome::NotHandled,
        }
    }

    fn paste(&mut self, text: &str) -> bool {
        // An open prompt owns the paste; pasting into the document behind it
        // would also force the document into insert mode.
        if self.commandline_active()
            && let Some(cl) = self.commandline_mut()
        {
            return matches!(
                cl.state_mut()
                    .handle_event(crossterm::event::Event::Paste(text.to_string())),
                CommandLineEventOutcome::Handled
            );
        }
        matches!(
            TextAreaState::paste(self, text),
            TextAreaEventOutcome::Handled
        )
    }

    fn exit_edit_mode(&mut self) {
        let _ = self.core_mut().exit_edit_mode();
    }

    fn dispatch_canvas_action(&mut self, action: CanvasAction) -> HostActionOutcome {
        // Line edits need the text area's row model; the shared core would only
        // move the cursor.
        match action {
            CanvasAction::OpenLineBelow => {
                self.open_line_below();
                HostActionOutcome::Applied(ActionResult::Success)
            }
            CanvasAction::OpenLineAbove => {
                self.open_line_above();
                HostActionOutcome::Applied(ActionResult::Success)
            }
            CanvasAction::DeleteBackward => {
                if self.mode() == AppMode::Ins {
                    self.backspace();
                }
                HostActionOutcome::Applied(ActionResult::Success)
            }
            CanvasAction::DeleteForward => {
                if self.mode() == AppMode::Ins {
                    self.delete_forward_or_join();
                }
                HostActionOutcome::Applied(ActionResult::Success)
            }
            other => HostActionOutcome::Applied(self.core_mut().execute(other)),
        }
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
    fn canvas_form_editor_ref(&self, _id: crate::ComponentId) -> Option<&dyn CanvasFormEditorHost> {
        None
    }

    fn canvas_form_editor(&mut self, _id: crate::ComponentId) -> Option<&mut dyn CanvasFormEditorHost> {
        None
    }

    fn canvas_textarea_ref(&self, _focus_index: crate::ComponentId) -> Option<&dyn CanvasTextAreaHost> {
        None
    }

    fn canvas_textarea(&mut self, _focus_index: crate::ComponentId) -> Option<&mut dyn CanvasTextAreaHost> {
        None
    }

    fn canvas_textarea_entered_ref(&self, _focus_index: crate::ComponentId) -> Option<&bool> {
        None
    }

    fn canvas_textarea_entered(&mut self, _focus_index: crate::ComponentId) -> Option<&mut bool> {
        None
    }

    fn canvas_textinput_ref(&self, _focus_index: crate::ComponentId) -> Option<&dyn CanvasTextInputHost> {
        None
    }

    fn canvas_textinput(&mut self, _focus_index: crate::ComponentId) -> Option<&mut dyn CanvasTextInputHost> {
        None
    }

    fn canvas_textinput_entered_ref(&self, _focus_index: crate::ComponentId) -> Option<&bool> {
        None
    }

    fn canvas_textinput_entered(&mut self, _focus_index: crate::ComponentId) -> Option<&mut bool> {
        None
    }

    fn canvas_textinput_suggestion_suffix(
        &mut self,
        _focus_index: crate::ComponentId,
        _text: &str,
    ) -> Option<String> {
        None
    }
}
