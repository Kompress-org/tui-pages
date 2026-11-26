// tests/canvas_integration.rs
#![cfg(feature = "canvas")]

//! Integration tests for canvas support in `tui-pages`.
//!
//! The `canvas` feature enables *full* canvas support in one switch (we do not
//! split it into sub-features), so these tests exercise both the `tui-pages`
//! glue (keybindings, typed-text routing, focus handoff, mode sync) and the
//! re-export surface for every canvas capability — GUI, suggestions,
//! validation, computed, textarea, textinput, keybindings, and cursor style.

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use tui_pages::{
    ActionContext, ActionOutcome, CanvasAction, CanvasDispatchOutcome, CanvasHooks, FocusIntent,
    FocusTarget, InteractionIntent, InteractionMovement, NoCanvasHooks, PageFn, PageFocusBuilder,
    PageSpec, RuntimeContext, TuiActionHandler, TuiApplication, TuiEffect, TuiPages,
    TuiPagesStatus,
    canvas::{self, AppMode, DataProvider, FormEditor},
    modes,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum View {
    Form,
    Second,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Action {
    Canvas(CanvasAction),
    FocusNext,
    FocusPrev,
    Activate,
    ShowModal,
    ClearOverlay,
}

impl From<CanvasAction> for Action {
    fn from(action: CanvasAction) -> Self {
        Action::Canvas(action)
    }
}

#[derive(Default)]
struct State {
    actions: Vec<Action>,
}

struct AppTypes;

impl TuiApplication for AppTypes {
    type PaneState = ();
    type View = View;
    type Action = Action;
    type Control = usize;
    type Modal = ();
    type Pages = PageFn<Self, State>;
    type Handler = Handler;
    type Hooks = NoCanvasHooks;
}

struct Handler;

impl TuiActionHandler<AppTypes, State> for Handler {
    type Error = std::convert::Infallible;
    type Layer = ();

    fn handle_action(
        &mut self,
        action: Action,
        _ctx: ActionContext<AppTypes>,
        state: &mut State,
        _runtime: RuntimeContext<'_, AppTypes>,
    ) -> Result<ActionOutcome<AppTypes>, Self::Error> {
        state.actions.push(action.clone());
        Ok(match action {
            Action::FocusNext => ActionOutcome::effect(TuiEffect::Focus(FocusIntent::Next)),
            Action::FocusPrev => ActionOutcome::effect(TuiEffect::Focus(FocusIntent::Prev)),
            Action::Activate => ActionOutcome::effect(TuiEffect::Focus(FocusIntent::Activate)),
            Action::ShowModal => ActionOutcome::effect(TuiEffect::Focus(FocusIntent::ShowModal {
                data: (),
                count: 2,
            })),
            Action::ClearOverlay => {
                ActionOutcome::effect(TuiEffect::Focus(FocusIntent::ClearOverlay))
            }
            Action::Canvas(_) => ActionOutcome::none(),
        })
    }
}

#[derive(Debug)]
struct Provider {
    values: Vec<String>,
}

impl Provider {
    fn new(values: &[&str]) -> Self {
        Self {
            values: values.iter().map(|s| s.to_string()).collect(),
        }
    }
}

impl DataProvider for Provider {
    fn field_count(&self) -> usize {
        self.values.len()
    }

    fn field_name(&self, _index: usize) -> &str {
        "field"
    }

    fn field_value(&self, index: usize) -> &str {
        &self.values[index]
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        self.values[index] = value;
    }
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::empty())
}

fn edit_page(_v: &View, _s: &State, _f: Option<&FocusTarget<usize>>) -> PageSpec<AppTypes> {
    PageSpec::new()
        .focus(PageFocusBuilder::new().target(FocusTarget::Component(tui_pages::ComponentId(0))))
        .canvas_mode(AppMode::Ins)
}

fn read_only_page(_v: &View, _s: &State, _f: Option<&FocusTarget<usize>>) -> PageSpec<AppTypes> {
    PageSpec::new()
        .focus(PageFocusBuilder::new().target(FocusTarget::Component(tui_pages::ComponentId(0))))
        .canvas_mode(AppMode::Nor)
}

fn mixed_focus_page(_v: &View, _s: &State, _f: Option<&FocusTarget<usize>>) -> PageSpec<AppTypes> {
    PageSpec::new()
        .focus(
            PageFocusBuilder::new()
                .target(FocusTarget::Component(tui_pages::ComponentId(0)))
                .button(0)
                .section_with_items(tui_pages::SectionId(7), 2)
                .target(FocusTarget::Component(tui_pages::ComponentId(1)))
                .target(FocusTarget::InternalComponent(tui_pages::ComponentId(99))),
        )
        .canvas_mode(AppMode::Nor)
}

// --- Glue: typed-text routing -------------------------------------------------

#[test]
fn canvas_defaults_route_typed_chars_to_canvas_actions() {
    let mut app = TuiPages::<AppTypes>::builder(View::Form, edit_page, Handler)
        .canvas_defaults()
        .build();
    let mut state = State::default();
    app.refresh_page(&state);

    let output = app.handle_key(key(KeyCode::Char('x')), &mut state).unwrap();

    assert_eq!(output.status, TuiPagesStatus::ActionHandled);
    assert_eq!(
        state.actions,
        vec![Action::Canvas(CanvasAction::InsertChar('x'))]
    );
}

#[test]
fn shifted_chars_route_as_text_but_modified_chars_do_not() {
    let mut app = TuiPages::<AppTypes>::builder(View::Form, edit_page, Handler)
        .canvas_defaults()
        .build();
    let mut state = State::default();
    app.refresh_page(&state);

    // Shift+A is still plain text input.
    let shifted = KeyEvent::new(KeyCode::Char('A'), KeyModifiers::SHIFT);
    app.handle_key(shifted, &mut state).unwrap();

    // Ctrl+A is not a text char; with no binding for it the pipeline does not
    // turn it into an InsertChar.
    let ctrl_a = KeyEvent::new(KeyCode::Char('a'), KeyModifiers::CONTROL);
    let out = app.handle_key(ctrl_a, &mut state).unwrap();

    assert_eq!(
        state.actions,
        vec![Action::Canvas(CanvasAction::InsertChar('A'))]
    );
    // Ctrl+A produced no canvas insert action.
    assert_ne!(out.status, TuiPagesStatus::ActionHandled);
}

#[test]
fn typed_text_chord_helper_maps_plain_chars_only() {
    use tui_pages::KeyChord;

    let plain = canvas::text_chord_to_canvas_action(KeyChord::new(
        KeyCode::Char('z'),
        KeyModifiers::empty(),
    ));
    assert_eq!(plain, Some(CanvasAction::InsertChar('z')));

    let with_ctrl = canvas::text_chord_to_canvas_action(KeyChord::new(
        KeyCode::Char('z'),
        KeyModifiers::CONTROL,
    ));
    assert_eq!(with_ctrl, None);
}

// --- Glue: keybindings --------------------------------------------------------

#[test]
fn normal_mode_keybindings_drive_canvas_movement_actions() {
    let mut app = TuiPages::<AppTypes>::builder(View::Form, read_only_page, Handler)
        .canvas_defaults()
        .build();
    let mut state = State::default();
    app.refresh_page(&state);

    // `j` in read-only navigation maps to MoveDown via the default keybindings.
    app.handle_key(key(KeyCode::Char('j')), &mut state).unwrap();
    // `i` enters edit mode.
    app.handle_key(key(KeyCode::Char('i')), &mut state).unwrap();
    // Undo/redo come from the canvas crate's default vim bindings.
    app.handle_key(key(KeyCode::Char('u')), &mut state).unwrap();
    app.handle_key(
        KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL),
        &mut state,
    )
    .unwrap();

    assert_eq!(
        state.actions,
        vec![
            Action::Canvas(CanvasAction::MoveDown),
            Action::Canvas(CanvasAction::EnterEditMode),
            Action::Canvas(CanvasAction::Undo),
            Action::Canvas(CanvasAction::Redo),
        ]
    );
}

#[test]
fn interaction_default_keybindings_route_to_canvas_actions() {
    let mut app = TuiPages::<AppTypes>::builder(View::Form, edit_page, Handler)
        .canvas_defaults()
        .build();
    let mut state = State::default();
    app.refresh_page(&state);

    app.handle_key(
        KeyEvent::new(KeyCode::Char(' '), KeyModifiers::CONTROL),
        &mut state,
    )
    .unwrap();
    app.handle_key(
        KeyEvent::new(KeyCode::Char('n'), KeyModifiers::CONTROL),
        &mut state,
    )
    .unwrap();
    app.handle_key(
        KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
        &mut state,
    )
    .unwrap();
    app.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE), &mut state)
        .unwrap();

    assert_eq!(
        state.actions,
        vec![
            Action::Canvas(CanvasAction::TriggerSuggestions),
            Action::Canvas(CanvasAction::Intent(InteractionIntent::Move(
                InteractionMovement::Next,
            ))),
            Action::Canvas(CanvasAction::Intent(InteractionIntent::Select)),
            Action::Canvas(CanvasAction::Intent(InteractionIntent::Exit)),
        ]
    );
}

// --- Glue: focus handoff at canvas boundaries --------------------------------

#[test]
fn dispatch_action_turns_read_only_bottom_boundary_into_forward_intent() {
    let mut editor = FormEditor::new(Provider::new(&["one"]));

    let outcome: CanvasDispatchOutcome<(), ()> =
        canvas::dispatch_action(&mut editor, CanvasAction::MoveDown);

    assert!(matches!(
        outcome,
        CanvasDispatchOutcome::Focus(FocusIntent::ExitCanvasForward)
    ));
}

#[test]
fn dispatch_action_turns_read_only_top_boundary_into_backward_intent() {
    let mut editor = FormEditor::new(Provider::new(&["one", "two"]));

    // Already at field 0, moving up exits backward.
    let outcome: CanvasDispatchOutcome<(), ()> =
        canvas::dispatch_action(&mut editor, CanvasAction::MoveUp);

    assert!(matches!(
        outcome,
        CanvasDispatchOutcome::Focus(FocusIntent::ExitCanvasBackward)
    ));
}

#[test]
fn dispatch_action_applies_interior_movement_without_handoff() {
    let mut editor = FormEditor::new(Provider::new(&["one", "two", "three"]));

    // Moving down from field 0 stays inside the canvas (Applied, not Focus).
    let outcome: CanvasDispatchOutcome<(), ()> =
        canvas::dispatch_action(&mut editor, CanvasAction::MoveDown);

    assert!(matches!(outcome, CanvasDispatchOutcome::Applied(_)));
    assert_eq!(editor.current_field(), 1);
}

#[test]
fn dispatch_key_event_maps_canvas_keybinding_boundaries_to_focus() {
    let mut read_only = std::collections::HashMap::new();
    read_only.insert("move_down".to_string(), vec!["down".to_string()]);

    let mut editor = FormEditor::new(Provider::new(&["one"]));
    editor.set_keybindings(canvas::CanvasKeyBindings::from_mode_maps(
        &read_only,
        &std::collections::HashMap::new(),
        &std::collections::HashMap::new(),
    ));

    let outcome: canvas::CanvasKeyDispatchOutcome<(), ()> =
        canvas::dispatch_key_event(&mut editor, key(KeyCode::Down));

    assert!(matches!(
        outcome,
        canvas::CanvasKeyDispatchOutcome::Focus(FocusIntent::ExitCanvasForward)
    ));
    assert_eq!(
        canvas::key_dispatch_status::<Action, _, _>(&outcome),
        Some(TuiPagesStatus::ActionHandled)
    );
}

#[test]
fn dispatch_key_event_maps_named_canvas_undo_redo_actions() {
    let mut read_only = std::collections::HashMap::new();
    read_only.insert("undo".to_string(), vec!["u".to_string()]);
    read_only.insert("redo".to_string(), vec!["ctrl+r".to_string()]);

    let mut editor = FormEditor::new(Provider::new(&[""]));
    editor.set_keybindings(canvas::CanvasKeyBindings::from_mode_maps(
        &read_only,
        &std::collections::HashMap::new(),
        &std::collections::HashMap::new(),
    ));

    editor.execute(CanvasAction::EnterEditMode);
    editor.execute(CanvasAction::InsertChar('a'));
    editor.execute(CanvasAction::ExitEditMode);

    let undo: canvas::CanvasKeyDispatchOutcome<(), ()> =
        canvas::dispatch_key_event(&mut editor, key(KeyCode::Char('u')));
    assert!(matches!(
        undo,
        canvas::CanvasKeyDispatchOutcome::Consumed(_)
    ));
    assert_eq!(editor.data_provider().field_value(0), "");

    let redo: canvas::CanvasKeyDispatchOutcome<(), ()> = canvas::dispatch_key_event(
        &mut editor,
        KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL),
    );
    assert!(matches!(
        redo,
        canvas::CanvasKeyDispatchOutcome::Consumed(_)
    ));
    assert_eq!(editor.data_provider().field_value(0), "a");
}

#[test]
fn boundary_helper_maps_exits_to_intents() {
    let fwd: FocusIntent = canvas::focus_intent_for_boundary(canvas::BoundaryExit::Bottom);
    let back: FocusIntent = canvas::focus_intent_for_boundary(canvas::BoundaryExit::Top);
    assert_eq!(fwd, FocusIntent::ExitCanvasForward);
    assert_eq!(back, FocusIntent::ExitCanvasBackward);
}

#[test]
fn canvas_focus_coexists_with_buttons_sections_modal_and_internal_targets() {
    let mut app = TuiPages::<AppTypes>::builder(View::Form, mixed_focus_page, Handler)
        .bind(tui_pages::modes::NORMAL, "tab", Action::FocusNext)
        .bind(tui_pages::modes::NORMAL, "shift+tab", Action::FocusPrev)
        .bind(tui_pages::modes::NORMAL, "enter", Action::Activate)
        .bind(tui_pages::modes::GLOBAL, "ctrl+o", Action::ShowModal)
        .bind(tui_pages::modes::GLOBAL, "esc", Action::ClearOverlay)
        .build();
    let mut state = State::default();
    app.refresh_page(&state);

    assert_eq!(
        app.focus.current(),
        Some(FocusTarget::Component(tui_pages::ComponentId(0)))
    );
    app.apply_effect(TuiEffect::Focus(FocusIntent::ExitCanvasForward), &state);
    assert_eq!(app.focus.current(), Some(FocusTarget::Button(0)));
    app.handle_key(key(KeyCode::Tab), &mut state).unwrap();
    assert_eq!(
        app.focus.current(),
        Some(FocusTarget::Section(tui_pages::SectionId(7)))
    );
    app.handle_key(key(KeyCode::Enter), &mut state).unwrap();
    assert_eq!(
        app.focus.current(),
        Some(FocusTarget::SectionItem {
            section: tui_pages::SectionId(7),
            item: 0
        })
    );
    app.handle_key(key(KeyCode::Tab), &mut state).unwrap();
    assert_eq!(
        app.focus.current(),
        Some(FocusTarget::SectionItem {
            section: tui_pages::SectionId(7),
            item: 1
        })
    );
    // Next at the last section item clamps (stays inside the section).
    app.handle_key(key(KeyCode::Tab), &mut state).unwrap();
    assert_eq!(
        app.focus.current(),
        Some(FocusTarget::SectionItem {
            section: tui_pages::SectionId(7),
            item: 1
        })
    );
    // Leave the section explicitly, then Tab advances to the next target.
    app.apply_effect(TuiEffect::Focus(FocusIntent::LeaveSection), &state);
    assert_eq!(
        app.focus.current(),
        Some(FocusTarget::Section(tui_pages::SectionId(7)))
    );
    app.handle_key(key(KeyCode::Tab), &mut state).unwrap();
    assert_eq!(
        app.focus.current(),
        Some(FocusTarget::Component(tui_pages::ComponentId(1)))
    );

    app.handle_key(
        KeyEvent::new(KeyCode::Char('o'), KeyModifiers::CONTROL),
        &mut state,
    )
    .unwrap();
    assert_eq!(app.focus.current(), Some(FocusTarget::ModalItem(0)));
    app.handle_key(key(KeyCode::Esc), &mut state).unwrap();
    assert_eq!(
        app.focus.current(),
        Some(FocusTarget::Component(tui_pages::ComponentId(1)))
    );

    app.apply_effect(TuiEffect::Navigate(View::Second), &state);
    app.apply_effect(TuiEffect::PreviousBuffer, &state);
    app.apply_effect(TuiEffect::NextBuffer, &state);
    app.apply_effect(
        TuiEffect::SplitPane(tui_pages::PaneSplit::Horizontal),
        &state,
    );
    app.apply_effect(TuiEffect::NextPane, &state);
    assert!(matches!(
        app.focus.current(),
        Some(FocusTarget::Component(_))
    ));

    assert!(
        app.focus
            .targets()
            .contains(&FocusTarget::InternalComponent(tui_pages::ComponentId(99)))
    );
}

// --- Glue: PageSpec mode sync -------------------------------------------------

#[test]
fn page_spec_canvas_editor_tracks_editor_mode() {
    let mut editor = FormEditor::new(Provider::new(&["a"]));

    let read_only: PageSpec<AppTypes> = PageSpec::new().canvas_editor(&editor);
    assert!(!read_only.accepts_text_input);

    editor.enter_edit_mode();
    let editing: PageSpec<AppTypes> = PageSpec::new().canvas_editor(&editor);
    assert!(editing.accepts_text_input);
}

#[test]
fn app_mode_to_modes_mapping_is_stable() {
    use tui_pages::modes;

    assert_eq!(canvas::mode_for_app_mode(AppMode::Ins), modes::INSERT);
    assert_eq!(canvas::mode_for_app_mode(AppMode::Sel), modes::SELECT);
    assert_eq!(canvas::mode_for_app_mode(AppMode::Nor), modes::NORMAL);
    assert!(canvas::accepts_text_input(AppMode::Ins));
    assert!(!canvas::accepts_text_input(AppMode::Nor));
}

// --- Editor: typed editing through CanvasAction::execute ----------------------

#[test]
fn editor_executes_insert_and_delete_actions() {
    let mut editor = FormEditor::new(Provider::new(&[""]));
    editor.execute(CanvasAction::EnterEditMode);
    editor.execute(CanvasAction::InsertChar('h'));
    editor.execute(CanvasAction::InsertChar('i'));
    assert_eq!(editor.current_text(), "hi");

    editor.execute(CanvasAction::DeleteBackward);
    assert_eq!(editor.current_text(), "h");
}

#[test]
fn suggestions_filter_select_escape_and_field_transition_work() {
    #[derive(Debug)]
    struct SuggestingProvider {
        values: Vec<String>,
    }

    impl DataProvider for SuggestingProvider {
        fn field_count(&self) -> usize {
            self.values.len()
        }

        fn field_name(&self, index: usize) -> &str {
            match index {
                0 => "tag",
                _ => "notes",
            }
        }

        fn field_value(&self, index: usize) -> &str {
            &self.values[index]
        }

        fn set_field_value(&mut self, index: usize, value: String) {
            self.values[index] = value;
        }

        fn supports_suggestions(&self, field_index: usize) -> bool {
            field_index == 0
        }

        fn suggestion_trigger(&self, field_index: usize) -> canvas::SuggestionTrigger {
            if field_index == 0 {
                canvas::SuggestionTrigger::WhenFieldStarts
            } else {
                canvas::SuggestionTrigger::None
            }
        }

        fn fetch_suggestions_sync(
            &self,
            _field_index: usize,
            query: &str,
        ) -> Vec<canvas::SuggestionItem> {
            ["alpha", "atom", "beta"]
                .into_iter()
                .filter(|item| item.starts_with(query))
                .map(|item| canvas::SuggestionItem::new(item, item))
                .collect()
        }
    }

    let mut editor = FormEditor::new(SuggestingProvider {
        values: vec!["a".to_string(), String::new()],
    });

    editor.execute(CanvasAction::TriggerSuggestions);
    assert!(editor.is_suggestions_open());
    assert_eq!(editor.suggestions().len(), 2);

    editor.execute(CanvasAction::Intent(InteractionIntent::Move(
        InteractionMovement::Next,
    )));
    editor.execute(CanvasAction::Intent(InteractionIntent::Select));
    assert_eq!(editor.current_text(), "atom");
    assert!(!editor.is_suggestions_open());

    editor.execute(CanvasAction::TriggerSuggestions);
    assert!(editor.is_suggestions_open());
    editor.execute(CanvasAction::Intent(InteractionIntent::Exit));
    assert!(!editor.is_suggestions_open());

    editor.execute(CanvasAction::TriggerSuggestions);
    assert!(editor.is_suggestions_open());
    editor.execute(CanvasAction::MoveDown);
    assert!(!editor.is_suggestions_open());
    assert_eq!(editor.current_field(), 1);
}

#[test]
#[cfg(not(feature = "validation-diagnostics"))]
fn validation_blocked_navigation_surfaces_as_action_error() {
    let mut editor = FormEditor::new(Provider::new(&["ab", "next"]));
    editor.set_field_validation(
        0,
        canvas::ValidationConfigBuilder::new()
            .with_character_limits(canvas::CharacterLimits::new_min(3))
            .build(),
    );

    let outcome: CanvasDispatchOutcome<(), ()> =
        canvas::dispatch_action(&mut editor, CanvasAction::MoveDown);

    match outcome {
        CanvasDispatchOutcome::Applied(canvas::ActionResult::Error(message)) => {
            assert!(message.contains("at least 3 characters"));
        }
        other => panic!("expected validation error, got {other:?}"),
    }
    assert_eq!(editor.current_field(), 0);
}

#[test]
#[cfg(feature = "validation-diagnostics")]
fn validation_diagnostics_allow_leaving_an_invalid_field() {
    let mut editor = FormEditor::new(Provider::new(&["ab", "next"]));
    editor.set_field_validation(
        0,
        canvas::ValidationConfigBuilder::new()
            .with_character_limits(canvas::CharacterLimits::new_min(3))
            .build(),
    );

    let outcome: CanvasDispatchOutcome<(), ()> =
        canvas::dispatch_action(&mut editor, CanvasAction::MoveDown);

    assert!(matches!(
        outcome,
        CanvasDispatchOutcome::Applied(canvas::ActionResult::Success)
    ));
    assert_eq!(editor.current_field(), 1);
}

#[test]
fn validation_display_masks_and_character_filters_are_reachable() {
    let mask = canvas::DisplayMask::new("(###) ###-####", '#');
    let config = canvas::ValidationConfigBuilder::new()
        .with_display_mask(mask)
        .with_pattern_filters(canvas::PatternFilters::new().add_filter(
            canvas::PositionFilter::new(
                canvas::PositionRange::From(0),
                canvas::CharacterFilter::Numeric,
            ),
        ))
        .build();
    let mut editor = FormEditor::new(Provider::new(&[""]));
    editor.set_field_validation(0, config);
    editor.enter_edit_mode();

    let _ = editor.insert_char('x');
    #[cfg(not(feature = "validation-diagnostics"))]
    assert_eq!(editor.current_text(), "");
    #[cfg(feature = "validation-diagnostics")]
    assert_eq!(editor.current_text(), "x");
    let _ = editor.insert_char('1');
    #[cfg(not(feature = "validation-diagnostics"))]
    assert_eq!(editor.current_text(), "1");
    #[cfg(not(feature = "validation-diagnostics"))]
    assert_eq!(editor.display_text_for_field(0), "(1");
    #[cfg(feature = "validation-diagnostics")]
    assert_eq!(editor.current_text(), "x1");
    #[cfg(feature = "validation-diagnostics")]
    assert_eq!(editor.display_text_for_field(0), "(x1");
}

#[test]
fn computed_fields_are_recomputed_and_read_only() {
    struct SumProvider;

    impl canvas::ComputedProvider for SumProvider {
        fn compute_field(&mut self, context: canvas::ComputedContext) -> String {
            let left = context.field_values[0].parse::<i32>().unwrap_or_default();
            let right = context.field_values[1].parse::<i32>().unwrap_or_default();
            (left + right).to_string()
        }

        fn handles_field(&self, field_index: usize) -> bool {
            field_index == 2
        }

        fn field_dependencies(&self, _field_index: usize) -> Vec<usize> {
            vec![0, 1]
        }
    }

    let mut editor = FormEditor::new(Provider::new(&["2", "3", ""]));
    let mut provider = SumProvider;
    editor.register_computed_provider(&provider);
    editor.recompute_all_fields(&mut provider);

    assert_eq!(editor.effective_field_value(2), "5");
    editor.execute(CanvasAction::MoveDown);
    assert_eq!(editor.current_field(), 1);
    editor.execute(CanvasAction::MoveDown);
    assert_eq!(editor.current_field(), 2);
    editor.execute(CanvasAction::EnterEditMode);
    assert_eq!(editor.mode(), AppMode::Nor);
}

// --- TextInput surface (proves textinput re-export works end to end) ----------

#[test]
fn text_input_round_trips_text_and_strips_pasted_newlines() {
    use canvas::{TextInputEventOutcome, TextInputState};

    let mut input = TextInputState::<canvas::TextInputProvider>::from_text("hello");
    assert_eq!(input.text(), "hello");

    input.set_text("");
    let outcome = input.paste("multi\nline\rpaste");
    assert_eq!(outcome, TextInputEventOutcome::Handled);
    // Newlines/carriage returns are filtered out of single-line input.
    assert_eq!(input.text(), "multilinepaste");
}

#[test]
fn text_input_accepts_suggestion_suffix() {
    use canvas::{TextInputEventOutcome, TextInputState};

    let mut input = TextInputState::<canvas::TextInputProvider>::from_text("doc");
    input.enter_edit_mode();
    input.set_cursor_position(3);
    input.set_suggestion_suffix("uments");
    let outcome = input.accept_suggestion_suffix();

    assert_eq!(outcome, TextInputEventOutcome::Handled);
    assert_eq!(input.text(), "documents");
    assert_eq!(input.suggestion_suffix(), None);
}

#[test]
fn text_input_dispatch_maps_submit_and_boundary_exit() {
    let mut input = canvas::TextInputState::<canvas::TextInputProvider>::from_text("hello");

    let submitted: canvas::CanvasTextWidgetOutcome<(), ()> =
        canvas::dispatch_text_input_key(&mut input, key(KeyCode::Enter));
    assert_eq!(submitted, canvas::CanvasTextWidgetOutcome::Submitted);

    let exit: canvas::CanvasTextWidgetOutcome<(), ()> =
        canvas::dispatch_text_input_key(&mut input, key(KeyCode::Down));
    assert_eq!(
        exit,
        canvas::CanvasTextWidgetOutcome::Focus(FocusIntent::ExitCanvasForward)
    );
}

#[test]
fn text_input_dispatch_handles_typing_delete_and_tab_suffix() {
    let mut input = canvas::TextInputState::<canvas::TextInputProvider>::from_text("ab");
    input.enter_edit_mode();
    input.set_cursor_position(2);

    assert_eq!(
        canvas::dispatch_text_input_key::<_, (), ()>(&mut input, key(KeyCode::Char('c'))),
        canvas::CanvasTextWidgetOutcome::Handled
    );
    assert_eq!(input.text(), "abc");

    let _ = canvas::dispatch_text_input_key::<_, (), ()>(&mut input, key(KeyCode::Backspace));
    assert_eq!(input.text(), "ab");

    input.set_suggestion_suffix("cd");
    let _ = canvas::dispatch_text_input_key::<_, (), ()>(&mut input, key(KeyCode::Tab));
    assert_eq!(input.text(), "abcd");
}

#[test]
fn textarea_dispatch_maps_vertical_boundaries_to_focus() {
    let mut textarea = canvas::TextAreaState::<canvas::TextAreaProvider>::from_text("first\nlast");

    let top: canvas::CanvasTextWidgetOutcome<(), ()> =
        canvas::dispatch_text_area_key(&mut textarea, key(KeyCode::Up));
    assert_eq!(
        top,
        canvas::CanvasTextWidgetOutcome::Focus(FocusIntent::ExitCanvasBackward)
    );

    let _ = canvas::dispatch_text_area_key::<_, (), ()>(&mut textarea, key(KeyCode::Down));
    let bottom: canvas::CanvasTextWidgetOutcome<(), ()> =
        canvas::dispatch_text_area_key(&mut textarea, key(KeyCode::Down));
    assert_eq!(
        bottom,
        canvas::CanvasTextWidgetOutcome::Focus(FocusIntent::ExitCanvasForward)
    );
}

#[test]
fn textarea_dispatch_handles_multiline_editing_paste_and_movement() {
    let mut textarea = canvas::TextAreaState::<canvas::TextAreaProvider>::from_text("");

    let _ = canvas::dispatch_text_area_key::<_, (), ()>(&mut textarea, key(KeyCode::Char('a')));
    let _ = canvas::dispatch_text_area_key::<_, (), ()>(&mut textarea, key(KeyCode::Enter));
    let _ = canvas::dispatch_text_area_key::<_, (), ()>(&mut textarea, key(KeyCode::Char('b')));
    assert_eq!(textarea.text(), "a\nb");

    assert_eq!(textarea.paste("\nc"), canvas::TextAreaEventOutcome::Handled);
    assert_eq!(textarea.text(), "a\nb\nc");
    let _ = canvas::dispatch_text_area_key::<_, (), ()>(&mut textarea, key(KeyCode::Up));
    assert_eq!(textarea.current_field(), 1);
}

#[test]
fn textarea_dispatch_uses_default_commandline_when_enabled() {
    let mut textarea = canvas::TextAreaState::<canvas::TextAreaProvider>::from_text("needle\nhay");
    textarea.use_default_commandline();

    let _ = canvas::dispatch_text_area_key::<_, (), ()>(&mut textarea, key(KeyCode::Char('/')));
    let _ = canvas::dispatch_text_area_key::<_, (), ()>(&mut textarea, key(KeyCode::Char('h')));
    let _ = canvas::dispatch_text_area_key::<_, (), ()>(&mut textarea, key(KeyCode::Char('a')));
    let _ = canvas::dispatch_text_area_key::<_, (), ()>(&mut textarea, key(KeyCode::Char('y')));
    let _ = canvas::dispatch_text_area_key::<_, (), ()>(&mut textarea, key(KeyCode::Enter));

    assert_eq!(textarea.search_query(), Some("hay"));
    assert_eq!(
        textarea.active_search_match(),
        Some(canvas::TextAreaSearchMatch {
            line: 1,
            start: 0,
            end: 3,
        })
    );
}

#[test]
fn textarea_dispatch_uses_installed_keybindings_without_commandline() {
    let mut textarea = canvas::TextAreaState::<canvas::TextAreaProvider>::from_text("abc");
    textarea.use_keybinding_preset(canvas::BuiltinCanvasKeybindingPreset::Vim);

    let outcome =
        canvas::dispatch_text_area_key::<_, (), ()>(&mut textarea, key(KeyCode::Char('x')));

    assert_eq!(outcome, canvas::CanvasTextWidgetOutcome::Handled);
    assert_eq!(textarea.text(), "bc", "vim `x` deletes instead of typing");
    assert_eq!(textarea.mode(), AppMode::Nor);
}

#[test]
fn textarea_host_canvas_actions_open_real_lines() {
    let mut above = canvas::TextAreaState::<canvas::TextAreaProvider>::from_text("a");
    let outcome =
        canvas::CanvasTextAreaHost::dispatch_canvas_action(&mut above, CanvasAction::OpenLineAbove);
    assert!(matches!(
        outcome,
        canvas::HostActionOutcome::Applied(canvas::ActionResult::Success)
    ));
    assert_eq!(above.text(), "\na");
    assert_eq!(above.current_field(), 0);
    assert_eq!(above.mode(), AppMode::Ins);

    let mut below = canvas::TextAreaState::<canvas::TextAreaProvider>::from_text("a");
    let outcome =
        canvas::CanvasTextAreaHost::dispatch_canvas_action(&mut below, CanvasAction::OpenLineBelow);
    assert!(matches!(
        outcome,
        canvas::HostActionOutcome::Applied(canvas::ActionResult::Success)
    ));
    assert_eq!(below.text(), "a\n");
    assert_eq!(below.current_field(), 1);
    assert_eq!(below.mode(), AppMode::Ins);
}

// --- Builder widgets ----------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
enum WidgetAction {
    Quit,
    GoToDefinition,
    ResetRouting { quit: bool },
}

struct WidgetState {
    actions: Vec<WidgetAction>,
    editor: FormEditor<Provider>,
    textarea: canvas::TextAreaState<canvas::TextAreaProvider>,
    textinput: canvas::TextInputState<canvas::TextInputProvider>,
    textarea_entered: bool,
    textinput_entered: bool,
}

impl Default for WidgetState {
    fn default() -> Self {
        Self {
            actions: Vec::new(),
            editor: FormEditor::new(Provider::new(&[""])),
            textarea: canvas::TextAreaState::from_text(""),
            textinput: canvas::TextInputState::from_text(""),
            textarea_entered: false,
            textinput_entered: false,
        }
    }
}

impl canvas::CanvasWidgetState for WidgetState {
    fn canvas_form_editor_ref(
        &self,
        id: tui_pages::ComponentId,
    ) -> Option<&dyn canvas::CanvasFormEditorHost> {
        match id {
            tui_pages::ComponentId(0) => Some(&self.editor),
            _ => None,
        }
    }

    fn canvas_form_editor(
        &mut self,
        id: tui_pages::ComponentId,
    ) -> Option<&mut dyn canvas::CanvasFormEditorHost> {
        match id {
            tui_pages::ComponentId(0) => Some(&mut self.editor),
            _ => None,
        }
    }

    fn canvas_textarea_ref(
        &self,
        focus_index: tui_pages::ComponentId,
    ) -> Option<&dyn canvas::CanvasTextAreaHost> {
        match focus_index {
            tui_pages::ComponentId(0) => Some(&self.textarea),
            _ => None,
        }
    }

    fn canvas_textarea(
        &mut self,
        focus_index: tui_pages::ComponentId,
    ) -> Option<&mut dyn canvas::CanvasTextAreaHost> {
        match focus_index {
            tui_pages::ComponentId(0) => Some(&mut self.textarea),
            _ => None,
        }
    }

    fn canvas_textarea_entered_ref(&self, focus_index: tui_pages::ComponentId) -> Option<&bool> {
        match focus_index {
            tui_pages::ComponentId(0) => Some(&self.textarea_entered),
            _ => None,
        }
    }

    fn canvas_textarea_entered(
        &mut self,
        focus_index: tui_pages::ComponentId,
    ) -> Option<&mut bool> {
        match focus_index {
            tui_pages::ComponentId(0) => Some(&mut self.textarea_entered),
            _ => None,
        }
    }

    fn canvas_textinput_ref(
        &self,
        focus_index: tui_pages::ComponentId,
    ) -> Option<&dyn canvas::CanvasTextInputHost> {
        match focus_index {
            tui_pages::ComponentId(0) => Some(&self.textinput),
            _ => None,
        }
    }

    fn canvas_textinput(
        &mut self,
        focus_index: tui_pages::ComponentId,
    ) -> Option<&mut dyn canvas::CanvasTextInputHost> {
        match focus_index {
            tui_pages::ComponentId(0) => Some(&mut self.textinput),
            _ => None,
        }
    }

    fn canvas_textinput_entered_ref(&self, focus_index: tui_pages::ComponentId) -> Option<&bool> {
        match focus_index {
            tui_pages::ComponentId(0) => Some(&self.textinput_entered),
            _ => None,
        }
    }

    fn canvas_textinput_entered(
        &mut self,
        focus_index: tui_pages::ComponentId,
    ) -> Option<&mut bool> {
        match focus_index {
            tui_pages::ComponentId(0) => Some(&mut self.textinput_entered),
            _ => None,
        }
    }

    fn canvas_textinput_suggestion_suffix(
        &mut self,
        focus_index: tui_pages::ComponentId,
        text: &str,
    ) -> Option<String> {
        match (focus_index, text) {
            (tui_pages::ComponentId(0), "a") => Some("dmin".to_string()),
            _ => None,
        }
    }
}

struct WidgetAppTypes;

impl TuiApplication for WidgetAppTypes {
    type PaneState = ();
    type View = View;
    type Action = WidgetAction;
    type Control = usize;
    type Modal = ();
    type Pages = PageFn<Self, WidgetState>;
    type Handler = WidgetHandler;
    type Hooks = CanvasHooks;
}

struct WidgetHandler;

impl TuiActionHandler<WidgetAppTypes, WidgetState> for WidgetHandler {
    type Error = std::convert::Infallible;
    type Layer = ();

    fn handle_action(
        &mut self,
        action: WidgetAction,
        _ctx: ActionContext<WidgetAppTypes>,
        state: &mut WidgetState,
        _runtime: RuntimeContext<'_, WidgetAppTypes>,
    ) -> Result<ActionOutcome<WidgetAppTypes>, Self::Error> {
        state.actions.push(action.clone());
        Ok(match action {
            WidgetAction::Quit => ActionOutcome::effect(TuiEffect::Quit),
            WidgetAction::GoToDefinition => ActionOutcome::none(),
            WidgetAction::ResetRouting { quit } => {
                let mut outcome = ActionOutcome::continue_routing();
                outcome.push(TuiEffect::ResetInputRouting);
                if quit {
                    outcome.push(TuiEffect::Quit);
                }
                outcome
            }
        })
    }
}

fn widget_page(
    _v: &View,
    _s: &WidgetState,
    _f: Option<&FocusTarget<usize>>,
) -> PageSpec<WidgetAppTypes> {
    PageSpec::new().focus(
        PageFocusBuilder::new()
            .target(FocusTarget::Component(tui_pages::ComponentId(0)))
            .button(0),
    )
}

mod borrowed_runtime_state {
    use super::{Provider, key};
    use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
    use tui_pages::canvas::{
        AppMode, CanvasAction, CanvasFormEditorHost, CanvasWidgetState, DefaultCursorBehavior,
        FormEditor,
    };
    use tui_pages::prelude::*;
    use tui_pages::{ActionExecution, ActionMacroResume, ActionTicket};

    struct App;
    struct Pages;
    struct Handler;

    #[derive(Clone, PartialEq)]
    enum Control {
        Save,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Action {
        Save,
        Finish,
    }

    impl TuiApplication for App {
        type PaneState = ();
        type View = ();
        type Action = Action;
        type Control = Control;
        type Modal = ();
        type Pages = Pages;
        type Handler = Handler;
        type Hooks = CanvasHooks;
    }

    struct EventState<'a> {
        editor: &'a mut FormEditor<Provider>,
        actions: &'a mut Vec<Action>,
        pending_ticket: &'a mut Option<ActionTicket>,
    }

    struct RenderState<'a>(&'a FormEditor<Provider>);

    impl CanvasWidgetState for EventState<'_> {
        fn canvas_form_editor_ref(
            &self,
            id: tui_pages::ComponentId,
        ) -> Option<&dyn CanvasFormEditorHost> {
            (id == tui_pages::ComponentId(0)).then_some(&*self.editor)
        }

        fn canvas_form_editor(
            &mut self,
            id: tui_pages::ComponentId,
        ) -> Option<&mut dyn CanvasFormEditorHost> {
            (id == tui_pages::ComponentId(0)).then_some(&mut *self.editor)
        }
    }

    impl CanvasWidgetState for RenderState<'_> {
        fn canvas_form_editor_ref(
            &self,
            id: tui_pages::ComponentId,
        ) -> Option<&dyn CanvasFormEditorHost> {
            (id == tui_pages::ComponentId(0)).then_some(self.0)
        }
    }

    fn page() -> PageSpec<App> {
        PageSpec::new()
            .focus(
                PageFocusBuilder::new().target(FocusTarget::Component(tui_pages::ComponentId(0))),
            )
            .button(Control::Save, Action::Save)
    }

    impl PageProvider<App, EventState<'_>> for Pages {
        fn page_spec(
            &self,
            _view: &(),
            _state: &EventState<'_>,
            _focus: Option<&FocusTarget<Control>>,
        ) -> PageSpec<App> {
            page()
        }
    }

    impl PageProvider<App, RenderState<'_>> for Pages {
        fn page_spec(
            &self,
            _view: &(),
            _state: &RenderState<'_>,
            _focus: Option<&FocusTarget<Control>>,
        ) -> PageSpec<App> {
            page()
        }
    }

    impl TuiActionHandler<App, EventState<'_>> for Handler {
        type Error = std::convert::Infallible;
        type Layer = ();

        fn handle_action(
            &mut self,
            action: Action,
            _ctx: ActionContext<App>,
            state: &mut EventState<'_>,
            runtime: RuntimeContext<'_, App>,
        ) -> Result<ActionOutcome<App>, Self::Error> {
            state.actions.push(action.clone());
            Ok(match action {
                Action::Save => {
                    *state.pending_ticket = Some(runtime.action_ticket);
                    ActionOutcome::none()
                        .with_execution(ActionExecution::Pending(runtime.action_ticket))
                }
                Action::Finish => ActionOutcome::effect(TuiEffect::Quit),
            })
        }
    }

    #[test]
    fn runtime_reborrows_event_and_render_state_and_resumes_pending_macros() {
        let mut app = TuiPages::<App>::builder((), Pages, Handler)
            .vim_defaults().unwrap()
            .canvas_form_editor(tui_pages::ComponentId(0))
            .action_registry(ActionRegistry::from_entries(vec![
                BindableActionInfo::new(Action::Save, "save", "Save"),
                BindableActionInfo::new(Action::Finish, "finish", "Finish"),
            ]))
            .action_macros_toml("[macros]\nsaveandfinish = [\"save\", \"finish\"]\n")
            .unwrap()
            .keybindings_toml("[keymap.global]\nsaveandfinish = [\"ctrl+s\"]\n")
            .unwrap()
            .build();
        let mut editor = FormEditor::new(Provider::new(&[""]));
        editor.enter_edit_mode();
        let mut actions = Vec::new();
        let mut pending_ticket = None;

        for (character, expected) in [('a', "a"), ('b', "ab")] {
            {
                let mut state = EventState {
                    editor: &mut editor,
                    actions: &mut actions,
                    pending_ticket: &mut pending_ticket,
                };
                app.handle_event(Event::Key(key(KeyCode::Char(character))), &mut state)
                    .unwrap();
            }
            assert_eq!(editor.current_text(), expected);
            assert_eq!(
                app.default_cursor_behavior(&RenderState(&editor)),
                DefaultCursorBehavior::Active { mode: AppMode::Ins },
            );
        }

        editor.execute(CanvasAction::InsertChar('!'));
        {
            let mut state = EventState {
                editor: &mut editor,
                actions: &mut actions,
                pending_ticket: &mut pending_ticket,
            };
            app.handle_paste("c", &mut state).unwrap();
        }
        assert_eq!(editor.current_text(), "ab!c");

        app.focus.set_focus(FocusTarget::Button(Control::Save));
        {
            let mut state = EventState {
                editor: &mut editor,
                actions: &mut actions,
                pending_ticket: &mut pending_ticket,
            };
            app.handle_key(
                KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL),
                &mut state,
            )
            .unwrap();
        }
        assert_eq!(actions, vec![Action::Save]);
        let ticket = pending_ticket
            .take()
            .expect("save should suspend the macro");
        assert_eq!(
            app.default_cursor_behavior(&RenderState(&editor)),
            DefaultCursorBehavior::InactiveUnderscore,
        );

        let resumed = {
            let mut state = EventState {
                editor: &mut editor,
                actions: &mut actions,
                pending_ticket: &mut pending_ticket,
            };
            app.resume_action_macro(ticket, true, &mut state).unwrap()
        };
        assert_eq!(
            resumed,
            ActionMacroResume::Completed {
                quit_requested: true
            }
        );
        assert_eq!(actions, vec![Action::Save, Action::Finish]);
    }
}

#[test]
fn default_cursor_behavior_is_hidden_without_canvas_cursor_widgets() {
    let mut app =
        TuiPages::<WidgetAppTypes>::builder(View::Form, widget_page, WidgetHandler).build();
    let state = WidgetState::default();

    assert_eq!(
        app.default_cursor_behavior(&state),
        canvas::DefaultCursorBehavior::Hidden
    );
}

#[test]
fn default_cursor_behavior_uses_focused_form_editor_mode() {
    let mut app = TuiPages::<WidgetAppTypes>::builder(View::Form, widget_page, WidgetHandler)
        .canvas_form_editor(tui_pages::ComponentId(0))
        .build();
    let state = WidgetState::default();

    assert_eq!(
        app.default_cursor_behavior(&state),
        canvas::DefaultCursorBehavior::Active {
            mode: canvas::AppMode::Nor
        }
    );
}

#[test]
fn default_cursor_behavior_keeps_inactive_underscore_when_focus_leaves_canvas() {
    let mut app = TuiPages::<WidgetAppTypes>::builder(View::Form, widget_page, WidgetHandler)
        .canvas_form_editor(tui_pages::ComponentId(0))
        .build();
    let state = WidgetState::default();
    app.refresh_page(&state);
    app.focus.set_focus(FocusTarget::Button(0));

    assert_eq!(
        app.default_cursor_behavior(&state),
        canvas::DefaultCursorBehavior::InactiveUnderscore
    );
}

#[test]
fn canvas_form_editor_builder_dispatches_without_canvas_actions_in_app_action() {
    let mut app = TuiPages::<WidgetAppTypes>::builder(View::Form, widget_page, WidgetHandler)
        .canvas_form_editor(tui_pages::ComponentId(0))
        .bind(tui_pages::modes::GLOBAL, "ctrl+c", WidgetAction::Quit)
        .build();
    let mut state = WidgetState::default();
    app.refresh_page(&state);

    app.handle_key(key(KeyCode::Char('i')), &mut state).unwrap();
    app.handle_key(
        KeyEvent::new(KeyCode::Char('A'), KeyModifiers::SHIFT),
        &mut state,
    )
    .unwrap();

    assert_eq!(state.editor.data_provider().field_value(0), "A");
}

#[test]
fn canvas_insert_mode_owns_text_even_without_page_mode_sync() {
    let mut app = TuiPages::<WidgetAppTypes>::builder(View::Form, widget_page, WidgetHandler)
        .canvas_form_editor(tui_pages::ComponentId(0))
        .bind(tui_pages::modes::GLOBAL, "j", WidgetAction::Quit)
        .build();
    let mut state = WidgetState::default();
    app.refresh_page(&state);

    app.handle_key(key(KeyCode::Char('i')), &mut state).unwrap();
    let output = app.handle_key(key(KeyCode::Char('j')), &mut state).unwrap();

    assert!(!output.quit_requested);
    assert_eq!(state.editor.data_provider().field_value(0), "j");
}

#[test]
fn canvas_form_editor_receives_bracketed_paste() {
    let mut app = TuiPages::<WidgetAppTypes>::builder(View::Form, widget_page, WidgetHandler)
        .canvas_form_editor(tui_pages::ComponentId(0))
        .build();
    let mut state = WidgetState::default();
    app.refresh_page(&state);

    // The canvas field is focused by default, so a paste lands in the editor
    // in a single insert (no per-character key events needed).
    let out = app.handle_paste("pasted text", &mut state).unwrap();

    assert_eq!(out.status, TuiPagesStatus::TextHandled);
    assert_eq!(state.editor.data_provider().field_value(0), "pasted text");
}

#[test]
fn canvas_form_editor_receives_bracketed_paste_through_event_api() {
    let mut app = TuiPages::<WidgetAppTypes>::builder(View::Form, widget_page, WidgetHandler)
        .canvas_form_editor(tui_pages::ComponentId(0))
        .build();
    let mut state = WidgetState::default();
    app.refresh_page(&state);

    let out = app
        .handle_event(Event::Paste("pasted text".to_string()), &mut state)
        .unwrap();

    assert_eq!(out.status, TuiPagesStatus::TextHandled);
    assert_eq!(state.editor.data_provider().field_value(0), "pasted text");
}

#[test]
fn runtime_rebind_canvas_reinstalls_existing_form_editor_bindings() {
    let mut app = TuiPages::<WidgetAppTypes>::builder(View::Form, widget_page, WidgetHandler)
        .canvas_form_editor(tui_pages::ComponentId(0))
        .build();
    let mut state = WidgetState::default();
    app.refresh_page(&state);

    app.handle_key(key(KeyCode::Char('i')), &mut state).unwrap();
    app.handle_key(
        KeyEvent::new(KeyCode::Char('A'), KeyModifiers::SHIFT),
        &mut state,
    )
    .unwrap();
    app.handle_key(key(KeyCode::Esc), &mut state).unwrap();
    assert_eq!(state.editor.data_provider().field_value(0), "A");

    app.rebind_canvas(AppMode::Nor, "undo", vec!["U".to_string()])
        .unwrap();
    app.handle_key(
        KeyEvent::new(KeyCode::Char('U'), KeyModifiers::SHIFT),
        &mut state,
    )
    .unwrap();

    assert_eq!(state.editor.data_provider().field_value(0), "");
}

#[test]
fn canvas_config_profile_preserves_exit_binding() {
    // A runtime config change must preserve the contextual row exit binding
    // straight from the preset.
    use ::canvas::keybindings::{KeyCode, KeyModifiers};
    use canvas::{CanvasKeyAction, KeyStroke};

    let config =
        tui_pages::keybindings::KeybindingConfig::from_toml("[canvas]\npreset = \"vim\"\n")
            .unwrap();
    let profile = config.canvas_profile().unwrap();

    let esc = [KeyStroke {
        code: KeyCode::Esc,
        modifiers: KeyModifiers::NONE,
    }];
    assert_eq!(
        profile.current().lookup_action(AppMode::Ins, &esc).0,
        Some(&CanvasKeyAction::Exit),
    );
}

#[test]
fn handle_paste_is_a_noop_without_a_focused_canvas_widget() {
    // No canvas hook registered, so there is nothing to receive the paste.
    let mut app =
        TuiPages::<WidgetAppTypes>::builder(View::Form, widget_page, WidgetHandler).build();
    let mut state = WidgetState::default();
    app.refresh_page(&state);

    let out = app.handle_paste("ignored", &mut state).unwrap();

    assert_eq!(out.status, TuiPagesStatus::Cancelled);
    assert_eq!(state.editor.data_provider().field_value(0), "");
}

#[test]
fn canvas_form_editor_builder_hands_off_focus_at_boundaries() {
    let mut app = TuiPages::<WidgetAppTypes>::builder(View::Form, widget_page, WidgetHandler)
        .canvas_form_editor(tui_pages::ComponentId(0))
        .build();
    let mut state = WidgetState::default();
    app.refresh_page(&state);

    let output = app.handle_key(key(KeyCode::Down), &mut state).unwrap();

    assert_eq!(output.status, TuiPagesStatus::ActionHandled);
    assert_eq!(app.focus.current(), Some(FocusTarget::Button(0)));
}

#[test]
fn canvas_textarea_widget_builder_owns_enter_edit_and_exit_flow() {
    let mut app = TuiPages::<WidgetAppTypes>::builder(View::Form, widget_page, WidgetHandler)
        .canvas_textarea_widget(tui_pages::ComponentId(0))
        .build();
    let mut state = WidgetState::default();
    app.refresh_page(&state);

    app.handle_key(key(KeyCode::Enter), &mut state).unwrap();
    app.handle_key(key(KeyCode::Char('i')), &mut state).unwrap();
    app.handle_key(
        KeyEvent::new(KeyCode::Char('A'), KeyModifiers::SHIFT),
        &mut state,
    )
    .unwrap();
    app.handle_key(key(KeyCode::Esc), &mut state).unwrap();
    app.handle_key(
        KeyEvent::new(KeyCode::Char('g'), KeyModifiers::CONTROL),
        &mut state,
    )
    .unwrap();

    assert_eq!(state.textarea.text(), "A");
    assert!(!state.textarea_entered);
    assert_eq!(app.focus.current(), Some(FocusTarget::Button(0)));
}

#[test]
fn canvas_textarea_widget_builder_uses_default_commandline() {
    let mut app = TuiPages::<WidgetAppTypes>::builder(View::Form, widget_page, WidgetHandler)
        .canvas_textarea_widget(tui_pages::ComponentId(0))
        .build();
    let mut state = WidgetState::default();
    state.textarea = canvas::TextAreaState::from_text("first\nsecond");
    state.textarea.use_default_commandline();
    app.refresh_page(&state);

    app.handle_key(key(KeyCode::Enter), &mut state).unwrap();
    app.handle_key(key(KeyCode::Char(':')), &mut state).unwrap();
    for ch in "set number".chars() {
        app.handle_key(key(KeyCode::Char(ch)), &mut state).unwrap();
    }
    app.handle_key(key(KeyCode::Enter), &mut state).unwrap();

    assert_eq!(
        state.textarea.line_number_mode(),
        canvas::TextAreaLineNumberMode::Absolute
    );
}

#[test]
fn helix_textarea_widget_uses_keybinding_engine_without_commandline() {
    let mut app = TuiPages::<WidgetAppTypes>::builder(View::Form, widget_page, WidgetHandler)
        .canvas_textarea_widget_with_preset(
            tui_pages::ComponentId(0),
            canvas::BuiltinCanvasKeybindingPreset::Helix,
        )
        .build();
    let mut state = WidgetState::default();
    state.textarea = canvas::TextAreaState::from_text("abc");
    app.refresh_page(&state);

    app.handle_key(key(KeyCode::Enter), &mut state).unwrap();
    assert_eq!(state.textarea.mode(), AppMode::Nor);

    app.handle_key(key(KeyCode::Char('x')), &mut state).unwrap();

    assert_ne!(state.textarea.text(), "abcx");
    assert_eq!(state.textarea.mode(), AppMode::Nor);

    app.handle_key(key(KeyCode::Char('v')), &mut state).unwrap();
    assert_eq!(state.textarea.mode(), AppMode::Sel);

    app.handle_key(key(KeyCode::Esc), &mut state).unwrap();

    assert_eq!(state.textarea.mode(), AppMode::Nor);
    assert!(state.textarea_entered);
}

#[test]
fn canvas_textarea_widget_builder_treats_unentered_widget_as_one_focus_stop() {
    let mut app = TuiPages::<WidgetAppTypes>::builder(View::Form, widget_page, WidgetHandler)
        .canvas_textarea_widget(tui_pages::ComponentId(0))
        .build();
    let mut state = WidgetState::default();
    app.refresh_page(&state);

    app.handle_key(key(KeyCode::Char('j')), &mut state).unwrap();

    assert_eq!(app.focus.current(), Some(FocusTarget::Button(0)));
    assert!(!state.textarea_entered);
}

#[test]
fn canvas_textinput_widget_builder_dispatches_raw_text_and_submit_focus() {
    let mut app = TuiPages::<WidgetAppTypes>::builder(View::Form, widget_page, WidgetHandler)
        .canvas_textinput_widget(tui_pages::ComponentId(0))
        .build();
    let mut state = WidgetState::default();
    app.refresh_page(&state);

    app.handle_key(key(KeyCode::Enter), &mut state).unwrap();
    app.handle_key(key(KeyCode::Char('i')), &mut state).unwrap();
    app.handle_key(
        KeyEvent::new(KeyCode::Char('A'), KeyModifiers::SHIFT),
        &mut state,
    )
    .unwrap();
    app.handle_key(key(KeyCode::Enter), &mut state).unwrap();

    assert_eq!(state.textinput.text(), "A");
    assert!(!state.textinput_entered);
    assert_eq!(app.focus.current(), Some(FocusTarget::Button(0)));
}

#[test]
fn canvas_textinput_widget_builder_updates_inline_suggestion_suffix() {
    let mut app = TuiPages::<WidgetAppTypes>::builder(View::Form, widget_page, WidgetHandler)
        .canvas_textinput_widget(tui_pages::ComponentId(0))
        .build();
    let mut state = WidgetState::default();
    app.refresh_page(&state);

    app.handle_key(key(KeyCode::Enter), &mut state).unwrap();
    app.handle_key(key(KeyCode::Char('i')), &mut state).unwrap();
    app.handle_key(key(KeyCode::Char('a')), &mut state).unwrap();

    assert_eq!(state.textinput.text(), "a");
    assert_eq!(state.textinput.suggestion_suffix(), Some("dmin"));

    app.handle_key(key(KeyCode::Tab), &mut state).unwrap();

    assert_eq!(state.textinput.text(), "admin");
    assert_eq!(state.textinput.suggestion_suffix(), None);
}

fn shift(ch: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(ch), KeyModifiers::SHIFT)
}

fn press_all(app: &mut WidgetApp, state: &mut WidgetState, keys: &[KeyEvent]) {
    for key in keys {
        app.handle_key(*key, state).unwrap();
    }
}

/// An entered textarea using `preset`, holding `text`.
fn entered_textarea_app(
    preset: canvas::BuiltinCanvasKeybindingPreset,
    text: &str,
) -> (WidgetApp, WidgetState) {
    let mut app = TuiPages::<WidgetAppTypes>::builder(View::Form, widget_page, WidgetHandler)
        .canvas_textarea_widget_with_preset(tui_pages::ComponentId(0), preset)
        .build();
    let mut state = WidgetState::default();
    state.textarea = canvas::TextAreaState::from_text(text);
    app.refresh_page(&state);
    app.handle_key(key(KeyCode::Enter), &mut state).unwrap();
    assert!(state.textarea_entered);
    assert_eq!(state.textarea.mode(), AppMode::Nor);
    (app, state)
}

#[test]
fn hosted_textarea_open_line_above_inserts_and_repeats() {
    for preset in [
        canvas::BuiltinCanvasKeybindingPreset::Vim,
        canvas::BuiltinCanvasKeybindingPreset::Helix,
    ] {
        let (mut app, mut state) = entered_textarea_app(preset, "a");

        press_all(
            &mut app,
            &mut state,
            &[shift('O'), shift('X'), key(KeyCode::Esc)],
        );
        assert_eq!(state.textarea.text(), "X\na", "{preset:?}: O inserts above");
        assert_eq!(state.textarea.mode(), AppMode::Nor);

        app.handle_key(key(KeyCode::Char('.')), &mut state).unwrap();
        assert_eq!(state.textarea.text(), "X\nX\na", "{preset:?}: . repeats O");
        assert!(state.textarea_entered);
    }
}

#[test]
fn shift_o_opens_line_above_in_hosted_textarea() {
    let (mut app, mut state) =
        entered_textarea_app(canvas::BuiltinCanvasKeybindingPreset::Vim, "a\nb");
    app.handle_key(key(KeyCode::Char('j')), &mut state).unwrap();
    assert_eq!(state.textarea.current_field(), 1);

    app.handle_key(shift('o'), &mut state).unwrap();

    assert_eq!(state.textarea.text(), "a\n\nb");
    assert_eq!(state.textarea.current_field(), 1);
    assert_eq!(state.textarea.mode(), AppMode::Ins);
}

#[test]
fn shift_o_opens_line_above_in_hosted_form() {
    let mut app = TuiPages::<WidgetAppTypes>::builder(View::Form, widget_page, WidgetHandler)
        .canvas_form_editor(tui_pages::ComponentId(0))
        .build();
    let mut state = WidgetState::default();
    state.editor = FormEditor::new(Provider::new(&["a", "b", "c"]));
    app.refresh_page(&state);
    app.handle_key(key(KeyCode::Char('j')), &mut state).unwrap();
    assert_eq!(state.editor.current_field(), 1);

    app.handle_key(shift('o'), &mut state).unwrap();

    assert_eq!(state.editor.current_field(), 0, "Shift+o is O, not o");
    assert_eq!(state.editor.mode(), AppMode::Ins);
}

#[test]
fn unentered_textarea_with_navigation_defaults_enters_on_enter() {
    for (preset, vim) in [
        (canvas::BuiltinCanvasKeybindingPreset::Vim, true),
        (canvas::BuiltinCanvasKeybindingPreset::Helix, false),
    ] {
        let builder = TuiPages::<WidgetAppTypes>::builder(View::Form, widget_page, WidgetHandler)
            .canvas_textarea_widget_with_preset(tui_pages::ComponentId(0), preset);
        let builder = if vim {
            builder.vim_defaults()
        } else {
            builder.helix_defaults()
        };
        let mut app = builder.unwrap().build();
        let mut state = WidgetState::default();
        state.textarea = canvas::TextAreaState::from_text("a");
        app.refresh_page(&state);

        app.handle_key(key(KeyCode::Enter), &mut state).unwrap();
        assert!(state.textarea_entered, "{preset:?}: Enter enters the textarea");
        assert_eq!(
            app.focus.current(),
            Some(FocusTarget::Component(tui_pages::ComponentId(0)))
        );

        app.handle_key(shift('O'), &mut state).unwrap();
        assert_eq!(state.textarea.text(), "\na", "{preset:?}: O opens a line above");
        assert_eq!(state.textarea.mode(), AppMode::Ins);
    }
}

#[test]
fn active_textarea_commandline_owns_vertical_keys_text_and_paste() {
    let mut app = TuiPages::<WidgetAppTypes>::builder(View::Form, widget_page, WidgetHandler)
        .canvas_textarea_widget(tui_pages::ComponentId(0))
        .bind(modes::GLOBAL, "q", WidgetAction::Quit)
        .build();
    let mut state = WidgetState::default();
    state.textarea = canvas::TextAreaState::from_text("first\nsecond");
    state.textarea.use_default_commandline();
    app.refresh_page(&state);
    app.handle_key(key(KeyCode::Enter), &mut state).unwrap();

    app.handle_key(key(KeyCode::Char(':')), &mut state).unwrap();
    assert!(canvas::CanvasTextAreaHost::commandline_active(&state.textarea));

    press_all(&mut app, &mut state, &[key(KeyCode::Up), key(KeyCode::Down)]);
    assert!(state.textarea_entered, "Up/Down browse prompt history");
    assert_eq!(
        app.focus.current(),
        Some(FocusTarget::Component(tui_pages::ComponentId(0)))
    );

    let output = app.handle_key(key(KeyCode::Char('q')), &mut state).unwrap();
    assert!(!output.quit_requested, "the prompt owns its characters");
    assert!(state.actions.is_empty());

    let output = app.handle_paste("w", &mut state).unwrap();
    assert_eq!(output.status, TuiPagesStatus::TextHandled);
    let commandline = state.textarea.commandline().unwrap().state();
    assert!(commandline.is_active());
    assert_eq!(commandline.input(), "qw");
    assert_eq!(state.textarea.text(), "first\nsecond");
    assert_eq!(state.textarea.mode(), AppMode::Nor);
}

#[test]
fn textarea_boundary_exit_leaves_only_from_plain_normal_mode_moves() {
    // Normal mode: Down on the last line hands focus on and leaves the widget.
    let (mut app, mut state) =
        entered_textarea_app(canvas::BuiltinCanvasKeybindingPreset::Vim, "one\ntwo");
    press_all(&mut app, &mut state, &[key(KeyCode::Down), key(KeyCode::Down)]);
    assert!(!state.textarea_entered);
    assert_eq!(app.focus.current(), Some(FocusTarget::Button(0)));

    let stays = |state: &WidgetState, app: &WidgetApp, why: &str| {
        assert!(state.textarea_entered, "{why}");
        assert_eq!(
            app.focus.current(),
            Some(FocusTarget::Component(tui_pages::ComponentId(0))),
            "{why}"
        );
    };

    // Select mode.
    let (mut app, mut state) =
        entered_textarea_app(canvas::BuiltinCanvasKeybindingPreset::Vim, "one");
    press_all(
        &mut app,
        &mut state,
        &[key(KeyCode::Char('v')), key(KeyCode::Up), key(KeyCode::Down)],
    );
    stays(&state, &app, "select mode keeps Up/Down");
    assert_eq!(state.textarea.mode(), AppMode::Sel);

    // Insert mode.
    let (mut app, mut state) =
        entered_textarea_app(canvas::BuiltinCanvasKeybindingPreset::Vim, "one");
    press_all(
        &mut app,
        &mut state,
        &[key(KeyCode::Char('i')), key(KeyCode::Up), key(KeyCode::Down)],
    );
    stays(&state, &app, "insert mode keeps Up/Down");
    assert_eq!(state.textarea.mode(), AppMode::Ins);

    // Modified vertical keys.
    let (mut app, mut state) =
        entered_textarea_app(canvas::BuiltinCanvasKeybindingPreset::Vim, "one");
    press_all(
        &mut app,
        &mut state,
        &[
            KeyEvent::new(KeyCode::Up, KeyModifiers::ALT),
            KeyEvent::new(KeyCode::Up, KeyModifiers::SHIFT),
            KeyEvent::new(KeyCode::Down, KeyModifiers::ALT),
            KeyEvent::new(KeyCode::Down, KeyModifiers::SHIFT),
        ],
    );
    stays(&state, &app, "Alt/Shift+Up/Down are not boundary moves");

    // Mid-operator: `d` then Down is a motion for the operator.
    let (mut app, mut state) =
        entered_textarea_app(canvas::BuiltinCanvasKeybindingPreset::Vim, "one");
    press_all(
        &mut app,
        &mut state,
        &[key(KeyCode::Char('d')), key(KeyCode::Down)],
    );
    stays(&state, &app, "a pending operator owns Down");
}

fn entered_textinput_app() -> (WidgetApp, WidgetState) {
    let mut app = TuiPages::<WidgetAppTypes>::builder(View::Form, widget_page, WidgetHandler)
        .canvas_textinput_widget(tui_pages::ComponentId(0))
        .build();
    let mut state = WidgetState::default();
    state.textinput = canvas::TextInputState::from_text("xyz");
    app.refresh_page(&state);
    app.handle_key(key(KeyCode::Enter), &mut state).unwrap();
    assert!(state.textinput_entered);
    assert_eq!(state.textinput.mode(), AppMode::Nor);
    (app, state)
}

#[test]
fn textinput_esc_leaves_modes_and_pending_commands_before_the_field() {
    let (mut app, mut state) = entered_textinput_app();

    press_all(&mut app, &mut state, &[key(KeyCode::Char('i')), key(KeyCode::Esc)]);
    assert_eq!(state.textinput.mode(), AppMode::Nor, "Esc leaves insert");
    assert!(state.textinput_entered);

    press_all(&mut app, &mut state, &[key(KeyCode::Char('v')), key(KeyCode::Esc)]);
    assert_eq!(state.textinput.mode(), AppMode::Nor, "Esc leaves select");
    assert!(state.textinput_entered);

    press_all(&mut app, &mut state, &[key(KeyCode::Char('f')), key(KeyCode::Esc)]);
    assert!(state.textinput_entered, "Esc cancels a pending f");
    assert!(!canvas::CanvasTextInputHost::is_sequence_pending(&state.textinput));

    press_all(&mut app, &mut state, &[key(KeyCode::Char('d')), key(KeyCode::Esc)]);
    assert!(state.textinput_entered, "Esc cancels a pending d");
    assert!(!canvas::CanvasTextInputHost::is_sequence_pending(&state.textinput));
    assert_eq!(state.textinput.text(), "xyz");

    app.handle_key(key(KeyCode::Esc), &mut state).unwrap();
    assert!(!state.textinput_entered, "a clean Esc leaves the field");
}

// --- Full-surface re-export proof ---------------------------------------------

/// Compile-time proof that the single `canvas` feature re-exports every canvas
/// surface through `tui_pages::canvas`. If any surface stopped being enabled by
/// the unified feature, this test would fail to compile.
#[test]
fn every_canvas_surface_is_reachable_through_tui_pages() {
    // Base + result types.
    let _action = CanvasAction::InsertChar('a');
    let _result: canvas::ActionResult = canvas::ActionResult::Success;
    let _: Option<canvas::EditorState> = None;

    // GUI: themes, display options, renderers.
    let _theme = canvas::DefaultCanvasTheme::default();
    let _opts = canvas::CanvasDisplayOptions {
        max_label_width: 18,
        max_input_width: Some(40),
        row_input_width: Some(|row, available| match row {
            0 => 12.min(available),
            1 => 40.min(available),
            _ => available,
        }),
        ..Default::default()
    };
    let _overflow: Option<canvas::OverflowMode> = None;
    // `render_canvas_default` draws into a ratatui `Frame`; we only prove the
    // path resolves (rendering needs a live terminal/frame to call).
    let _render = canvas::render_canvas_default::<Provider>;
    let _render_unmanaged_cursor = canvas::render_canvas_default_unmanaged_cursor::<Provider>;
    let _render_with_suggestions = canvas::render_canvas_with_suggestions_default::<Provider>;
    let _render_with_suggestions_options =
        canvas::render_canvas_with_suggestions_default_options::<Provider>;

    // Cursor style.
    let _cursor: Option<canvas::CursorManager> = None;
    let _cursor_mode = canvas::update_cursor_style_for_mode;
    let _default_cursor_mode = canvas::update_default_cursor_style;
    let _default_cursor_behavior = canvas::DefaultCursorBehavior::Hidden;

    // Suggestions.
    let _trigger = canvas::SuggestionTrigger::WhenFieldStarts;
    let _query = canvas::SuggestionQuery::whole_field("q");
    let _: Option<canvas::SuggestionItem> = None;

    // Validation.
    let _: Option<canvas::ValidationConfig> = None;
    let _: Option<canvas::ValidationRule> = None;
    let _: Option<canvas::DisplayMask> = None;
    let _: Option<canvas::ValidationSummary> = None;

    // Computed.
    let _: Option<canvas::ComputedState> = None;

    // Textarea / textinput widgets.
    let _: Option<canvas::TextAreaState> = None;
    let _: Option<canvas::TextAreaCommandLineState> = None;
    let _line_numbers = canvas::TextAreaLineNumberMode::Absolute;
    let _search_match = canvas::TextAreaSearchMatch {
        line: 0,
        start: 0,
        end: 1,
    };
    let _: Option<canvas::TextInputProvider> = None;

    // Command line.
    let _commandline = canvas::CommandLineState::new();
    let _commandline_widget = canvas::CommandLine::default();
    let _commandline_mode = canvas::CommandLineMode::Command;
    let _commandline_submit = canvas::CommandLineSubmit::Command("write".to_string());
    let _parsed = canvas::parse_command_line("set number");
    let _args = canvas::parse_command_args("set number");
    let _registry = canvas::CommandLineRegistry::new();
    let _command = canvas::CommandLineCommand::new("write");
    let _: Option<canvas::CommandLineEventOutcome> = None;
    let _: Option<canvas::CommandLinePlacement> = None;
    let _: Option<canvas::CommandLineDispatchError> = None;
    let _: Option<canvas::CommandLineParseError> = None;
    let _: Option<canvas::CommandLineParsedCommand> = None;
    let _: Option<canvas::CommandLineCommandInvocation> = None;
    let _: Option<canvas::CommandLineRegistrationError> = None;

    // Keybindings + host handoff. `CanvasKeyBindings` is built from mode->binding maps.
    let empty = std::collections::HashMap::new();
    let _keybindings = canvas::CanvasKeyBindings::from_mode_maps(&empty, &empty, &empty);
    let _builtin_bindings =
        canvas::default_builtin_action_bindings(canvas::BuiltinCanvasKeybindingPreset::Vim);
    let _helix_bindings = canvas::default_helix_action_bindings();
    let _emacs_bindings = canvas::default_emacs_action_bindings();
    let _: Option<canvas::CanvasActionKeyBinding> = None;
    let _: Option<canvas::KeyEventOutcome> = None;
    let _: Option<canvas::CanvasKeyAction> = None;
    let _: Option<canvas::HostKeyEventOutcome> = None;
    let _: Option<canvas::CanvasKeyDispatchOutcome> = None;
    let _: Option<canvas::CanvasTextWidgetOutcome> = None;

    // Crossterm session helpers.
    let _: Option<canvas::CrosstermInputOptions> = None;

    // Touch a value so the bindings are not all dead.
    assert!(_action.is_editing_action());
    assert!(_result.is_success());
    let _ = (
        _theme,
        _opts,
        _trigger,
        _query,
        _keybindings,
        _builtin_bindings,
        _helix_bindings,
        _emacs_bindings,
        _render,
        _render_unmanaged_cursor,
        _render_with_suggestions,
        _render_with_suggestions_options,
        _cursor_mode,
        _default_cursor_mode,
        _default_cursor_behavior,
        _commandline,
        _commandline_widget,
        _commandline_mode,
        _commandline_submit,
        _parsed,
        _args,
        _registry,
        _command,
        _line_numbers,
        _search_match,
    );
}

#[test]
fn canvas_suggestions_renderer_honors_per_row_input_width_options() {
    use ratatui::{Terminal, backend::TestBackend, layout::Rect};

    fn row_width(row: usize, available: u16) -> u16 {
        match row {
            0 => 8.min(available),
            1 => 31.min(available),
            _ => available,
        }
    }

    let mut editor = FormEditor::new(Provider::new(&["short", "wide"]));
    let _ = editor.execute(CanvasAction::MoveDown);

    let backend = TestBackend::new(80, 10);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut active_rect = None;

    terminal
        .draw(|frame| {
            active_rect = canvas::render_canvas_with_suggestions_default_options(
                frame,
                frame.area(),
                Rect::new(0, 0, 80, 10),
                &editor,
                canvas::CanvasDisplayOptions {
                    max_label_width: 10,
                    max_input_width: None,
                    row_input_width: Some(row_width),
                    ..Default::default()
                },
            );
        })
        .unwrap();

    assert_eq!(active_rect.map(|rect| rect.width), Some(31));
}

#[test]
fn theme_styles_render_current_form_label_with_selected_linenr_color() {
    use ratatui::{Terminal, backend::TestBackend, layout::Rect, style::Color};
    use std::fs;

    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("test.toml"),
        r##"
"ui.text" = { fg = "line" }
"ui.linenr" = { fg = "line" }
"ui.linenr.selected" = { fg = "line_selected" }
"ui.cursorline.primary" = { bg = "cursorline" }

[palette]
line = "blue"
line_selected = "yellow"
cursorline = "light-gray"
"##,
    )
    .unwrap();
    let loader = tui_pages::ThemeLoader::new(vec![dir.path().to_path_buf()]);
    let raw_theme = loader.load("test").unwrap();
    let styles = tui_pages::ThemeStyles::from_theme(&raw_theme);
    let mut editor = FormEditor::new(Provider::new(&["one", "two"]));
    editor.exit_edit_mode().unwrap();

    let backend = TestBackend::new(24, 4);
    let mut terminal = Terminal::new(backend).unwrap();

    terminal
        .draw(|frame| {
            canvas::render_canvas_with_options(
                frame,
                Rect::new(0, 0, 24, 4),
                &editor,
                &styles,
                canvas::CanvasDisplayOptions {
                    max_label_width: 8,
                    max_input_width: None,
                    row_input_width: None,
                    ..Default::default()
                },
            );
        })
        .unwrap();

    let buffer = terminal.backend().buffer();
    assert_eq!(buffer[(0, 0)].fg, Color::Yellow);
    assert_eq!(buffer[(0, 1)].fg, Color::Blue);
}

// --- Shared prefixes across input layers --------------------------------------
//
// A multi-key prefix is not owned by one layer. `g` can open a host binding
// (`g d`) and a Helix goto motion (`g h`) at the same time, so both layers hold
// it and the key that follows decides which one resolves. These tests pin that
// contract down from both directions.

type WidgetApp = TuiPages<WidgetAppTypes>;

/// A Helix textarea, entered and in normal mode, alongside a host binding whose
/// sequence starts with the same key as the editor's goto motions.
fn helix_textarea_app_with_host_g_binding(binding: &str) -> (WidgetApp, WidgetState) {
    let page: fn(&View, &WidgetState, Option<&FocusTarget<usize>>) -> PageSpec<WidgetAppTypes> =
        widget_page;
    let mut app = TuiPages::<WidgetAppTypes>::builder(View::Form, page, WidgetHandler)
        .canvas_textarea_widget_with_preset(
            tui_pages::ComponentId(0),
            canvas::BuiltinCanvasKeybindingPreset::Helix,
        )
        .bind(modes::GLOBAL, binding, WidgetAction::GoToDefinition)
        .build();
    let mut state = WidgetState::default();
    state.textarea = canvas::TextAreaState::from_text("hello world");
    app.refresh_page(&state);

    // Enter the widget, then park the cursor away from the line start so a
    // `gh` motion is observable.
    app.handle_key(key(KeyCode::Enter), &mut state).unwrap();
    assert_eq!(state.textarea.mode(), AppMode::Nor);
    for _ in 0..4 {
        app.handle_key(key(KeyCode::Char('l')), &mut state).unwrap();
    }
    assert_ne!(state.textarea.cursor_position(), 0);

    (app, state)
}

#[test]
fn shared_prefix_reports_hints_from_every_layer_holding_it() {
    let (mut app, mut state) = helix_textarea_app_with_host_g_binding("g d");

    let output = app.handle_key(key(KeyCode::Char('g')), &mut state).unwrap();

    let TuiPagesStatus::Waiting(hints) = output.status else {
        panic!("expected a shared prefix to keep waiting");
    };

    let host: Vec<_> = hints
        .iter()
        .filter_map(|hint| hint.action.action().map(|action| (hint.key, action)))
        .collect();
    assert_eq!(
        host,
        vec![(
            tui_pages::KeyChord::new(KeyCode::Char('d'), KeyModifiers::empty()),
            &WidgetAction::GoToDefinition
        )],
        "the host's own binding must be listed"
    );

    let editor: Vec<_> = hints
        .iter()
        .filter_map(|hint| hint.action.layer_action())
        .collect();
    for expected in [
        "move_line_start",
        "move_line_end",
        "move_first_line",
        "move_last_line",
        "goto_first_nonwhitespace",
    ] {
        assert!(
            editor.contains(&expected),
            "expected the Helix goto motions to be listed, got {editor:?}"
        );
    }
}

#[test]
fn canvas_only_prefix_is_reported_by_the_runtime() {
    let page: fn(&View, &WidgetState, Option<&FocusTarget<usize>>) -> PageSpec<WidgetAppTypes> =
        widget_page;
    let mut app = TuiPages::<WidgetAppTypes>::builder(View::Form, page, WidgetHandler)
        .canvas_textarea_widget_with_preset(
            tui_pages::ComponentId(0),
            canvas::BuiltinCanvasKeybindingPreset::Helix,
        )
        .build();
    let mut state = WidgetState::default();
    state.textarea = canvas::TextAreaState::from_text("hello world");
    app.refresh_page(&state);
    app.handle_key(key(KeyCode::Enter), &mut state).unwrap();

    let output = app.handle_key(key(KeyCode::Char('g')), &mut state).unwrap();

    assert!(matches!(output.status, TuiPagesStatus::Waiting(_)));
    assert_eq!(
        app.input_prefix(),
        &[tui_pages::KeyChord::new(
            KeyCode::Char('g'),
            KeyModifiers::empty()
        )]
    );
    assert!(app.input_active());
}

#[test]
fn handler_reset_stops_the_current_key_before_a_canvas_hook_can_hold_it() {
    for quit in [false, true] {
        let mut app = TuiPages::<WidgetAppTypes>::builder(View::Form, widget_page, WidgetHandler)
            .canvas_textarea_widget_with_preset(
                tui_pages::ComponentId(0),
                canvas::BuiltinCanvasKeybindingPreset::Helix,
            )
            .bind(modes::GLOBAL, "f12 g", WidgetAction::ResetRouting { quit })
            .build();
        let mut state = WidgetState {
            textarea: canvas::TextAreaState::from_text("hello world"),
            ..WidgetState::default()
        };
        app.handle_key(key(KeyCode::Enter), &mut state).unwrap();
        assert!(state.textarea_entered);
        for _ in 0..4 {
            app.handle_key(key(KeyCode::Char('l')), &mut state).unwrap();
        }
        let cursor = state.textarea.cursor_position();
        assert!(cursor > 1);

        let output = app.handle_key(key(KeyCode::F(12)), &mut state).unwrap();
        assert!(matches!(output.status, TuiPagesStatus::Waiting(_)));
        assert!(app.input_active());

        let output = app.handle_key(key(KeyCode::Char('g')), &mut state).unwrap();
        assert_eq!(output.status, TuiPagesStatus::ActionHandled);
        assert_eq!(output.quit_requested, quit);
        assert_eq!(state.actions, [WidgetAction::ResetRouting { quit }]);
        assert!(!app.input_active());

        app.handle_key(key(KeyCode::Char('h')), &mut state).unwrap();
        assert_eq!(state.textarea.cursor_position(), cursor - 1);
        let output = app.handle_key(key(KeyCode::Char('g')), &mut state).unwrap();
        assert!(matches!(output.status, TuiPagesStatus::Waiting(_)));
    }
}

#[test]
fn shared_prefix_dispatches_to_whichever_layer_binds_the_next_key() {
    // The editor's continuation resolves in the editor.
    let (mut app, mut state) = helix_textarea_app_with_host_g_binding("g d");
    app.handle_key(key(KeyCode::Char('g')), &mut state).unwrap();
    app.handle_key(key(KeyCode::Char('h')), &mut state).unwrap();
    assert_eq!(
        state.textarea.cursor_position(),
        0,
        "gh moved to line start"
    );
    assert!(state.actions.is_empty(), "no host action should have fired");

    // The host's continuation resolves in the host.
    let (mut app, mut state) = helix_textarea_app_with_host_g_binding("g d");
    let before = state.textarea.cursor_position();
    app.handle_key(key(KeyCode::Char('g')), &mut state).unwrap();
    app.handle_key(key(KeyCode::Char('d')), &mut state).unwrap();
    assert_eq!(state.actions, vec![WidgetAction::GoToDefinition]);
    assert_eq!(
        state.textarea.cursor_position(),
        before,
        "the editor must not also act on the resolved sequence"
    );
}

#[test]
fn a_host_binding_overrides_the_editors_binding_for_the_same_sequence() {
    // `g h` is bound both by the host and by the Helix preset. The host wins:
    // layer order puts the keymap first in command contexts.
    let (mut app, mut state) = helix_textarea_app_with_host_g_binding("g h");
    let before = state.textarea.cursor_position();

    app.handle_key(key(KeyCode::Char('g')), &mut state).unwrap();
    let output = app.handle_key(key(KeyCode::Char('h')), &mut state).unwrap();

    assert_eq!(output.status, TuiPagesStatus::ActionHandled);
    assert_eq!(state.actions, vec![WidgetAction::GoToDefinition]);
    assert_eq!(
        state.textarea.cursor_position(),
        before,
        "the editor's own gh must not also run"
    );
}

#[test]
fn the_losing_layer_does_not_keep_holding_the_abandoned_prefix() {
    // `g d` resolves in the host while the editor is also holding `g`. If the
    // editor kept that prefix, the next `h` would be read as `gh` instead of a
    // plain leftward motion.
    let (mut app, mut state) = helix_textarea_app_with_host_g_binding("g d");
    app.handle_key(key(KeyCode::Char('g')), &mut state).unwrap();
    app.handle_key(key(KeyCode::Char('d')), &mut state).unwrap();

    let before = state.textarea.cursor_position();
    app.handle_key(key(KeyCode::Char('h')), &mut state).unwrap();

    assert_eq!(
        state.textarea.cursor_position(),
        before - 1,
        "h must move one left, not jump to the line start"
    );
}

#[test]
fn resetting_routing_abandons_the_canvas_prefix_before_the_next_key() {
    let (mut app, mut state) = helix_textarea_app_with_host_g_binding("g d");
    app.handle_key(key(KeyCode::Char('g')), &mut state).unwrap();
    app.reset_input_routing();

    assert!(app.input_prefix().is_empty());
    assert!(!app.input_active());
    let before = state.textarea.cursor_position();
    app.handle_key(key(KeyCode::Char('h')), &mut state).unwrap();

    assert_eq!(
        state.textarea.cursor_position(),
        before - 1,
        "h must be fresh input after routing is reset"
    );
}

#[test]
fn a_shared_prefix_that_resolves_nowhere_is_cancelled_rather_than_typed() {
    let (mut app, mut state) = helix_textarea_app_with_host_g_binding("g d");
    let text_before = state.textarea.text();

    app.handle_key(key(KeyCode::Char('g')), &mut state).unwrap();
    let output = app.handle_key(key(KeyCode::Char('q')), &mut state).unwrap();

    assert_eq!(output.status, TuiPagesStatus::Cancelled);
    assert_eq!(
        state.textarea.text(),
        text_before,
        "a dead sequence's final key must not be typed as text"
    );
    assert!(state.actions.is_empty());
}

#[test]
fn a_dead_sequence_swallows_its_final_key_even_when_only_one_layer_held_it() {
    // `q` starts a host binding the editor knows nothing about, so the keymap is
    // the only layer holding the prefix. `q x` is unbound: the sequence dies.
    // The `x` must not then be re-offered to the editor as a fresh key — in a
    // modal editor an aborted sequence swallows the key that aborted it.
    let (mut app, mut state) = helix_textarea_app_with_host_g_binding("q d");
    let text_before = state.textarea.text();

    app.handle_key(key(KeyCode::Char('q')), &mut state).unwrap();
    let output = app.handle_key(key(KeyCode::Char('x')), &mut state).unwrap();

    assert_eq!(output.status, TuiPagesStatus::Cancelled);
    assert_eq!(
        state.textarea.text(),
        text_before,
        "the aborted sequence's final key must not run as an editor command"
    );
}

#[test]
fn a_prefix_waits_indefinitely_and_only_ends_by_resolving_or_cancelling() {
    // A prefix has no clock. Nothing but a resolving key, a key that resolves
    // nowhere, or an explicit reset can end it — so an arbitrary number of
    // intervening no-op passes over the runtime must leave `g` still armed.
    let (mut app, mut state) = helix_textarea_app_with_host_g_binding("g d");
    app.handle_key(key(KeyCode::Char('g')), &mut state).unwrap();

    for _ in 0..100 {
        app.refresh_page(&state);
        assert!(app.input_active(), "the prefix must stay armed");
    }

    app.handle_key(key(KeyCode::Char('d')), &mut state).unwrap();
    assert_eq!(
        state.actions,
        vec![WidgetAction::GoToDefinition],
        "the sequence still resolves however long it was left waiting"
    );
    assert!(!app.input_active());
}

#[test]
fn esc_cancels_a_pending_prefix_in_every_layer_holding_it() {
    // Esc is bound to nothing under `g` in either layer, so it resolves nowhere
    // and both layers drop the prefix. This is the deliberate way out of a
    // chord now that no timeout can end one; any other unbound key does the
    // same, Ctrl+G included.
    let (mut app, mut state) = helix_textarea_app_with_host_g_binding("g d");
    app.handle_key(key(KeyCode::Char('g')), &mut state).unwrap();
    assert!(app.input_active());

    let output = app.handle_key(key(KeyCode::Esc), &mut state).unwrap();

    assert_eq!(output.status, TuiPagesStatus::Cancelled);
    assert!(app.input_prefix().is_empty());
    assert!(!app.input_active());
    assert!(state.actions.is_empty());

    // The abandoned prefix must not survive into the next key: `h` is a plain
    // leftward motion, not the `gh` it would be if the editor still held `g`.
    let before = state.textarea.cursor_position();
    app.handle_key(key(KeyCode::Char('h')), &mut state).unwrap();
    assert_eq!(state.textarea.cursor_position(), before - 1);
}

#[test]
fn key_releases_neither_run_actions_nor_disturb_a_pending_sequence() {
    let (mut app, mut state) = helix_textarea_app_with_host_g_binding("g d");
    let release =
        |code| KeyEvent::new_with_kind(code, KeyModifiers::empty(), KeyEventKind::Release);

    app.handle_key(key(KeyCode::Char('g')), &mut state).unwrap();
    app.handle_key(release(KeyCode::Char('g')), &mut state).unwrap();
    app.handle_key(release(KeyCode::Char('d')), &mut state).unwrap();

    assert!(state.actions.is_empty(), "a released `d` must not resolve `g d`");
    assert!(app.input_active(), "the prefix survives key releases");

    app.handle_key(key(KeyCode::Char('h')), &mut state).unwrap();
    assert_eq!(state.textarea.cursor_position(), 0, "gh still resolves");
}

mod component_identity {
    use super::*;
    use tui_pages::{
        ComponentId,
        canvas::{CanvasFormEditorHost, CanvasWidgetState, DefaultCursorBehavior},
    };

    const LEFT: ComponentId = ComponentId(10);
    const RIGHT: ComponentId = ComponentId(20);

    struct App;
    struct Handler;
    struct Editors {
        left: FormEditor<Provider>,
        right: FormEditor<Provider>,
    }

    impl CanvasWidgetState for Editors {
        fn canvas_form_editor_ref(&self, id: ComponentId) -> Option<&dyn CanvasFormEditorHost> {
            match id {
                LEFT => Some(&self.left),
                RIGHT => Some(&self.right),
                _ => None,
            }
        }

        fn canvas_form_editor(&mut self, id: ComponentId) -> Option<&mut dyn CanvasFormEditorHost> {
            match id {
                LEFT => Some(&mut self.left),
                RIGHT => Some(&mut self.right),
                _ => None,
            }
        }
    }

    impl TuiApplication for App {
        type PaneState = ();
        type View = ();
        type Action = ();
        type Control = ();
        type Modal = ();
        type Pages = PageFn<Self, Editors>;
        type Handler = Handler;
        type Hooks = CanvasHooks;
    }

    impl TuiActionHandler<App, Editors> for Handler {
        type Error = std::convert::Infallible;
        type Layer = ();

        fn handle_action(
            &mut self,
            _action: (),
            _ctx: ActionContext<App>,
            _state: &mut Editors,
            _runtime: RuntimeContext<'_, App>,
        ) -> Result<ActionOutcome<App>, Self::Error> {
            Ok(ActionOutcome::none())
        }
    }

    fn page(_view: &(), _state: &Editors, _focus: Option<&FocusTarget>) -> PageSpec<App> {
        PageSpec::new()
            .target(FocusTarget::Component(LEFT))
            .target(FocusTarget::InternalComponent(RIGHT))
            .button((), ())
    }

    #[test]
    fn keys_paste_and_cursor_follow_the_focused_editor_identity() {
        let mut app = TuiPages::<App>::builder((), page, Handler)
            .canvas_form_editor(LEFT)
            .canvas_form_editor(RIGHT)
            .build();
        let mut state = Editors {
            left: FormEditor::new(Provider::new(&[""])),
            right: FormEditor::new(Provider::new(&[""])),
        };
        app.refresh_page(&state);
        app.focus.set_focus(FocusTarget::InternalComponent(RIGHT));

        app.handle_key(key(KeyCode::Char('i')), &mut state).unwrap();
        app.handle_key(key(KeyCode::Char('x')), &mut state).unwrap();
        app.handle_paste("y", &mut state).unwrap();
        assert_eq!(state.left.data_provider().field_value(0), "");
        assert_eq!(state.right.data_provider().field_value(0), "xy");
        assert_eq!(
            app.default_cursor_behavior(&state),
            DefaultCursorBehavior::Active { mode: AppMode::Ins }
        );

        app.focus.set_focus(FocusTarget::Component(LEFT));
        assert_eq!(
            app.default_cursor_behavior(&state),
            DefaultCursorBehavior::Active { mode: AppMode::Nor }
        );
        app.handle_paste("left", &mut state).unwrap();
        assert_eq!(state.left.data_provider().field_value(0), "left");
        assert_eq!(state.right.data_provider().field_value(0), "xy");

        app.focus.set_focus(FocusTarget::Button(()));
        app.handle_paste("ignored", &mut state).unwrap();
        assert_eq!(state.left.data_provider().field_value(0), "left");
        assert_eq!(state.right.data_provider().field_value(0), "xy");
        assert_eq!(
            app.default_cursor_behavior(&state),
            DefaultCursorBehavior::InactiveUnderscore
        );
    }
}

#[test]
fn text_input_page_cursor_respects_focused_canvas_widgets() {
    let pages = |view: &View, state: &WidgetState, focus: Option<&FocusTarget<usize>>| {
        widget_page(view, state, focus).accepts_text_input(true)
    };
    let state = WidgetState::default();
    let mut input = TuiPages::<WidgetAppTypes>::builder(View::Form, pages, WidgetHandler)
        .canvas_textinput_widget(tui_pages::ComponentId(0))
        .build();
    assert_eq!(
        input.default_cursor_behavior(&state),
        canvas::DefaultCursorBehavior::InactiveUnderscore
    );
    assert_eq!(input.focus.current(), Some(FocusTarget::Component(tui_pages::ComponentId(0))));
    assert!(!state.textinput_entered);

    let mut editor = TuiPages::<WidgetAppTypes>::builder(View::Form, pages, WidgetHandler)
        .canvas_form_editor(tui_pages::ComponentId(0))
        .build();
    assert_eq!(
        editor.default_cursor_behavior(&state),
        canvas::DefaultCursorBehavior::Active { mode: AppMode::Nor }
    );
}

#[test]
fn text_input_page_gets_insert_cursor_when_the_focused_canvas_widget_is_absent() {
    const MISSING: tui_pages::ComponentId = tui_pages::ComponentId(1);
    let pages = |_: &View, _: &WidgetState, _: Option<&FocusTarget<usize>>| {
        PageSpec::new()
            .target(FocusTarget::Component(MISSING))
            .accepts_text_input(true)
    };
    let state = WidgetState::default();
    let builder = || TuiPages::<WidgetAppTypes>::builder(View::Form, pages, WidgetHandler);

    for mut app in [
        builder().canvas_textinput_widget(MISSING).build(),
        builder().canvas_textarea_widget(MISSING).build(),
    ] {
        assert_eq!(
            app.default_cursor_behavior(&state),
            canvas::DefaultCursorBehavior::Active { mode: AppMode::Ins }
        );
        assert_eq!(app.focus.current(), Some(FocusTarget::Component(MISSING)));
    }
}

#[test]
fn text_input_overlay_gets_insert_cursor_over_an_unfocused_canvas_widget() {
    let pages = |view: &View, state: &WidgetState, focus: Option<&FocusTarget<usize>>| {
        widget_page(view, state, focus)
            .accepts_text_input(matches!(focus, Some(FocusTarget::Overlay(1))))
    };
    let mut app = TuiPages::<WidgetAppTypes>::builder(View::Form, pages, WidgetHandler)
        .canvas_form_editor(tui_pages::ComponentId(0))
        .build();
    let state = WidgetState::default();
    app.refresh_page(&state);
    app.focus.set_focus(FocusTarget::Button(0));

    assert_eq!(
        app.default_cursor_behavior(&state),
        canvas::DefaultCursorBehavior::InactiveUnderscore
    );
    app.apply_effect(TuiEffect::Focus(FocusIntent::Open(FocusTarget::Overlay(1))), &state);
    assert_eq!(
        app.default_cursor_behavior(&state),
        canvas::DefaultCursorBehavior::Active { mode: AppMode::Ins }
    );
}

#[test]
fn empty_text_input_page_gets_insert_cursor_without_canvas_focus() {
    let pages = |_: &View, _: &WidgetState, _: Option<&FocusTarget<usize>>| {
        PageSpec::new().accepts_text_input(true)
    };
    let mut app = TuiPages::<WidgetAppTypes>::builder(View::Form, pages, WidgetHandler).build();

    assert_eq!(
        app.default_cursor_behavior(&WidgetState::default()),
        canvas::DefaultCursorBehavior::Active { mode: AppMode::Ins }
    );
    assert_eq!(app.focus.current(), None);
}
