type TextInputMapper<C> = fn(KeyChord) -> Option<<C as TuiApplication>::Action>;

/// Gives a pane opened by [`TuiEffect::SplitPane`] its state, from the view
/// and state of the pane being split. See
/// [`TuiPagesBuilder::split_pane_state`].
pub type SplitPaneState<C> = fn(
    &<C as TuiApplication>::View,
    &<C as TuiApplication>::PaneState,
) -> <C as TuiApplication>::PaneState;

type RunLayerResult<C, S> = TuiPagesResult<
    C,
    S,
    LayerResult<<C as TuiApplication>::Action, TuiPagesOutput<<C as TuiApplication>::Action>>,
>;

/// The coordination runtime for the types declared by [`TuiApplication`].
pub struct TuiPages<C: TuiApplication> {
    pub(crate) input: InputPipeline<BindingTarget<C::Action>>,
    pub commands: CommandResolver<C::Action>,
    navigation_overrides: HashMap<NavigationAction, C::Action>,
    pub focus: FocusManager<C::Control, C::Modal>,
    pub buffer: BufferState<C::View, C::PaneState>,
    split_pane_state: SplitPaneState<C>,
    pages: C::Pages,
    handler: C::Handler,
    fallback_view: C::View,
    reserve_command_line: bool,
    pub(crate) text_input_mapper: Option<TextInputMapper<C>>,
    pub(crate) key_hooks: Vec<KeyHook>,
    pub(crate) input_router: InputRouter,
    keybinding_store: Option<BindingStore<BindingTarget<C::Action>>>,
    keybinding_report: Option<RuntimeKeybindingReport<C::Action>>,
    keybinding_inheritances: Vec<KeybindingInheritance<BindingTarget<C::Action>>>,
    action_registry: Option<crate::keybindings::ActionRegistry<BindingTarget<C::Action>>>,
    pending_action_macros: HashMap<ActionTicket, VecDeque<C::Action>>,
    next_action_ticket: u64,
    #[cfg(feature = "canvas")]
    canvas_keybinding_profile: CanvasKeybindingProfileHandle,
    _hooks: PhantomData<C::Hooks>,
}

impl<C: TuiApplication> Clone for TuiPages<C>
where
    C::Pages: Clone,
    C::Handler: Clone,
    C::Modal: Clone,
    C::PaneState: Clone,
{
    fn clone(&self) -> Self {
        Self {
            input: self.input.clone(),
            commands: self.commands.clone(),
            navigation_overrides: self.navigation_overrides.clone(),
            focus: self.focus.clone(),
            buffer: self.buffer.clone(),
            split_pane_state: self.split_pane_state,
            pages: self.pages.clone(),
            handler: self.handler.clone(),
            fallback_view: self.fallback_view.clone(),
            reserve_command_line: self.reserve_command_line,
            text_input_mapper: self.text_input_mapper,
            key_hooks: self.key_hooks.clone(),
            input_router: self.input_router.clone(),
            keybinding_store: self.keybinding_store.clone(),
            keybinding_report: self.keybinding_report.clone(),
            keybinding_inheritances: self.keybinding_inheritances.clone(),
            action_registry: self.action_registry.clone(),
            pending_action_macros: self.pending_action_macros.clone(),
            next_action_ticket: self.next_action_ticket,
            #[cfg(feature = "canvas")]
            canvas_keybinding_profile: self.canvas_keybinding_profile.clone(),
            _hooks: self._hooks,
        }
    }
}

impl<C: TuiApplication> fmt::Debug for TuiPages<C>
where
    C::View: fmt::Debug,
    C::Action: fmt::Debug,
    C::Pages: fmt::Debug,
    C::Handler: fmt::Debug,
    C::Control: fmt::Debug,
    C::Modal: fmt::Debug,
    C::PaneState: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut value = f.debug_struct("TuiPages");
        value.field("input", &self.input);
        value.field("commands", &self.commands);
        value.field("navigation_overrides", &self.navigation_overrides);
        value.field("focus", &self.focus);
        value.field("buffer", &self.buffer);
        value.field("split_pane_state", &self.split_pane_state);
        value.field("pages", &self.pages);
        value.field("handler", &self.handler);
        value.field("fallback_view", &self.fallback_view);
        value.field("reserve_command_line", &self.reserve_command_line);
        value.field("text_input_mapper", &self.text_input_mapper);
        value.field("key_hooks", &self.key_hooks);
        value.field("input_router", &self.input_router);
        value.field("keybinding_store", &self.keybinding_store);
        value.field("keybinding_report", &self.keybinding_report);
        value.field("keybinding_inheritances", &self.keybinding_inheritances);
        value.field("action_registry", &self.action_registry);
        value.field("pending_action_macros", &self.pending_action_macros);
        value.field("next_action_ticket", &self.next_action_ticket);
        #[cfg(feature = "canvas")]
        value.field("canvas_keybinding_profile", &self.canvas_keybinding_profile);
        value.field("_hooks", &self._hooks);
        value.finish()
    }
}

impl<C: TuiApplication> TuiPages<C>
where
    C::PaneState: Default,
{
    /// Start with the initial view, page provider, and action handler. When
    /// `C::Pages` is [`PageFn<C, S>`](PageFn), free functions and noncapturing
    /// closures coerce directly to the required function pointer.
    ///
    /// Panes start with `C::PaneState::default()`; use
    /// [`builder_with_pane_state`](Self::builder_with_pane_state) for other
    /// pane state.
    pub fn builder(initial_view: C::View, pages: C::Pages, handler: C::Handler) -> TuiPagesBuilder<C> {
        TuiPagesBuilder::new(initial_view, pages, handler)
    }
}

impl<C: TuiApplication> TuiPages<C> {
    /// Like [`builder`](Self::builder), with the first pane's state and the
    /// function that gives a pane opened by [`TuiEffect::SplitPane`] its state
    /// (from the view and state of the pane being split). `C::PaneState` needs
    /// no `Default`.
    pub fn builder_with_pane_state(
        initial_view: C::View,
        initial_pane_state: C::PaneState,
        split_pane_state: SplitPaneState<C>,
        pages: C::Pages,
        handler: C::Handler,
    ) -> TuiPagesBuilder<C> {
        TuiPagesBuilder::new_with_pane_state(
            initial_view,
            initial_pane_state,
            split_pane_state,
            pages,
            handler,
        )
    }

    /// Clear partially matched input without borrowing application state.
    pub(crate) fn clear_input_routing(&mut self) {
        self.input.reset();
        self.input_router.reset();
        for hook in &mut self.key_hooks {
            hook.reset_sequence = true;
        }
        self.pending_action_macros.clear();
    }

    /// The view in the active pane, which the current page is built from.
    ///
    /// This is the active buffer unless the active pane shows a view outside
    /// the buffer list (see [`BufferState`]).
    pub fn current_view(&self) -> &C::View {
        self.buffer
            .active_pane_view()
            .or_else(|| self.buffer.get_active_view())
            .expect("TuiPages buffer always contains at least one view")
    }

    /// Whether the named button, custom control, or overlay currently has focus.
    pub fn is_focused(&self, control: C::Control) -> bool {
        match self.focus.current() {
            Some(FocusTarget::Button(current) | FocusTarget::Custom(current)
                | FocusTarget::Overlay(current)) => current == control,
            _ => false,
        }
    }

    pub fn pages(&self) -> &C::Pages {
        &self.pages
    }

    pub fn pages_mut(&mut self) -> &mut C::Pages {
        &mut self.pages
    }

    pub fn handler(&self) -> &C::Handler {
        &self.handler
    }

    pub fn handler_mut(&mut self) -> &mut C::Handler {
        &mut self.handler
    }

    pub fn reserve_command_line(&self) -> bool {
        self.reserve_command_line
    }

    #[cfg(feature = "command-line")]
    pub fn render_areas(&self, area: Rect) -> CommandLineAreas {
        CommandLineAreas::split(area, self.reserve_command_line)
    }

    pub fn refresh_page<S: ?Sized>(&mut self, state: &S)
    where
        C::Pages: PageProvider<C, S>,
    {
        let spec = self.current_page_spec(state);
        self.sync_focus_to_spec(spec);
    }

    /// Drop all in-flight input-routing state in one place: partial sequences,
    /// pending action macros, and every canvas sequence held by a registered
    /// hook. Call this whenever the world shifts out
    /// from under pending input — page navigation, buffer switch, or runtime
    /// remapping — so work cannot resume against a different context.
    pub fn reset_input_routing(&mut self) {
        self.clear_input_routing();
    }

    /// The multi-key sequence typed so far, empty when no sequence is pending.
    /// Feed it to a which-key style menu to show what the next key could do.
    pub fn input_prefix(&self) -> &[KeyChord] {
        self.input_router.prefix()
    }

    /// Whether a multi-key sequence is part-way typed and waiting for more
    /// keys. Equivalent to `!self.input_prefix().is_empty()`.
    pub fn input_active(&self) -> bool {
        self.input_router.is_active()
    }

    /// Take the diagnostics from the most recent keymap load or rebind, if any
    /// are still unread. See [`RuntimeKeybindingReport`].
    pub fn take_keybinding_report(&mut self) -> Option<RuntimeKeybindingReport<C::Action>> {
        self.keybinding_report.take()
    }

    /// The diagnostics from the most recent keymap load or rebind, without
    /// consuming them. Returns `None` once
    /// [`take_keybinding_report`](Self::take_keybinding_report) has taken
    /// them, or when no keymap was loaded or rebound yet.
    pub fn keybinding_report(&self) -> Option<&RuntimeKeybindingReport<C::Action>> {
        self.keybinding_report.as_ref()
    }

    /// Every binding in the live keymap, across all modes, sorted by mode and
    /// then by displayed sequence for stable output.
    ///
    /// This is the effective keymap the runtime routes keys through: built-in
    /// defaults, user configuration, and runtime rebinds already merged, so it
    /// reflects [`apply_keybindings_toml`](Self::apply_keybindings_toml),
    /// [`rebind_keymap`](Self::rebind_keymap), and
    /// [`reset_keybindings_to_defaults`](Self::reset_keybindings_to_defaults).
    /// Each binding carries its [`BindingSource`](crate::BindingSource). When
    /// no layered keymap was ever loaded, the bindings installed through the
    /// builder report [`BindingSource::Builtin`](crate::BindingSource::Builtin).
    ///
    /// Canvas editing keys live in a separate layer; see
    /// `canvas_keybinding_profile` (with the `canvas` feature).
    pub fn live_bindings(&self) -> Vec<LiveBinding<'_, C::Action>>
    where
        C::Action: PartialEq,
    {
        self.collect_live_bindings(None)
    }

    /// The live bindings owned by `mode` alone, sorted by displayed sequence.
    /// Bindings of other modes that are active at the same time (for example
    /// `global`) are not included; query each mode separately.
    pub fn live_bindings_in_mode(&self, mode: impl AsRef<str>) -> Vec<LiveBinding<'_, C::Action>>
    where
        C::Action: PartialEq,
    {
        self.collect_live_bindings(Some(mode.as_ref()))
    }

    fn collect_live_bindings(&self, mode: Option<&str>) -> Vec<LiveBinding<'_, C::Action>>
    where
        C::Action: PartialEq,
    {
        let mut bindings: Vec<_> = self
            .input
            .registry
            .maps
            .values()
            .filter(|map| mode.is_none_or(|mode| map.id == mode))
            .flat_map(|map| {
                map.bindings.iter().map(|(sequence, target)| LiveBinding {
                    mode: map.id.as_str(),
                    sequence: sequence.as_slice(),
                    target: LiveBindingTarget::from_target(target),
                    source: self.live_binding_source(&map.id, sequence, target),
                })
            })
            .collect();
        bindings.sort_by_cached_key(|binding| (binding.mode, binding.display_sequence()));
        bindings
    }

    /// Which layer supplied a live `(mode, sequence, target)` binding. Later
    /// layers win, mirroring how the effective registry is merged. A binding
    /// copied by a keymap inheritance reports the source of the binding it
    /// was copied from.
    fn live_binding_source(
        &self,
        mode: &str,
        sequence: &[KeyChord],
        target: &BindingTarget<C::Action>,
    ) -> crate::input::BindingSource
    where
        C::Action: PartialEq,
    {
        use crate::input::BindingSource;

        let Some(store) = self.keybinding_store.as_ref() else {
            return BindingSource::Builtin;
        };
        let mut mode = mode;
        let mut target = target;
        // Each inheritance hop moves to its source binding; bounding the walk by
        // the number of inheritances keeps a cyclic declaration from looping.
        for _ in 0..=self.keybinding_inheritances.len() {
            let contains = |catalog: &crate::input::BindingCatalog<BindingTarget<C::Action>>| {
                catalog.bindings.iter().any(|binding| {
                    binding.mode == mode && binding.sequence == sequence && &binding.action == target
                })
            };
            if contains(&store.runtime_keymap) {
                return BindingSource::Runtime;
            }
            if contains(&store.user_keymap) {
                return BindingSource::Config;
            }
            if contains(&store.builtin_keymap) {
                return BindingSource::Builtin;
            }
            let Some(inheritance) = self.keybinding_inheritances.iter().find(|inheritance| {
                inheritance.target_mode.as_str() == mode && &inheritance.target_action == target
            }) else {
                break;
            };
            mode = inheritance.source_mode.as_str();
            target = &inheritance.source_action;
        }
        BindingSource::Unknown
    }

    /// The action the runtime dispatches first for a built-in navigation
    /// action, when the application installed an override for it. Use it to
    /// describe a [`LiveBindingTarget::Navigation`] the way the runtime will
    /// actually run it.
    pub fn navigation_override(&self, action: NavigationAction) -> Option<&C::Action> {
        self.navigation_overrides.get(&action)
    }

    /// The key currently bound to `action`, formatted for display (e.g.
    /// `"Ctrl+b"`, or `"g d"` for a chord sequence), or `None` if it is
    /// unbound. The one-liner behind a footer/help hint — "which key does X?".
    ///
    /// If the action is bound to several sequences, the lexicographically first
    /// is returned; use [`keys_for`](Self::keys_for) to get them all.
    ///
    /// Only keys bound *directly* to `action` count. A key bound to an action
    /// macro that happens to contain `action` is reported by
    /// [`keys_for_macro`](Self::keys_for_macro) instead.
    ///
    /// ```ignore
    /// let hint = app.key_for(&Action::ToggleSidebar).unwrap_or_else(|| "(unbound)".into());
    /// ```
    pub fn key_for(&self, action: &C::Action) -> Option<String>
    where
        C::Action: PartialEq,
    {
        self.keys_for(action).into_iter().next()
    }

    /// Every key sequence currently bound to `action`, each formatted for
    /// display and sorted for stable output. Use for actions that may carry
    /// more than one binding; for the common single-binding case reach for
    /// [`key_for`](Self::key_for).
    pub fn keys_for(&self, action: &C::Action) -> Vec<String>
    where
        C::Action: PartialEq,
    {
        self.keys_matching(None, |target| self.target_fires_action(target, action))
    }

    /// The first key bound to `action` in `mode` alone, formatted for display.
    /// The per-mode counterpart of [`key_for`](Self::key_for), for hints that
    /// should only mention keys that work in a specific mode.
    pub fn key_for_in_mode(&self, mode: impl AsRef<str>, action: &C::Action) -> Option<String>
    where
        C::Action: PartialEq,
    {
        self.keys_for_in_mode(mode, action).into_iter().next()
    }

    /// Every key sequence bound to `action` in `mode` alone, formatted for
    /// display and sorted. Bindings in other simultaneously active modes (such
    /// as `global`) are not included.
    pub fn keys_for_in_mode(&self, mode: impl AsRef<str>, action: &C::Action) -> Vec<String>
    where
        C::Action: PartialEq,
    {
        self.keys_matching(Some(mode.as_ref()), |target| {
            self.target_fires_action(target, action)
        })
    }

    /// Whether a key bound to `target` directly fires `action`: either bound
    /// to it, or bound to a navigation action the application overrides with it.
    fn target_fires_action(&self, target: &BindingTarget<C::Action>, action: &C::Action) -> bool
    where
        C::Action: PartialEq,
    {
        match target {
            BindingTarget::Action(bound) => bound == action,
            BindingTarget::Navigation(navigation) => {
                self.navigation_overrides.get(navigation) == Some(action)
            }
            BindingTarget::Macro(_) => false,
        }
    }

    /// The key currently bound to the action macro `name`, formatted for
    /// display, or `None` if that macro is unbound. The macro counterpart of
    /// [`key_for`](Self::key_for).
    pub fn key_for_macro(&self, name: &str) -> Option<String> {
        self.keys_for_macro(name).into_iter().next()
    }

    /// Every key sequence bound to the action macro `name`, each formatted for
    /// display and sorted for stable output.
    ///
    /// Kept separate from [`keys_for`](Self::keys_for) on purpose: a macro's
    /// key runs the whole macro, not the individual actions inside it, so
    /// folding these into the per-action lookup would report a key that does
    /// considerably more than the action asked about.
    pub fn keys_for_macro(&self, name: &str) -> Vec<String> {
        self.keys_matching(None, |target| {
            matches!(target, BindingTarget::Macro(bound) if bound.name() == name)
        })
    }

    /// Every key sequence bound to the action macro `name` in `mode` alone,
    /// formatted for display and sorted.
    pub fn keys_for_macro_in_mode(&self, mode: impl AsRef<str>, name: &str) -> Vec<String> {
        self.keys_matching(Some(mode.as_ref()), |target| {
            matches!(target, BindingTarget::Macro(bound) if bound.name() == name)
        })
    }

    /// The first live keybinding for a built-in navigation action.
    pub fn key_for_navigation(&self, action: NavigationAction) -> Option<String> {
        self.keys_for_navigation(action).into_iter().next()
    }

    /// All live keybindings for a built-in navigation action, including remaps.
    pub fn keys_for_navigation(&self, action: NavigationAction) -> Vec<String> {
        self.keys_matching(None, |target| {
            matches!(target, BindingTarget::Navigation(bound) if *bound == action)
        })
    }

    /// All live keybindings for a built-in navigation action in `mode` alone,
    /// formatted for display and sorted.
    pub fn keys_for_navigation_in_mode(
        &self,
        mode: impl AsRef<str>,
        action: NavigationAction,
    ) -> Vec<String> {
        self.keys_matching(Some(mode.as_ref()), |target| {
            matches!(target, BindingTarget::Navigation(bound) if *bound == action)
        })
    }

    /// Displayed sequences of every live binding whose target matches, limited
    /// to `mode` when one is given.
    fn keys_matching(
        &self,
        mode: Option<&str>,
        matches_target: impl Fn(&BindingTarget<C::Action>) -> bool,
    ) -> Vec<String> {
        let mut keys: Vec<String> = self
            .input
            .registry
            .maps
            .values()
            .filter(|map| mode.is_none_or(|mode| map.id == mode))
            .flat_map(|map| {
                map.bindings.iter().filter_map(|(sequence, target)| {
                    matches_target(target).then_some(sequence.as_slice())
                })
            })
            .map(keymap_view::display_sequence)
            .collect();
        keys.sort();
        keys.dedup();
        keys
    }

    fn keybinding_builtin_registry(&self) -> InputRegistry<BindingTarget<C::Action>>
    where
        C::Action: Clone + PartialEq,
    {
        self.keybinding_store
            .as_ref()
            .map(BindingStore::builtin_registry)
            .unwrap_or_else(|| self.input.registry.clone())
    }

    fn set_keybinding_store_and_registry(
        &mut self,
        store: BindingStore<BindingTarget<C::Action>>,
        report: KeybindingReport<BindingTarget<C::Action>>,
    ) where
        C::Action: Clone + PartialEq,
    {
        self.input.registry = store.effective_registry();
        self.keybinding_store = Some(store);
        self.keybinding_report = Some(RuntimeKeybindingReport::new(report));
        self.reset_input_routing();
    }

    /// Parse and apply tui-pages' generic TOML to an existing runtime.
    ///
    /// Use this for runtime reloads when the host stores `[keymap.*]` /
    /// `[canvas]` TOML directly.
    pub fn apply_keybindings_toml(
        &mut self,
        source: &str,
    ) -> Result<RuntimeKeybindingReport<C::Action>, KeybindingConfigError>
    where
        C::Action: Clone + PartialEq,
    {
        let config = KeybindingConfig::from_toml(source)?;
        let builtin = self.keybinding_builtin_registry();
        let actions = self
            .action_registry
            .clone()
            .unwrap_or_else(crate::keybindings::ActionRegistry::navigation);
        let (store, _, report) = BindingStore::with_user_config_and_inheritances(
            &builtin,
            &config,
            &actions,
            self.keybinding_inheritances.clone(),
        )?;
        #[cfg(feature = "canvas")]
        {
            let profile = config.canvas_profile()?;
            self.canvas_keybinding_profile.borrow_mut().replace(profile);
        }
        self.set_keybinding_store_and_registry(store, report.clone());
        Ok(RuntimeKeybindingReport::new(report))
    }

    /// Serialize the current live keybindings (config + runtime rebinds) to the
    /// unified TOML schema — the inverse of [`Self::apply_keybindings_toml`] and
    /// the builder's `keybindings_toml`. Persisting the string is the caller's
    /// job, e.g. `std::fs::write(path, app.export_keybindings_toml()?)?;`, and a
    /// later launch loads it back via `builder.keybindings_toml(&contents)`.
    ///
    /// Use this for applications that persist tui-pages' generic TOML format.
    /// Applications with their own config schema should save through that
    /// schema instead of replacing their application config with this output.
    pub fn export_keybindings_toml(&self) -> Result<String, KeybindingConfigError>
    where
        C::Action: Clone + PartialEq,
    {
        let actions = self
            .action_registry
            .clone()
            .unwrap_or_else(crate::keybindings::ActionRegistry::navigation);
        let store = self.keybinding_store.clone().unwrap_or_default();
        #[cfg(feature = "canvas")]
        {
            let profile = self.canvas_keybinding_profile.borrow().profile.clone();
            crate::keybindings::export_to_toml(&store, &actions, &profile)
        }
        #[cfg(not(feature = "canvas"))]
        {
            crate::keybindings::export_to_toml(&store, &actions)
        }
    }

    /// A snapshot of the live canvas editing keybindings: the configured
    /// preset and overrides plus any [`rebind_canvas`](Self::rebind_canvas)
    /// remaps, or the defaults again after
    /// [`reset_keybindings_to_defaults`](Self::reset_keybindings_to_defaults).
    /// Use [`CanvasKeybindingProfile::entries`](crate::canvas::CanvasKeybindingProfile::entries)
    /// to list them for a help screen.
    ///
    /// The snapshot is owned and does not follow later remaps; read it again
    /// after changing bindings.
    #[cfg(feature = "canvas")]
    pub fn canvas_keybinding_profile(&self) -> crate::canvas::CanvasKeybindingProfile {
        self.canvas_keybinding_profile.borrow().profile.clone()
    }

    pub fn rebind_keymap(
        &mut self,
        mode: impl Into<String>,
        sequence: &str,
        action: C::Action,
    ) -> Result<RuntimeKeybindingReport<C::Action>, KeybindingConfigError>
    where
        C::Action: Clone + PartialEq,
    {
        let mode = mode.into();
        let sequence =
            crate::input::try_parse_binding(sequence).map_err(KeybindingConfigError::KeyBinding)?;
        let mut store = self.keybinding_store.clone().unwrap_or_else(|| {
            let mut store = BindingStore::default();
            store.builtin_keymap = crate::input::BindingCatalog::from_registry(
                &self.input.registry,
                crate::input::BindingSource::Builtin,
            );
            store
        });
        store.runtime_keymap.bindings.retain(|binding| {
            !(binding.mode == mode && binding.action == BindingTarget::Action(action.clone()))
        });
        store.runtime_keymap.push(crate::input::BindingInfo {
            layer: crate::input::BindingLayer::Keymap,
            mode,
            sequence,
            action: BindingTarget::Action(action),
            source: crate::input::BindingSource::Runtime,
        });
        let report = store.report(&["global", "general", "nor", "ins", "sel"]);
        self.set_keybinding_store_and_registry(store, report.clone());
        Ok(RuntimeKeybindingReport::new(report))
    }

    pub fn reset_keybindings_to_defaults(&mut self)
    where
        C::Action: Clone + PartialEq,
    {
        if let Some(mut store) = self.keybinding_store.clone() {
            store.user_keymap.bindings.clear();
            store.runtime_keymap.bindings.clear();
            #[cfg(feature = "canvas")]
            {
                store.user_canvas.bindings.clear();
                store.runtime_canvas.bindings.clear();
                if let Some(first) = store.builtin_canvas.bindings.first() {
                    let preset = match first.source {
                        crate::input::BindingSource::CanvasBuiltin => {
                            self.canvas_keybinding_profile.borrow().profile.preset()
                        }
                        _ => crate::canvas::BuiltinCanvasKeybindingPreset::Vim,
                    };
                    self.canvas_keybinding_profile
                        .borrow_mut()
                        .replace(preset.profile());
                }
            }
            let report = store.report(&["global", "general", "nor", "ins", "sel"]);
            self.set_keybinding_store_and_registry(store, report);
        } else {
            self.reset_input_routing();
        }
    }

    #[cfg(feature = "canvas")]
    pub fn rebind_canvas(
        &mut self,
        mode: crate::canvas::AppMode,
        action_name: &str,
        sequences: Vec<String>,
    ) -> Result<RuntimeKeybindingReport<C::Action>, KeybindingConfigError>
    where
        C::Action: Clone + PartialEq,
    {
        let Some(action) = crate::canvas::CanvasKeyAction::from_name(action_name) else {
            return Err(KeybindingConfigError::CanvasAction {
                action: action_name.to_string(),
            });
        };
        // Parse every sequence with tui-pages' parser up front, before mutating
        // anything, so a parse error can't leave the live profile half-changed.
        for sequence in &sequences {
            crate::input::try_parse_binding(sequence).map_err(KeybindingConfigError::KeyBinding)?;
        }
        let mut current_sequences = {
            let mut profile = self.canvas_keybinding_profile.borrow_mut();
            profile
                .profile
                .remap_action(mode, action.clone(), sequences)
                .map_err(KeybindingConfigError::Canvas)?;
            profile.bump();
            profile.profile.current().bindings_for(mode, &action)
        };

        let mut store = self.keybinding_store.clone().unwrap_or_else(|| {
            let mut store = BindingStore::default();
            store.builtin_keymap = crate::input::BindingCatalog::from_registry(
                &self.input.registry,
                crate::input::BindingSource::Builtin,
            );
            store.builtin_canvas = crate::canvas::canvas_default_binding_catalog(
                self.canvas_keybinding_profile.borrow().profile.preset(),
            );
            store
        });
        store.runtime_canvas.bindings.retain(|binding| {
            !(binding.mode == crate::canvas::mode_for_app_mode(mode).as_str()
                && crate::canvas::canvas_action_name(&binding.action) == Some(action_name))
        });
        if let Some(canvas_action) = action.to_canvas_action() {
            if current_sequences.is_empty() {
                // An empty sequence masks lower-priority bindings for this action.
                current_sequences.push(Vec::new());
            }
            for sequence in current_sequences {
                store.runtime_canvas.push(crate::input::BindingInfo {
                    layer: crate::input::BindingLayer::Canvas,
                    mode: crate::canvas::mode_for_app_mode(mode).as_str().to_string(),
                    sequence: crate::canvas::canvas_key_strokes_to_chords(&sequence),
                    action: canvas_action.clone(),
                    source: crate::input::BindingSource::Runtime,
                });
            }
        }
        let report = store.report(&["global", "general", "nor", "ins", "sel"]);
        let report = RuntimeKeybindingReport::new(report);
        self.keybinding_store = Some(store);
        self.keybinding_report = Some(report.clone());
        self.reset_input_routing();
        Ok(report)
    }

    /// Refresh a page's targets and counts while preserving focus by identity.
    /// Section selections are clamped to the new count, and overlays keep both
    /// their own selection and the surviving page selection underneath them.
    fn sync_focus_to_spec(&mut self, spec: PageSpec<C>) {
        let PageSpec {
            focus_targets,
            section_items,
            ..
        } = spec;
        self.focus.refresh_page(focus_targets, section_items);
    }

    fn handle_key_inner<S: ?Sized>(
        &mut self,
        key: KeyEvent,
        state: &mut S,
    ) -> TuiPagesResult<C, S>
    where
        C::Pages: PageProvider<C, S>,
        C::Handler: TuiActionHandler<C, S>,
        C::Hooks: TuiHooks<C, S>,
    {
        if key.kind != crossterm::event::KeyEventKind::Press {
            return Ok(TuiPagesOutput::new(TuiPagesStatus::Cancelled, false));
        }

        self.flush_hook_sequence_resets(state);
        let spec = self.current_page_spec(state);
        let modes = spec.modes.clone();
        let page_accepts_text_input = spec.accepts_text_input;
        self.sync_focus_to_spec(spec);

        let ctx = ActionContext::<C> {
            current_view: self.current_view().clone(),
            focus: self.focus.current(),
            has_overlay: self.focus.has_overlay(),
        };
        let focused_hook = self.focused_hook_context(&ctx, state);
        let focused_canvas_accepts_text =
            matches!(focused_hook, Some((_, InputLayerContext::Text)));
        let accepts_text_input = page_accepts_text_input || focused_canvas_accepts_text;
        let focus_accepts_mapped_text = focused_canvas_accepts_text
            || (page_accepts_text_input
                && self
                    .focus
                    .current()
                    .as_ref()
                    .map(FocusTarget::is_canvas)
                    .unwrap_or(false));

        let order = layer_order(self.key_hooks.len(), focused_hook, page_accepts_text_input);
        let mut router = std::mem::take(&mut self.input_router);
        let routed = {
            let mut route_context = (&mut *self, &mut *state);
            router.route(
                key,
                order,
                &mut route_context,
                |(runtime, state), owner| {
                    runtime.run_layer(
                        owner,
                        key,
                        &ctx,
                        &modes,
                        accepts_text_input,
                        focus_accepts_mapped_text,
                        &mut **state,
                    )
                },
                |(runtime, state), owners| runtime.abandon_sequences(owners, &mut **state),
            )
        };
        self.input_router = router;

        match routed? {
            RoutingResult::Waiting {
                hints,
                quit_requested,
            } => Ok(TuiPagesOutput::new(
                TuiPagesStatus::Waiting(hints),
                quit_requested,
            )),
            RoutingResult::Handled {
                mut output,
                quit_requested,
            } => {
                output.quit_requested |= quit_requested;
                Ok(output)
            }
            RoutingResult::Cancelled { quit_requested } => Ok(TuiPagesOutput::new(
                TuiPagesStatus::Cancelled,
                quit_requested,
            )),
            RoutingResult::Unclaimed {
                text_chord,
                mut quit_requested,
            } => {
                let chord = text_chord.unwrap_or_else(|| KeyChord::from_event(&key));
                quit_requested |= self.dispatch_text(chord, state)?;
                Ok(TuiPagesOutput::new(
                    TuiPagesStatus::TextHandled,
                    quit_requested,
                ))
            }
        }
    }

    /// Tell each layer to discard the prefix it is holding, because a competing
    /// layer resolved the sequence first.
    fn abandon_sequences<S: ?Sized>(&mut self, owners: &[LayerOwner], state: &mut S)
    where
        C::Hooks: TuiHooks<C, S>,
    {
        for owner in owners {
            match owner {
                LayerOwner::Keymap => self.input.reset(),
                LayerOwner::Hook(index) => {
                    if let Some(hook) = self.key_hooks.get_mut(*index) {
                        <C::Hooks as HookDispatch<C, S>>::abandon_hook_sequence(hook, state);
                        hook.reset_sequence = false;
                    }
                }
            }
        }
    }

    fn flush_hook_sequence_resets<S: ?Sized>(&mut self, state: &mut S)
    where
        C::Hooks: TuiHooks<C, S>,
    {
        for hook in &mut self.key_hooks {
            if hook.reset_sequence {
                <C::Hooks as HookDispatch<C, S>>::abandon_hook_sequence(hook, state);
                hook.reset_sequence = false;
            }
        }
    }

    fn focused_hook_context<S: ?Sized>(
        &self,
        ctx: &ActionContext<C>,
        state: &S,
    ) -> Option<(usize, InputLayerContext)>
    where
        C::Hooks: TuiHooks<C, S>,
    {
        <C::Hooks as HookDispatch<C, S>>::focused_hook_context(&self.key_hooks, ctx, state)
    }

    /// Offer a key to a single input layer and normalise its outcome into a
    /// [`LayerResult`] the orchestrator can act on uniformly.
    #[allow(clippy::too_many_arguments)]
    fn run_layer<S: ?Sized>(
        &mut self,
        owner: LayerOwner,
        key: KeyEvent,
        ctx: &ActionContext<C>,
        modes: &[ModeId],
        accepts_text_input: bool,
        focus_accepts_mapped_text: bool,
        state: &mut S,
    ) -> RunLayerResult<C, S>
    where
        C::Pages: PageProvider<C, S>,
        C::Handler: TuiActionHandler<C, S>,
        C::Hooks: TuiHooks<C, S>,
    {
        match owner {
            LayerOwner::Hook(index) => {
                let response =
                    <C::Hooks as HookDispatch<C, S>>::dispatch_hook(&mut self.key_hooks[index], key, ctx.clone(), state);
                match response {
                    None => Ok(LayerResult::Ignored(None, false)),
                    Some(response) => {
                        let status = response.status;
                        let outcome = response.outcome;
                        let routing = response.routing;
                        #[cfg(feature = "canvas")]
                        let canvas_mutation = response.canvas_mutation;
                        let quit_requested = self.apply_outcome(outcome, state);
                        if matches!(routing, KeyHookRouting::Pending) {
                            let TuiPagesStatus::Waiting(hints) = status else {
                                return Ok(LayerResult::Pending(Vec::new()));
                            };
                            Ok(LayerResult::Pending(hints))
                        } else {
                            #[cfg(feature = "canvas")]
                            {
                                Ok(LayerResult::Handled(
                                    TuiPagesOutput::new_with_canvas_mutation(
                                        status,
                                        quit_requested,
                                        canvas_mutation,
                                    ),
                                ))
                            }
                            #[cfg(not(feature = "canvas"))]
                            {
                                Ok(LayerResult::Handled(TuiPagesOutput::new(
                                    status,
                                    quit_requested,
                                )))
                            }
                        }
                    }
                }
            }
            LayerOwner::Keymap => {
                let response = match self.input.process(key, modes, accepts_text_input) {
                    crate::input::PipelineResponse::Type(chord) if focus_accepts_mapped_text => {
                        self.text_input_mapper
                            .and_then(|mapper| mapper(chord))
                            .map(BindingTarget::Action)
                            .map(crate::input::PipelineResponse::Execute)
                            .unwrap_or(crate::input::PipelineResponse::Type(chord))
                    }
                    response => response,
                };
                match response {
                    crate::input::PipelineResponse::Execute(target) => {
                        let (routing, quit_requested) = match target {
                            BindingTarget::Action(action) => {
                                let (routing, quit_requested, _) =
                                    self.dispatch_action(action, state)?;
                                (routing, quit_requested)
                            }
                            BindingTarget::Navigation(action) => {
                                self.dispatch_navigation(action, state)?
                            }
                            BindingTarget::Macro(action_macro) => {
                                let (quit_requested, _) = self.dispatch_action_macro(
                                    action_macro.into_actions().collect(),
                                    state,
                                )?;
                                (ActionRouting::Handled, quit_requested)
                            }
                        };
                        if routing == ActionRouting::Continue {
                            Ok(LayerResult::Ignored(None, quit_requested))
                        } else {
                            Ok(LayerResult::Handled(TuiPagesOutput::new(
                                TuiPagesStatus::ActionHandled,
                                quit_requested,
                            )))
                        }
                    }
                    crate::input::PipelineResponse::Wait(hints) => {
                        let hints = hints
                            .into_iter()
                            .map(|hint| match hint.action {
                                crate::input::HintTarget::Action(target) => {
                                    match target {
                                        BindingTarget::Action(action) => InputHint::action(hint.key, action),
                                        BindingTarget::Macro(action_macro) => {
                                            InputHint::action(hint.key, action_macro.first_action().clone())
                                        }
                                        BindingTarget::Navigation(action) => {
                                            if let Some(override_action) = self.navigation_overrides.get(&action) {
                                                InputHint::action(hint.key, override_action.clone())
                                            } else {
                                                let info = action.info();
                                                InputHint::layer(hint.key, info.name, info.description)
                                            }
                                        }
                                    }
                                }
                                crate::input::HintTarget::Layer { name, description } => {
                                    InputHint::layer(hint.key, name, description)
                                }
                            })
                            .collect();
                        Ok(LayerResult::Pending(hints))
                    }
                    // The keymap's sequence died on this key. It is not handled
                    // here: another layer may still be holding the same prefix
                    // and able to resolve it. The orchestrator reports the
                    // cancellation only once every layer has dropped out.
                    crate::input::PipelineResponse::Cancel => Ok(LayerResult::Dropped),
                    crate::input::PipelineResponse::Type(chord) => {
                        Ok(LayerResult::Ignored(Some(chord), false))
                    }
                }
            }
        }
    }

    /// Route bracketed paste through focused widget hooks, then the application
    /// handler. Returns `TextHandled` when either consumes it and `Cancelled`
    /// when every receiver declines it.
    fn handle_paste_inner<S: ?Sized>(
        &mut self,
        text: &str,
        state: &mut S,
    ) -> TuiPagesResult<C, S>
    where
        C::Pages: PageProvider<C, S>,
        C::Handler: TuiActionHandler<C, S>,
        C::Hooks: TuiHooks<C, S>,
    {
        self.clear_input_routing();
        self.flush_hook_sequence_resets(state);
        let spec = self.current_page_spec(state);
        self.sync_focus_to_spec(spec);

        let ctx = ActionContext::<C> {
            current_view: self.current_view().clone(),
            focus: self.focus.current(),
            has_overlay: self.focus.has_overlay(),
        };

        let mut paste_response: Option<KeyHookOutcome<C>> = None;
        for hook in &mut self.key_hooks {
            let response = <C::Hooks as HookDispatch<C, S>>::paste_hook(hook, text, ctx.clone(), state);
            if let Some(response) = response {
                paste_response = Some(response);
                break;
            }
        }

        if let Some(response) = paste_response {
            #[cfg(feature = "canvas")]
            let canvas_mutation = response.canvas_mutation;
            let quit_requested = self.apply_outcome(response.outcome, state);
            #[cfg(feature = "canvas")]
            {
                return Ok(TuiPagesOutput::new_with_canvas_mutation(
                    response.status,
                    quit_requested,
                    canvas_mutation,
                ));
            }
            #[cfg(not(feature = "canvas"))]
            {
                return Ok(TuiPagesOutput::new(response.status, quit_requested));
            }
        }

        let action_ticket = self.allocate_action_ticket();
        let runtime = RuntimeContext::<C> {
            buffer: &mut self.buffer,
            focus: &mut self.focus,
            commands: &mut self.commands,
            action_ticket,
        };
        let outcome = self.handler.handle_paste(text, ctx, state, runtime)
            .map_err(TuiPagesError::Handler)?;
        let status = if outcome.routing == ActionRouting::Handled {
            TuiPagesStatus::TextHandled
        } else {
            TuiPagesStatus::Cancelled
        };
        let quit_requested = self.apply_outcome(outcome, state);
        Ok(TuiPagesOutput::new(status, quit_requested))
    }

    fn submit_command_inner<S: ?Sized>(
        &mut self,
        input: &str,
        state: &mut S,
    ) -> TuiPagesResult<C, S>
    where
        C::Pages: PageProvider<C, S>,
        C::Handler: TuiActionHandler<C, S>,
    {
        match self.commands.process(input) {
            CommandResponse::Execute(action) => {
                let (routing, quit_requested, _) = self.dispatch_action(action, state)?;
                Ok(TuiPagesOutput::new(
                    if routing == ActionRouting::Handled {
                        TuiPagesStatus::ActionHandled
                    } else {
                        TuiPagesStatus::Cancelled
                    },
                    quit_requested,
                ))
            }
            CommandResponse::Incomplete(hints) => Ok(TuiPagesOutput::new(
                TuiPagesStatus::CommandIncomplete(hints),
                false,
            )),
            CommandResponse::Unknown => {
                Ok(TuiPagesOutput::new(TuiPagesStatus::CommandUnknown, false))
            }
            CommandResponse::Empty => Ok(TuiPagesOutput::new(TuiPagesStatus::CommandEmpty, false)),
        }
    }

    pub fn apply_effect<S: ?Sized>(&mut self, effect: TuiEffect<C>, state: &S) -> bool
    where
        C::Pages: PageProvider<C, S>,
    {
        match effect {
            TuiEffect::None => false,
            TuiEffect::Focus(intent) => {
                self.focus.apply_focus_intent(intent);
                false
            }
            TuiEffect::Navigate(view) => {
                self.reset_input_routing();
                self.buffer.update_history(view);
                self.refresh_page(state);
                false
            }
            TuiEffect::NextBuffer => {
                self.reset_input_routing();
                self.switch_buffer(true, state);
                false
            }
            TuiEffect::PreviousBuffer => {
                self.reset_input_routing();
                self.switch_buffer(false, state);
                false
            }
            TuiEffect::CloseBuffer => {
                self.reset_input_routing();
                if let Some(closed) = self.buffer.close_active_buffer(self.fallback_view.clone())
                    && let Some(replacement) = self.buffer.get_active_view().cloned()
                {
                    // Other panes must not keep showing the closed buffer.
                    self.buffer.replace_workspace_view(&closed, replacement);
                }
                self.refresh_page(state);
                false
            }
            TuiEffect::SplitPane(split) => {
                if let Some(source) = self.buffer.workspace.active_pane() {
                    let pane_state = (self.split_pane_state)(&source.view, &source.state);
                    let view = source.view.clone();
                    self.buffer.split_active_pane_with(split, view, pane_state);
                    self.refresh_page(state);
                }
                false
            }
            TuiEffect::ClosePane => {
                self.buffer.close_active_pane();
                self.refresh_page(state);
                false
            }
            TuiEffect::NextPane => {
                self.buffer.focus_next_pane(self.focus.focus_wrap());
                self.refresh_page(state);
                false
            }
            TuiEffect::PreviousPane => {
                self.buffer.focus_previous_pane(self.focus.focus_wrap());
                self.refresh_page(state);
                false
            }
            TuiEffect::RefreshPage => {
                self.refresh_page(state);
                false
            }
            TuiEffect::ResetInputRouting => {
                self.reset_input_routing();
                false
            }
            TuiEffect::Quit => true,
        }
    }

    fn current_page_spec<S: ?Sized>(&self, state: &S) -> PageSpec<C>
    where
        C::Pages: PageProvider<C, S>,
    {
        let view = self.current_view();
        let focus = self.focus.current();
        self.pages.page_spec(view, state, focus.as_ref())
    }

    fn dispatch_navigation<S: ?Sized>(
        &mut self,
        navigation: NavigationAction,
        state: &mut S,
    ) -> TuiPagesResult<C, S, (ActionRouting, bool)>
    where
        C::Pages: PageProvider<C, S>,
        C::Handler: TuiActionHandler<C, S>,
    {
        let mut quit_requested = false;
        if let Some(action) = self.navigation_overrides.get(&navigation).cloned() {
            let (routing, quit, _) = self.dispatch_action(action, state)?;
            quit_requested |= quit;
            if routing == ActionRouting::Handled {
                return Ok((ActionRouting::Handled, quit_requested));
            }
        }

        if navigation == NavigationAction::Activate {
            if let Some(action) = self.focused_button_action(state) {
                let (routing, quit, _) = self.dispatch_action(action, state)?;
                quit_requested |= quit;
                if routing == ActionRouting::Handled {
                    return Ok((ActionRouting::Handled, quit_requested));
                }
            }
            let routing = if self.focus.activate() {
                ActionRouting::Handled
            } else {
                ActionRouting::Continue
            };
            return Ok((routing, quit_requested));
        }

        quit_requested |= self.apply_effect(navigation.to_effect(), state);
        Ok((ActionRouting::Handled, quit_requested))
    }

    fn focused_button_action<S: ?Sized>(&self, state: &S) -> Option<C::Action>
    where
        C::Pages: PageProvider<C, S>,
    {
        let FocusTarget::Button(control) = self.focus.current()? else { return None; };
        self.current_page_spec(state).button_action(&control).cloned()
    }

    fn dispatch_action<S: ?Sized>(
        &mut self,
        action: C::Action,
        state: &mut S,
    ) -> TuiPagesResult<C, S, (ActionRouting, bool, ActionExecution)>
    where
        C::Pages: PageProvider<C, S>,
        C::Handler: TuiActionHandler<C, S>,
    {
        let action = if <C::Handler as TuiActionHandler<C, S>>::is_activation_action(&action) {
            self.focused_button_action(state).unwrap_or(action)
        } else {
            action
        };
        let action_ticket = self.allocate_action_ticket();
        let ctx = ActionContext::<C> {
            current_view: self.current_view().clone(),
            focus: self.focus.current(),
            has_overlay: self.focus.has_overlay(),
        };
        let mut quit_requested = false;

        let runtime = RuntimeContext::<C> {
            buffer: &mut self.buffer,
            focus: &mut self.focus,
            commands: &mut self.commands,
            action_ticket,
        };
        self.handler
            .begin_action(&action, &ctx, state, runtime)
            .map_err(TuiPagesError::Handler)?;

        for &layer in <C::Handler as TuiActionHandler<C, S>>::action_layers() {
            let runtime = RuntimeContext::<C> {
                buffer: &mut self.buffer,
                focus: &mut self.focus,
                commands: &mut self.commands,
                action_ticket,
            };
            let outcome = self
                .handler
                .handle_action_layer(layer, &action, &ctx, state, runtime)
                .map_err(TuiPagesError::Handler)?;
            let routing = outcome.routing;
            let execution = outcome.execution;
            quit_requested |= self.apply_outcome(outcome, state);
            if routing == ActionRouting::Handled {
                return Ok((routing, quit_requested, execution));
            }
        }

        let runtime = RuntimeContext::<C> {
            buffer: &mut self.buffer,
            focus: &mut self.focus,
            commands: &mut self.commands,
            action_ticket,
        };
        let outcome = self
            .handler
            .handle_action(action, ctx, state, runtime)
            .map_err(TuiPagesError::Handler)?;
        let routing = outcome.routing;
        let execution = outcome.execution;
        quit_requested |= self.apply_outcome(outcome, state);
        Ok((routing, quit_requested, execution))
    }

    fn allocate_action_ticket(&mut self) -> ActionTicket {
        let ticket = ActionTicket(self.next_action_ticket);
        self.next_action_ticket = self.next_action_ticket.wrapping_add(1).max(1);
        ticket
    }

    fn dispatch_action_macro<S: ?Sized>(
        &mut self,
        mut actions: VecDeque<C::Action>,
        state: &mut S,
    ) -> TuiPagesResult<C, S, (bool, Option<ActionTicket>)>
    where
        C::Pages: PageProvider<C, S>,
        C::Handler: TuiActionHandler<C, S>,
    {
        let mut quit_requested = false;
        while let Some(action) = actions.pop_front() {
            let (_, action_quit_requested, execution) = self.dispatch_action(action, state)?;
            quit_requested |= action_quit_requested;
            match execution {
                ActionExecution::Completed => {}
                ActionExecution::Failed => {
                    return Ok((quit_requested, None));
                }
                ActionExecution::Pending(ticket) => {
                    if !actions.is_empty() {
                        self.pending_action_macros.insert(ticket, actions);
                    }
                    return Ok((quit_requested, Some(ticket)));
                }
            }
            if quit_requested {
                return Ok((true, None));
            }
        }
        Ok((quit_requested, None))
    }

    pub fn resume_action_macro<S: ?Sized>(
        &mut self,
        ticket: ActionTicket,
        succeeded: bool,
        state: &mut S,
    ) -> TuiPagesResult<C, S, ActionMacroResume>
    where
        C::Pages: PageProvider<C, S>,
        C::Handler: TuiActionHandler<C, S>,
    {
        let Some(actions) = self.pending_action_macros.remove(&ticket) else {
            return Ok(ActionMacroResume::NotFound);
        };
        if !succeeded {
            return Ok(ActionMacroResume::Cancelled);
        }

        let (quit_requested, pending) = self.dispatch_action_macro(actions, state)?;
        if let Some(ticket) = pending {
            return Ok(ActionMacroResume::Pending { ticket });
        }
        Ok(ActionMacroResume::Completed { quit_requested })
    }

    fn dispatch_text<S: ?Sized>(
        &mut self,
        chord: KeyChord,
        state: &mut S,
    ) -> TuiPagesResult<C, S, bool>
    where
        C::Pages: PageProvider<C, S>,
        C::Handler: TuiActionHandler<C, S>,
    {
        let action_ticket = self.allocate_action_ticket();
        let ctx = ActionContext::<C> {
            current_view: self.current_view().clone(),
            focus: self.focus.current(),
            has_overlay: self.focus.has_overlay(),
        };
        let runtime = RuntimeContext::<C> {
            buffer: &mut self.buffer,
            focus: &mut self.focus,
            commands: &mut self.commands,
            action_ticket,
        };
        let outcome = self
            .handler
            .handle_text(chord, ctx, state, runtime)
            .map_err(TuiPagesError::Handler)?;
        Ok(self.apply_outcome(outcome, state))
    }

    fn apply_outcome<S: ?Sized>(&mut self, outcome: ActionOutcome<C>, state: &S) -> bool
    where
        C::Pages: PageProvider<C, S>,
    {
        let mut quit_requested = false;
        for effect in outcome.effects {
            quit_requested |= self.apply_effect(effect, state);
        }
        quit_requested
    }

    fn switch_buffer<S: ?Sized>(&mut self, forward: bool, state: &S)
    where
        C::Pages: PageProvider<C, S>,
    {
        if self.buffer.switch_buffer(forward, self.focus.focus_wrap()) {
            self.refresh_page(state);
        }
    }

    /// The cursor the current page and focus call for, ready to hand to
    /// [`update_default_cursor_style`](crate::canvas::update_default_cursor_style).
    ///
    /// - A focused canvas widget that is being edited reports
    ///   [`Active`](crate::canvas::DefaultCursorBehavior::Active) in its own
    ///   mode; this always wins.
    /// - Otherwise, when the page spec sets
    ///   [`accepts_text_input`](PageSpec::accepts_text_input) and no canvas
    ///   widget owns the focused target — a picker, prompt, or command bar
    ///   overlay, or any application-drawn text field — the result is
    ///   `Active { mode: AppMode::Ins }`: a text surface is live and draws or
    ///   positions its own cursor.
    /// - Otherwise a canvas widget on the page that is not being edited gives
    ///   [`InactiveUnderscore`](crate::canvas::DefaultCursorBehavior::InactiveUnderscore),
    ///   and a page with neither gives
    ///   [`Hidden`](crate::canvas::DefaultCursorBehavior::Hidden).
    ///
    /// A focused canvas widget that is not being edited keeps its
    /// `InactiveUnderscore` even on a page that accepts text input: the widget,
    /// not the page, owns the cursor of the target it occupies.
    #[cfg(feature = "canvas")]
    pub fn default_cursor_behavior<S: ?Sized>(
        &mut self, state: &S,
    ) -> crate::canvas::DefaultCursorBehavior
    where
        C::Pages: PageProvider<C, S>,
        C::Hooks: TuiHooks<C, S>,
    {
        use crate::canvas::{AppMode, DefaultCursorBehavior};

        let spec = self.current_page_spec(state);
        let page_accepts_text_input = spec.accepts_text_input;
        self.sync_focus_to_spec(spec);
        let ctx = ActionContext::<C> {
            current_view: self.current_view().clone(),
            focus: self.focus.current(),
            has_overlay: self.focus.has_overlay(),
        };
        let hooks_behavior =
            <C::Hooks as HookDispatch<C, S>>::cursor_behavior(&self.key_hooks, &ctx, state);
        if matches!(hooks_behavior, DefaultCursorBehavior::Active { .. }) {
            return hooks_behavior;
        }
        if page_accepts_text_input && self.focused_hook_context(&ctx, state).is_none() {
            return DefaultCursorBehavior::Active { mode: AppMode::Ins };
        }
        hooks_behavior
    }

    pub fn handle_key<S: ?Sized>(
        &mut self, key: KeyEvent, state: &mut S,
    ) -> TuiPagesResult<C, S>
    where
        C::Pages: PageProvider<C, S>,
        C::Handler: TuiActionHandler<C, S>,
        C::Hooks: TuiHooks<C, S>,
    {
        self.handle_key_inner(key, state)
    }

    pub fn handle_paste<S: ?Sized>(
        &mut self, text: &str, state: &mut S,
    ) -> TuiPagesResult<C, S>
    where
        C::Pages: PageProvider<C, S>,
        C::Handler: TuiActionHandler<C, S>,
        C::Hooks: TuiHooks<C, S>,
    {
        self.handle_paste_inner(text, state)
    }

    pub fn handle_event<S: ?Sized>(
        &mut self, event: Event, state: &mut S,
    ) -> TuiPagesResult<C, S>
    where
        C::Pages: PageProvider<C, S>,
        C::Handler: TuiActionHandler<C, S>,
        C::Hooks: TuiHooks<C, S>,
    {
        match event {
            Event::Key(key) => self.handle_key_inner(key, state),
            Event::Paste(text) => self.handle_paste_inner(&text, state),
            _ => Ok(TuiPagesOutput::new(TuiPagesStatus::Cancelled, false)),
        }
    }

    pub fn submit_command<S: ?Sized>(
        &mut self, input: &str, state: &mut S,
    ) -> TuiPagesResult<C, S>
    where
        C::Pages: PageProvider<C, S>,
        C::Handler: TuiActionHandler<C, S>,
    {
        self.submit_command_inner(input, state)
    }
}

include!("builder.rs");
