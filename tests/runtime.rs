// tests/runtime.rs
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tui_pages::{
    ActionContext, ActionOutcome, FocusIntent, FocusTarget, KeyChord, NavigationAction, PageSpec,
    RuntimeContext, TuiActionHandler, TuiEffect, TuiPages, TuiPagesStatus, modes,
    navigation_action_outcome,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum View {
    Home,
    Settings,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Action {
    Next,
    Settings,
    Quit,
    Continue,
    ContinueQuit,
    Nav(NavigationAction),
}

impl From<NavigationAction> for Action {
    fn from(value: NavigationAction) -> Self {
        Action::Nav(value)
    }
}

#[derive(Default)]
struct State {
    handled: Vec<Action>,
    typed: Vec<KeyChord>,
}

#[derive(Clone, Copy)]
struct Handler;

impl TuiActionHandler<View, Action, State> for Handler {
    type Error = std::convert::Infallible;
    type Layer = ();

    fn handle_action(
        &mut self,
        action: Action,
        _ctx: ActionContext<View>,
        state: &mut State,
        _runtime: RuntimeContext<'_, Action>,
    ) -> Result<ActionOutcome<View>, Self::Error> {
        state.handled.push(action.clone());
        Ok(match action {
            Action::Next => ActionOutcome::effect(TuiEffect::Focus(FocusIntent::Next)),
            Action::Settings => ActionOutcome::effect(TuiEffect::Navigate(View::Settings)),
            Action::Quit => ActionOutcome::effect(TuiEffect::Quit),
            Action::Continue => ActionOutcome::continue_routing(),
            Action::ContinueQuit => {
                let mut outcome = ActionOutcome::continue_routing();
                outcome.push(TuiEffect::Quit);
                outcome
            }
            Action::Nav(nav) => navigation_action_outcome(nav),
        })
    }

    fn handle_text(
        &mut self,
        chord: KeyChord,
        _ctx: ActionContext<View>,
        state: &mut State,
        _runtime: RuntimeContext<'_, Action>,
    ) -> Result<ActionOutcome<View>, Self::Error> {
        state.typed.push(chord);
        Ok(ActionOutcome::none())
    }
}

#[test]
fn runtime_remap_navigation_preset_toml_changes_live_keymap_and_resets_sequence() {
    let pages = |_view: &View, _state: &State, _focus: Option<&FocusTarget>| {
        PageSpec::new()
            .focus_targets(vec![FocusTarget::Button(0)])
            .modes(vec![modes::GENERAL, modes::GLOBAL])
    };

    let mut tui = TuiPages::<View, Action>::builder(View::Home)
        .pages(pages)
        .handler(Handler)
        .helix_navigation_defaults()
        .build();
    let mut state = State::default();
    tui.refresh_page(&state);

    let output = tui.handle_key(key(KeyCode::Char('g')), &mut state).unwrap();
    assert!(matches!(output.status, TuiPagesStatus::Waiting(_)));
    assert!(tui.input_active());

    let remap = r#"
[general]
mode = "general"
next_buffer = ["n"]
"#;
    tui.remap_navigation_preset_toml(remap).unwrap();
    assert!(!tui.input_active());

    let output = tui.handle_key(key(KeyCode::Char('n')), &mut state).unwrap();
    assert_eq!(output.status, TuiPagesStatus::ActionHandled);
    assert_eq!(
        state.handled,
        vec![Action::Nav(NavigationAction::NextBuffer)]
    );
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::empty())
}

fn map_text_to_next(_chord: KeyChord) -> Option<Action> {
    Some(Action::Next)
}

#[test]
fn runtime_maps_user_actions_to_library_effects() {
    let pages = |view: &View, _state: &State, _focus: Option<&FocusTarget>| match view {
        View::Home => PageSpec::new()
            .focus_targets(vec![FocusTarget::Button(0), FocusTarget::Button(1)])
            .modes(vec![modes::GENERAL, modes::GLOBAL]),
        View::Settings => PageSpec::new()
            .focus_targets(vec![FocusTarget::Button(0)])
            .modes(vec![modes::GENERAL, modes::GLOBAL]),
    };

    let mut tui = TuiPages::<View, Action>::builder(View::Home)
        .pages(pages)
        .handler(Handler)
        .bind(modes::GENERAL, "tab", Action::Next)
        .bind(modes::GENERAL, "s", Action::Settings)
        .command("Quit", ["q", "quit"], Action::Quit)
        .build();

    let mut state = State::default();
    tui.refresh_page(&state);
    assert_eq!(tui.focus.current(), Some(FocusTarget::Button(0)));

    let output = tui.handle_key(key(KeyCode::Tab), &mut state).unwrap();
    assert_eq!(output.status, TuiPagesStatus::ActionHandled);
    assert_eq!(tui.focus.current(), Some(FocusTarget::Button(1)));

    tui.handle_key(key(KeyCode::Char('s')), &mut state).unwrap();
    assert_eq!(tui.current_view(), &View::Settings);
    assert_eq!(tui.focus.current(), Some(FocusTarget::Button(0)));

    let output = tui.submit_command("q", &mut state).unwrap();
    assert!(output.quit_requested);
    assert_eq!(
        state.handled,
        vec![Action::Next, Action::Settings, Action::Quit]
    );
}

#[test]
fn continued_actions_preserve_quit_requests_across_input_layers() {
    let pages = |_view: &View, _state: &State, _focus: Option<&FocusTarget>| PageSpec::new();
    let mut tui = TuiPages::<View, Action>::builder(View::Home)
        .pages(pages)
        .handler(Handler)
        .bind(modes::GLOBAL, "x", Action::ContinueQuit)
        .build();
    let mut state = State::default();

    let output = tui.handle_key(key(KeyCode::Char('x')), &mut state).unwrap();

    assert_eq!(state.handled, vec![Action::ContinueQuit]);
    assert_eq!(
        state.typed,
        vec![KeyChord::new(KeyCode::Char('x'), KeyModifiers::empty())]
    );
    assert_eq!(output.status, TuiPagesStatus::TextHandled);
    assert!(output.quit_requested);
}

#[test]
fn continued_sequence_action_is_not_reprocessed_by_its_keymap() {
    let pages = |_view: &View, _state: &State, _focus: Option<&FocusTarget>| PageSpec::new();
    let mut tui = TuiPages::<View, Action>::builder(View::Home)
        .pages(pages)
        .handler(Handler)
        .bind(modes::GLOBAL, "g x", Action::Continue)
        .bind(modes::GLOBAL, "x", Action::Quit)
        .build();
    let mut state = State::default();

    let pending = tui.handle_key(key(KeyCode::Char('g')), &mut state).unwrap();
    assert!(matches!(pending.status, TuiPagesStatus::Waiting(_)));

    let output = tui.handle_key(key(KeyCode::Char('x')), &mut state).unwrap();

    assert_eq!(state.handled, vec![Action::Continue]);
    assert_eq!(
        state.typed,
        vec![KeyChord::new(KeyCode::Char('x'), KeyModifiers::empty())]
    );
    assert_eq!(output.status, TuiPagesStatus::TextHandled);
}

#[test]
fn text_mapper_does_not_hijack_non_canvas_text_targets() {
    let pages = |_view: &View, _state: &State, _focus: Option<&FocusTarget>| {
        PageSpec::new()
            .focus_targets(vec![FocusTarget::Overlay(())])
            .modes(vec![modes::INSERT, modes::GLOBAL])
            .accepts_text_input(true)
    };

    let mut tui = TuiPages::<View, Action>::builder(View::Home)
        .pages(pages)
        .handler(Handler)
        .text_input_mapper(map_text_to_next)
        .build();
    let mut state = State::default();
    tui.refresh_page(&state);

    let output = tui
        .handle_key(
            KeyEvent::new(KeyCode::Char('A'), KeyModifiers::SHIFT),
            &mut state,
        )
        .unwrap();

    assert_eq!(output.status, TuiPagesStatus::TextHandled);
    assert!(state.handled.is_empty());
    assert_eq!(
        state.typed,
        vec![KeyChord::new(KeyCode::Char('A'), KeyModifiers::SHIFT)]
    );
}

#[cfg(feature = "command-line")]
#[test]
fn command_line_reservation_splits_bottom_row_from_page_area() {
    use ratatui::layout::Rect;

    let pages = |_view: &View, _state: &State, _focus: Option<&FocusTarget>| -> PageSpec {
        PageSpec::new()
    };

    let tui = TuiPages::<View, Action>::builder(View::Home)
        .pages(pages)
        .handler(Handler)
        .reserve_command_line(true)
        .build();

    let areas = tui.render_areas(Rect::new(0, 0, 80, 24));

    assert_eq!(areas.page, Rect::new(0, 0, 80, 23));
    assert_eq!(areas.command_line, Some(Rect::new(0, 23, 80, 1)));
}

#[cfg(feature = "command-line")]
#[test]
fn command_line_reservation_gives_command_line_priority_on_tiny_area() {
    use ratatui::layout::Rect;

    let pages = |_view: &View, _state: &State, _focus: Option<&FocusTarget>| -> PageSpec {
        PageSpec::new()
    };

    let tui = TuiPages::<View, Action>::builder(View::Home)
        .pages(pages)
        .handler(Handler)
        .reserve_command_line(true)
        .build();

    let areas = tui.render_areas(Rect::new(0, 0, 80, 1));

    assert_eq!(areas.page, Rect::new(0, 0, 80, 0));
    assert_eq!(areas.command_line, Some(Rect::new(0, 0, 80, 1)));
}

#[cfg(feature = "command-line")]
#[test]
fn command_line_area_is_absent_when_not_reserved() {
    use ratatui::layout::Rect;

    let pages = |_view: &View, _state: &State, _focus: Option<&FocusTarget>| -> PageSpec {
        PageSpec::new()
    };

    let tui = TuiPages::<View, Action>::builder(View::Home)
        .pages(pages)
        .handler(Handler)
        .reserve_command_line(false)
        .build();

    let areas = tui.render_areas(Rect::new(0, 0, 80, 24));

    assert_eq!(areas.page, Rect::new(0, 0, 80, 24));
    assert_eq!(areas.command_line, None);
}

// --- Semantic action-layer routing invariants. ---
//
// The runtime owns traversal: it offers each dispatched action to the
// registered layers in order, stops on Handled, and only reaches the default
// handler after every registered layer returned Continue.

#[derive(Debug, Clone, PartialEq, Eq)]
enum LayerAction {
    Nav(NavigationAction),
    Unhandled,
}

#[derive(Default)]
struct TraceState {
    trace: Vec<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layer {
    Choice,
    Page,
    Application,
}

struct LayeredHandler {
    none_first: bool,
}

impl LayeredHandler {
    fn new(none_first: bool) -> Self {
        Self { none_first }
    }
}

impl TuiActionHandler<View, LayerAction, TraceState> for LayeredHandler {
    type Error = std::convert::Infallible;
    type Layer = Layer;

    fn action_layers() -> &'static [Self::Layer] {
        &[Layer::Choice, Layer::Page, Layer::Application]
    }

    fn begin_action(
        &mut self,
        _action: &LayerAction,
        _ctx: &ActionContext<View>,
        state: &mut TraceState,
        _runtime: RuntimeContext<'_, LayerAction>,
    ) -> Result<(), Self::Error> {
        state.trace.push("begin");
        Ok(())
    }

    fn handle_action_layer(
        &mut self,
        layer: Self::Layer,
        action: &LayerAction,
        _ctx: &ActionContext<View>,
        state: &mut TraceState,
        _runtime: RuntimeContext<'_, LayerAction>,
    ) -> Result<ActionOutcome<View>, Self::Error> {
        state.trace.push(match layer {
            Layer::Choice => "choice",
            Layer::Page => "page",
            Layer::Application => "application",
        });
        if self.none_first && layer == Layer::Choice {
            // Handled with no effect: bubbling must stop here.
            return Ok(ActionOutcome::none());
        }
        if layer == Layer::Page && matches!(action, LayerAction::Nav(_)) {
            return Ok(ActionOutcome::none());
        }
        Ok(ActionOutcome::continue_routing())
    }

    fn handle_action(
        &mut self,
        _action: LayerAction,
        _ctx: ActionContext<View>,
        state: &mut TraceState,
        _runtime: RuntimeContext<'_, LayerAction>,
    ) -> Result<ActionOutcome<View>, Self::Error> {
        state.trace.push("default");
        Ok(ActionOutcome::none())
    }
}

/// A handler that registers zero layers and therefore relies on the legacy
/// `handle_action` path unchanged.
struct LegacyHandler;

impl TuiActionHandler<View, LayerAction, TraceState> for LegacyHandler {
    type Error = std::convert::Infallible;
    type Layer = ();

    fn handle_action(
        &mut self,
        _action: LayerAction,
        _ctx: ActionContext<View>,
        state: &mut TraceState,
        _runtime: RuntimeContext<'_, LayerAction>,
    ) -> Result<ActionOutcome<View>, Self::Error> {
        state.trace.push("legacy-handle-action");
        Ok(ActionOutcome::none())
    }

    fn handle_text(
        &mut self,
        _chord: KeyChord,
        _ctx: ActionContext<View>,
        state: &mut TraceState,
        _runtime: RuntimeContext<'_, LayerAction>,
    ) -> Result<ActionOutcome<View>, Self::Error> {
        state.trace.push("legacy-handle-text");
        Ok(ActionOutcome::none())
    }
}

fn layered_page_spec(
    _view: &View,
    _state: &TraceState,
    _focus: Option<&FocusTarget>,
) -> PageSpec {
    PageSpec::new()
}

#[test]
fn registered_layers_run_in_declared_order_and_handled_stops_bubbling() {
    let mut tui = TuiPages::<View, LayerAction>::builder(View::Home)
        .page_fn(layered_page_spec)
        .handler(LayeredHandler::new(false))
        .bind(modes::GLOBAL, "x", LayerAction::Nav(NavigationAction::Quit))
        .build();
    let mut state = TraceState::default();

    let output = tui
        .handle_key(key(KeyCode::Char('x')), &mut state)
        .unwrap();

    // Choice continues, Page handles: the later layer and the default handler
    // must never run, and `begin_action` ran exactly once.
    assert_eq!(state.trace, vec!["begin", "choice", "page"]);
    assert_eq!(output.status, TuiPagesStatus::ActionHandled);
}

#[test]
fn all_layers_continuing_reaches_the_default_handler_exactly_once() {
    let mut tui = TuiPages::<View, LayerAction>::builder(View::Home)
        .page_fn(layered_page_spec)
        .handler(LayeredHandler::new(false))
        .bind(modes::GLOBAL, "x", LayerAction::Unhandled)
        .build();
    let mut state = TraceState::default();

    let output = tui
        .handle_key(key(KeyCode::Char('x')), &mut state)
        .unwrap();

    assert_eq!(
        state.trace,
        vec!["begin", "choice", "page", "application", "default"]
    );
    assert_eq!(output.status, TuiPagesStatus::ActionHandled);
}

#[test]
fn none_outcome_is_handled_and_stops_bubbling_without_effects() {
    let mut tui = TuiPages::<View, LayerAction>::builder(View::Home)
        .page_fn(layered_page_spec)
        .handler(LayeredHandler::new(true))
        .bind(modes::GLOBAL, "x", LayerAction::Unhandled)
        .build();
    let mut state = TraceState::default();

    let output = tui
        .handle_key(key(KeyCode::Char('x')), &mut state)
        .unwrap();

    // `none()` is handled even though no effect was produced: neither the
    // remaining layers nor the default handler are consulted.
    assert_eq!(state.trace, vec!["begin", "choice"]);
    assert_eq!(output.status, TuiPagesStatus::ActionHandled);
}

#[test]
fn legacy_zero_layer_handler_runs_handle_action_exactly_as_before() {
    let mut tui = TuiPages::<View, LayerAction>::builder(View::Home)
        .page_fn(layered_page_spec)
        .handler(LegacyHandler)
        .bind(modes::GLOBAL, "x", LayerAction::Unhandled)
        .build();
    let mut state = TraceState::default();

    let output = tui
        .handle_key(key(KeyCode::Char('x')), &mut state)
        .unwrap();

    // Zero registered layers means no begin_action / handle_action_layer calls
    // at all; the legacy handle_action path runs unchanged and its `none()`
    // result is treated as handled.
    assert_eq!(state.trace, vec!["legacy-handle-action"]);
    assert_eq!(output.status, TuiPagesStatus::ActionHandled);
}
