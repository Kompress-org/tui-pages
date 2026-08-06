// src/runtime/mod.rs
mod report;

pub use report::{RuntimeBindingNotice, RuntimeKeybindingReport};

#[cfg(feature = "canvas")]
use crate::canvas::CanvasMutation;
use crate::command::{CommandHint, CommandRegistry, CommandResolver, CommandResponse};
use crate::focus::{FocusController, FocusIntent, FocusManager, FocusTarget, FocusWrap};
use crate::input::{
    InputHint, InputPipeline, InputRegistry, KeyChord, KeyMap, SequenceTimeout, parse_binding,
};
use crate::interaction::{ActionExecution, ActionRouting, ActionTicket, RoutingOutcome};
use crate::keybindings::{
    ActionMacroError, ActionMacroRegistry, ActionMacroResume, BindingStore, BindingTarget,
    KeybindingConfig, KeybindingConfigError, KeybindingInheritance, KeybindingReport,
    NavigationAction,
};
use crate::navigation::{BufferState, PaneSplit};
use crossterm::event::{Event, KeyEvent};
#[cfg(feature = "command-line")]
use ratatui::layout::{Constraint, Layout, Rect};
use std::borrow::Cow;
#[cfg(feature = "canvas")]
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::error::Error;
use std::fmt;
use std::marker::PhantomData;
#[cfg(feature = "canvas")]
use std::rc::Rc;

#[cfg(feature = "canvas")]
#[derive(Debug, Clone)]
pub(crate) struct CanvasKeybindingProfileState {
    pub profile: crate::canvas::CanvasKeybindingProfile,
    pub sequence_timeout: crate::canvas::CanvasSequenceTimeout,
    pub profile_configured: bool,
    pub generation: u64,
}

#[cfg(feature = "canvas")]
impl CanvasKeybindingProfileState {
    pub fn new(profile: crate::canvas::CanvasKeybindingProfile) -> Self {
        Self {
            profile,
            sequence_timeout: crate::canvas::CanvasSequenceTimeout::After(
                std::time::Duration::from_millis(400),
            ),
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

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PageSpec<O = ()> {
    pub focus_targets: Vec<FocusTarget<O>>,
    /// `(section_id, item_count)` for sections the runtime may enter on its
    /// own. Populated by [`PageSpec::focus`] from
    /// [`PageFocusBuilder::section_with_items`](crate::PageFocusBuilder::section_with_items);
    /// empty when sections are registered count-less.
    pub(crate) section_items: Vec<(usize, usize)>,
    pub modes: Vec<ModeId>,
    pub accepts_text_input: bool,
}

impl<O> Default for PageSpec<O> {
    fn default() -> Self {
        Self {
            focus_targets: Vec::new(),
            section_items: Vec::new(),
            modes: vec![modes::GENERAL, modes::GLOBAL],
            accepts_text_input: false,
        }
    }
}

impl<O> PageSpec<O> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn focus_targets(mut self, targets: Vec<FocusTarget<O>>) -> Self {
        self.focus_targets = targets;
        self
    }

    /// Set the focus targets *and* section item counts from a builder in one
    /// call. Prefer this over [`focus_targets`](Self::focus_targets) when any
    /// section is declared with
    /// [`section_with_items`](crate::PageFocusBuilder::section_with_items), so
    /// the runtime can enter the section on its own.
    pub fn focus(mut self, builder: crate::PageFocusBuilder<O>) -> Self {
        let (targets, section_items) = builder.into_parts();
        self.focus_targets = targets;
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

/// A plain function that maps `(view, state, focus)` to a [`PageSpec`].
///
/// Most apps describe their pages with a free function; this alias spells out
/// the signature so a `type App = TuiPages<…>` alias can name the page
/// provider:
///
/// ```ignore
/// type App = TuiPages<View, Action, PageFn<View, State>, Handler>;
/// //                  builder: .page_fn(page_spec)   // coerces for you
/// ```
///
/// Pass the function to [`page_fn`](TuiPagesBuilder::page_fn) rather than
/// [`pages`](TuiPagesBuilder::pages): it pins this pointer type and coerces the
/// fn item at the call site, so the application never writes
/// `page_spec as PageFn<…>`.
pub type PageFn<V, S, O = ()> = fn(&V, &S, Option<&FocusTarget<O>>) -> PageSpec<O>;

/// The common shape of a [`TuiPages`] application: pages described by a plain
/// [`PageFn`].
///
/// [`TuiPages`] carries the page provider as its own type parameter so an
/// advanced caller can plug in any [`PageProvider`]. Almost no one needs that —
/// pages are a free function — and spelling the provider out forces the view
/// and state types to be repeated inside `PageFn<…>`:
///
/// ```ignore
/// // the long form names View / State / Overlay twice
/// type App = TuiPages<View, Action, PageFn<View, State, Overlay>, Handler, Overlay>;
/// // this alias names each once
/// type App = TuiApp<View, Action, State, Handler, Overlay>;
/// ```
///
/// `O` (overlay) and `M` (modal payload) default to `()`, so an app with
/// neither writes `TuiApp<View, Action, State, Handler>`. Build it with
/// [`TuiPages::builder`] + [`page_fn`](TuiPagesBuilder::page_fn); the resulting
/// type *is* a `TuiApp`, so `fn build() -> App` lines up with no extra effort.
pub type TuiApp<V, A, S, Handler, O = (), M = (), Hooks = NoCanvasHooks> =
    TuiPages<V, A, PageFn<V, S, O>, Handler, O, M, Hooks>;

pub trait PageProvider<V, S: ?Sized, O = ()> {
    fn page_spec(&self, view: &V, state: &S, focus: Option<&FocusTarget<O>>) -> PageSpec<O>;
}

impl<V, S: ?Sized, O, F> PageProvider<V, S, O> for F
where
    F: Fn(&V, &S, Option<&FocusTarget<O>>) -> PageSpec<O>,
{
    fn page_spec(&self, view: &V, state: &S, focus: Option<&FocusTarget<O>>) -> PageSpec<O> {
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

pub(crate) struct KeyHookOutcome<V, A, O, M> {
    pub status: TuiPagesStatus<A>,
    pub outcome: ActionOutcome<V, O, M>,
    pub routing: KeyHookRouting,
    #[cfg(feature = "canvas")]
    pub canvas_mutation: Option<CanvasMutation>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Both variants are only *constructed* by the canvas key hooks; without the
// `canvas` feature they're still matched in `run_layer` but never built.
#[cfg_attr(not(feature = "canvas"), allow(dead_code))]
pub(crate) enum KeyHookRouting {
    Handled,
    Pending,
}

/// Which input context a focused widget is in. `Command`-context keys are
/// routed to the global keymap first; `Text`-context keys flow to the canvas
/// editing layer first. Exposed so [`crate::canvas::analyze_canvas_overlaps`]
/// can explain which layer wins for an overlapping sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputLayerContext {
    Command,
    Select,
    Text,
}

#[cfg(feature = "command-line")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandLineAreas {
    pub page: Rect,
    pub command_line: Option<Rect>,
}

#[cfg(feature = "command-line")]
impl CommandLineAreas {
    pub fn split(area: Rect, reserve_command_line: bool) -> Self {
        if !reserve_command_line {
            return Self {
                page: area,
                command_line: None,
            };
        }

        let [page, command_line] =
            Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(area);

        Self {
            page,
            command_line: Some(command_line),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum KeyHookKind {
    #[cfg(feature = "canvas")]
    CanvasFormEditor {
        id: usize,
        profile: CanvasKeybindingProfileHandle,
        installed_generation: Option<u64>,
    },
    #[cfg(feature = "canvas")]
    CanvasTextArea {
        focus_index: usize,
        profile: CanvasKeybindingProfileHandle,
        installed_generation: Option<u64>,
    },
    #[cfg(feature = "canvas")]
    CanvasTextInput {
        focus_index: usize,
        profile: CanvasKeybindingProfileHandle,
        installed_generation: Option<u64>,
    },
}

#[derive(Debug, Clone)]
#[cfg_attr(not(feature = "canvas"), allow(dead_code))]
pub(crate) struct KeyHook {
    pub kind: KeyHookKind,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NoCanvasHooks;

#[cfg(feature = "canvas")]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CanvasHooks;

pub(crate) trait HookDispatch<S: ?Sized, V, A, O, M> {
    fn focused_hook_context(
        hooks: &[KeyHook],
        ctx: &ActionContext<V, O>,
        state: &S,
    ) -> Option<(usize, InputLayerContext)>;

    #[cfg(feature = "canvas")]
    fn cursor_behavior(
        hooks: &[KeyHook],
        ctx: &ActionContext<V, O>,
        state: &S,
    ) -> crate::canvas::DefaultCursorBehavior;

    fn dispatch_hook(
        hook: &mut KeyHook,
        key: KeyEvent,
        ctx: ActionContext<V, O>,
        state: &mut S,
    ) -> Option<KeyHookOutcome<V, A, O, M>>;

    fn paste_hook(
        hook: &mut KeyHook,
        text: &str,
        ctx: ActionContext<V, O>,
        state: &mut S,
    ) -> Option<KeyHookOutcome<V, A, O, M>>;

    /// Discard whatever partial sequence this hook is holding, without running
    /// it. Called when a competing layer resolved the keys this hook was also
    /// accumulating, so the abandoned prefix cannot leak into the next keystroke.
    fn abandon_hook_sequence(_hook: &mut KeyHook, _state: &mut S) {}
}

impl<S: ?Sized, V, A, O, M> HookDispatch<S, V, A, O, M> for NoCanvasHooks {
    fn focused_hook_context(
        _hooks: &[KeyHook],
        _ctx: &ActionContext<V, O>,
        _state: &S,
    ) -> Option<(usize, InputLayerContext)> {
        None
    }

    #[cfg(feature = "canvas")]
    fn cursor_behavior(
        _hooks: &[KeyHook],
        _ctx: &ActionContext<V, O>,
        _state: &S,
    ) -> crate::canvas::DefaultCursorBehavior {
        crate::canvas::DefaultCursorBehavior::Hidden
    }

    fn dispatch_hook(
        _hook: &mut KeyHook,
        _key: KeyEvent,
        _ctx: ActionContext<V, O>,
        _state: &mut S,
    ) -> Option<KeyHookOutcome<V, A, O, M>> {
        None
    }

    fn paste_hook(
        _hook: &mut KeyHook,
        _text: &str,
        _ctx: ActionContext<V, O>,
        _state: &mut S,
    ) -> Option<KeyHookOutcome<V, A, O, M>> {
        None
    }
}

#[cfg(feature = "canvas")]
impl<S, V, A, O, M> HookDispatch<S, V, A, O, M> for CanvasHooks
where
    S: crate::canvas::CanvasWidgetState + ?Sized,
{
    fn focused_hook_context(
        hooks: &[KeyHook],
        ctx: &ActionContext<V, O>,
        state: &S,
    ) -> Option<(usize, InputLayerContext)> {
        hooks.iter().enumerate().find_map(|(index, hook)| {
            crate::canvas::canvas_hook_context(&hook.kind, ctx, state)
                .map(|context| (index, context))
        })
    }

    fn cursor_behavior(
        hooks: &[KeyHook],
        ctx: &ActionContext<V, O>,
        state: &S,
    ) -> crate::canvas::DefaultCursorBehavior {
        hooks
            .iter()
            .find_map(|hook| crate::canvas::canvas_hook_cursor_behavior(&hook.kind, ctx, state))
            .unwrap_or(crate::canvas::DefaultCursorBehavior::Hidden)
    }

    fn dispatch_hook(
        hook: &mut KeyHook,
        key: KeyEvent,
        ctx: ActionContext<V, O>,
        state: &mut S,
    ) -> Option<KeyHookOutcome<V, A, O, M>> {
        crate::canvas::dispatch_canvas_key_hook(&mut hook.kind, key, ctx, state)
    }

    fn paste_hook(
        hook: &mut KeyHook,
        text: &str,
        ctx: ActionContext<V, O>,
        state: &mut S,
    ) -> Option<KeyHookOutcome<V, A, O, M>> {
        crate::canvas::dispatch_canvas_paste_hook(&mut hook.kind, text, ctx, state)
    }

    fn abandon_hook_sequence(hook: &mut KeyHook, state: &mut S) {
        crate::canvas::abandon_canvas_key_hook_sequence(&hook.kind, state);
    }
}

/// Identifies which input layer the orchestrator is talking to. The global
/// keymap (`self.input`) and each registered canvas [`KeyHook`] are layers; the
/// orchestrator in [`TuiPages::handle_key`] drives them as an ordered stack and
/// remembers which one owns an in-flight multi-key sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LayerOwner {
    /// The global keymap pipeline (`self.input`).
    Keymap,
    /// The canvas key hook at this index in `key_hooks`.
    Hook(usize),
}

/// The result of offering a key to a single input layer. Unifies the keymap's
/// `PipelineResponse` and a canvas hook's `KeyHookOutcome` so the orchestrator
/// can treat every layer the same way.
pub(crate) enum LayerResult<A> {
    /// The layer began (or continued) a multi-key sequence and holds the keys
    /// that follow until it resolves. Other layers may hold the same prefix at
    /// the same time. Carries the status to report.
    Pending(TuiPagesStatus<A>),
    /// The layer fully handled the key; nothing else should see it.
    Handled(TuiPagesOutput<A>),
    /// The layer abandoned an in-flight sequence on this key: the prefix it was
    /// holding has no continuation here. It does not claim the key, so other
    /// layers holding the same prefix still get their turn — but the key was a
    /// sequence continuation, not text, so it must never reach the text
    /// fallback if nobody resolves it.
    Dropped,
    /// The layer declined the key; try the next layer. Carries the typed chord
    /// when the keymap produced one, so the final text fallback can use it, and
    /// whether effects applied by the layer requested shutdown.
    Ignored(Option<KeyChord>, bool),
}

/// Merge one pending layer's hints into the running union, keeping the entry
/// already there when two layers offer the same continuation key.
///
/// Layers are visited in [`layer_order`](TuiPages::layer_order), which puts the
/// global keymap ahead of the canvas in command contexts. So a continuation
/// bound in both places is described by the host's own binding — and dispatches
/// there too, since resolution walks the same order.
fn collect_hints<A>(status: TuiPagesStatus<A>, hints: &mut Vec<InputHint<A>>) {
    let TuiPagesStatus::Waiting(layer_hints) = status else {
        return;
    };
    for hint in layer_hints {
        if hints.iter().any(|existing| existing.key == hint.key) {
            continue;
        }
        hints.push(hint);
    }
}

fn binding_target_registry<A>(actions: InputRegistry<A>) -> InputRegistry<BindingTarget<A>> {
    let mut registry = InputRegistry::empty();
    for map in actions.maps.into_values() {
        for (sequence, action) in map.bindings {
            registry
                .map_mut(map.id.as_str())
                .bind(sequence, BindingTarget::Action(action));
        }
    }
    registry
}

#[derive(Debug, Clone)]
pub struct TuiPages<V, A, Pages = (), Handler = (), O = (), M = (), Hooks = NoCanvasHooks> {
    pub(crate) input: InputPipeline<BindingTarget<A>>,
    pub commands: CommandResolver<A>,
    pub focus: FocusManager<O, M>,
    pub buffer: BufferState<V>,
    pages: Pages,
    handler: Handler,
    fallback_view: V,
    reserve_command_line: bool,
    pub(crate) text_input_mapper: Option<fn(KeyChord) -> Option<A>>,
    pub(crate) key_hooks: Vec<KeyHook>,
    /// Every layer currently holding a partial match for the in-flight
    /// multi-key sequence, in [`layer_order`](Self::layer_order) order. Empty
    /// means the next key is freshly arbitrated.
    ///
    /// A prefix is not owned exclusively. `g` can begin a keymap binding (`g d`)
    /// *and* a canvas motion (`g h`) at the same time, so both layers hold it
    /// and the key that follows decides which one resolves. The layers that lose
    /// are told to abandon their prefix.
    pub(crate) pending_owners: Vec<LayerOwner>,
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
        self.pending_owners.clear();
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
        Pages: PageProvider<V, S, O>,
    {
        let spec = self.current_page_spec(state);
        self.sync_focus_to_spec(spec);
    }

    /// Drop all in-flight input-routing state in one place: partial sequences,
    /// pending action macros, and the [`pending_owners`](Self) set that canvas
    /// hooks and the keymap may hold. Call this whenever the world shifts out
    /// from under pending input — page navigation, buffer switch, or runtime
    /// remapping — so work cannot resume against a different context.
    pub fn reset_input_routing(&mut self) {
        self.clear_input_routing();
    }

    /// The multi-key sequence typed so far, empty when no sequence is pending.
    /// Feed it to a which-key style menu to show what the next key could do.
    pub fn input_prefix(&self) -> &[KeyChord] {
        self.input.tracker.get()
    }

    /// Whether a multi-key sequence is part-way typed and waiting for more
    /// keys. Equivalent to `!self.input_prefix().is_empty()`.
    pub fn input_active(&self) -> bool {
        !self.input_prefix().is_empty()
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
            |target| matches!(target, BindingTarget::Action(bound) if bound == action),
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

    pub fn apply_keybindings_toml(
        &mut self,
        source: &str,
    ) -> Result<RuntimeKeybindingReport<A>, KeybindingConfigError>
    where
        A: Clone + PartialEq + From<NavigationAction>,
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
    pub fn export_keybindings_toml(&self) -> Result<String, KeybindingConfigError>
    where
        A: Clone + PartialEq + From<NavigationAction>,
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
        let action = crate::canvas::CanvasKeyAction::from_name(action_name);
        if matches!(action, crate::canvas::CanvasKeyAction::Unknown(_)) {
            return Err(KeybindingConfigError::CanvasAction {
                action: action_name.to_string(),
            });
        }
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
    fn sync_focus_to_spec(&mut self, spec: PageSpec<O>) {
        let PageSpec {
            focus_targets,
            section_items,
            ..
        } = spec;
        if self.focus.targets() != focus_targets.as_slice() {
            self.focus.register_page(focus_targets);
        }
        self.focus.set_section_items(section_items);
    }

    fn handle_key_inner<S: ?Sized>(
        &mut self,
        key: KeyEvent,
        state: &mut S,
    ) -> TuiPagesResult<TuiPagesOutput<A>, Handler::Error>
    where
        Pages: PageProvider<V, S, O>,
        Handler: TuiActionHandler<V, A, S, O, M>,
        Hooks: HookDispatch<S, V, A, O, M>,
    {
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

        // The orchestrator drives the input layers as an ordered stack: the
        // global keymap (`self.input`) and each canvas hook. A key that any
        // layer can act on now is dispatched there and the walk stops. A key
        // that only *starts* sequences is held by every layer it could belong
        // to — see `pending_owners` — because a prefix like `g` may open a
        // keymap binding and a canvas motion at the same time.
        let order = self.layer_order(focused_hook, page_accepts_text_input);

        let mut quit_requested = false;
        let mut text_chord = None;

        // A sequence in flight offers its continuation to each layer still
        // holding the prefix, in the order they claimed it. The first that can
        // resolve wins; the rest are told to drop what they were holding.
        let mut offered = Vec::new();
        if !self.pending_owners.is_empty() {
            let mut sequence_died = false;
            let owners = std::mem::take(&mut self.pending_owners);
            let mut still_pending = Vec::new();
            let mut hints = Vec::new();

            for (position, owner) in owners.iter().copied().enumerate() {
                offered.push(owner);
                match self.run_layer(
                    owner,
                    key,
                    &ctx,
                    &modes,
                    accepts_text_input,
                    focus_accepts_mapped_text,
                    state,
                )? {
                    LayerResult::Pending(status) => {
                        still_pending.push(owner);
                        collect_hints(status, &mut hints);
                    }
                    LayerResult::Handled(mut output) => {
                        // Everyone else — those that stayed pending above and
                        // those further down that never saw this key — is still
                        // holding a prefix that just lost.
                        self.abandon_sequences(&still_pending, state);
                        self.abandon_sequences(&owners[position + 1..], state);
                        output.quit_requested |= quit_requested;
                        return Ok(output);
                    }
                    LayerResult::Dropped => sequence_died = true,
                    LayerResult::Ignored(chord, layer_quit_requested) => {
                        if chord.is_some() {
                            text_chord = chord;
                        }
                        quit_requested |= layer_quit_requested;
                    }
                }
            }

            if !still_pending.is_empty() {
                self.pending_owners = still_pending;
                return Ok(TuiPagesOutput::new(
                    TuiPagesStatus::Waiting(hints),
                    quit_requested,
                ));
            }

            // Every layer holding the sequence has now dropped it and none
            // resolved. The key was a continuation attempt, so it dies with the
            // sequence: it is neither re-arbitrated as a fresh key nor typed as
            // text. Anything else would let `q x` run the editor's `x` once the
            // host's `q d` failed to match.
            if sequence_died {
                return Ok(TuiPagesOutput::new(
                    TuiPagesStatus::Cancelled,
                    quit_requested,
                ));
            }
        }

        // Fresh arbitration. Layers that only start a sequence accumulate into
        // the pending set rather than short-circuiting, so a shared prefix is
        // held by all of them at once.
        let mut pending = Vec::new();
        let mut hints = Vec::new();
        for owner in order {
            if offered.contains(&owner) {
                continue;
            }
            match self.run_layer(
                owner,
                key,
                &ctx,
                &modes,
                accepts_text_input,
                focus_accepts_mapped_text,
                state,
            )? {
                LayerResult::Pending(status) => {
                    pending.push(owner);
                    collect_hints(status, &mut hints);
                }
                // A layer that can act on this key now beats layers merely
                // waiting to see what follows it. This is the same rule each
                // engine already applies internally — both the keymap pipeline
                // and `CanvasKeyBindings::lookup_action` test for an exact match
                // before testing for a prefix — so a short binding shadows a
                // longer one it prefixes, across layers exactly as within one.
                LayerResult::Handled(mut output) => {
                    self.abandon_sequences(&pending, state);
                    output.quit_requested |= quit_requested;
                    return Ok(output);
                }
                // Unreachable here: a layer only drops a sequence it was
                // already holding, and every such layer was consulted in the
                // continuation phase above.
                LayerResult::Dropped => {}
                LayerResult::Ignored(chord, layer_quit_requested) => {
                    if chord.is_some() {
                        text_chord = chord;
                    }
                    quit_requested |= layer_quit_requested;
                }
            }
        }

        if !pending.is_empty() {
            self.pending_owners = pending;
            return Ok(TuiPagesOutput::new(
                TuiPagesStatus::Waiting(hints),
                quit_requested,
            ));
        }

        // No layer claimed the key: it is plain text for the focused widget.
        let chord = text_chord.unwrap_or_else(|| KeyChord::from_event(&key));
        quit_requested |= self.dispatch_text(chord, state)?;
        Ok(TuiPagesOutput::new(
            TuiPagesStatus::TextHandled,
            quit_requested,
        ))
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
                    }
                }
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

    fn layer_order(
        &self,
        focused_hook: Option<(usize, InputLayerContext)>,
        page_accepts_text_input: bool,
    ) -> Vec<LayerOwner> {
        let mut order = Vec::with_capacity(self.key_hooks.len() + 1);
        let focused_index = focused_hook.map(|(index, _)| index);
        let text_context = page_accepts_text_input
            || matches!(
                focused_hook,
                Some((_, InputLayerContext::Select | InputLayerContext::Text))
            );

        if text_context {
            if let Some(index) = focused_index {
                order.push(LayerOwner::Hook(index));
            } else {
                order.extend((0..self.key_hooks.len()).map(LayerOwner::Hook));
            }
            order.push(LayerOwner::Keymap);
        } else {
            order.push(LayerOwner::Keymap);
            if let Some(index) = focused_index {
                order.push(LayerOwner::Hook(index));
            }
        }

        let remaining = (0..self.key_hooks.len())
            .map(LayerOwner::Hook)
            .filter(|owner| !order.contains(owner))
            .collect::<Vec<_>>();
        order.extend(remaining);
        order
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
    ) -> TuiPagesResult<LayerResult<A>, Handler::Error>
    where
        Handler: TuiActionHandler<V, A, S, O, M>,
        Pages: PageProvider<V, S, O>,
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
                            Ok(LayerResult::Pending(status))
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
                                    InputHint::action(hint.key, target.first_action().clone())
                                }
                                crate::input::HintTarget::Layer(name) => {
                                    InputHint::layer(hint.key, name)
                                }
                            })
                            .collect();
                        Ok(LayerResult::Pending(TuiPagesStatus::Waiting(hints)))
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
        Pages: PageProvider<V, S, O>,
        Handler: TuiActionHandler<V, A, S, O, M>,
        Hooks: HookDispatch<S, V, A, O, M>,
    {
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
        Pages: PageProvider<V, S, O>,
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
        Pages: PageProvider<V, S, O>,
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

    fn current_page_spec<S: ?Sized>(&self, state: &S) -> PageSpec<O>
    where
        Pages: PageProvider<V, S, O>,
    {
        let view = self.current_view();
        let focus = self.focus.current();
        self.pages.page_spec(view, state, focus.as_ref())
    }

    fn dispatch_action<S: ?Sized>(
        &mut self,
        action: A,
        state: &mut S,
    ) -> TuiPagesResult<(ActionRouting, bool, ActionExecution), Handler::Error>
    where
        Pages: PageProvider<V, S, O>,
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
        Pages: PageProvider<V, S, O>,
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
        Pages: PageProvider<V, S, O>,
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
        Pages: PageProvider<V, S, O>,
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
        Pages: PageProvider<V, S, O>,
    {
        let mut quit_requested = false;
        for effect in outcome.effects {
            quit_requested |= self.apply_effect(effect, state);
        }
        quit_requested
    }

    fn switch_buffer<S: ?Sized>(&mut self, forward: bool, state: &S)
    where
        Pages: PageProvider<V, S, O>,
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
        Pages: PageProvider<V, S, O>,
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
        Pages: PageProvider<V, S, O>,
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
        Pages: PageProvider<V, S, O>,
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
        Pages: PageProvider<V, S, O>,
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
        Pages: PageProvider<V, S, O>,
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
        Pages: PageProvider<V, S, O>,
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
        Pages: PageProvider<V, S, O>,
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
        Pages: PageProvider<V, S, O>,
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
        Pages: PageProvider<V, S, O>,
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
        Pages: PageProvider<V, S, O>,
        Handler: TuiActionHandler<V, A, S, O, M>,
    {
        self.submit_command_inner(input, state)
    }
}

#[derive(Debug, Clone)]
pub struct TuiPagesBuilder<V, A, O = (), M = (), Pages = (), Handler = (), Hooks = NoCanvasHooks> {
    pub(crate) initial_view: V,
    pub(crate) fallback_view: Option<V>,
    pub(crate) input_registry: InputRegistry<BindingTarget<A>>,
    pub(crate) command_registry: CommandRegistry<A>,
    pub(crate) input_timeout: SequenceTimeout,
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
            input_timeout: SequenceTimeout::After(std::time::Duration::from_millis(1000)),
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
    /// action type `A`, used to load and export keybindings. When unset, the
    /// crate defaults to [`ActionRegistry::navigation`](crate::keybindings::ActionRegistry::navigation).
    /// Build one from `navigation_bindable_actions()` /
    /// `canvas_bindable_actions()` plus the app's own bindable actions.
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

    pub fn input_timeout_ms(mut self, timeout_ms: u64) -> Self {
        self.input_timeout = timeout_ms.into();
        self
    }

    pub fn input_timeout(mut self, timeout: SequenceTimeout) -> Self {
        self.input_timeout = timeout;
        self
    }

    pub fn command_timeout_ms(mut self, timeout_ms: u64) -> Self {
        self.command_timeout_ms = timeout_ms;
        self
    }

    pub fn pages<NextPages>(
        self,
        pages: NextPages,
    ) -> TuiPagesBuilder<V, A, O, M, NextPages, Handler, Hooks> {
        TuiPagesBuilder {
            initial_view: self.initial_view,
            fallback_view: self.fallback_view,
            input_registry: self.input_registry,
            command_registry: self.command_registry,
            input_timeout: self.input_timeout,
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
        page_fn: PageFn<V, S, O>,
    ) -> TuiPagesBuilder<V, A, O, M, PageFn<V, S, O>, Handler, Hooks> {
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
            input_timeout: self.input_timeout,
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
            input: InputPipeline::new(self.input_registry, self.input_timeout),
            commands: CommandResolver::new(self.command_registry, self.command_timeout_ms),
            focus,
            buffer: BufferState::new(self.initial_view),
            pages: self.pages,
            handler: self.handler,
            fallback_view,
            reserve_command_line: self.reserve_command_line,
            text_input_mapper: self.text_input_mapper,
            key_hooks: self.key_hooks,
            pending_owners: Vec::new(),
            keybinding_store: self.keybinding_store,
            keybinding_report: self.keybinding_report,
            keybinding_inheritances: self.keybinding_inheritances,
            action_registry: self.action_registry.map(|registry| {
                let mut registry = registry.map(BindingTarget::Action);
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
    A: Clone + PartialEq + From<NavigationAction>,
{
    pub fn keybindings_toml(mut self, source: &str) -> Result<Self, KeybindingConfigError> {
        let config = KeybindingConfig::from_toml(source)?;
        self = self.keybindings_config(config)?;
        Ok(self)
    }

    pub fn keybindings_config(
        mut self,
        config: KeybindingConfig,
    ) -> Result<Self, KeybindingConfigError> {
        let mut actions = self
            .action_registry
            .clone()
            .unwrap_or_else(crate::keybindings::ActionRegistry::navigation)
            .map(BindingTarget::Action);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keybindings::NavigationAction;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum View {
        Main,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Action {
        Nav(NavigationAction),
        Unhandled,
    }

    impl From<NavigationAction> for Action {
        fn from(value: NavigationAction) -> Self {
            Self::Nav(value)
        }
    }

    struct Handler;

    impl TuiActionHandler<View, Action, ()> for Handler {
        type Error = std::convert::Infallible;
        type Layer = ();

        fn handle_action(
            &mut self,
            _action: Action,
            _ctx: ActionContext<View>,
            _state: &mut (),
            _runtime: RuntimeContext<'_, Action>,
        ) -> Result<ActionOutcome<View>, Self::Error> {
            Ok(ActionOutcome::none())
        }
    }

    fn page_spec(_view: &View, _state: &(), _focus: Option<&FocusTarget>) -> PageSpec {
        PageSpec::new()
    }

    struct ContinueHandler;

    impl TuiActionHandler<View, Action, (usize, usize)> for ContinueHandler {
        type Error = std::convert::Infallible;
        type Layer = ();

        fn handle_action(
            &mut self,
            _action: Action,
            _ctx: ActionContext<View>,
            state: &mut (usize, usize),
            _runtime: RuntimeContext<'_, Action>,
        ) -> Result<ActionOutcome<View>, Self::Error> {
            state.0 += 1;
            Ok(ActionOutcome::continue_routing())
        }

        fn handle_text(
            &mut self,
            _chord: KeyChord,
            _ctx: ActionContext<View>,
            state: &mut (usize, usize),
            _runtime: RuntimeContext<'_, Action>,
        ) -> Result<ActionOutcome<View>, Self::Error> {
            state.1 += 1;
            Ok(ActionOutcome::none())
        }
    }

    fn stateful_page_spec(
        _view: &View,
        _state: &(usize, usize),
        _focus: Option<&FocusTarget>,
    ) -> PageSpec {
        PageSpec::new()
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum TestActionLayer {
        Choice,
        Page,
        Application,
    }

    struct LayeredHandler;

    impl Default for LayeredHandler {
        fn default() -> Self {
            Self
        }
    }

    impl TuiActionHandler<View, Action, Vec<&'static str>> for LayeredHandler {
        type Error = std::convert::Infallible;
        type Layer = TestActionLayer;

        fn action_layers() -> &'static [Self::Layer] {
            &[
                TestActionLayer::Choice,
                TestActionLayer::Page,
                TestActionLayer::Application,
            ]
        }

        fn begin_action(
            &mut self,
            _action: &Action,
            _ctx: &ActionContext<View>,
            state: &mut Vec<&'static str>,
            _runtime: RuntimeContext<'_, Action>,
        ) -> Result<(), Self::Error> {
            state.push("begin");
            Ok(())
        }

        fn handle_action_layer(
            &mut self,
            layer: Self::Layer,
            action: &Action,
            _ctx: &ActionContext<View>,
            state: &mut Vec<&'static str>,
            _runtime: RuntimeContext<'_, Action>,
        ) -> Result<ActionOutcome<View>, Self::Error> {
            state.push(match layer {
                TestActionLayer::Choice => "choice",
                TestActionLayer::Page => "page",
                TestActionLayer::Application => "application",
            });
            if layer == TestActionLayer::Page && matches!(action, Action::Nav(_)) {
                Ok(ActionOutcome::none())
            } else {
                Ok(ActionOutcome::continue_routing())
            }
        }

        fn handle_action(
            &mut self,
            _action: Action,
            _ctx: ActionContext<View>,
            state: &mut Vec<&'static str>,
            _runtime: RuntimeContext<'_, Action>,
        ) -> Result<ActionOutcome<View>, Self::Error> {
            state.push("default");
            Ok(ActionOutcome::none())
        }
    }

    fn layered_page_spec(
        _view: &View,
        _state: &Vec<&'static str>,
        _focus: Option<&FocusTarget>,
    ) -> PageSpec {
        PageSpec::new()
    }

    #[test]
    fn runtime_traverses_registered_action_layers_and_stops_when_handled() {
        let mut app = TuiPages::<View, Action>::builder(View::Main)
            .page_fn(layered_page_spec)
            .handler(LayeredHandler::default())
            .bind(modes::GLOBAL, "x", Action::Nav(NavigationAction::Quit))
            .build();
        let mut state = Vec::new();

        app.handle_key(
            KeyEvent::new(
                crossterm::event::KeyCode::Char('x'),
                crossterm::event::KeyModifiers::NONE,
            ),
            &mut state,
        )
        .unwrap();

        assert_eq!(state, vec!["begin", "choice", "page"]);
    }

    #[test]
    fn runtime_reaches_the_default_handler_after_all_registered_layers_continue() {
        let mut app = TuiPages::<View, Action>::builder(View::Main)
            .page_fn(layered_page_spec)
            .handler(LayeredHandler::default())
            .bind(modes::GLOBAL, "x", Action::Unhandled)
            .build();
        let mut state = Vec::new();

        app.handle_key(
            KeyEvent::new(
                crossterm::event::KeyCode::Char('x'),
                crossterm::event::KeyModifiers::NONE,
            ),
            &mut state,
        )
        .unwrap();

        assert_eq!(
            state,
            vec!["begin", "choice", "page", "application", "default"]
        );
    }

    #[test]
    fn continued_actions_automatically_reach_the_next_input_layer() {
        let mut app = TuiPages::<View, Action>::builder(View::Main)
            .page_fn(stateful_page_spec)
            .handler(ContinueHandler)
            .bind(modes::GLOBAL, "x", Action::Nav(NavigationAction::Quit))
            .build();
        let mut state = (0, 0);

        let output = app
            .handle_key(
                KeyEvent::new(
                    crossterm::event::KeyCode::Char('x'),
                    crossterm::event::KeyModifiers::NONE,
                ),
                &mut state,
            )
            .unwrap();

        assert_eq!(state, (1, 1));
        assert_eq!(output.status, TuiPagesStatus::TextHandled);
    }

    #[test]
    fn runtime_rebind_keymap_and_reset_restore_defaults() {
        let mut app = TuiPages::<View, Action>::builder(View::Main)
            .page_fn(page_spec)
            .handler(Handler)
            .bind(modes::GLOBAL, "ctrl+c", Action::Nav(NavigationAction::Quit))
            .build();

        let report = app
            .rebind_keymap("global", "ctrl+q", Action::Nav(NavigationAction::Quit))
            .unwrap();
        assert!(report.is_empty());
        let global = app.input.registry.maps.get("global").unwrap();
        assert!(
            global
                .bindings
                .contains_key(&crate::input::try_parse_binding("ctrl+q").unwrap())
        );
        assert!(
            !global
                .bindings
                .contains_key(&crate::input::try_parse_binding("ctrl+c").unwrap())
        );

        app.reset_keybindings_to_defaults();
        let global = app.input.registry.maps.get("global").unwrap();
        assert!(
            global
                .bindings
                .contains_key(&crate::input::try_parse_binding("ctrl+c").unwrap())
        );
        assert!(
            !global
                .bindings
                .contains_key(&crate::input::try_parse_binding("ctrl+q").unwrap())
        );
    }

    #[test]
    fn export_keybindings_toml_round_trips_and_is_idempotent() {
        // Config override (`focus_next = j` in general) + a runtime rebind
        // (`quit = ctrl+q` in global), exported and reloaded into a fresh app.
        let mut app = TuiPages::<View, Action>::builder(View::Main)
            .page_fn(page_spec)
            .handler(Handler)
            .bind(modes::GLOBAL, "ctrl+c", Action::Nav(NavigationAction::Quit))
            .keybindings_toml("[keymap.general]\nfocus_next = [\"j\"]\n")
            .unwrap()
            .build();
        app.rebind_keymap("global", "ctrl+q", Action::Nav(NavigationAction::Quit))
            .unwrap();

        let exported = app.export_keybindings_toml().unwrap();

        let reloaded = TuiPages::<View, Action>::builder(View::Main)
            .page_fn(page_spec)
            .handler(Handler)
            .bind(modes::GLOBAL, "ctrl+c", Action::Nav(NavigationAction::Quit))
            .keybindings_toml(&exported)
            .unwrap()
            .build();

        let general = reloaded.input.registry.maps.get("general").unwrap();
        assert!(
            general
                .bindings
                .contains_key(&crate::input::try_parse_binding("j").unwrap())
        );
        let global = reloaded.input.registry.maps.get("global").unwrap();
        assert!(
            global
                .bindings
                .contains_key(&crate::input::try_parse_binding("ctrl+q").unwrap())
        );

        // Re-exporting the reloaded state yields the identical document.
        assert_eq!(reloaded.export_keybindings_toml().unwrap(), exported);
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum MacroAction {
        Nav(NavigationAction),
        Save,
        Exit,
        Unhandled,
    }

    impl From<NavigationAction> for MacroAction {
        fn from(value: NavigationAction) -> Self {
            Self::Nav(value)
        }
    }

    #[derive(Default)]
    struct MacroState {
        handled: Vec<MacroAction>,
        pending_ticket: Option<ActionTicket>,
        fail_save: bool,
    }

    struct MacroHandler;

    impl TuiActionHandler<View, MacroAction, MacroState> for MacroHandler {
        type Error = std::convert::Infallible;
        type Layer = ();

        fn handle_action(
            &mut self,
            action: MacroAction,
            _ctx: ActionContext<View>,
            state: &mut MacroState,
            runtime: RuntimeContext<'_, MacroAction>,
        ) -> Result<ActionOutcome<View>, Self::Error> {
            state.handled.push(action);
            if action == MacroAction::Unhandled {
                return Ok(ActionOutcome::continue_routing());
            }
            if action == MacroAction::Save {
                let execution = if state.fail_save {
                    ActionExecution::Failed
                } else {
                    state.pending_ticket = Some(runtime.action_ticket);
                    ActionExecution::Pending(runtime.action_ticket)
                };
                return Ok(ActionOutcome::none().with_execution(execution));
            }
            Ok(ActionOutcome::none())
        }
    }

    fn macro_page_spec(
        _view: &View,
        _state: &MacroState,
        _focus: Option<&FocusTarget>,
    ) -> PageSpec {
        PageSpec::new()
    }

    fn macro_app() -> TuiPages<View, MacroAction, PageFn<View, MacroState>, MacroHandler> {
        let registry = crate::keybindings::ActionRegistry::from_entries(vec![
            crate::input::BindableActionInfo::new(MacroAction::Save, "save", "Save"),
            crate::input::BindableActionInfo::new(MacroAction::Exit, "exit", "Exit"),
            crate::input::BindableActionInfo::new(MacroAction::Unhandled, "unhandled", "Unhandled"),
        ]);
        TuiPages::<View, MacroAction>::builder(View::Main)
            .page_fn(macro_page_spec)
            .handler(MacroHandler)
            .action_registry(registry)
            // A builtin default on `x`, which the config below rebinds to the
            // `saveandexit` macro. Mirrors a real app (defaults underneath, user
            // config on top) and makes the keymap emit an override notice whose
            // new action is a macro.
            .bind(modes::GLOBAL, "x", MacroAction::Save)
            .action_macros_toml(
                "[macros]\nsaveandexit = [\"save\", \"exit\"]\nskipandexit = [\"unhandled\", \"exit\"]\n",
            )
            .unwrap()
            .keybindings_toml(
                "[keymap.global]\nsaveandexit = [\"x\"]\nskipandexit = [\"y\"]\n",
            )
            .unwrap()
            .build()
    }

    #[test]
    fn action_macro_waits_for_pending_action_before_continuing() {
        let mut app = macro_app();
        let mut state = MacroState::default();

        app.handle_key(
            KeyEvent::new(
                crossterm::event::KeyCode::Char('x'),
                crossterm::event::KeyModifiers::NONE,
            ),
            &mut state,
        )
        .unwrap();
        assert_eq!(state.handled, vec![MacroAction::Save]);

        let ticket = state.pending_ticket.take().unwrap();
        let result = app.resume_action_macro(ticket, true, &mut state).unwrap();
        assert_eq!(
            result,
            ActionMacroResume::Completed {
                quit_requested: false
            }
        );
        assert_eq!(state.handled, vec![MacroAction::Save, MacroAction::Exit]);
    }

    #[test]
    fn keymap_resolves_a_macro_name_to_its_expanded_target() {
        let app = macro_app();

        let target = app
            .input
            .registry
            .match_action(&parse_binding("x"), &["global"])
            .expect("the configured macro binding resolves");

        match target {
            BindingTarget::Macro(action_macro) => {
                assert_eq!(action_macro.name(), "saveandexit");
                assert_eq!(
                    action_macro.actions().copied().collect::<Vec<_>>(),
                    vec![MacroAction::Save, MacroAction::Exit]
                );
            }
            BindingTarget::Action(action) => {
                panic!("expected a macro target, got the single action {action:?}")
            }
        }
    }

    #[test]
    fn macro_keys_are_looked_up_by_name_not_by_contained_action() {
        let app = macro_app();

        assert_eq!(app.keys_for_macro("saveandexit"), vec!["x".to_string()]);
        assert_eq!(app.key_for_macro("saveandexit").as_deref(), Some("x"));
        assert!(app.keys_for_macro("nonexistent").is_empty());
        // `Save` only runs as part of the macro, so it has no key of its own.
        assert!(app.keys_for(&MacroAction::Save).is_empty());
    }

    #[test]
    fn macro_targets_report_their_name_rather_than_their_expansion() {
        let app = macro_app();
        let target = app
            .input
            .registry
            .match_action(&parse_binding("x"), &["global"])
            .expect("the configured macro binding resolves");

        // Notices format actions with `{:?}`; a macro must not dump its whole
        // expanded action list into every diagnostic line.
        assert_eq!(format!("{target:?}"), "macro \"saveandexit\"");
        assert_eq!(
            format!("{:?}", BindingTarget::Action(MacroAction::Save)),
            "Save"
        );
    }

    /// The whole public reporting path in one go: the keymap produces a notice
    /// whose new action is a macro, the runtime facade hands it out, and the
    /// rendered text names the macro instead of dumping its expansion.
    ///
    /// Asserts the complete message rather than substrings on purpose. The
    /// macro is called `saveandexit` and one of its actions is `Exit`, so a
    /// `contains`-style check could pass or fail for reasons unrelated to the
    /// leak it is meant to catch.
    #[test]
    fn macro_override_notice_reports_the_macro_by_name() {
        let mut app = macro_app();

        let report = app
            .take_keybinding_report()
            .expect("building with a keymap config leaves a report to read");

        assert!(!report.is_empty());
        assert_eq!(report.len(), 1);
        assert_eq!(report.notices().len(), 1);

        let notice = report.notices().next().expect("the report has one notice");
        assert_eq!(
            notice.to_string(),
            "user binding [KeyChord { code: Char('x'), modifiers: KeyModifiers(0x0) }] \
             in mode \"global\" overrides default Save with macro \"saveandexit\"",
        );

        // Printing the whole report yields the same single line.
        assert_eq!(report.to_string(), notice.to_string());
    }

    #[test]
    fn action_macro_exports_through_the_normal_keybinding_store() {
        let app = macro_app();

        let exported = app.export_keybindings_toml().unwrap();

        assert!(exported.contains("saveandexit = [\"x\"]"));
    }

    #[test]
    fn unhandled_action_does_not_discard_remaining_macro_actions() {
        let mut app = macro_app();
        let mut state = MacroState::default();

        app.handle_key(
            KeyEvent::new(
                crossterm::event::KeyCode::Char('y'),
                crossterm::event::KeyModifiers::NONE,
            ),
            &mut state,
        )
        .unwrap();

        assert_eq!(
            state.handled,
            vec![MacroAction::Unhandled, MacroAction::Exit]
        );
    }

    #[test]
    fn failed_pending_action_cancels_remaining_macro_actions() {
        let mut app = macro_app();
        let mut state = MacroState::default();

        app.handle_key(
            KeyEvent::new(
                crossterm::event::KeyCode::Char('x'),
                crossterm::event::KeyModifiers::NONE,
            ),
            &mut state,
        )
        .unwrap();
        let ticket = state.pending_ticket.take().unwrap();
        let result = app.resume_action_macro(ticket, false, &mut state).unwrap();

        assert_eq!(result, ActionMacroResume::Cancelled);
        assert_eq!(state.handled, vec![MacroAction::Save]);
    }

    #[test]
    fn synchronous_action_failure_cancels_remaining_macro_actions() {
        let mut app = macro_app();
        let mut state = MacroState {
            fail_save: true,
            ..MacroState::default()
        };

        app.handle_key(
            KeyEvent::new(
                crossterm::event::KeyCode::Char('x'),
                crossterm::event::KeyModifiers::NONE,
            ),
            &mut state,
        )
        .unwrap();

        assert_eq!(state.handled, vec![MacroAction::Save]);
    }
}
