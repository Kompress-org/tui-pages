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

impl TuiActionHandler<View, Action, State, usize> for Handler {
    type Error = std::convert::Infallible;
    type Layer = ();

    fn handle_action(
        &mut self,
        action: Action,
        _ctx: ActionContext<View, usize>,
        state: &mut State,
        _runtime: RuntimeContext<'_, Action, usize>,
    ) -> Result<ActionOutcome<View, usize>, Self::Error> {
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
        _ctx: ActionContext<View, usize>,
        state: &mut State,
        _runtime: RuntimeContext<'_, Action, usize>,
    ) -> Result<ActionOutcome<View, usize>, Self::Error> {
        state.typed.push(chord);
        Ok(ActionOutcome::none())
    }
}

#[test]
fn runtime_remap_navigation_preset_toml_changes_live_keymap_and_resets_sequence() {
    let pages = |_view: &View, _state: &State, _focus: Option<&FocusTarget<usize>>| {
        PageSpec::new()
            .focus_targets(vec![FocusTarget::Button(0)])
            .modes(vec![modes::GENERAL, modes::GLOBAL])
    };

    let mut tui = TuiPages::<View, Action, (), (), usize>::builder(View::Home)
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
    assert!(state.handled.is_empty());
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::empty())
}

fn map_text_to_next(_chord: KeyChord) -> Option<Action> {
    Some(Action::Next)
}

#[test]
fn runtime_maps_user_actions_to_library_effects() {
    let pages = |view: &View, _state: &State, _focus: Option<&FocusTarget<usize>>| match view {
        View::Home => PageSpec::new()
            .focus_targets(vec![FocusTarget::Button(0), FocusTarget::Button(1)])
            .modes(vec![modes::GENERAL, modes::GLOBAL]),
        View::Settings => PageSpec::new()
            .focus_targets(vec![FocusTarget::Button(0)])
            .modes(vec![modes::GENERAL, modes::GLOBAL]),
    };

    let mut tui = TuiPages::<View, Action, (), (), usize>::builder(View::Home)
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
    let pages = |_view: &View, _state: &State, _focus: Option<&FocusTarget<usize>>| PageSpec::new();
    let mut tui = TuiPages::<View, Action, (), (), usize>::builder(View::Home)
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
    let pages = |_view: &View, _state: &State, _focus: Option<&FocusTarget<usize>>| PageSpec::new();
    let mut tui = TuiPages::<View, Action, (), (), usize>::builder(View::Home)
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
    let pages = |_view: &View, _state: &State, _focus: Option<&FocusTarget<usize>>| {
        PageSpec::new()
            .focus_targets(vec![FocusTarget::Overlay(())])
            .modes(vec![modes::INSERT, modes::GLOBAL])
            .accepts_text_input(true)
    };

    let mut tui = TuiPages::<View, Action, (), (), usize>::builder(View::Home)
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

    let pages = |_view: &View, _state: &State, _focus: Option<&FocusTarget<usize>>| -> PageSpec<Action, usize> {
        PageSpec::new()
    };

    let tui = TuiPages::<View, Action, (), (), usize>::builder(View::Home)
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

    let pages = |_view: &View, _state: &State, _focus: Option<&FocusTarget<usize>>| -> PageSpec<Action, usize> {
        PageSpec::new()
    };

    let tui = TuiPages::<View, Action, (), (), usize>::builder(View::Home)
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

    let pages = |_view: &View, _state: &State, _focus: Option<&FocusTarget<usize>>| -> PageSpec<Action, usize> {
        PageSpec::new()
    };

    let tui = TuiPages::<View, Action, (), (), usize>::builder(View::Home)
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

impl TuiActionHandler<View, LayerAction, TraceState, usize> for LayeredHandler {
    type Error = std::convert::Infallible;
    type Layer = Layer;

    fn action_layers() -> &'static [Self::Layer] {
        &[Layer::Choice, Layer::Page, Layer::Application]
    }

    fn begin_action(
        &mut self,
        _action: &LayerAction,
        _ctx: &ActionContext<View, usize>,
        state: &mut TraceState,
        _runtime: RuntimeContext<'_, LayerAction, usize>,
    ) -> Result<(), Self::Error> {
        state.trace.push("begin");
        Ok(())
    }

    fn handle_action_layer(
        &mut self,
        layer: Self::Layer,
        action: &LayerAction,
        _ctx: &ActionContext<View, usize>,
        state: &mut TraceState,
        _runtime: RuntimeContext<'_, LayerAction, usize>,
    ) -> Result<ActionOutcome<View, usize>, Self::Error> {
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
        _ctx: ActionContext<View, usize>,
        state: &mut TraceState,
        _runtime: RuntimeContext<'_, LayerAction, usize>,
    ) -> Result<ActionOutcome<View, usize>, Self::Error> {
        state.trace.push("default");
        Ok(ActionOutcome::none())
    }
}

/// A handler that registers zero layers and therefore relies on the legacy
/// `handle_action` path unchanged.
struct LegacyHandler;

impl TuiActionHandler<View, LayerAction, TraceState, usize> for LegacyHandler {
    type Error = std::convert::Infallible;
    type Layer = ();

    fn handle_action(
        &mut self,
        _action: LayerAction,
        _ctx: ActionContext<View, usize>,
        state: &mut TraceState,
        _runtime: RuntimeContext<'_, LayerAction, usize>,
    ) -> Result<ActionOutcome<View, usize>, Self::Error> {
        state.trace.push("legacy-handle-action");
        Ok(ActionOutcome::none())
    }

    fn handle_text(
        &mut self,
        _chord: KeyChord,
        _ctx: ActionContext<View, usize>,
        state: &mut TraceState,
        _runtime: RuntimeContext<'_, LayerAction, usize>,
    ) -> Result<ActionOutcome<View, usize>, Self::Error> {
        state.trace.push("legacy-handle-text");
        Ok(ActionOutcome::none())
    }
}

fn layered_page_spec(_view: &View, _state: &TraceState, _focus: Option<&FocusTarget<usize>>) -> PageSpec<LayerAction, usize> {
    PageSpec::new()
}

#[test]
fn registered_layers_run_in_declared_order_and_handled_stops_bubbling() {
    let mut tui = TuiPages::<View, LayerAction, (), (), usize>::builder(View::Home)
        .page_fn(layered_page_spec)
        .handler(LayeredHandler::new(false))
        .bind(modes::GLOBAL, "x", LayerAction::Nav(NavigationAction::Quit))
        .build();
    let mut state = TraceState::default();

    let output = tui.handle_key(key(KeyCode::Char('x')), &mut state).unwrap();

    // Choice continues, Page handles: the later layer and the default handler
    // must never run, and `begin_action` ran exactly once.
    assert_eq!(state.trace, vec!["begin", "choice", "page"]);
    assert_eq!(output.status, TuiPagesStatus::ActionHandled);
}

#[test]
fn all_layers_continuing_reaches_the_default_handler_exactly_once() {
    let mut tui = TuiPages::<View, LayerAction, (), (), usize>::builder(View::Home)
        .page_fn(layered_page_spec)
        .handler(LayeredHandler::new(false))
        .bind(modes::GLOBAL, "x", LayerAction::Unhandled)
        .build();
    let mut state = TraceState::default();

    let output = tui.handle_key(key(KeyCode::Char('x')), &mut state).unwrap();

    assert_eq!(
        state.trace,
        vec!["begin", "choice", "page", "application", "default"]
    );
    assert_eq!(output.status, TuiPagesStatus::ActionHandled);
}

#[test]
fn none_outcome_is_handled_and_stops_bubbling_without_effects() {
    let mut tui = TuiPages::<View, LayerAction, (), (), usize>::builder(View::Home)
        .page_fn(layered_page_spec)
        .handler(LayeredHandler::new(true))
        .bind(modes::GLOBAL, "x", LayerAction::Unhandled)
        .build();
    let mut state = TraceState::default();

    let output = tui.handle_key(key(KeyCode::Char('x')), &mut state).unwrap();

    // `none()` is handled even though no effect was produced: neither the
    // remaining layers nor the default handler are consulted.
    assert_eq!(state.trace, vec!["begin", "choice"]);
    assert_eq!(output.status, TuiPagesStatus::ActionHandled);
}

#[test]
fn legacy_zero_layer_handler_runs_handle_action_exactly_as_before() {
    let mut tui = TuiPages::<View, LayerAction, (), (), usize>::builder(View::Home)
        .page_fn(layered_page_spec)
        .handler(LegacyHandler)
        .bind(modes::GLOBAL, "x", LayerAction::Unhandled)
        .build();
    let mut state = TraceState::default();

    let output = tui.handle_key(key(KeyCode::Char('x')), &mut state).unwrap();

    // Zero registered layers means no begin_action / handle_action_layer calls
    // at all; the legacy handle_action path runs unchanged and its `none()`
    // result is treated as handled.
    assert_eq!(state.trace, vec!["legacy-handle-action"]);
    assert_eq!(output.status, TuiPagesStatus::ActionHandled);
}

mod automatic_navigation {
    use super::*;
    use tui_pages::{BuiltinNavigationPreset, PageFocusBuilder, TuiApp};

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum AppAction {
        Activate,
        Veto,
        Pass,
        Fail,
    }

    #[derive(Default)]
    struct AppState {
        actions: Vec<AppAction>,
    }

    struct AppHandler;

    impl TuiActionHandler<View, AppAction, AppState, usize> for AppHandler {
        type Error = &'static str;
        type Layer = ();

        fn handle_action(
            &mut self,
            action: AppAction,
            _ctx: ActionContext<View, usize>,
            state: &mut AppState,
            _runtime: RuntimeContext<'_, AppAction, usize>,
        ) -> Result<ActionOutcome<View, usize>, Self::Error> {
            state.actions.push(action.clone());
            match action {
                AppAction::Activate => Ok(ActionOutcome::effect(TuiEffect::Navigate(View::Settings))),
                AppAction::Veto => Ok(ActionOutcome::none()),
                AppAction::Pass => Ok(ActionOutcome::continue_routing()),
                AppAction::Fail => Err("navigation rejected"),
            }
        }
    }

    fn pages(_view: &View, _state: &AppState, _focus: Option<&FocusTarget<usize>>) -> PageSpec<AppAction, usize> {
        PageSpec::new().focus(PageFocusBuilder::new().button(0).button(1))
    }

    type App = TuiApp<View, AppAction, AppState, AppHandler, usize>;

    fn send_navigation(app: &mut App, state: &mut AppState, action: NavigationAction) -> bool {
        let binding = app.key_for_navigation(action).expect("preset supplies the binding");
        let mut quit = false;
        for chord in tui_pages::try_parse_binding(&binding).unwrap() {
            quit |= app.handle_key(KeyEvent::new(chord.code, chord.modifiers), state)
                .unwrap().quit_requested;
        }
        quit
    }

    #[test]
    fn navigation_only_apps_need_no_handler() {
        let mut app = TuiPages::<View, std::convert::Infallible, (), (), usize>::builder(View::Home)
            .pages(|_: &View, _: &(), _: Option<&FocusTarget<usize>>| {
                PageSpec::new().focus(PageFocusBuilder::new().button(0).button(1))
            })
            .vim_defaults()
            .build();
        app.handle_key(key(KeyCode::Tab), &mut ()).unwrap();
        assert_eq!(app.focus.current(), Some(FocusTarget::Button(1)));
        assert!(app.handle_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL), &mut ())
            .unwrap().quit_requested);
    }

    #[test]
    fn presets_handle_focus_and_quit_without_application_navigation_actions() {
        for preset in [BuiltinNavigationPreset::Vim, BuiltinNavigationPreset::Emacs, BuiltinNavigationPreset::Helix] {
            let mut app: App = TuiPages::builder(View::Home)
                .page_fn(pages)
                .handler(AppHandler)
                .builtin_navigation_defaults(preset)
                .build();
            let mut state = AppState::default();
            app.refresh_page(&state);
            assert!(!send_navigation(&mut app, &mut state, NavigationAction::FocusNext));
            assert_eq!(app.focus.current(), Some(FocusTarget::Button(1)));
            assert!(!send_navigation(&mut app, &mut state, NavigationAction::FocusPrev));
            assert_eq!(app.focus.current(), Some(FocusTarget::Button(0)));
            assert!(send_navigation(&mut app, &mut state, NavigationAction::Quit));
            assert!(state.actions.is_empty());
        }
    }

    #[test]
    fn workspace_navigation_uses_runtime_effects() {
        let mut app: App = TuiPages::builder(View::Home)
            .page_fn(pages)
            .handler(AppHandler)
            .vim_navigation_defaults()
            .build();
        let mut state = AppState::default();
        app.apply_effect(TuiEffect::Navigate(View::Settings), &state);
        send_navigation(&mut app, &mut state, NavigationAction::PrevBuffer);
        assert_eq!(app.current_view(), &View::Home);
        send_navigation(&mut app, &mut state, NavigationAction::NextBuffer);
        assert_eq!(app.current_view(), &View::Settings);
        send_navigation(&mut app, &mut state, NavigationAction::SplitVertical);
        assert_eq!(app.buffer.panes().len(), 2);
        send_navigation(&mut app, &mut state, NavigationAction::ClosePane);
        assert_eq!(app.buffer.panes().len(), 1);
        send_navigation(&mut app, &mut state, NavigationAction::CloseBuffer);
        assert_eq!(app.current_view(), &View::Home);
        assert!(state.actions.is_empty());
    }

    #[test]
    fn activation_enters_sections_without_an_override() {
        let mut app = TuiPages::<View, AppAction, (), (), usize>::builder(View::Home)
            .pages(|_: &View, _: &AppState, _: Option<&FocusTarget<usize>>| {
                PageSpec::new().focus(PageFocusBuilder::new().section_with_items(0, 2))
            })
            .handler(AppHandler)
            .vim_defaults()
            .build();
        let mut state = AppState::default();
        app.handle_key(key(KeyCode::Enter), &mut state).unwrap();
        assert_eq!(app.focus.current(), Some(FocusTarget::SectionItem { section: 0, item: 0 }));
        app.handle_key(key(KeyCode::Esc), &mut state).unwrap();
        assert_eq!(app.focus.current(), Some(FocusTarget::Section(0)));
        assert!(state.actions.is_empty());
    }

    #[test]
    fn activation_override_follows_config_and_runtime_remaps() {
        let mut app: App = TuiPages::builder(View::Home)
            .on_navigation(NavigationAction::Activate, AppAction::Activate)
            .page_fn(pages)
            .handler(AppHandler)
            .vim_defaults()
            .action_registry(tui_pages::ActionRegistry::from_entries(vec![
                tui_pages::BindableActionInfo::new(AppAction::Activate, "open_settings", "Open settings"),
            ]))
            .keybindings_toml("[keymap.general]\nactivate = [\"g a\"]")
            .unwrap()
            .build();
        let mut state = AppState::default();
        let waiting = app.handle_key(key(KeyCode::Char('g')), &mut state).unwrap();
        let TuiPagesStatus::Waiting(hints) = waiting.status else { panic!("expected activation hint") };
        assert!(hints.iter().any(|hint| hint.action.action() == Some(&AppAction::Activate)));
        app.handle_key(key(KeyCode::Char('a')), &mut state).unwrap();
        assert_eq!(app.current_view(), &View::Settings);
        assert_eq!(state.actions, vec![AppAction::Activate]);
        assert_eq!(app.key_for(&AppAction::Activate), app.key_for_navigation(NavigationAction::Activate));

        app.remap_navigation_preset_toml("[general]\nmode = \"general\"\nactivate = [\"space\"]").unwrap();
        app.apply_effect(TuiEffect::Navigate(View::Home), &state);
        app.handle_key(key(KeyCode::Char(' ')), &mut state).unwrap();
        assert_eq!(app.current_view(), &View::Settings);
        assert_eq!(state.actions.len(), 2);
    }

    #[test]
    fn navigation_overrides_can_veto_continue_or_fail() {
        for (action, expected_quit) in [(AppAction::Veto, false), (AppAction::Pass, true)] {
            let mut app: App = TuiPages::builder(View::Home)
                .page_fn(pages)
                .handler(AppHandler)
                .vim_defaults()
                .on_navigation(NavigationAction::Quit, action.clone())
                .build();
            let mut state = AppState::default();
            assert_eq!(send_navigation(&mut app, &mut state, NavigationAction::Quit), expected_quit);
            assert_eq!(state.actions, vec![action]);
        }
        let mut app: App = TuiPages::builder(View::Home)
            .page_fn(pages)
            .handler(AppHandler)
            .vim_defaults()
            .on_navigation(NavigationAction::Quit, AppAction::Fail)
            .build();
        assert_eq!(
            app.handle_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL), &mut AppState::default()),
            Err(tui_pages::TuiPagesError::Handler("navigation rejected")),
        );
    }

    #[test]
    fn navigation_config_round_trips_without_an_application_registry() {
        let mut app: App = TuiPages::builder(View::Home)
            .page_fn(pages)
            .handler(AppHandler)
            .emacs_defaults()
            .build();
        let mut state = AppState::default();
        let waiting = app.handle_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::CONTROL), &mut state).unwrap();
        let TuiPagesStatus::Waiting(hints) = waiting.status else { panic!("expected navigation hints") };
        assert!(hints.iter().any(|hint| hint.action.layer_action() == Some("quit")));
        app.apply_keybindings_toml("[keymap.global]\nquit = [\"ctrl+q\"]").unwrap();
        assert!(!app.input_active());
        let exported = app.export_keybindings_toml().unwrap();
        app.apply_keybindings_toml(&exported).unwrap();
        assert_eq!(app.keys_for_navigation(NavigationAction::Quit), vec!["Ctrl+q".to_string()]);
        assert!(send_navigation(&mut app, &mut state, NavigationAction::Quit));
        assert!(state.actions.is_empty());
    }
}

mod declarative_controls {
    use super::{key, View};
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use tui_pages::prelude::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Control {
        Save,
        Cancel,
        Row(u64),
        Palette,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Action {
        Save,
        Cancel,
        Remove(u64),
        Intercept,
        Fail,
    }

    #[derive(Default)]
    struct State {
        saved: usize,
        called: Vec<Action>,
        records: Vec<u64>,
        reversed: bool,
        consume_activation: bool,
        block_actions: bool,
        layer_calls: usize,
    }

    struct Handler;

    impl TuiActionHandler<View, Action, State, Control> for Handler {
        type Error = &'static str;
        type Layer = ();

        fn action_layers() -> &'static [()] {
            &[()]
        }

        fn handle_action_layer(
            &mut self,
            _layer: (),
            _action: &Action,
            _ctx: &ActionContext<View, Control>,
            state: &mut State,
            _runtime: RuntimeContext<'_, Action, Control>,
        ) -> Result<ActionOutcome<View, Control>, Self::Error> {
            state.layer_calls += 1;
            Ok(if state.block_actions {
                ActionOutcome::none()
            } else {
                ActionOutcome::continue_routing()
            })
        }

        fn handle_action(
            &mut self,
            action: Action,
            _ctx: ActionContext<View, Control>,
            state: &mut State,
            _runtime: RuntimeContext<'_, Action, Control>,
        ) -> Result<ActionOutcome<View, Control>, Self::Error> {
            state.called.push(action.clone());
            Ok(match action {
                Action::Save => {
                    state.saved += 1;
                    ActionOutcome::none()
                }
                Action::Cancel => ActionOutcome::effect(TuiEffect::Quit),
                Action::Remove(id) => {
                    state.records.retain(|record| *record != id);
                    ActionOutcome::effect(TuiEffect::RefreshPage)
                }
                Action::Intercept if state.consume_activation => ActionOutcome::none(),
                Action::Intercept => ActionOutcome::continue_routing(),
                Action::Fail => return Err("save failed"),
            })
        }
    }

    fn page(view: &View, state: &State, _focus: Option<&FocusTarget<Control>>) -> PageSpec<Action, Control> {
        let save_action = match view {
            View::Home => Action::Save,
            View::Settings => Action::Cancel,
        };
        let mut spec = if state.reversed {
            PageSpec::new()
                .button(Control::Cancel, Action::Cancel)
                .button(Control::Save, save_action)
        } else {
            PageSpec::new()
                .button(Control::Save, save_action)
                .button(Control::Cancel, Action::Cancel)
        };
        for &record in &state.records {
            spec = spec.button(Control::Row(record), Action::Remove(record));
        }
        spec
    }

    type App = TuiApp<View, Action, State, Handler, Control>;

    fn app() -> App {
        TuiPages::builder(View::Home)
            .page_fn(page)
            .handler(Handler)
            .vim_defaults()
            .bind(modes::GLOBAL, "ctrl+s", Action::Save)
            .command("Save", ["save"], Action::Save)
            .build()
    }

    #[test]
    fn buttons_shortcuts_and_commands_share_application_actions() {
        let mut app = app();
        let mut state = State::default();
        app.refresh_page(&state);
        assert!(app.is_focused(Control::Save));
        assert!(!app.handle_key(key(KeyCode::Enter), &mut state).unwrap().quit_requested);
        app.handle_key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL), &mut state).unwrap();
        app.submit_command("save", &mut state).unwrap();
        assert_eq!(state.saved, 3);
        assert_eq!(state.called, vec![Action::Save, Action::Save, Action::Save]);
        assert_eq!(state.layer_calls, 3);

        app.handle_key(key(KeyCode::Tab), &mut state).unwrap();
        assert!(app.is_focused(Control::Cancel));
        assert!(app.handle_key(key(KeyCode::Enter), &mut state).unwrap().quit_requested);
    }

    #[test]
    fn reordering_preserves_identity_and_changes_navigation_order() {
        let mut app = app();
        let mut state = State::default();
        app.refresh_page(&state);
        state.reversed = true;
        app.refresh_page(&state);
        assert!(app.is_focused(Control::Save));
        app.handle_key(key(KeyCode::Enter), &mut state).unwrap();
        assert_eq!(state.saved, 1);
        app.handle_key(key(KeyCode::BackTab), &mut state).unwrap();
        assert!(app.is_focused(Control::Cancel));
    }

    #[test]
    fn dynamic_buttons_target_records_by_identity_not_position() {
        let mut app = app();
        let mut state = State { records: vec![10, 20], ..State::default() };
        app.refresh_page(&state);
        app.focus.set_focus(FocusTarget::Button(Control::Row(20)));
        state.records.reverse();
        app.refresh_page(&state);
        assert!(app.is_focused(Control::Row(20)));
        app.handle_key(key(KeyCode::Enter), &mut state).unwrap();
        assert_eq!(state.records, vec![10]);
        assert_eq!(state.called, vec![Action::Remove(20)]);
        assert!(app.is_focused(Control::Save));
    }

    #[test]
    fn activation_uses_the_current_pages_action_even_when_ids_are_unchanged() {
        let mut app = app();
        let mut state = State::default();
        app.refresh_page(&state);
        app.apply_effect(TuiEffect::Navigate(View::Settings), &state);
        assert!(app.is_focused(Control::Save));
        assert!(app.handle_key(key(KeyCode::Enter), &mut state).unwrap().quit_requested);
        assert_eq!(state.saved, 0);
        assert_eq!(state.called, vec![Action::Cancel]);
    }

    #[test]
    fn activation_override_can_consume_or_defer_to_registered_buttons() {
        let mut app: App = TuiPages::builder(View::Home)
            .page_fn(page)
            .handler(Handler)
            .vim_defaults()
            .on_navigation(NavigationAction::Activate, Action::Intercept)
            .build();
        let mut state = State { consume_activation: true, ..State::default() };
        app.handle_key(key(KeyCode::Enter), &mut state).unwrap();
        assert_eq!(state.saved, 0);
        state.consume_activation = false;
        app.handle_key(key(KeyCode::Enter), &mut state).unwrap();
        assert_eq!(state.saved, 1);
        assert_eq!(state.called, vec![Action::Intercept, Action::Intercept, Action::Save]);
    }

    #[test]
    fn overlays_and_modals_do_not_activate_background_buttons() {
        let mut app = app();
        let mut state = State::default();
        app.refresh_page(&state);
        app.focus.apply_focus_intent(FocusIntent::Open(FocusTarget::Overlay(Control::Palette)));
        assert!(app.is_focused(Control::Palette));
        assert!(!app.is_focused(Control::Save));
        app.handle_key(key(KeyCode::Enter), &mut state).unwrap();
        app.focus.apply_focus_intent(FocusIntent::ShowModal { data: (), count: 2 });
        app.handle_key(key(KeyCode::Enter), &mut state).unwrap();
        assert_eq!(state.saved, 0);
        assert!(state.called.is_empty());
        app.focus.apply_focus_intent(FocusIntent::ClearOverlay);
        app.handle_key(key(KeyCode::Enter), &mut state).unwrap();
        assert_eq!(state.saved, 1);
    }

    #[test]
    fn remapped_activation_and_action_layers_apply_to_buttons() {
        let mut app = app();
        let mut state = State::default();
        app.apply_keybindings_toml("[keymap.general]\nactivate = [\"space\"]").unwrap();
        app.handle_key(key(KeyCode::Enter), &mut state).unwrap();
        assert_eq!(state.saved, 0);
        state.block_actions = true;
        app.handle_key(key(KeyCode::Char(' ')), &mut state).unwrap();
        assert_eq!(state.saved, 0);
        assert!(state.called.is_empty());
        state.block_actions = false;
        app.handle_key(key(KeyCode::Char(' ')), &mut state).unwrap();
        assert_eq!(state.saved, 1);
    }

    #[test]
    fn button_handler_errors_propagate() {
        let mut app: App = TuiPages::builder(View::Home)
            .page_fn(|_: &View, _: &State, _: Option<&FocusTarget<Control>>| {
                PageSpec::new().button(Control::Save, Action::Fail)
            })
            .handler(Handler)
            .vim_defaults()
            .build();
        assert_eq!(
            app.handle_key(key(KeyCode::Enter), &mut State::default()),
            Err(tui_pages::TuiPagesError::Handler("save failed")),
        );
    }

    #[test]
    fn replacing_focus_targets_clears_old_button_actions() {
        let mut app: App = TuiPages::builder(View::Home)
            .page_fn(|_: &View, _: &State, _: Option<&FocusTarget<Control>>| {
                PageSpec::new()
                    .button(Control::Save, Action::Save)
                    .focus(PageFocusBuilder::new().button(Control::Save))
            })
            .handler(Handler)
            .vim_defaults()
            .build();
        let mut state = State::default();
        app.handle_key(key(KeyCode::Enter), &mut state).unwrap();
        assert!(app.is_focused(Control::Save));
        assert_eq!(state.saved, 0);
        assert!(state.called.is_empty());
    }

    #[test]
    #[should_panic(expected = "button identity is already registered on this page")]
    fn duplicate_button_identity_is_rejected() {
        let _ = PageSpec::new()
            .button(Control::Save, Action::Save)
            .button(Control::Save, Action::Cancel);
    }
}
