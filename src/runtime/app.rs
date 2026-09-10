#[derive(Debug, Clone)]
pub struct TuiPages<V, A, Pages = (), Handler = (), O = (), M = (), Hooks = NoCanvasHooks> {
    pub(crate) input: InputPipeline<BindingTarget<A>>,
    pub commands: CommandResolver<A>,
    navigation_overrides: HashMap<NavigationAction, A>,
    pub focus: FocusManager<O, M>,
    pub buffer: BufferState<V>,
    pages: Pages,
    handler: Handler,
    fallback_view: V,
    reserve_command_line: bool,
    pub(crate) text_input_mapper: Option<fn(KeyChord) -> Option<A>>,
    pub(crate) key_hooks: Vec<KeyHook>,
    pub(crate) input_router: InputRouter,
    keybinding_store: Option<BindingStore<BindingTarget<A>>>,
    keybinding_report: Option<KeybindingReport<BindingTarget<A>>>,
    keybinding_inheritances: Vec<KeybindingInheritance<BindingTarget<A>>>,
    action_registry: Option<crate::keybindings::ActionRegistry<BindingTarget<A>>>,
    pending_action_macros: HashMap<ActionTicket, VecDeque<A>>,
    next_action_ticket: u64,
    #[cfg(feature = "canvas")]
    canvas_keybinding_profile: CanvasKeybindingProfileHandle,
    _hooks: PhantomData<Hooks>,
}

impl<V, A, O, M> TuiPages<V, A, (), (), O, M>
where
    V: Clone + PartialEq,
{
    pub fn builder(initial_view: V) -> TuiPagesBuilder<V, A, O, M, (), (), NoCanvasHooks> {
        TuiPagesBuilder::new(initial_view)
    }
}

impl<V, A, Pages, Handler, O, M, Hooks> TuiPages<V, A, Pages, Handler, O, M, Hooks> {
    /// The body of [`reset_input_routing`](Self::reset_input_routing), free of
    /// that method's `impl` bounds so the keybinding-preset remaps can reach it
    /// too.
    pub(crate) fn clear_input_routing(&mut self) {
        self.input.reset();
        self.input_router.reset();
        for hook in &mut self.key_hooks {
            hook.reset_sequence = true;
        }
        self.pending_action_macros.clear();
    }
}

impl<V, A, Pages, Handler, O, M, Hooks> TuiPages<V, A, Pages, Handler, O, M, Hooks>
where
    V: Clone + PartialEq,
    A: Clone,
    O: Clone + PartialEq,
{
    pub fn current_view(&self) -> &V {
        self.buffer
            .get_active_view()
            .expect("TuiPages buffer always contains at least one view")
    }

    /// Whether the named button, custom control, or overlay currently has focus.
    pub fn is_focused(&self, control: O) -> bool {
        match self.focus.current() {
            Some(FocusTarget::Button(current) | FocusTarget::Custom(current)
                | FocusTarget::Overlay(current)) => current == control,
            _ => false,
        }
    }

    pub fn pages(&self) -> &Pages {
        &self.pages
    }

    pub fn pages_mut(&mut self) -> &mut Pages {
        &mut self.pages
    }

    pub fn handler(&self) -> &Handler {
        &self.handler
    }

    pub fn handler_mut(&mut self) -> &mut Handler {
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
        Pages: PageProvider<V, S, A, O>,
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
    pub fn take_keybinding_report(&mut self) -> Option<RuntimeKeybindingReport<A>> {
        self.keybinding_report
            .take()
            .map(RuntimeKeybindingReport::new)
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
    pub fn key_for(&self, action: &A) -> Option<String>
    where
        A: PartialEq,
    {
        self.keys_for(action).into_iter().next()
    }

    /// Every key sequence currently bound to `action`, each formatted for
    /// display and sorted for stable output. Use for actions that may carry
    /// more than one binding; for the common single-binding case reach for
    /// [`key_for`](Self::key_for).
    pub fn keys_for(&self, action: &A) -> Vec<String>
    where
        A: PartialEq,
    {
        self.keys_matching(
            |target| match target {
                BindingTarget::Action(bound) => bound == action,
                BindingTarget::Navigation(navigation) => {
                    self.navigation_overrides.get(navigation) == Some(action)
                }
                BindingTarget::Macro(_) => false,
            },
        )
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
        self.keys_matching(
            |target| matches!(target, BindingTarget::Macro(bound) if bound.name() == name),
        )
    }

    /// The first live keybinding for a built-in navigation action.
    pub fn key_for_navigation(&self, action: NavigationAction) -> Option<String> {
        self.keys_for_navigation(action).into_iter().next()
    }

    /// All live keybindings for a built-in navigation action, including remaps.
    pub fn keys_for_navigation(&self, action: NavigationAction) -> Vec<String> {
        self.keys_matching(|target| {
            matches!(target, BindingTarget::Navigation(bound) if *bound == action)
        })
    }

    fn keys_matching(&self, matches_target: impl Fn(&BindingTarget<A>) -> bool) -> Vec<String> {
        let mut keys: Vec<String> = self
            .input
            .registry
            .maps
            .values()
            .flat_map(|map| {
                map.bindings.iter().filter_map(|(sequence, target)| {
                    matches_target(target).then_some(sequence.as_slice())
                })
            })
            .map(|sequence| {
                sequence
                    .iter()
                    .map(|chord| chord.display_string())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect();
        keys.sort();
        keys.dedup();
        keys
    }

    fn keybinding_builtin_registry(&self) -> InputRegistry<BindingTarget<A>>
    where
        A: Clone + PartialEq,
    {
        self.keybinding_store
            .as_ref()
            .map(BindingStore::builtin_registry)
            .unwrap_or_else(|| self.input.registry.clone())
    }

    fn set_keybinding_store_and_registry(
        &mut self,
        store: BindingStore<BindingTarget<A>>,
        report: KeybindingReport<BindingTarget<A>>,
    ) where
        A: Clone + PartialEq,
    {
        self.input.registry = store.effective_registry();
        self.keybinding_store = Some(store);
        self.keybinding_report = Some(report);
        self.reset_input_routing();
    }

    /// Parse and apply tui-pages' generic TOML to an existing runtime.
    ///
    /// Use this for runtime reloads when the host stores `[keymap.*]` /
    /// `[canvas]` TOML directly.
    pub fn apply_keybindings_toml(
        &mut self,
        source: &str,
    ) -> Result<RuntimeKeybindingReport<A>, KeybindingConfigError>
    where
        A: Clone + PartialEq,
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
        A: Clone + PartialEq,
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

    pub fn rebind_keymap(
        &mut self,
        mode: impl Into<String>,
        sequence: &str,
        action: A,
    ) -> Result<RuntimeKeybindingReport<A>, KeybindingConfigError>
    where
        A: Clone + PartialEq,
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
        A: Clone + PartialEq,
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
    ) -> Result<RuntimeKeybindingReport<A>, KeybindingConfigError>
    where
        A: Clone + PartialEq,
    {
        let Some(action) = crate::canvas::CanvasKeyAction::from_name(action_name) else {
            return Err(KeybindingConfigError::CanvasAction {
                action: action_name.to_string(),
            });
        };
        // Parse every sequence with tui-pages' parser up front, before mutating
        // anything, so a parse error can't leave the live profile half-changed.
        let parsed_sequences = sequences
            .iter()
            .map(|sequence| crate::input::try_parse_binding(sequence))
            .collect::<Result<Vec<_>, _>>()
            .map_err(KeybindingConfigError::KeyBinding)?;
        {
            let mut profile = self.canvas_keybinding_profile.borrow_mut();
            profile
                .profile
                .remap_action(mode, action.clone(), sequences.clone())
                .map_err(KeybindingConfigError::Canvas)?;
            profile.bump();
        }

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
            for sequence in parsed_sequences {
                store.runtime_canvas.push(crate::input::BindingInfo {
                    layer: crate::input::BindingLayer::Canvas,
                    mode: crate::canvas::mode_for_app_mode(mode).as_str().to_string(),
                    sequence,
                    action: canvas_action.clone(),
                    source: crate::input::BindingSource::Runtime,
                });
            }
        }
        let report = store.report(&["global", "general", "nor", "ins", "sel"]);
        self.keybinding_store = Some(store);
        self.keybinding_report = Some(report.clone());
        self.reset_input_routing();
        Ok(RuntimeKeybindingReport::new(report))
    }

    /// Register a page spec's focus targets and section item counts. Targets
    /// are only re-registered when they actually change (so focus position is
    /// preserved across redraws), but the section item counts are always
    /// refreshed — a list may grow or shrink while its `Section` target stays
    /// the same.
    fn sync_focus_to_spec(&mut self, spec: PageSpec<A, O>) {
        let PageSpec {
            focus_targets,
            section_items,
            ..
        } = spec;
        if self.focus.targets() != focus_targets.as_slice() {
            let previous = self.focus.current();
            self.focus.register_page(focus_targets);
            if let Some(target @ (FocusTarget::Button(_) | FocusTarget::Custom(_))) = previous {
                if self.focus.targets().contains(&target) {
                    self.focus.set_focus(target);
                }
            }
        }
        self.focus.set_section_items(section_items);
    }

    fn handle_key_inner<S: ?Sized>(
        &mut self,
        key: KeyEvent,
        state: &mut S,
    ) -> TuiPagesResult<TuiPagesOutput<A>, Handler::Error>
    where
        Pages: PageProvider<V, S, A, O>,
        Handler: TuiActionHandler<V, A, S, O, M>,
        Hooks: HookDispatch<S, V, A, O, M>,
    {
        self.flush_hook_sequence_resets(state);
        let spec = self.current_page_spec(state);
        let modes = spec.modes.clone();
        let page_accepts_text_input = spec.accepts_text_input;
        self.sync_focus_to_spec(spec);

        let ctx = ActionContext {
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
        Hooks: HookDispatch<S, V, A, O, M>,
    {
        for owner in owners {
            match owner {
                LayerOwner::Keymap => self.input.reset(),
                LayerOwner::Hook(index) => {
                    if let Some(hook) = self.key_hooks.get_mut(*index) {
                        Hooks::abandon_hook_sequence(hook, state);
                        hook.reset_sequence = false;
                    }
                }
            }
        }
    }

    fn flush_hook_sequence_resets<S: ?Sized>(&mut self, state: &mut S)
    where
        Hooks: HookDispatch<S, V, A, O, M>,
    {
        for hook in &mut self.key_hooks {
            if hook.reset_sequence {
                Hooks::abandon_hook_sequence(hook, state);
                hook.reset_sequence = false;
            }
        }
    }

    fn focused_hook_context<S: ?Sized>(
        &self,
        ctx: &ActionContext<V, O>,
        state: &S,
    ) -> Option<(usize, InputLayerContext)>
    where
        Hooks: HookDispatch<S, V, A, O, M>,
    {
        Hooks::focused_hook_context(&self.key_hooks, ctx, state)
    }

    /// Offer a key to a single input layer and normalise its outcome into a
    /// [`LayerResult`] the orchestrator can act on uniformly.
    #[allow(clippy::too_many_arguments)]
    fn run_layer<S: ?Sized>(
        &mut self,
        owner: LayerOwner,
        key: KeyEvent,
        ctx: &ActionContext<V, O>,
        modes: &[ModeId],
        accepts_text_input: bool,
        focus_accepts_mapped_text: bool,
        state: &mut S,
    ) -> TuiPagesResult<LayerResult<A, TuiPagesOutput<A>>, Handler::Error>
    where
        Handler: TuiActionHandler<V, A, S, O, M>,
        Pages: PageProvider<V, S, A, O>,
        Hooks: HookDispatch<S, V, A, O, M>,
    {
        match owner {
            LayerOwner::Hook(index) => {
                let response =
                    Hooks::dispatch_hook(&mut self.key_hooks[index], key, ctx.clone(), state);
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
                                (ActionRouting::Handled, self.dispatch_navigation(action, state)?)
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

    /// Route a bracketed-paste payload to the focused canvas widget, if any.
    ///
    /// Mirrors [`handle_key`](Self::handle_key): it walks the registered hooks
    /// and lets the first one whose widget currently holds focus consume the
    /// pasted text. Returns [`TuiPagesStatus::TextHandled`] when a widget took
    /// the paste, and [`TuiPagesStatus::Cancelled`] when nothing was focused to
    /// receive it.
    fn handle_paste_inner<S: ?Sized>(
        &mut self,
        text: &str,
        state: &mut S,
    ) -> TuiPagesResult<TuiPagesOutput<A>, Handler::Error>
    where
        Pages: PageProvider<V, S, A, O>,
        Handler: TuiActionHandler<V, A, S, O, M>,
        Hooks: HookDispatch<S, V, A, O, M>,
    {
        self.clear_input_routing();
        self.flush_hook_sequence_resets(state);
        let spec = self.current_page_spec(state);
        self.sync_focus_to_spec(spec);

        let ctx = ActionContext {
            current_view: self.current_view().clone(),
            focus: self.focus.current(),
            has_overlay: self.focus.has_overlay(),
        };

        let mut paste_response: Option<KeyHookOutcome<V, A, O, M>> = None;
        for hook in &mut self.key_hooks {
            let response = Hooks::paste_hook(hook, text, ctx.clone(), state);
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

        Ok(TuiPagesOutput::new(TuiPagesStatus::Cancelled, false))
    }

    fn submit_command_inner<S: ?Sized>(
        &mut self,
        input: &str,
        state: &mut S,
    ) -> TuiPagesResult<TuiPagesOutput<A>, Handler::Error>
    where
        Pages: PageProvider<V, S, A, O>,
        Handler: TuiActionHandler<V, A, S, O, M>,
        Hooks: HookDispatch<S, V, A, O, M>,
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

    pub fn apply_effect<S: ?Sized>(&mut self, effect: TuiEffect<V, O, M>, state: &S) -> bool
    where
        Pages: PageProvider<V, S, A, O>,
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
                self.buffer.close_active_buffer(self.fallback_view.clone());
                self.refresh_page(state);
                false
            }
            TuiEffect::SplitPane(split) => {
                self.buffer.split_active_pane(split);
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
            TuiEffect::Quit => true,
        }
    }

    fn current_page_spec<S: ?Sized>(&self, state: &S) -> PageSpec<A, O>
    where
        Pages: PageProvider<V, S, A, O>,
    {
        let view = self.current_view();
        let focus = self.focus.current();
        self.pages.page_spec(view, state, focus.as_ref())
    }

    fn dispatch_navigation<S: ?Sized>(
        &mut self,
        navigation: NavigationAction,
        state: &mut S,
    ) -> TuiPagesResult<bool, Handler::Error>
    where
        Pages: PageProvider<V, S, A, O>,
        Handler: TuiActionHandler<V, A, S, O, M>,
        Hooks: HookDispatch<S, V, A, O, M>,
    {
        let mut quit_requested = false;
        if let Some(action) = self.navigation_overrides.get(&navigation).cloned() {
            let (routing, quit, _) = self.dispatch_action(action, state)?;
            quit_requested |= quit;
            if routing == ActionRouting::Handled {
                return Ok(quit_requested);
            }
        }

        if navigation == NavigationAction::Activate {
            if let Some(FocusTarget::Button(control)) = self.focus.current() {
                let spec = self.current_page_spec(state);
                let action = spec.button_actions.into_iter()
                    .find(|(candidate, _)| candidate == &control)
                    .map(|(_, action)| action);
                if let Some(action) = action {
                    let (routing, quit, _) = self.dispatch_action(action, state)?;
                    quit_requested |= quit;
                    if routing == ActionRouting::Handled {
                        return Ok(quit_requested);
                    }
                }
            }
        }

        quit_requested |= self.apply_effect(navigation.to_effect(), state);
        Ok(quit_requested)
    }

    fn dispatch_action<S: ?Sized>(
        &mut self,
        action: A,
        state: &mut S,
    ) -> TuiPagesResult<(ActionRouting, bool, ActionExecution), Handler::Error>
    where
        Pages: PageProvider<V, S, A, O>,
        Handler: TuiActionHandler<V, A, S, O, M>,
        Hooks: HookDispatch<S, V, A, O, M>,
    {
        let action_ticket = self.allocate_action_ticket();
        let ctx = ActionContext {
            current_view: self.current_view().clone(),
            focus: self.focus.current(),
            has_overlay: self.focus.has_overlay(),
        };
        let mut quit_requested = false;

        let runtime = RuntimeContext {
            focus: &mut self.focus,
            commands: &mut self.commands,
            action_ticket,
        };
        self.handler
            .begin_action(&action, &ctx, state, runtime)
            .map_err(TuiPagesError::Handler)?;

        for &layer in Handler::action_layers() {
            let runtime = RuntimeContext {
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

        let runtime = RuntimeContext {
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
        mut actions: VecDeque<A>,
        state: &mut S,
    ) -> TuiPagesResult<(bool, Option<ActionTicket>), Handler::Error>
    where
        Pages: PageProvider<V, S, A, O>,
        Handler: TuiActionHandler<V, A, S, O, M>,
        Hooks: HookDispatch<S, V, A, O, M>,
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

    #[allow(private_bounds)]
    pub fn resume_action_macro<S: ?Sized>(
        &mut self,
        ticket: ActionTicket,
        succeeded: bool,
        state: &mut S,
    ) -> TuiPagesResult<ActionMacroResume, Handler::Error>
    where
        Pages: PageProvider<V, S, A, O>,
        Handler: TuiActionHandler<V, A, S, O, M>,
        Hooks: HookDispatch<S, V, A, O, M>,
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
    ) -> TuiPagesResult<bool, Handler::Error>
    where
        Pages: PageProvider<V, S, A, O>,
        Handler: TuiActionHandler<V, A, S, O, M>,
        Hooks: HookDispatch<S, V, A, O, M>,
    {
        let action_ticket = self.allocate_action_ticket();
        let ctx = ActionContext {
            current_view: self.current_view().clone(),
            focus: self.focus.current(),
            has_overlay: self.focus.has_overlay(),
        };
        let runtime = RuntimeContext {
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

    fn apply_outcome<S: ?Sized>(&mut self, outcome: ActionOutcome<V, O, M>, state: &S) -> bool
    where
        Pages: PageProvider<V, S, A, O>,
    {
        let mut quit_requested = false;
        for effect in outcome.effects {
            quit_requested |= self.apply_effect(effect, state);
        }
        quit_requested
    }

    fn switch_buffer<S: ?Sized>(&mut self, forward: bool, state: &S)
    where
        Pages: PageProvider<V, S, A, O>,
    {
        if self.buffer.history.len() <= 1 {
            return;
        }

        let len = self.buffer.history.len();
        self.buffer.active_index =
            self.focus
                .focus_wrap()
                .step(self.buffer.active_index, len, forward);
        self.buffer.sync_active_pane_to_active_buffer();
        self.refresh_page(state);
    }
}

impl<V, A, Pages, Handler, O, M> TuiPages<V, A, Pages, Handler, O, M, NoCanvasHooks>
where
    V: Clone + PartialEq,
    A: Clone,
    O: Clone + PartialEq,
{
    #[cfg(feature = "canvas")]
    pub fn default_cursor_behavior<S: ?Sized>(
        &mut self,
        state: &S,
    ) -> crate::canvas::DefaultCursorBehavior
    where
        Pages: PageProvider<V, S, A, O>,
    {
        let spec = self.current_page_spec(state);
        self.sync_focus_to_spec(spec);
        crate::canvas::DefaultCursorBehavior::Hidden
    }

    pub fn handle_key<S: ?Sized>(
        &mut self,
        key: KeyEvent,
        state: &mut S,
    ) -> TuiPagesResult<TuiPagesOutput<A>, Handler::Error>
    where
        Pages: PageProvider<V, S, A, O>,
        Handler: TuiActionHandler<V, A, S, O, M>,
    {
        self.handle_key_inner(key, state)
    }

    pub fn handle_paste<S: ?Sized>(
        &mut self,
        text: &str,
        state: &mut S,
    ) -> TuiPagesResult<TuiPagesOutput<A>, Handler::Error>
    where
        Pages: PageProvider<V, S, A, O>,
        Handler: TuiActionHandler<V, A, S, O, M>,
    {
        self.handle_paste_inner(text, state)
    }

    pub fn handle_event<S: ?Sized>(
        &mut self,
        event: Event,
        state: &mut S,
    ) -> TuiPagesResult<TuiPagesOutput<A>, Handler::Error>
    where
        Pages: PageProvider<V, S, A, O>,
        Handler: TuiActionHandler<V, A, S, O, M>,
    {
        match event {
            Event::Key(key) => self.handle_key_inner(key, state),
            Event::Paste(text) => self.handle_paste_inner(&text, state),
            _ => Ok(TuiPagesOutput::new(TuiPagesStatus::Cancelled, false)),
        }
    }

    pub fn submit_command<S: ?Sized>(
        &mut self,
        input: &str,
        state: &mut S,
    ) -> TuiPagesResult<TuiPagesOutput<A>, Handler::Error>
    where
        Pages: PageProvider<V, S, A, O>,
        Handler: TuiActionHandler<V, A, S, O, M>,
    {
        self.submit_command_inner(input, state)
    }
}

#[cfg(feature = "canvas")]
impl<V, A, Pages, Handler, O, M> TuiPages<V, A, Pages, Handler, O, M, CanvasHooks>
where
    V: Clone + PartialEq,
    A: Clone,
    O: Clone + PartialEq,
{
    pub fn default_cursor_behavior<S>(&mut self, state: &S) -> crate::canvas::DefaultCursorBehavior
    where
        S: crate::canvas::CanvasWidgetState + ?Sized,
        Pages: PageProvider<V, S, A, O>,
    {
        let spec = self.current_page_spec(state);
        self.sync_focus_to_spec(spec);
        let ctx = ActionContext {
            current_view: self.current_view().clone(),
            focus: self.focus.current(),
            has_overlay: self.focus.has_overlay(),
        };
        <CanvasHooks as HookDispatch<S, V, A, O, M>>::cursor_behavior(&self.key_hooks, &ctx, state)
    }

    pub fn handle_key<S>(
        &mut self,
        key: KeyEvent,
        state: &mut S,
    ) -> TuiPagesResult<TuiPagesOutput<A>, Handler::Error>
    where
        S: crate::canvas::CanvasWidgetState + ?Sized,
        Pages: PageProvider<V, S, A, O>,
        Handler: TuiActionHandler<V, A, S, O, M>,
    {
        self.handle_key_inner(key, state)
    }

    pub fn handle_paste<S>(
        &mut self,
        text: &str,
        state: &mut S,
    ) -> TuiPagesResult<TuiPagesOutput<A>, Handler::Error>
    where
        S: crate::canvas::CanvasWidgetState + ?Sized,
        Pages: PageProvider<V, S, A, O>,
        Handler: TuiActionHandler<V, A, S, O, M>,
    {
        self.handle_paste_inner(text, state)
    }

    pub fn handle_event<S>(
        &mut self,
        event: Event,
        state: &mut S,
    ) -> TuiPagesResult<TuiPagesOutput<A>, Handler::Error>
    where
        S: crate::canvas::CanvasWidgetState + ?Sized,
        Pages: PageProvider<V, S, A, O>,
        Handler: TuiActionHandler<V, A, S, O, M>,
    {
        match event {
            Event::Key(key) => self.handle_key_inner(key, state),
            Event::Paste(text) => self.handle_paste_inner(&text, state),
            _ => Ok(TuiPagesOutput::new(TuiPagesStatus::Cancelled, false)),
        }
    }

    pub fn submit_command<S>(
        &mut self,
        input: &str,
        state: &mut S,
    ) -> TuiPagesResult<TuiPagesOutput<A>, Handler::Error>
    where
        S: crate::canvas::CanvasWidgetState + ?Sized,
        Pages: PageProvider<V, S, A, O>,
        Handler: TuiActionHandler<V, A, S, O, M>,
    {
        self.submit_command_inner(input, state)
    }
}

include!("builder.rs");
