impl<C: TuiApplication> PageSpec<C> {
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

impl<C: TuiApplication> TuiPagesBuilder<C>
where
    C::Action: From<CanvasAction>,
{
    pub fn canvas_defaults(self) -> Self {
        self.canvas_defaults_with_preset(BuiltinCanvasKeybindingPreset::Vim)
    }

    pub fn canvas_defaults_with_preset(self, preset: BuiltinCanvasKeybindingPreset) -> Self {
        self.canvas_keybindings_with_preset(preset)
            .canvas_text_actions()
    }

    /// Install the Vim canvas bindings in the application keymap.
    /// Widget hooks (`canvas_form_editor`, `canvas_textarea_widget`, and
    /// `canvas_textinput_widget`) own their modal keys and can be used on their own.
    pub fn canvas_keybindings(self) -> Self {
        self.canvas_keybindings_with_preset(BuiltinCanvasKeybindingPreset::Vim)
    }

    pub fn canvas_keybindings_with_preset(mut self, preset: BuiltinCanvasKeybindingPreset) -> Self {
        let mut normal = KeyMap::new(modes::NORMAL.as_str());
        let mut insert = KeyMap::new(modes::INSERT.as_str());
        let mut select = KeyMap::new(modes::SELECT.as_str());
        bind_builtin_keymaps(preset, &mut normal, &mut insert, &mut select);
        for map in [normal, insert, select] {
            self.input_registry
                .map_mut(map.id)
                .bindings
                .extend(map.bindings);
        }
        self
    }

    pub fn canvas_text_actions(mut self) -> Self {
        self.text_input_mapper = Some(text_chord_to_action::<C::Action>);
        self
    }
}

impl<C: TuiApplication<Hooks = CanvasHooks>> TuiPagesBuilder<C> {
    pub fn canvas_form_editor(
        self,
        id: crate::ComponentId,
    ) -> Self {
        self.canvas_form_editor_with_preset(id, BuiltinCanvasKeybindingPreset::Vim)
    }

    pub fn canvas_form_editor_with_preset(
        mut self,
        id: crate::ComponentId,
        preset: BuiltinCanvasKeybindingPreset,
    ) -> Self {
        seed_canvas_profile_if_unconfigured(&self.canvas_keybinding_profile, preset);
        self.key_hooks.push(KeyHook {
            kind: KeyHookKind::CanvasFormEditor {
                id,
                profile: self.canvas_keybinding_profile.clone(),
                installed_generation: None,
            },
            reset_sequence: false,
        });
        self
    }

    pub fn canvas_textarea_widget(
        self,
        focus_index: crate::ComponentId,
    ) -> Self {
        self.canvas_textarea_widget_with_preset(focus_index, BuiltinCanvasKeybindingPreset::Vim)
    }

    pub fn canvas_textarea_widget_with_preset(
        mut self,
        focus_index: crate::ComponentId,
        preset: BuiltinCanvasKeybindingPreset,
    ) -> Self {
        seed_canvas_profile_if_unconfigured(&self.canvas_keybinding_profile, preset);
        self.key_hooks.push(KeyHook {
            kind: KeyHookKind::CanvasTextArea {
                focus_index,
                profile: self.canvas_keybinding_profile.clone(),
                installed_generation: None,
            },
            reset_sequence: false,
        });
        self
    }

    pub fn canvas_textinput_widget(
        self,
        focus_index: crate::ComponentId,
    ) -> Self {
        self.canvas_textinput_widget_with_preset(focus_index, BuiltinCanvasKeybindingPreset::Vim)
    }

    pub fn canvas_textinput_widget_with_preset(
        mut self,
        focus_index: crate::ComponentId,
        preset: BuiltinCanvasKeybindingPreset,
    ) -> Self {
        seed_canvas_profile_if_unconfigured(&self.canvas_keybinding_profile, preset);
        self.key_hooks.push(KeyHook {
            kind: KeyHookKind::CanvasTextInput {
                focus_index,
                profile: self.canvas_keybinding_profile.clone(),
                installed_generation: None,
            },
            reset_sequence: false,
        });
        self
    }

}
