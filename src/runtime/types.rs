#[cfg(feature = "canvas")]
#[derive(Debug, Clone)]
pub(crate) struct CanvasKeybindingProfileState {
    pub profile: crate::canvas::CanvasKeybindingProfile,
    pub profile_configured: bool,
    pub generation: u64,
}

#[cfg(feature = "canvas")]
impl CanvasKeybindingProfileState {
    pub fn new(profile: crate::canvas::CanvasKeybindingProfile) -> Self {
        Self {
            profile,
            profile_configured: false,
            generation: 0,
        }
    }

    pub fn replace(&mut self, profile: crate::canvas::CanvasKeybindingProfile) {
        self.profile = profile;
        self.profile_configured = true;
        self.generation = self.generation.wrapping_add(1);
    }

    pub fn bump(&mut self) {
        self.profile_configured = true;
        self.generation = self.generation.wrapping_add(1);
    }
}

#[cfg(feature = "canvas")]
pub(crate) type CanvasKeybindingProfileHandle = Rc<RefCell<CanvasKeybindingProfileState>>;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct ModeId(Cow<'static, str>);

impl ModeId {
    pub const fn borrowed(value: &'static str) -> Self {
        Self(Cow::Borrowed(value))
    }

    pub fn owned(value: impl Into<String>) -> Self {
        Self(Cow::Owned(value.into()))
    }

    pub fn as_str(&self) -> &str {
        self.0.as_ref()
    }
}

impl AsRef<str> for ModeId {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for ModeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<&'static str> for ModeId {
    fn from(value: &'static str) -> Self {
        Self::borrowed(value)
    }
}

impl From<String> for ModeId {
    fn from(value: String) -> Self {
        Self(Cow::Owned(value))
    }
}

/// Built-in mode identifiers shipped by the runtime.
///
/// These cover the input states the runtime itself reasons about. A [`ModeId`]
/// is just a string key, so consumers are free to define their own modes for
/// their own components — a picker, a palette, a sidebar — without the library
/// knowing anything about them:
///
/// ```ignore
/// const PICKER: ModeId = ModeId::borrowed("picker");
///
/// builder
///     .bind(PICKER, "j", Action::PickerDown)
///     .bind(PICKER, "k", Action::PickerUp);
///
/// // then activate it for the relevant page/overlay:
/// PageSpec::new().modes(vec![modes::GLOBAL, PICKER])
/// ```
///
/// Nothing in the runtime is hardcoded to a specific component mode; register
/// whatever your UI needs.
pub mod modes {
    use super::ModeId;

    /// Default page-navigation mode (Tab, arrows, Enter on buttons).
    pub const GENERAL: ModeId = ModeId::borrowed("general");
    /// Read-only navigation within form fields.
    pub const NORMAL: ModeId = ModeId::borrowed("nor");
    /// Typing into a text field; plain characters flow to the focused input.
    pub const INSERT: ModeId = ModeId::borrowed("ins");
    /// Text selection / highlighting.
    pub const SELECT: ModeId = ModeId::borrowed("sel");
    /// Command bar (`:`) is open.
    pub const COMMAND: ModeId = ModeId::borrowed("command");
    /// Bindings shared across non-typing modes (active alongside `nor` and `sel`).
    pub const COMMON: ModeId = ModeId::borrowed("common");
    /// Always active, regardless of the current mode.
    pub const GLOBAL: ModeId = ModeId::borrowed("global");
}

/// The current page's focus order, activation actions, and input modes.
/// `A` is the application action type; `O` identifies buttons, custom controls,
/// and overlays. Register buttons with [`button`](Self::button).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PageSpec<A = (), O = ()> {
    pub focus_targets: Vec<FocusTarget<O>>,
    button_actions: Vec<(O, A)>,
    /// `(section_id, item_count)` for sections the runtime may enter on its
    /// own. Populated by [`PageSpec::focus`] from
    /// [`PageFocusBuilder::section_with_items`](crate::PageFocusBuilder::section_with_items);
    /// empty when sections are registered count-less.
    pub(crate) section_items: Vec<(usize, usize)>,
    pub modes: Vec<ModeId>,
    pub accepts_text_input: bool,
}

impl<A, O> Default for PageSpec<A, O> {
    fn default() -> Self {
        Self {
            focus_targets: Vec::new(),
            button_actions: Vec::new(),
            section_items: Vec::new(),
            modes: vec![modes::GENERAL, modes::GLOBAL],
            accepts_text_input: false,
        }
    }
}

impl<A, O> PageSpec<A, O> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Replace focus targets, clearing previously registered button actions and section counts.
    pub fn focus_targets(mut self, targets: Vec<FocusTarget<O>>) -> Self {
        self.focus_targets = targets;
        self.button_actions.clear();
        self.section_items.clear();
        self
    }

    /// Set the focus targets *and* section item counts from a builder in one
    /// call. Prefer this over [`focus_targets`](Self::focus_targets) when any
    /// section is declared with
    /// [`section_with_items`](crate::PageFocusBuilder::section_with_items), so
    /// the runtime can enter the section on its own. Previously registered button
    /// actions are cleared; append buttons after this call.
    pub fn focus(mut self, builder: crate::PageFocusBuilder<O>) -> Self {
        let (targets, section_items) = builder.into_parts();
        self.focus_targets = targets;
        self.button_actions.clear();
        self.section_items = section_items;
        self
    }

    pub fn modes(mut self, modes: impl IntoIterator<Item = ModeId>) -> Self {
        self.modes = modes.into_iter().collect();
        self
    }

    pub fn accepts_text_input(mut self, accepts_text_input: bool) -> Self {
        self.accepts_text_input = accepts_text_input;
        self
    }
}

impl<A, O: Clone + PartialEq> PageSpec<A, O> {
    /// Append a named button and the application action to dispatch on activation.
    /// Registration order determines focus order; control identity is independent
    /// of that order. Call after `focus`/`focus_targets`, which replace the list.
    ///
    /// Activation uses the normal application handler and action layers. An
    /// `on_navigation(Activate, ...)` override runs first and must return
    /// `continue_routing()` to allow the button action.
    ///
    /// ```
    /// use tui_pages::PageSpec;
    /// #[derive(Clone, PartialEq)]
    /// enum Control { Save }
    /// enum Action { Save }
    /// let page = PageSpec::new().button(Control::Save, Action::Save);
    /// assert_eq!(page.focus_targets.len(), 1);
    /// ```
    ///
    /// Panics if the button identity is already registered on this page.
    pub fn button(mut self, control: O, action: A) -> Self {
        let target = FocusTarget::Button(control.clone());
        assert!(
            !self.focus_targets.contains(&target),
            "button identity is already registered on this page",
        );
        self.focus_targets.push(target);
        self.button_actions.push((control, action));
        self
    }
}

/// A plain function that maps `(view, state, focus)` to a [`PageSpec`].
///
/// Most apps describe their pages with a free function; this alias spells out
/// the signature so a `type App = TuiPages<…>` alias can name the page
/// provider:
///
/// ```ignore
/// type App = TuiPages<View, Action, PageFn<View, State, Action>, Handler>;
/// //                  builder: .page_fn(page_spec)   // coerces for you
/// ```
///
/// Pass the function to [`page_fn`](TuiPagesBuilder::page_fn) rather than
/// [`pages`](TuiPagesBuilder::pages): it pins this pointer type and coerces the
/// fn item at the call site, so the application never writes
/// `page_spec as PageFn<…>`.
pub type PageFn<V, S, A = (), O = ()> = fn(&V, &S, Option<&FocusTarget<O>>) -> PageSpec<A, O>;

/// The common shape of a [`TuiPages`] application: pages described by a plain
/// [`PageFn`].
///
/// [`TuiPages`] carries the page provider as its own type parameter so an
/// advanced caller can plug in any [`PageProvider`]. Almost no one needs that —
/// pages are a free function — and spelling the provider out forces the view
/// and state types to be repeated inside `PageFn<…>`:
///
/// ```ignore
/// // the long form repeats application types
/// type App = TuiPages<View, Action, PageFn<View, State, Action, Control>, Handler, Control>;
/// // this alias names each once
/// type App = TuiApp<View, Action, State, Handler, Control>;
/// ```
///
/// `O` (control identity) and `M` (modal payload) default to `()`, so an app with
/// neither writes `TuiApp<View, Action, State, Handler>`. Build it with
/// [`TuiPages::builder`] + [`page_fn`](TuiPagesBuilder::page_fn); the resulting
/// type *is* a `TuiApp`, so `fn build() -> App` lines up with no extra effort.
pub type TuiApp<V, A, S, Handler, O = (), M = (), Hooks = NoCanvasHooks> =
    TuiPages<V, A, PageFn<V, S, A, O>, Handler, O, M, Hooks>;

pub trait PageProvider<V, S: ?Sized, A, O = ()> {
    fn page_spec(&self, view: &V, state: &S, focus: Option<&FocusTarget<O>>) -> PageSpec<A, O>;
}

impl<V, S: ?Sized, A, O, F> PageProvider<V, S, A, O> for F
where
    F: Fn(&V, &S, Option<&FocusTarget<O>>) -> PageSpec<A, O>,
{
    fn page_spec(&self, view: &V, state: &S, focus: Option<&FocusTarget<O>>) -> PageSpec<A, O> {
        self(view, state, focus)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TuiEffect<V, O = (), M = ()> {
    None,
    Focus(FocusIntent<O, M>),
    Navigate(V),
    NextBuffer,
    PreviousBuffer,
    CloseBuffer,
    SplitPane(PaneSplit),
    ClosePane,
    NextPane,
    PreviousPane,
    RefreshPage,
    Quit,
}

pub type ActionOutcome<V, O = (), M = ()> = RoutingOutcome<TuiEffect<V, O, M>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionContext<V, O = ()> {
    pub current_view: V,
    pub focus: Option<FocusTarget<O>>,
    pub has_overlay: bool,
}

pub struct RuntimeContext<'a, A, O = (), M = ()> {
    pub focus: &'a mut FocusManager<O, M>,
    pub commands: &'a mut CommandResolver<A>,
    pub action_ticket: ActionTicket,
}

/// Handles application actions. Navigation presets execute in the runtime;
/// use [`TuiPagesBuilder::on_navigation`] to route a navigation action through
/// this handler and its action layers instead.
pub trait TuiActionHandler<V, A, S: ?Sized, O = (), M = ()> {
    type Error;
    type Layer: Copy + 'static;

    /// Application-owned semantic layers offered before the default handler.
    fn action_layers() -> &'static [Self::Layer] {
        &[]
    }

    /// Prepare application routing state once before any registered layer runs.
    fn begin_action(
        &mut self,
        _action: &A,
        _ctx: &ActionContext<V, O>,
        _state: &mut S,
        _runtime: RuntimeContext<'_, A, O, M>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    /// Offer an action to one application-owned layer selected by the runtime.
    fn handle_action_layer(
        &mut self,
        _layer: Self::Layer,
        _action: &A,
        _ctx: &ActionContext<V, O>,
        _state: &mut S,
        _runtime: RuntimeContext<'_, A, O, M>,
    ) -> Result<ActionOutcome<V, O, M>, Self::Error> {
        Ok(ActionOutcome::continue_routing())
    }

    fn handle_action(
        &mut self,
        action: A,
        ctx: ActionContext<V, O>,
        state: &mut S,
        runtime: RuntimeContext<'_, A, O, M>,
    ) -> Result<ActionOutcome<V, O, M>, Self::Error>;

    fn handle_text(
        &mut self,
        _chord: KeyChord,
        _ctx: ActionContext<V, O>,
        _state: &mut S,
        _runtime: RuntimeContext<'_, A, O, M>,
    ) -> Result<ActionOutcome<V, O, M>, Self::Error> {
        Ok(ActionOutcome::none())
    }
}

impl<V, S: ?Sized, O, M> TuiActionHandler<V, std::convert::Infallible, S, O, M> for () {
    type Error = std::convert::Infallible;
    type Layer = ();

    fn handle_action(
        &mut self,
        action: std::convert::Infallible,
        _ctx: ActionContext<V, O>,
        _state: &mut S,
        _runtime: RuntimeContext<'_, std::convert::Infallible, O, M>,
    ) -> Result<ActionOutcome<V, O, M>, Self::Error> {
        match action {}
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TuiPagesError<E> {
    Handler(E),
}

impl<E> fmt::Display for TuiPagesError<E>
where
    E: fmt::Display,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TuiPagesError::Handler(error) => write!(f, "handler error: {error}"),
        }
    }
}

impl<E> Error for TuiPagesError<E> where E: Error + 'static {}

impl<E> From<E> for TuiPagesError<E> {
    fn from(error: E) -> Self {
        Self::Handler(error)
    }
}

pub type TuiPagesResult<T, E> = Result<T, TuiPagesError<E>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TuiPagesStatus<A> {
    ActionHandled,
    TextHandled,
    Waiting(Vec<InputHint<A>>),
    Cancelled,
    CommandIncomplete(Vec<CommandHint>),
    CommandUnknown,
    CommandEmpty,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TuiPagesOutput<A> {
    pub status: TuiPagesStatus<A>,
    pub quit_requested: bool,
    #[cfg(feature = "canvas")]
    pub canvas_mutation: Option<CanvasMutation>,
}

impl<A> TuiPagesOutput<A> {
    fn new(status: TuiPagesStatus<A>, quit_requested: bool) -> Self {
        Self {
            status,
            quit_requested,
            #[cfg(feature = "canvas")]
            canvas_mutation: None,
        }
    }

    #[cfg(feature = "canvas")]
    fn new_with_canvas_mutation(
        status: TuiPagesStatus<A>,
        quit_requested: bool,
        canvas_mutation: Option<CanvasMutation>,
    ) -> Self {
        Self {
            status,
            quit_requested,
            canvas_mutation,
        }
    }
}
