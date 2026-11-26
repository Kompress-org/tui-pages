/// Configures bindings, navigation, and widgets for one application.
/// The page provider and handler are supplied when the builder is created.
pub struct TuiPagesBuilder<C: TuiApplication> {
    pub(crate) initial_view: C::View,
    pub(crate) initial_pane_state: C::PaneState,
    pub(crate) split_pane_state: SplitPaneState<C>,
    pub(crate) fallback_view: Option<C::View>,
    pub(crate) input_registry: InputRegistry<BindingTarget<C::Action>>,
    pub(crate) command_registry: CommandRegistry<C::Action>,
    pub(crate) navigation_overrides: HashMap<NavigationAction, C::Action>,
    pub(crate) command_timeout_ms: u64,
    pub(crate) focus_wrap: FocusWrap,
    pub(crate) reserve_command_line: bool,
    pub(crate) text_input_mapper: Option<TextInputMapper<C>>,
    pub(crate) key_hooks: Vec<KeyHook>,
    pub(crate) keybinding_store: Option<BindingStore<BindingTarget<C::Action>>>,
    keybinding_sources: KeybindingSources<BindingTarget<C::Action>>,
    pub(crate) keybinding_report: Option<KeybindingReport<BindingTarget<C::Action>>>,
    pub(crate) keybinding_inheritances: Vec<KeybindingInheritance<BindingTarget<C::Action>>>,
    pub(crate) action_registry: Option<crate::keybindings::ActionRegistry<C::Action>>,
    pub(crate) action_macros: ActionMacroRegistry<C::Action>,
    #[cfg(feature = "canvas")]
    pub(crate) canvas_keybinding_profile: CanvasKeybindingProfileHandle,
    pub(crate) pages: C::Pages,
    pub(crate) handler: C::Handler,
    pub(crate) _overlay: PhantomData<C::Control>,
    pub(crate) _modal: PhantomData<C::Modal>,
    pub(crate) _hooks: PhantomData<C::Hooks>,
}

impl<C: TuiApplication> Clone for TuiPagesBuilder<C>
where
    C::Pages: Clone,
    C::Handler: Clone,
    C::PaneState: Clone,
{
    fn clone(&self) -> Self {
        Self {
            initial_view: self.initial_view.clone(),
            initial_pane_state: self.initial_pane_state.clone(),
            split_pane_state: self.split_pane_state,
            fallback_view: self.fallback_view.clone(),
            input_registry: self.input_registry.clone(),
            command_registry: self.command_registry.clone(),
            navigation_overrides: self.navigation_overrides.clone(),
            command_timeout_ms: self.command_timeout_ms,
            focus_wrap: self.focus_wrap,
            reserve_command_line: self.reserve_command_line,
            text_input_mapper: self.text_input_mapper,
            key_hooks: self.key_hooks.clone(),
            keybinding_store: self.keybinding_store.clone(),
            keybinding_sources: self.keybinding_sources.clone(),
            keybinding_report: self.keybinding_report.clone(),
            keybinding_inheritances: self.keybinding_inheritances.clone(),
            action_registry: self.action_registry.clone(),
            action_macros: self.action_macros.clone(),
            #[cfg(feature = "canvas")]
            canvas_keybinding_profile: self.canvas_keybinding_profile.clone(),
            pages: self.pages.clone(),
            handler: self.handler.clone(),
            _overlay: self._overlay,
            _modal: self._modal,
            _hooks: self._hooks,
        }
    }
}

impl<C: TuiApplication> fmt::Debug for TuiPagesBuilder<C>
where
    C::View: fmt::Debug,
    C::Action: fmt::Debug,
    C::Pages: fmt::Debug,
    C::Handler: fmt::Debug,
    C::PaneState: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut value = f.debug_struct("TuiPagesBuilder");
        value.field("initial_view", &self.initial_view);
        value.field("initial_pane_state", &self.initial_pane_state);
        value.field("split_pane_state", &self.split_pane_state);
        value.field("fallback_view", &self.fallback_view);
        value.field("input_registry", &self.input_registry);
        value.field("command_registry", &self.command_registry);
        value.field("navigation_overrides", &self.navigation_overrides);
        value.field("command_timeout_ms", &self.command_timeout_ms);
        value.field("focus_wrap", &self.focus_wrap);
        value.field("reserve_command_line", &self.reserve_command_line);
        value.field("text_input_mapper", &self.text_input_mapper);
        value.field("key_hooks", &self.key_hooks);
        value.field("keybinding_store", &self.keybinding_store);
        value.field("keybinding_sources", &self.keybinding_sources);
        value.field("keybinding_report", &self.keybinding_report);
        value.field("keybinding_inheritances", &self.keybinding_inheritances);
        value.field("action_registry", &self.action_registry);
        value.field("action_macros", &self.action_macros);
        #[cfg(feature = "canvas")]
        value.field("canvas_keybinding_profile", &self.canvas_keybinding_profile);
        value.field("pages", &self.pages);
        value.field("handler", &self.handler);
        value.field("_overlay", &self._overlay);
        value.field("_modal", &self._modal);
        value.field("_hooks", &self._hooks);
        value.finish()
    }
}

impl<C: TuiApplication> TuiPagesBuilder<C>
where
    C::PaneState: Default,
{
    /// Start a builder whose first pane, and every pane opened by
    /// [`TuiEffect::SplitPane`], starts with `C::PaneState::default()`.
    pub fn new(initial_view: C::View, pages: C::Pages, handler: C::Handler) -> Self {
        Self::new_with_pane_state(
            initial_view,
            C::PaneState::default(),
            |_, _| C::PaneState::default(),
            pages,
            handler,
        )
    }
}

impl<C: TuiApplication> TuiPagesBuilder<C> {
    /// Start a builder with the first pane's state and the function that gives
    /// a pane opened by [`TuiEffect::SplitPane`] its state. The function gets
    /// the view and state of the pane being split, so it can start fresh or
    /// copy what it needs. `C::PaneState` needs no `Default`.
    pub fn new_with_pane_state(
        initial_view: C::View,
        initial_pane_state: C::PaneState,
        split_pane_state: SplitPaneState<C>,
        pages: C::Pages,
        handler: C::Handler,
    ) -> Self {
        Self {
            initial_view,
            initial_pane_state,
            split_pane_state,
            fallback_view: None,
            input_registry: InputRegistry::empty(),
            command_registry: CommandRegistry::new(),
            navigation_overrides: HashMap::new(),
            command_timeout_ms: 1000,
            focus_wrap: FocusWrap::default(),
            reserve_command_line: cfg!(feature = "command-line"),
            text_input_mapper: None,
            key_hooks: Vec::new(),
            keybinding_store: None,
            keybinding_sources: InputRegistry::empty(),
            keybinding_report: None,
            keybinding_inheritances: Vec::new(),
            action_registry: None,
            action_macros: ActionMacroRegistry::default(),
            #[cfg(feature = "canvas")]
            canvas_keybinding_profile: Rc::new(RefCell::new(CanvasKeybindingProfileState::new(
                crate::canvas::BuiltinCanvasKeybindingPreset::Vim.profile(),
            ))),
            pages,
            handler,
            _overlay: PhantomData,
            _modal: PhantomData,
            _hooks: PhantomData,
        }
    }

    /// Replace the function that gives a pane opened by
    /// [`TuiEffect::SplitPane`] its state. It gets the view and state of the
    /// pane being split; for example `|_, source| source.clone()` copies the
    /// source pane's scroll position into the new pane.
    pub fn split_pane_state(mut self, split_pane_state: SplitPaneState<C>) -> Self {
        self.split_pane_state = split_pane_state;
        self
    }

    /// Supply the table that maps `[keymap.*]` action *names* to the app's
    /// action type `C::Action`, used to load and export keybindings. Built-in navigation
    /// names are registered automatically; only application actions need entries.
    /// Explicit application entries take precedence when names overlap.
    pub fn action_registry(mut self, registry: crate::keybindings::ActionRegistry<C::Action>) -> Self {
        self.action_registry = Some(registry);
        self
    }

    /// Load ordered action macros. Call this after [`Self::action_registry`]
    /// and before [`Self::keybindings_toml`] so macro names can be bound like
    /// ordinary actions in the keymap configuration.
    pub fn action_macros_toml(mut self, source: &str) -> Result<Self, ActionMacroError> {
        let actions = self
            .action_registry
            .as_ref()
            .ok_or(ActionMacroError::MissingActionRegistry)?;
        self.action_macros = ActionMacroRegistry::from_toml(source, actions)?;
        Ok(self)
    }

    pub fn fallback_view(mut self, fallback_view: C::View) -> Self {
        self.fallback_view = Some(fallback_view);
        self
    }

    pub fn command_timeout_ms(mut self, timeout_ms: u64) -> Self {
        self.command_timeout_ms = timeout_ms;
        self
    }

    /// Set how focus navigation behaves at the ends of a list — clamp (default)
    /// or wrap-around. Applies to page focus and modal items.
    pub fn focus_wrap(mut self, wrap: FocusWrap) -> Self {
        self.focus_wrap = wrap;
        self
    }

    pub fn reserve_command_line(mut self, reserve: bool) -> Self {
        self.reserve_command_line = reserve;
        self
    }

    /// Map raw text-input chords into application actions before
    /// [`TuiActionHandler::handle_text`] is called.
    ///
    /// The mapper only runs when the current focus target is a canvas target
    /// and the current [`PageSpec`] accepts text input. This keeps command bars,
    /// palettes, and other text overlays on their normal `handle_text` path.
    pub fn text_input_mapper(mut self, mapper: fn(KeyChord) -> Option<C::Action>) -> Self {
        self.text_input_mapper = Some(mapper);
        self
    }

    pub fn keymap(
        mut self,
        mode: impl Into<ModeId>,
        configure: impl FnOnce(&mut KeyMap<C::Action>),
    ) -> Self {
        let mode = mode.into();
        let mut map = KeyMap::new(mode.as_str());
        configure(&mut map);
        for (sequence, action) in map.bindings {
            self.bind_action(&mode, sequence, action);
        }
        self
    }

    /// Override a built-in navigation action with an application action.
    ///
    /// The application action runs through the normal handler and action layers.
    /// A handled outcome replaces the built-in behavior (including `none()` to
    /// veto it); `continue_routing()` lets the runtime apply its default effect.
    /// The override follows navigation preset remaps and user keybindings.
    pub fn on_navigation(mut self, navigation: NavigationAction, action: C::Action) -> Self {
        self.navigation_overrides.insert(navigation, action);
        self
    }

    pub fn bind(mut self, mode: impl Into<ModeId>, binding: &str, action: C::Action) -> Self {
        let mode = mode.into();
        self.bind_action(&mode, parse_binding(binding), action);
        self
    }

    fn bind_action(&mut self, mode: &ModeId, sequence: Vec<KeyChord>, action: C::Action) {
        if let Some(sources) = self.keybinding_sources.maps.get_mut(mode.as_str()) {
            sources.unbind(&sequence);
        }
        self.input_registry
            .map_mut(mode.as_str())
            .bind(sequence, BindingTarget::Action(action));
    }

    /// Replace the built-in keymap layer with a pre-built registry. This is the
    /// app's default bindings, on top of which `[keymap.*]` config overrides and
    /// runtime rebinds layer. Use when the app builds its defaults as a whole
    /// [`InputRegistry`] rather than one `.bind()` at a time; call it before
    /// [`keybindings_toml`](Self::keybindings_toml) so the config layers on top.
    pub fn input_registry(mut self, registry: InputRegistry<C::Action>) -> Self {
        self.input_registry = binding_target_registry(registry);
        self.keybinding_sources.maps.clear();
        self
    }

    pub fn inherit_keybinding(
        mut self,
        target_mode: impl Into<ModeId>,
        target_action: C::Action,
        source_mode: impl Into<ModeId>,
        source_action: C::Action,
    ) -> Self {
        self.keybinding_inheritances
            .push(KeybindingInheritance::new(
                target_mode,
                BindingTarget::Action(target_action),
                source_mode,
                BindingTarget::Action(source_action),
            ));
        self
    }

    pub fn command<I, Alias>(
        mut self,
        action_name: impl Into<String>,
        aliases: I,
        action: C::Action,
    ) -> Self
    where
        I: IntoIterator<Item = Alias>,
        Alias: Into<String>,
    {
        self.command_registry
            .bind_aliases(action_name, aliases, action);
        self
    }

    pub fn build(self) -> TuiPages<C> {
        let fallback_view = self
            .fallback_view
            .unwrap_or_else(|| self.initial_view.clone());

        let mut focus = FocusManager::new();
        focus.set_focus_wrap(self.focus_wrap);

        TuiPages {
            input: InputPipeline::new(self.input_registry),
            commands: CommandResolver::new(self.command_registry, self.command_timeout_ms),
            navigation_overrides: self.navigation_overrides,
            focus,
            buffer: BufferState::new_with_pane_state(self.initial_view, self.initial_pane_state),
            split_pane_state: self.split_pane_state,
            pages: self.pages,
            handler: self.handler,
            fallback_view,
            reserve_command_line: self.reserve_command_line,
            text_input_mapper: self.text_input_mapper,
            key_hooks: self.key_hooks,
            input_router: InputRouter::default(),
            routing_reset: false,
            keybinding_store: self.keybinding_store,
            keybinding_sources: self.keybinding_sources,
            keybinding_report: self.keybinding_report.map(RuntimeKeybindingReport::new),
            keybinding_inheritances: self.keybinding_inheritances,
            action_registry: Some({
                let mut registry = runtime_action_registry(self.action_registry);
                self.action_macros.extend_action_registry(&mut registry);
                registry
            }),
            pending_action_macros: HashMap::new(),
            next_action_ticket: 1,
            #[cfg(feature = "canvas")]
            canvas_keybinding_profile: self.canvas_keybinding_profile,
            _hooks: PhantomData,
        }
    }
}

impl<C: TuiApplication> TuiPagesBuilder<C>
where
    C::Action: Clone + PartialEq,
{
    /// Parse and apply tui-pages' generic keybinding TOML.
    ///
    /// Use this when the host stores `[keymap.*]` / `[canvas]` directly. If the
    /// host already parsed its own configuration format, construct a
    /// [`KeybindingConfig`] and call [`Self::keybindings_config`] instead.
    pub fn keybindings_toml(mut self, source: &str) -> Result<Self, KeybindingConfigError> {
        let config = KeybindingConfig::from_toml(source)?;
        self = self.keybindings_config(config)?;
        Ok(self)
    }

    /// Apply an already-parsed structured keybinding configuration.
    ///
    /// Use this when the host has its own config schema or parser. It avoids a
    /// structured-data → TOML → structured-data round trip. File discovery and
    /// persistence remain the host application's responsibility.
    pub fn keybindings_config(
        mut self,
        config: KeybindingConfig,
    ) -> Result<Self, KeybindingConfigError> {
        let mut actions = runtime_action_registry(self.action_registry.clone());
        self.action_macros.extend_action_registry(&mut actions);
        let (store, report) = BindingStore::load_user_config(
            &self.input_registry,
            &config,
            &actions,
            self.keybinding_inheritances.clone(),
        )?;
        (self.input_registry, self.keybinding_sources) = store.effective_registry_with_sources();
        #[cfg(feature = "canvas")]
        {
            let profile = config.canvas_profile()?;
            self.canvas_keybinding_profile.borrow_mut().replace(profile);
        }
        self.keybinding_store = Some(store);
        self.keybinding_report = Some(report);
        Ok(self)
    }
}
