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
/// The application supplies its action and control types. Register buttons
/// with [`button`](Self::button).
#[non_exhaustive]
pub struct PageSpec<C: TuiApplication> {
    pub focus_targets: Vec<FocusTarget<C::Control>>,
    button_actions: Vec<(C::Control, C::Action)>,
    /// `(section_id, item_count)` for sections the runtime may enter on its
    /// own. Populated by [`PageSpec::section`] or [`PageSpec::focus`] from
    /// [`PageFocusBuilder::section_with_items`](crate::PageFocusBuilder::section_with_items);
    /// empty when sections are registered count-less.
    pub(crate) section_items: Vec<(crate::SectionId, usize)>,
    pub modes: Vec<ModeId>,
    pub accepts_text_input: bool,
}

impl<C: TuiApplication> Clone for PageSpec<C> {
    fn clone(&self) -> Self {
        Self {
            focus_targets: self.focus_targets.clone(),
            button_actions: self.button_actions.clone(),
            section_items: self.section_items.clone(),
            modes: self.modes.clone(),
            accepts_text_input: self.accepts_text_input,
        }
    }
}

impl<C: TuiApplication> fmt::Debug for PageSpec<C>
where
    C::Action: fmt::Debug,
    C::Control: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut value = f.debug_struct("PageSpec");
        value.field("focus_targets", &self.focus_targets);
        value.field("button_actions", &self.button_actions);
        value.field("section_items", &self.section_items);
        value.field("modes", &self.modes);
        value.field("accepts_text_input", &self.accepts_text_input);
        value.finish()
    }
}

impl<C: TuiApplication> PartialEq for PageSpec<C>
where
    C::Action: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        self.focus_targets == other.focus_targets
            && self.button_actions == other.button_actions
            && self.section_items == other.section_items
            && self.modes == other.modes
            && self.accepts_text_input == other.accepts_text_input
    }
}

impl<C: TuiApplication> Eq for PageSpec<C>
where
    C::Action: Eq,
    C::Control: Eq,
{}


impl<C: TuiApplication> Default for PageSpec<C> {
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

impl<C: TuiApplication> PageSpec<C> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Replace focus targets, clearing previously registered button actions and section counts.
    pub fn focus_targets(mut self, targets: Vec<FocusTarget<C::Control>>) -> Self {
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
    pub fn focus(mut self, builder: crate::PageFocusBuilder<C::Control>) -> Self {
        let (targets, section_items) = builder.into_parts();
        self.focus_targets = targets;
        self.button_actions.clear();
        self.section_items = section_items;
        self
    }

    /// Append a non-button, non-section target in navigation order.
    /// Declare buttons with `button` and sections with `section` so their
    /// activation and item counts cannot be omitted accidentally.
    pub fn target(mut self, target: FocusTarget<C::Control>) -> Self {
        assert!(!matches!(target, FocusTarget::Button(_) | FocusTarget::Section(_)),
            "use button or section to declare this target");
        assert!(!self.focus_targets.iter().any(|existing| {
            existing == &target || target.component_id().is_some_and(|id| existing.component_id() == Some(id))
        }), "focus target is already registered on this page");
        self.focus_targets.push(target);
        self
    }

    /// Append a section and its current item count in navigation order.
    ///
    /// Declarations can interleave any kinds of controls:
    /// ```
    /// use tui_pages::{ComponentId, FocusTarget, PageSpec, SectionId, TuiApplication};
    /// const DETAILS: ComponentId = ComponentId(0);
    /// const NOTES: ComponentId = ComponentId(1);
    /// const INVOICES: SectionId = SectionId(0);
    /// #[derive(Clone, PartialEq)]
    /// enum Control { Save }
    /// #[derive(Clone)]
    /// enum Action { Save }
    /// fn page<C: TuiApplication<Action = Action, Control = Control>>(invoice_count: usize) -> PageSpec<C> {
    ///     PageSpec::new()
    ///         .target(FocusTarget::Component(DETAILS))
    ///         .button(Control::Save, Action::Save)
    ///         .section(INVOICES, invoice_count)
    ///         .target(FocusTarget::Component(NOTES))
    /// }
    /// ```
    pub fn section(mut self, id: crate::SectionId, item_count: usize) -> Self {
        let target = FocusTarget::Section(id);
        assert!(!self.focus_targets.contains(&target), "section is already registered on this page");
        self.focus_targets.push(target);
        self.section_items.push((id, item_count));
        self
    }

    pub fn section_item_count(&self, id: crate::SectionId) -> Option<usize> {
        self.section_items.iter().find(|(section, _)| *section == id).map(|(_, count)| *count)
    }

    /// Register this declaration's focus order and all section counts, then
    /// optionally select a target. Section selections use the declared count.
    /// Button actions and modes remain owned by the runtime's page provider.
    pub fn into_focus_intent<M>(self, target: Option<FocusTarget<C::Control>>) -> FocusIntent<C::Control, M> {
        FocusIntent::RegisterPageSpec {
            targets: self.focus_targets,
            section_items: self.section_items,
            target,
        }
    }

    pub fn modes(mut self, modes: impl IntoIterator<Item = ModeId>) -> Self {
        self.modes = modes.into_iter().collect();
        self
    }

    pub fn accepts_text_input(mut self, accepts_text_input: bool) -> Self {
        self.accepts_text_input = accepts_text_input;
        self
    }

    pub fn button_action(&self, control: &C::Control) -> Option<&C::Action> {
        self.button_actions.iter().find(|(candidate, _)| candidate == control).map(|(_, action)| action)
    }

    /// Append a named button and the application action to dispatch on activation.
    /// Registration order determines focus order; control identity is independent
    /// of that order. Call after `focus`/`focus_targets`, which replace the list.
    ///
    /// Activation uses the normal application handler and action layers. An
    /// `on_navigation(Activate, ...)` override runs first and must return
    /// `continue_routing()` to allow the button action.
    ///
    /// ```
    /// use tui_pages::{PageSpec, TuiApplication};
    /// #[derive(Clone, PartialEq)]
    /// enum Control { Save }
    /// #[derive(Clone)]
    /// enum Action { Save }
    /// fn page<C: TuiApplication<Action = Action, Control = Control>>() -> PageSpec<C> {
    ///     PageSpec::new().button(Control::Save, Action::Save)
    /// }
    /// ```
    ///
    /// Panics if the button identity is already registered on this page.
    pub fn button(mut self, control: C::Control, action: C::Action) -> Self {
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

/// The types that belong to one application. Runtime state remains owned by
/// the caller and is borrowed for each event.
///
/// Use [`PageFn<Self, S>`](PageFn) for pages described by a free function, or a
/// custom [`PageProvider`]. Choose [`NoCanvasHooks`] for ordinary applications
/// and `CanvasHooks` with a `CanvasWidgetState` when registering canvas widgets.
///
/// Declare this once; handlers, pages, contexts, and effects then name the same
/// application. The marker itself needs no `Clone`, `Debug`, or `Default` impl.
/// State is chosen by each operation: a provider can support several state
/// adapters, while a handler only needs to support state used to execute actions.
/// State borrows are independent of the application's lifetime.
///
/// ```
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// use tui_pages::prelude::*;
/// use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
///
/// struct MyApp;
/// #[derive(Clone, PartialEq)]
/// enum View { Home }
/// #[derive(Clone, PartialEq)]
/// enum Control { Save }
/// #[derive(Clone)]
/// enum Action { Save }
/// struct Handler;
///
/// impl TuiApplication for MyApp {
///     type View = View;
///     type Action = Action;
///     type Control = Control;
///     type Modal = ();
///     type Pages = PageFn<Self, usize>;
///     type Handler = Handler;
///     type Hooks = NoCanvasHooks;
///     type PaneState = ();
/// }
///
/// impl TuiActionHandler<MyApp, usize> for Handler {
///     type Error = std::convert::Infallible;
///     type Layer = ();
///
///     fn handle_action(
///         &mut self, action: Action, _ctx: ActionContext<MyApp>,
///         saves: &mut usize, _runtime: RuntimeContext<'_, MyApp>,
///     ) -> Result<ActionOutcome<MyApp>, Self::Error> {
///         match action {
///             Action::Save => *saves += 1,
///         }
///         Ok(ActionOutcome::none())
///     }
/// }
///
/// fn pages(_view: &View, _state: &usize, _focus: Option<&FocusTarget<Control>>)
///     -> PageSpec<MyApp>
/// {
///     PageSpec::new().button(Control::Save, Action::Save)
/// }
///
/// let mut app = TuiPages::<MyApp>::builder(View::Home, pages, Handler)
///     .vim_defaults()?.build();
/// let mut saves = 0;
/// app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE), &mut saves).unwrap();
/// assert_eq!(saves, 1);
/// assert!(app.is_focused(Control::Save));
/// # Ok(())
/// # }
/// ```
///
/// A page cannot dispatch an action outside its application's action type:
///
/// ```compile_fail
/// use tui_pages::{PageSpec, TuiApplication};
/// #[derive(Clone, PartialEq)]
/// enum Control { Save }
/// #[derive(Clone)]
/// enum Action { Save }
/// enum OtherAction { Delete }
/// fn page<C: TuiApplication<Action = Action, Control = Control>>() -> PageSpec<C> {
///     PageSpec::new().button(Control::Save, OtherAction::Delete)
/// }
/// ```
pub trait TuiApplication: Sized {
    type View: Clone + PartialEq;
    type Action: Clone;
    type Control: Clone + PartialEq;
    type Modal;
    type Pages;
    type Handler;
    type Hooks;
    /// Application-owned state stored with each pane in
    /// [`TuiPages::buffer`](crate::TuiPages::buffer) (see
    /// [`PaneSession::state`](crate::PaneSession::state)): a scroll offset,
    /// cursor, or selection that differs between two panes showing the same
    /// view. Use `()` when panes need no state of their own.
    ///
    /// No bounds are required. [`TuiPages::builder`](crate::TuiPages::builder)
    /// needs `Default` to build the first pane's state and the state of panes
    /// opened by [`TuiEffect::SplitPane`]; otherwise use
    /// [`TuiPages::builder_with_pane_state`](crate::TuiPages::builder_with_pane_state).
    type PaneState;
}

/// A page function for one application. The builder coerces free functions
/// to this pointer type when `TuiApplication::Pages` is `PageFn<Self, S>`.
/// Use a custom provider to support multiple state types with one runtime.
pub type PageFn<C, S> = fn(
    &<C as TuiApplication>::View,
    &S,
    Option<&FocusTarget<<C as TuiApplication>::Control>>,
) -> PageSpec<C>;

pub trait PageProvider<C: TuiApplication, S: ?Sized> {
    fn page_spec(
        &self,
        view: &C::View,
        state: &S,
        focus: Option<&FocusTarget<C::Control>>,
    ) -> PageSpec<C>;
}

impl<C: TuiApplication, S: ?Sized, F> PageProvider<C, S> for F
where
    F: Fn(&C::View, &S, Option<&FocusTarget<C::Control>>) -> PageSpec<C>,
{
    fn page_spec(
        &self,
        view: &C::View,
        state: &S,
        focus: Option<&FocusTarget<C::Control>>,
    ) -> PageSpec<C> {
        self(view, state, focus)
    }
}

pub enum TuiEffect<C: TuiApplication> {
    None,
    Focus(FocusIntent<C::Control, C::Modal>),
    /// Make the view the active buffer and show it in the active pane. Resets
    /// input routing and refreshes the page.
    Navigate(C::View),
    NextBuffer,
    PreviousBuffer,
    CloseBuffer,
    /// Split the active pane. The new pane shows the same view, gets its state
    /// from the builder's split-pane state function, and becomes active.
    SplitPane(PaneSplit),
    ClosePane,
    NextPane,
    PreviousPane,
    RefreshPage,
    /// Drop partially typed key sequences, paused action macros, and canvas
    /// key sequences (see [`TuiPages::reset_input_routing`](crate::TuiPages::reset_input_routing)).
    /// Return it with [`RefreshPage`](Self::RefreshPage) after changing
    /// [`RuntimeContext::buffer`] directly, to get what
    /// [`Navigate`](Self::Navigate) does for the built-in navigation.
    ResetInputRouting,
    Quit,
}

impl<C: TuiApplication> Clone for TuiEffect<C>
where
    C::Modal: Clone,
{
    fn clone(&self) -> Self {
        match self {
            Self::None => Self::None,
            Self::NextBuffer => Self::NextBuffer,
            Self::PreviousBuffer => Self::PreviousBuffer,
            Self::CloseBuffer => Self::CloseBuffer,
            Self::ClosePane => Self::ClosePane,
            Self::NextPane => Self::NextPane,
            Self::PreviousPane => Self::PreviousPane,
            Self::RefreshPage => Self::RefreshPage,
            Self::ResetInputRouting => Self::ResetInputRouting,
            Self::Quit => Self::Quit,
            Self::Focus(value) => Self::Focus(value.clone()),
            Self::Navigate(value) => Self::Navigate(value.clone()),
            Self::SplitPane(value) => Self::SplitPane(*value),
        }
    }
}

impl<C: TuiApplication> fmt::Debug for TuiEffect<C>
where
    C::View: fmt::Debug,
    C::Control: fmt::Debug,
    C::Modal: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => f.write_str("None"),
            Self::NextBuffer => f.write_str("NextBuffer"),
            Self::PreviousBuffer => f.write_str("PreviousBuffer"),
            Self::CloseBuffer => f.write_str("CloseBuffer"),
            Self::ClosePane => f.write_str("ClosePane"),
            Self::NextPane => f.write_str("NextPane"),
            Self::PreviousPane => f.write_str("PreviousPane"),
            Self::RefreshPage => f.write_str("RefreshPage"),
            Self::ResetInputRouting => f.write_str("ResetInputRouting"),
            Self::Quit => f.write_str("Quit"),
            Self::Focus(value) => f.debug_tuple("Focus").field(value).finish(),
            Self::Navigate(value) => f.debug_tuple("Navigate").field(value).finish(),
            Self::SplitPane(value) => f.debug_tuple("SplitPane").field(value).finish(),
        }
    }
}

impl<C: TuiApplication> PartialEq for TuiEffect<C>
where
    C::Modal: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::None, Self::None) => true,
            (Self::NextBuffer, Self::NextBuffer) => true,
            (Self::PreviousBuffer, Self::PreviousBuffer) => true,
            (Self::CloseBuffer, Self::CloseBuffer) => true,
            (Self::ClosePane, Self::ClosePane) => true,
            (Self::NextPane, Self::NextPane) => true,
            (Self::PreviousPane, Self::PreviousPane) => true,
            (Self::RefreshPage, Self::RefreshPage) => true,
            (Self::ResetInputRouting, Self::ResetInputRouting) => true,
            (Self::Quit, Self::Quit) => true,
            (Self::Focus(left), Self::Focus(right)) => left == right,
            (Self::Navigate(left), Self::Navigate(right)) => left == right,
            (Self::SplitPane(left), Self::SplitPane(right)) => left == right,
            _ => false,
        }
    }
}

impl<C: TuiApplication> Eq for TuiEffect<C>
where
    C::View: Eq,
    C::Control: Eq,
    C::Modal: Eq,
{}

pub type ActionOutcome<C> = RoutingOutcome<TuiEffect<C>>;

pub struct ActionContext<C: TuiApplication> {
    pub current_view: C::View,
    pub focus: Option<FocusTarget<C::Control>>,
    pub has_overlay: bool,
}

impl<C: TuiApplication> Clone for ActionContext<C> {
    fn clone(&self) -> Self {
        Self {
            current_view: self.current_view.clone(),
            focus: self.focus.clone(),
            has_overlay: self.has_overlay,
        }
    }
}

impl<C: TuiApplication> fmt::Debug for ActionContext<C>
where
    C::View: fmt::Debug,
    C::Control: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut value = f.debug_struct("ActionContext");
        value.field("current_view", &self.current_view);
        value.field("focus", &self.focus);
        value.field("has_overlay", &self.has_overlay);
        value.finish()
    }
}

impl<C: TuiApplication> PartialEq for ActionContext<C> {
    fn eq(&self, other: &Self) -> bool {
        self.current_view == other.current_view
            && self.focus == other.focus
            && self.has_overlay == other.has_overlay
    }
}

impl<C: TuiApplication> Eq for ActionContext<C>
where
    C::View: Eq,
    C::Control: Eq,
{}


pub struct RuntimeContext<'a, C: TuiApplication> {
    /// The runtime-owned buffers and panes, for application navigation
    /// policies. Changes made here are not followed by a page refresh or an
    /// input-routing reset; return [`TuiEffect::RefreshPage`] (and
    /// [`TuiEffect::ResetInputRouting`] when the current page changed) for that.
    pub buffer: &'a mut crate::BufferState<C::View, C::PaneState>,
    pub focus: &'a mut FocusManager<C::Control, C::Modal>,
    pub commands: &'a mut CommandResolver<C::Action>,
    pub action_ticket: ActionTicket,
}

/// Handles application actions. Navigation presets execute in the runtime;
/// use [`TuiPagesBuilder::on_navigation`] to route a navigation action through
/// this handler and its action layers instead.
pub trait TuiActionHandler<C: TuiApplication, S: ?Sized> {
    type Error;
    type Layer: Copy + 'static;

    /// Identify an application action that activates the focused control.
    /// On a declared button, the runtime dispatches its page action instead,
    /// before `begin_action`. Other targets retain the original action so the
    /// application can handle selection or veto section entry.
    fn is_activation_action(_action: &C::Action) -> bool {
        false
    }

    /// Application-owned semantic layers offered before the default handler.
    fn action_layers() -> &'static [Self::Layer] {
        &[]
    }

    /// Prepare application routing state once before any registered layer runs.
    fn begin_action(
        &mut self,
        _action: &C::Action,
        _ctx: &ActionContext<C>,
        _state: &mut S,
        _runtime: RuntimeContext<'_, C>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    /// Offer an action to one application-owned layer selected by the runtime.
    fn handle_action_layer(
        &mut self,
        _layer: Self::Layer,
        _action: &C::Action,
        _ctx: &ActionContext<C>,
        _state: &mut S,
        _runtime: RuntimeContext<'_, C>,
    ) -> Result<ActionOutcome<C>, Self::Error> {
        Ok(ActionOutcome::continue_routing())
    }

    fn handle_action(
        &mut self,
        action: C::Action,
        ctx: ActionContext<C>,
        state: &mut S,
        runtime: RuntimeContext<'_, C>,
    ) -> Result<ActionOutcome<C>, Self::Error>;

    /// Receive paste not consumed by a registered widget (for example an overlay).
    fn handle_paste(
        &mut self,
        _text: &str,
        _ctx: ActionContext<C>,
        _state: &mut S,
        _runtime: RuntimeContext<'_, C>,
    ) -> Result<ActionOutcome<C>, Self::Error> {
        Ok(ActionOutcome::continue_routing())
    }

    fn handle_text(
        &mut self,
        _chord: KeyChord,
        _ctx: ActionContext<C>,
        _state: &mut S,
        _runtime: RuntimeContext<'_, C>,
    ) -> Result<ActionOutcome<C>, Self::Error> {
        Ok(ActionOutcome::none())
    }
}

impl<C: TuiApplication<Action = std::convert::Infallible>, S: ?Sized> TuiActionHandler<C, S> for () {
    type Error = std::convert::Infallible;
    type Layer = ();

    fn handle_action(
        &mut self,
        action: std::convert::Infallible,
        _ctx: ActionContext<C>,
        _state: &mut S,
        _runtime: RuntimeContext<'_, C>,
    ) -> Result<ActionOutcome<C>, Self::Error> {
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

/// A runtime result for the handler's implementation over the supplied state `S`.
/// Event methods return `TuiPagesOutput` by default; operations such as macro
/// resumption select a different value type.
pub type TuiPagesResult<C, S, T = TuiPagesOutput<<C as TuiApplication>::Action>> = Result<
    T,
    TuiPagesError<<<C as TuiApplication>::Handler as TuiActionHandler<C, S>>::Error>,
>;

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
