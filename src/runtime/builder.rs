#[derive(Debug, Clone)]
pub struct TuiPagesBuilder<V, A, O = (), M = (), Pages = (), Handler = (), Hooks = NoCanvasHooks> {
    pub(crate) initial_view: V,
    pub(crate) fallback_view: Option<V>,
    pub(crate) input_registry: InputRegistry<BindingTarget<A>>,
    pub(crate) command_registry: CommandRegistry<A>,
    pub(crate) navigation_overrides: HashMap<NavigationAction, A>,
    pub(crate) command_timeout_ms: u64,
    pub(crate) focus_wrap: FocusWrap,
    pub(crate) reserve_command_line: bool,
    pub(crate) text_input_mapper: Option<fn(KeyChord) -> Option<A>>,
    pub(crate) key_hooks: Vec<KeyHook>,
    pub(crate) keybinding_store: Option<BindingStore<BindingTarget<A>>>,
    pub(crate) keybinding_report: Option<KeybindingReport<BindingTarget<A>>>,
    pub(crate) keybinding_inheritances: Vec<KeybindingInheritance<BindingTarget<A>>>,
    pub(crate) action_registry: Option<crate::keybindings::ActionRegistry<A>>,
    pub(crate) action_macros: ActionMacroRegistry<A>,
    #[cfg(feature = "canvas")]
    pub(crate) canvas_keybinding_profile: CanvasKeybindingProfileHandle,
    pub(crate) pages: Pages,
    pub(crate) handler: Handler,
    pub(crate) _overlay: PhantomData<O>,
    pub(crate) _modal: PhantomData<M>,
    pub(crate) _hooks: PhantomData<Hooks>,
}

impl<V, A, O, M> TuiPagesBuilder<V, A, O, M, (), (), NoCanvasHooks> {
    pub fn new(initial_view: V) -> Self {
        Self {
            initial_view,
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
            keybinding_report: None,
            keybinding_inheritances: Vec::new(),
            action_registry: None,
            action_macros: ActionMacroRegistry::default(),
            #[cfg(feature = "canvas")]
            canvas_keybinding_profile: Rc::new(RefCell::new(CanvasKeybindingProfileState::new(
                crate::canvas::BuiltinCanvasKeybindingPreset::Vim.profile(),
            ))),
            pages: (),
            handler: (),
            _overlay: PhantomData,
            _modal: PhantomData,
            _hooks: PhantomData,
        }
    }
}

impl<V, A, O, M, Pages, Handler, Hooks> TuiPagesBuilder<V, A, O, M, Pages, Handler, Hooks> {
    /// Supply the table that maps `[keymap.*]` action *names* to the app's
    /// action type `A`, used to load and export keybindings. Built-in navigation
    /// names are registered automatically; only application actions need entries.
    /// Explicit application entries take precedence when names overlap.
    pub fn action_registry(mut self, registry: crate::keybindings::ActionRegistry<A>) -> Self {
        self.action_registry = Some(registry);
        self
    }

    /// Load ordered action macros. Call this after [`Self::action_registry`]
    /// and before [`Self::keybindings_toml`] so macro names can be bound like
    /// ordinary actions in the keymap configuration.
    pub fn action_macros_toml(mut self, source: &str) -> Result<Self, ActionMacroError>
    where
        A: Clone,
    {
        let actions = self
            .action_registry
            .as_ref()
            .ok_or(ActionMacroError::MissingActionRegistry)?;
        self.action_macros = ActionMacroRegistry::from_toml(source, actions)?;
        Ok(self)
    }

    pub fn fallback_view(mut self, fallback_view: V) -> Self {
        self.fallback_view = Some(fallback_view);
        self
    }

    pub fn command_timeout_ms(mut self, timeout_ms: u64) -> Self {
        self.command_timeout_ms = timeout_ms;
        self
    }

    pub fn pages<S: ?Sized, NextPages>(
        self,
        pages: NextPages,
    ) -> TuiPagesBuilder<V, A, O, M, NextPages, Handler, Hooks>
    where
        NextPages: PageProvider<V, S, A, O>,
    {
        TuiPagesBuilder {
            initial_view: self.initial_view,
            fallback_view: self.fallback_view,
            input_registry: self.input_registry,
            command_registry: self.command_registry,
            navigation_overrides: self.navigation_overrides,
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
            #[cfg(feature = "canvas")]
            canvas_keybinding_profile: self.canvas_keybinding_profile,
            pages,
            handler: self.handler,
            _overlay: PhantomData,
            _modal: PhantomData,
            _hooks: PhantomData,
        }
    }

    /// Set the page provider to a plain `fn`, coercing it to [`PageFn`] at the
    /// call site so the application never writes `page_spec as PageFn<…>`.
    ///
    /// `.pages(f)` keeps the fn *item* type, which a `type App = TuiPages<…>`
    /// alias cannot name; this method pins the [`PageFn`] pointer type the
    /// alias uses, so `.page_fn(page_spec)` just works:
    ///
    /// ```ignore
    /// TuiPages::builder(View::Home).page_fn(page_spec).handler(Handler).build()
    /// ```
    pub fn page_fn<S>(
        self,
        page_fn: PageFn<V, S, A, O>,
    ) -> TuiPagesBuilder<V, A, O, M, PageFn<V, S, A, O>, Handler, Hooks> {
        self.pages(page_fn)
    }

    pub fn handler<NextHandler>(
        self,
        handler: NextHandler,
    ) -> TuiPagesBuilder<V, A, O, M, Pages, NextHandler, Hooks> {
        TuiPagesBuilder {
            initial_view: self.initial_view,
            fallback_view: self.fallback_view,
            input_registry: self.input_registry,
            command_registry: self.command_registry,
            navigation_overrides: self.navigation_overrides,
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
            #[cfg(feature = "canvas")]
            canvas_keybinding_profile: self.canvas_keybinding_profile,
            pages: self.pages,
            handler,
            _overlay: PhantomData,
            _modal: PhantomData,
            _hooks: PhantomData,
        }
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
    pub fn text_input_mapper(mut self, mapper: fn(KeyChord) -> Option<A>) -> Self {
        self.text_input_mapper = Some(mapper);
        self
    }

    pub fn keymap(
        mut self,
        mode: impl Into<ModeId>,
        configure: impl FnOnce(&mut KeyMap<A>),
    ) -> Self {
        let mode = mode.into();
        let mut map = KeyMap::new(mode.as_str());
        configure(&mut map);
        for (sequence, action) in map.bindings {
            self.input_registry
                .map_mut(mode.as_str())
                .bind(sequence, BindingTarget::Action(action));
        }
        self
    }

    /// Override a built-in navigation action with an application action.
    ///
    /// The application action runs through the normal handler and action layers.
    /// A handled outcome replaces the built-in behavior (including `none()` to
    /// veto it); `continue_routing()` lets the runtime apply its default effect.
    /// The override follows navigation preset remaps and user keybindings.
    pub fn on_navigation(mut self, navigation: NavigationAction, action: A) -> Self {
        self.navigation_overrides.insert(navigation, action);
        self
    }

    pub fn bind(mut self, mode: impl Into<ModeId>, binding: &str, action: A) -> Self {
        let mode = mode.into();
        self.input_registry
            .map_mut(mode.as_str())
            .bind(parse_binding(binding), BindingTarget::Action(action));
        self
    }

    /// Replace the built-in keymap layer with a pre-built registry. This is the
    /// app's default bindings, on top of which `[keymap.*]` config overrides and
    /// runtime rebinds layer. Use when the app builds its defaults as a whole
    /// [`InputRegistry`] rather than one `.bind()` at a time; call it before
    /// [`keybindings_toml`](Self::keybindings_toml) so the config layers on top.
    pub fn input_registry(mut self, registry: InputRegistry<A>) -> Self {
        self.input_registry = binding_target_registry(registry);
        self
    }

    pub fn inherit_keybinding(
        mut self,
        target_mode: impl Into<ModeId>,
        target_action: A,
        source_mode: impl Into<ModeId>,
        source_action: A,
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
        action: A,
    ) -> Self
    where
        A: Clone,
        I: IntoIterator<Item = Alias>,
        Alias: Into<String>,
    {
        self.command_registry
            .bind_aliases(action_name, aliases, action);
        self
    }

    pub fn build(self) -> TuiPages<V, A, Pages, Handler, O, M, Hooks>
    where
        V: Clone + PartialEq,
        A: Clone,
    {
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
            buffer: BufferState::new(self.initial_view),
            pages: self.pages,
            handler: self.handler,
            fallback_view,
            reserve_command_line: self.reserve_command_line,
            text_input_mapper: self.text_input_mapper,
            key_hooks: self.key_hooks,
            input_router: InputRouter::default(),
            keybinding_store: self.keybinding_store,
            keybinding_report: self.keybinding_report,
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

impl<V, A, O, M, Pages, Handler, Hooks> TuiPagesBuilder<V, A, O, M, Pages, Handler, Hooks>
where
    A: Clone + PartialEq,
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
        let (store, registry, report) = BindingStore::with_user_config_and_inheritances(
            &self.input_registry,
            &config,
            &actions,
            self.keybinding_inheritances.clone(),
        )?;
        self.input_registry = registry;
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
