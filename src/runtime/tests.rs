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

    struct AppTypes;

    impl TuiApplication for AppTypes {
        type View = View;
        type Action = Action;
        type Control = ();
        type Modal = ();
        type Pages = PageFn<Self, ()>;
        type Handler = Handler;
        type Hooks = NoCanvasHooks;
        type PaneState = ();
    }

    struct Handler;

    impl TuiActionHandler<AppTypes, ()> for Handler {
        type Error = std::convert::Infallible;
        type Layer = ();

        fn handle_action(
            &mut self,
            _action: Action,
            _ctx: ActionContext<AppTypes>,
            _state: &mut (),
            _runtime: RuntimeContext<'_, AppTypes>,
        ) -> Result<ActionOutcome<AppTypes>, Self::Error> {
            Ok(ActionOutcome::none())
        }
    }

    fn page_spec(_view: &View, _state: &(), _focus: Option<&FocusTarget>) -> PageSpec<AppTypes> {
        PageSpec::new()
    }

    #[test]
    fn ordered_page_spec_keeps_controls_actions_and_section_counts_together() {
        let spec = PageSpec::<AppTypes>::new()
            .target(FocusTarget::Component(crate::ComponentId(0)))
            .button((), Action::Unhandled)
            .section(crate::SectionId(4), 3)
            .target(FocusTarget::InternalComponent(crate::ComponentId(2)))
            .target(FocusTarget::Component(crate::ComponentId(1)));
        assert_eq!(spec.focus_targets, vec![
            FocusTarget::Component(crate::ComponentId(0)), FocusTarget::Button(()),
            FocusTarget::Section(crate::SectionId(4)), FocusTarget::InternalComponent(crate::ComponentId(2)),
            FocusTarget::Component(crate::ComponentId(1)),
        ]);
        assert_eq!(spec.button_action(&()), Some(&Action::Unhandled));
        assert_eq!(spec.section_item_count(crate::SectionId(4)), Some(3));
        assert_eq!(spec.section_item_count(crate::SectionId(9)), None);

        let mut focus = FocusManager::<(), ()>::new();
        focus.apply_focus_intent(spec.into_focus_intent(None));
        focus.exit_canvas_forward();
        assert_eq!(focus.current(), Some(FocusTarget::Button(())));
        focus.next();
        assert_eq!(focus.current(), Some(FocusTarget::Section(crate::SectionId(4))));
        focus.activate();
        focus.next();
        focus.next();
        focus.next();
        assert_eq!(focus.current(), Some(FocusTarget::SectionItem { section: crate::SectionId(4), item: 2 }));
        focus.leave_section();
        focus.next();
        assert_eq!(focus.current(), Some(FocusTarget::Component(crate::ComponentId(1))));
    }

    #[test]
    fn ordered_page_spec_registration_installs_all_counts_before_selecting_an_item() {
        let mut focus = FocusManager::<(), ()>::new();
        for count in [3, 1, 0] {
            let spec = PageSpec::<AppTypes>::new().section(crate::SectionId(4), count).section(crate::SectionId(5), 2);
            focus.apply_focus_intent(spec.into_focus_intent(Some(FocusTarget::SectionItem { section: crate::SectionId(4), item: 99 })));
            assert_eq!(focus.current(), Some(if count == 0 {
                FocusTarget::Section(crate::SectionId(4))
            } else {
                FocusTarget::SectionItem { section: crate::SectionId(4), item: count - 1 }
            }));
            focus.leave_section();
            focus.set_focus(FocusTarget::Section(crate::SectionId(5)));
            focus.activate();
            focus.next();
            assert_eq!(focus.current(), Some(FocusTarget::SectionItem { section: crate::SectionId(5), item: 1 }));
        }
        focus.apply_focus_intent(PageSpec::<AppTypes>::new().into_focus_intent(None));
        assert_eq!(focus.current(), None);
    }

    /// Smoke test: a text-input page with no canvas widget owning focus (an
    /// overlay such as a picker or prompt) asks for an active insert cursor.
    #[cfg(feature = "canvas")]
    #[test]
    fn default_cursor_behavior_is_active_insert_for_text_input_pages() {
        use crate::canvas::{AppMode, DefaultCursorBehavior};

        fn text_page(_view: &View, _state: &(), _focus: Option<&FocusTarget>) -> PageSpec<AppTypes> {
            PageSpec::new().accepts_text_input(true)
        }

        let mut app = TuiPages::<AppTypes>::builder(View::Main, page_spec, Handler).build();
        assert_eq!(app.default_cursor_behavior(&()), DefaultCursorBehavior::Hidden);

        let mut app = TuiPages::<AppTypes>::builder(View::Main, text_page, Handler).build();
        assert_eq!(
            app.default_cursor_behavior(&()),
            DefaultCursorBehavior::Active { mode: AppMode::Ins }
        );
    }

    #[test]
    fn ordered_page_spec_refresh_clamps_selection_when_only_counts_change() {
        let mut app = TuiPages::<AppTypes>::builder(View::Main, page_spec, Handler).build();
        app.sync_focus_to_spec(PageSpec::new().section(crate::SectionId(4), 3));
        app.focus.set_focus(FocusTarget::SectionItem { section: crate::SectionId(4), item: 2 });
        app.sync_focus_to_spec(PageSpec::new().section(crate::SectionId(4), 1));
        assert_eq!(app.focus.current(), Some(FocusTarget::SectionItem { section: crate::SectionId(4), item: 0 }));
        app.sync_focus_to_spec(PageSpec::new().section(crate::SectionId(4), 0));
        app.focus.activate();
        assert_eq!(app.focus.current(), Some(FocusTarget::Section(crate::SectionId(4))));
    }

    #[test]
    fn focus_refresh_preserves_surviving_targets_when_controls_are_added_or_reordered() {
        let first = FocusTarget::Component(crate::ComponentId(0));
        let editor = FocusTarget::Component(crate::ComponentId(1));
        let internal = FocusTarget::InternalComponent(crate::ComponentId(2));
        let section = crate::SectionId(3);
        for selected in [editor.clone(), internal.clone(), FocusTarget::Section(section),
            FocusTarget::Button(()), FocusTarget::Custom(())]
        {
            let mut app = TuiPages::<AppTypes>::builder(View::Main, page_spec, Handler).build();
            let original = PageSpec::new().target(first.clone()).target(editor.clone())
                .target(internal.clone()).section(section, 4)
                .button((), Action::Unhandled).target(FocusTarget::Custom(()));
            app.sync_focus_to_spec(original.clone());
            app.focus.set_focus(selected.clone());

            app.sync_focus_to_spec(original.target(FocusTarget::Component(crate::ComponentId(9))));
            assert_eq!(app.focus.current(), Some(selected.clone()));
            app.sync_focus_to_spec(PageSpec::new().button((), Action::Unhandled)
                .section(section, 4).target(internal.clone()).target(editor.clone())
                .target(first.clone()).target(FocusTarget::Custom(())));
            assert_eq!(app.focus.current(), Some(selected));
        }
    }

    #[test]
    fn focus_refresh_preserves_entered_section_and_clamps_to_updated_count() {
        let section = crate::SectionId(3);
        let editor = FocusTarget::Component(crate::ComponentId(0));
        let mut app = TuiPages::<AppTypes>::builder(View::Main, page_spec, Handler).build();
        app.sync_focus_to_spec(PageSpec::new().target(editor.clone()).section(section, 5));
        app.focus.set_focus(FocusTarget::SectionItem { section, item: 4 });

        app.sync_focus_to_spec(PageSpec::new().section(section, 6).target(editor.clone()));
        assert_eq!(app.focus.current(), Some(FocusTarget::SectionItem { section, item: 4 }));
        app.sync_focus_to_spec(PageSpec::new().target(editor.clone()).section(section, 2));
        assert_eq!(app.focus.current(), Some(FocusTarget::SectionItem { section, item: 1 }));
        app.sync_focus_to_spec(PageSpec::new().button((), Action::Unhandled).section(section, 0)
            .target(editor));
        assert_eq!(app.focus.current(), Some(FocusTarget::Section(section)));
    }

    #[test]
    fn focus_refresh_preserves_overlay_and_underlying_selection() {
        let editor = FocusTarget::Component(crate::ComponentId(1));
        let section = crate::SectionId(3);
        for selected in [editor.clone(), FocusTarget::SectionItem { section, item: 3 }] {
            for modal in [false, true] {
                let mut app = TuiPages::<AppTypes>::builder(View::Main, page_spec, Handler).build();
                app.sync_focus_to_spec(PageSpec::new().button((), Action::Unhandled)
                    .target(editor.clone()).section(section, 4));
                app.focus.set_focus(selected.clone());
                if modal {
                    app.focus.show_modal((), 3);
                    app.focus.set_focus(FocusTarget::ModalItem(2));
                } else {
                    app.focus.open_overlay(FocusTarget::Overlay(()));
                }
                let overlay = app.focus.overlay().cloned();

                app.sync_focus_to_spec(PageSpec::new().section(section, 2)
                    .button((), Action::Unhandled).target(editor.clone()));
                assert_eq!(app.focus.overlay(), overlay.as_ref());
                app.focus.clear_overlay();
                let expected = match selected {
                    FocusTarget::SectionItem { .. } => FocusTarget::SectionItem { section, item: 1 },
                    _ => selected.clone(),
                };
                assert_eq!(app.focus.current(), Some(expected));
            }
        }
    }

    #[test]
    fn focus_refresh_falls_back_when_selected_target_or_section_disappears() {
        let editor = FocusTarget::Component(crate::ComponentId(1));
        let section = crate::SectionId(3);
        for selected in [editor.clone(), FocusTarget::SectionItem { section, item: 2 }] {
            let mut app = TuiPages::<AppTypes>::builder(View::Main, page_spec, Handler).build();
            app.sync_focus_to_spec(PageSpec::new().button((), Action::Unhandled)
                .target(editor.clone()).section(section, 3));
            app.focus.set_focus(selected);
            app.focus.show_modal((), 1);

            app.sync_focus_to_spec(PageSpec::new().button((), Action::Unhandled));
            assert_eq!(app.focus.current(), Some(FocusTarget::ModalItem(0)));
            app.focus.clear_overlay();
            assert_eq!(app.focus.current(), Some(FocusTarget::Button(())));
            app.sync_focus_to_spec(PageSpec::new());
            assert_eq!(app.focus.current(), None);
        }
    }

    #[test]
    fn focus_refresh_preserves_component_identity_when_navigation_visibility_changes() {
        let id = crate::ComponentId(1);
        let mut app = TuiPages::<AppTypes>::builder(View::Main, page_spec, Handler).build();
        app.sync_focus_to_spec(PageSpec::new().button((), Action::Unhandled)
            .target(FocusTarget::Component(id)));
        app.focus.set_focus(FocusTarget::Component(id));
        app.sync_focus_to_spec(PageSpec::new().button((), Action::Unhandled)
            .target(FocusTarget::InternalComponent(id)));
        assert_eq!(app.focus.current(), Some(FocusTarget::InternalComponent(id)));
        app.sync_focus_to_spec(PageSpec::new().button((), Action::Unhandled)
            .target(FocusTarget::Component(id)));
        assert_eq!(app.focus.current(), Some(FocusTarget::Component(id)));
    }

    #[test]
    #[should_panic(expected = "section is already registered")]
    fn ordered_page_spec_rejects_duplicate_sections() {
        PageSpec::<AppTypes>::new().section(crate::SectionId(4), 1).section(crate::SectionId(4), 2);
    }

    #[test]
    #[should_panic(expected = "button identity is already registered")]
    fn ordered_page_spec_rejects_duplicate_buttons() {
        PageSpec::<AppTypes>::new().button((), Action::Unhandled)
            .section(crate::SectionId(4), 2).button((), Action::Nav(NavigationAction::Activate));
    }

    #[test]
    #[should_panic(expected = "focus target is already registered")]
    fn ordered_page_spec_rejects_duplicate_canvas_targets() {
        PageSpec::<AppTypes>::new().target(FocusTarget::Component(crate::ComponentId(0))).target(FocusTarget::Component(crate::ComponentId(0)));
    }

    #[test]
    #[should_panic(expected = "focus target is already registered")]
    fn ordered_page_spec_rejects_reusing_a_component_as_internal() {
        let editor = crate::ComponentId(7);
        PageSpec::<AppTypes>::new()
            .target(FocusTarget::Component(editor))
            .target(FocusTarget::InternalComponent(editor));
    }

    #[test]
    #[should_panic(expected = "use button or section")]
    fn ordered_page_spec_requires_an_action_for_a_button() {
        PageSpec::<AppTypes>::new().target(FocusTarget::Button(()));
    }

    #[test]
    #[should_panic(expected = "use button or section")]
    fn ordered_page_spec_requires_a_count_for_a_section() {
        PageSpec::<AppTypes>::new().target(FocusTarget::Section(crate::SectionId(4)));
    }

    struct ContinueAppTypes;

    impl TuiApplication for ContinueAppTypes {
        type View = View;
        type Action = Action;
        type Control = ();
        type Modal = ();
        type Pages = PageFn<Self, (usize, usize)>;
        type Handler = ContinueHandler;
        type Hooks = NoCanvasHooks;
        type PaneState = ();
    }

    struct ContinueHandler;

    impl TuiActionHandler<ContinueAppTypes, (usize, usize)> for ContinueHandler {
        type Error = std::convert::Infallible;
        type Layer = ();

        fn handle_action(
            &mut self,
            _action: Action,
            _ctx: ActionContext<ContinueAppTypes>,
            state: &mut (usize, usize),
            _runtime: RuntimeContext<'_, ContinueAppTypes>,
        ) -> Result<ActionOutcome<ContinueAppTypes>, Self::Error> {
            state.0 += 1;
            Ok(ActionOutcome::continue_routing())
        }

        fn handle_text(
            &mut self,
            _chord: KeyChord,
            _ctx: ActionContext<ContinueAppTypes>,
            state: &mut (usize, usize),
            _runtime: RuntimeContext<'_, ContinueAppTypes>,
        ) -> Result<ActionOutcome<ContinueAppTypes>, Self::Error> {
            state.1 += 1;
            Ok(ActionOutcome::none())
        }
    }

    fn stateful_page_spec(
        _view: &View,
        _state: &(usize, usize),
        _focus: Option<&FocusTarget>,
    ) -> PageSpec<ContinueAppTypes> {
        PageSpec::new()
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum TestActionLayer {
        Choice,
        Page,
        Application,
    }

    struct LayerAppTypes;

    impl TuiApplication for LayerAppTypes {
        type View = View;
        type Action = Action;
        type Control = ();
        type Modal = ();
        type Pages = PageFn<Self, Vec<&'static str>>;
        type Handler = LayeredHandler;
        type Hooks = NoCanvasHooks;
        type PaneState = ();
    }

    struct LayeredHandler;

    impl Default for LayeredHandler {
        fn default() -> Self {
            Self
        }
    }

    impl TuiActionHandler<LayerAppTypes, Vec<&'static str>> for LayeredHandler {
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
            _ctx: &ActionContext<LayerAppTypes>,
            state: &mut Vec<&'static str>,
            _runtime: RuntimeContext<'_, LayerAppTypes>,
        ) -> Result<(), Self::Error> {
            state.push("begin");
            Ok(())
        }

        fn handle_action_layer(
            &mut self,
            layer: Self::Layer,
            action: &Action,
            _ctx: &ActionContext<LayerAppTypes>,
            state: &mut Vec<&'static str>,
            _runtime: RuntimeContext<'_, LayerAppTypes>,
        ) -> Result<ActionOutcome<LayerAppTypes>, Self::Error> {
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
            _ctx: ActionContext<LayerAppTypes>,
            state: &mut Vec<&'static str>,
            _runtime: RuntimeContext<'_, LayerAppTypes>,
        ) -> Result<ActionOutcome<LayerAppTypes>, Self::Error> {
            state.push("default");
            Ok(ActionOutcome::none())
        }
    }

    fn layered_page_spec(
        _view: &View,
        _state: &Vec<&'static str>,
        _focus: Option<&FocusTarget>,
    ) -> PageSpec<LayerAppTypes> {
        PageSpec::new()
    }

    #[test]
    fn runtime_traverses_registered_action_layers_and_stops_when_handled() {
        let mut app = TuiPages::<LayerAppTypes>::builder(View::Main, layered_page_spec, LayeredHandler::default())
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
        let mut app = TuiPages::<LayerAppTypes>::builder(View::Main, layered_page_spec, LayeredHandler::default())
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
        let mut app = TuiPages::<ContinueAppTypes>::builder(View::Main, stateful_page_spec, ContinueHandler)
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
        let mut app = TuiPages::<AppTypes>::builder(View::Main, page_spec, Handler)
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
        let actions = || {
            crate::keybindings::ActionRegistry::from_entries(vec![
                crate::input::BindableActionInfo {
                    action: Action::Nav(NavigationAction::Quit),
                    name: "quit",
                    description: "Quit",
                    modes: &["global"],
                },
            ])
        };
        // Config override (`focus_next = j` in general) + a runtime rebind
        // (`quit = ctrl+q` in global), exported and reloaded into a fresh app.
        let mut app = TuiPages::<AppTypes>::builder(View::Main, page_spec, Handler)
            .action_registry(actions())
            .bind(modes::GLOBAL, "ctrl+c", Action::Nav(NavigationAction::Quit))
            .keybindings_toml("[keymap.general]\nfocus_next = [\"j\"]\n")
            .unwrap()
            .build();
        app.rebind_keymap("global", "ctrl+q", Action::Nav(NavigationAction::Quit))
            .unwrap();

        let exported = app.export_keybindings_toml().unwrap();

        let reloaded = TuiPages::<AppTypes>::builder(View::Main, page_spec, Handler)
            .action_registry(actions())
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

    #[test]
    fn export_keybindings_toml_drops_displaced_shortcut_on_reload() {
        let actions = || {
            crate::keybindings::ActionRegistry::from_entries(vec![
                crate::input::BindableActionInfo {
                    action: Action::Nav(NavigationAction::FocusNext),
                    name: "focus_next",
                    description: "Focus next",
                    modes: &["general"],
                },
                crate::input::BindableActionInfo {
                    action: Action::Nav(NavigationAction::FocusPrev),
                    name: "focus_prev",
                    description: "Focus prev",
                    modes: &["general"],
                },
            ])
        };
        // `focus_prev` sorts after `focus_next` alphabetically. Taking `k` for
        // `focus_next` at runtime must not leave `k` on `focus_prev` in the
        // exported TOML, or reloading would flip `k` back to `focus_prev`.
        let mut app = TuiPages::<AppTypes>::builder(View::Main, page_spec, Handler)
            .action_registry(actions())
            .keybindings_toml("[keymap.general]\nfocus_prev = [\"k\", \"p\"]\n")
            .unwrap()
            .build();
        app.rebind_keymap("general", "k", Action::Nav(NavigationAction::FocusNext))
            .unwrap();

        let exported = app.export_keybindings_toml().unwrap();

        let reloaded = TuiPages::<AppTypes>::builder(View::Main, page_spec, Handler)
            .action_registry(actions())
            .keybindings_toml(&exported)
            .unwrap()
            .build();

        let general = reloaded.input.registry.maps.get("general").unwrap();
        assert_eq!(
            general
                .bindings
                .get(&crate::input::try_parse_binding("k").unwrap()),
            Some(&crate::runtime::BindingTarget::Action(Action::Nav(
                NavigationAction::FocusNext
            )))
        );
        assert_eq!(
            general
                .bindings
                .get(&crate::input::try_parse_binding("p").unwrap()),
            Some(&crate::runtime::BindingTarget::Action(Action::Nav(
                NavigationAction::FocusPrev
            )))
        );
        assert_eq!(reloaded.export_keybindings_toml().unwrap(), exported);
    }

    #[test]
    fn export_keybindings_toml_prefers_latest_runtime_rebind_on_same_shortcut() {
        let actions = || {
            crate::keybindings::ActionRegistry::from_entries(vec![
                crate::input::BindableActionInfo {
                    action: Action::Nav(NavigationAction::FocusNext),
                    name: "focus_next",
                    description: "Focus next",
                    modes: &["general"],
                },
                crate::input::BindableActionInfo {
                    action: Action::Nav(NavigationAction::FocusPrev),
                    name: "focus_prev",
                    description: "Focus prev",
                    modes: &["general"],
                },
            ])
        };
        let mut app = TuiPages::<AppTypes>::builder(View::Main, page_spec, Handler)
            .action_registry(actions())
            .build();
        app.rebind_keymap("general", "k", Action::Nav(NavigationAction::FocusPrev))
            .unwrap();
        app.rebind_keymap("general", "k", Action::Nav(NavigationAction::FocusNext))
            .unwrap();

        let exported = app.export_keybindings_toml().unwrap();

        let reloaded = TuiPages::<AppTypes>::builder(View::Main, page_spec, Handler)
            .action_registry(actions())
            .keybindings_toml(&exported)
            .unwrap()
            .build();

        let general = reloaded.input.registry.maps.get("general").unwrap();
        assert_eq!(
            general
                .bindings
                .get(&crate::input::try_parse_binding("k").unwrap()),
            Some(&crate::runtime::BindingTarget::Action(Action::Nav(
                NavigationAction::FocusNext
            )))
        );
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

    struct MacroAppTypes;

    impl TuiApplication for MacroAppTypes {
        type View = View;
        type Action = MacroAction;
        type Control = ();
        type Modal = ();
        type Pages = PageFn<Self, MacroState>;
        type Handler = MacroHandler;
        type Hooks = NoCanvasHooks;
        type PaneState = ();
    }

    struct MacroHandler;

    impl TuiActionHandler<MacroAppTypes, MacroState> for MacroHandler {
        type Error = std::convert::Infallible;
        type Layer = ();

        fn handle_action(
            &mut self,
            action: MacroAction,
            _ctx: ActionContext<MacroAppTypes>,
            state: &mut MacroState,
            runtime: RuntimeContext<'_, MacroAppTypes>,
        ) -> Result<ActionOutcome<MacroAppTypes>, Self::Error> {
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
    ) -> PageSpec<MacroAppTypes> {
        PageSpec::new()
    }

    fn ordered_macro_page(
        _view: &View, _state: &MacroState, _focus: Option<&FocusTarget>,
    ) -> PageSpec<MacroAppTypes> {
        PageSpec::new().target(FocusTarget::Component(crate::ComponentId(0))).button((), MacroAction::Exit).section(crate::SectionId(4), 2).target(FocusTarget::Component(crate::ComponentId(1)))
    }

    #[test]
    fn ordered_page_spec_dispatches_the_interleaved_buttons_action() {
        let mut app = TuiPages::<MacroAppTypes>::builder(View::Main, ordered_macro_page, MacroHandler).build();
        let mut state = MacroState::default();
        app.refresh_page(&state);
        app.focus.exit_canvas_forward();
        app.dispatch_navigation(NavigationAction::Activate, &mut state).unwrap();
        assert_eq!(state.handled, vec![MacroAction::Exit]);
        app.focus.next();
        app.dispatch_navigation(NavigationAction::Activate, &mut state).unwrap();
        assert_eq!(app.focus.current(), Some(FocusTarget::SectionItem { section: crate::SectionId(4), item: 0 }));
        assert_eq!(state.handled, vec![MacroAction::Exit]);
    }

    fn macro_app() -> TuiPages<MacroAppTypes> {
        let registry = crate::keybindings::ActionRegistry::from_entries(vec![
            crate::input::BindableActionInfo::new(MacroAction::Save, "save", "Save"),
            crate::input::BindableActionInfo::new(MacroAction::Exit, "exit", "Exit"),
            crate::input::BindableActionInfo::new(MacroAction::Unhandled, "unhandled", "Unhandled"),
        ]);
        TuiPages::<MacroAppTypes>::builder(View::Main, macro_page_spec, MacroHandler)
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
            BindingTarget::Navigation(action) => {
                panic!("expected a macro target, got navigation {action:?}")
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

    /// Smoke test for the read-only keymap view; deeper coverage lives with
    /// the dedicated introspection tests.
    #[test]
    fn live_bindings_project_targets_with_their_source() {
        let mut app = macro_app();

        assert!(app.keybinding_report().is_some());
        assert!(app.keybinding_report().is_some(), "peeking must not consume");

        let global = app.live_bindings_in_mode(modes::GLOBAL);
        let x = global
            .iter()
            .find(|binding| binding.display_sequence() == "x")
            .expect("the configured macro binding is live");
        assert_eq!(x.mode, "global");
        assert_eq!(x.source, crate::input::BindingSource::Config);
        let LiveBindingTarget::Macro(action_macro) = x.target else {
            panic!("`x` is bound to a macro, got {:?}", x.target);
        };
        assert_eq!(action_macro.name(), "saveandexit");
        assert_eq!(
            action_macro.actions().copied().collect::<Vec<_>>(),
            vec![MacroAction::Save, MacroAction::Exit]
        );

        app.rebind_keymap("global", "ctrl+e", MacroAction::Exit).unwrap();
        let exit = app
            .live_bindings()
            .into_iter()
            .find(|binding| binding.target == LiveBindingTarget::Action(&MacroAction::Exit))
            .expect("the runtime rebind is live");
        assert_eq!(exit.source, crate::input::BindingSource::Runtime);
        assert_eq!(app.keys_for_in_mode("global", &MacroAction::Exit), vec!["Ctrl+e"]);
        assert!(app.keys_for_in_mode("general", &MacroAction::Exit).is_empty());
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

#[cfg(test)]
mod runtime_context_tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyModifiers};

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum View { First, Second }

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Action { Advance, Observe }

    #[derive(Default)]
    struct State {
        views: Vec<View>,
        pasted: Vec<String>,
        accept_paste: bool,
    }

    struct App;
    struct Handler;

    impl TuiApplication for App {
        type View = View;
        type Action = Action;
        type Control = ();
        type Modal = ();
        type Pages = PageFn<Self, State>;
        type Handler = Handler;
        type Hooks = NoCanvasHooks;
        type PaneState = ();
    }

    fn page(_view: &View, _state: &State, _focus: Option<&FocusTarget>) -> PageSpec<App> {
        PageSpec::new()
    }

    impl TuiActionHandler<App, State> for Handler {
        type Error = std::convert::Infallible;
        type Layer = ();

        fn handle_action(
            &mut self, action: Action, ctx: ActionContext<App>, state: &mut State,
            runtime: RuntimeContext<'_, App>,
        ) -> Result<ActionOutcome<App>, Self::Error> {
            state.views.push(ctx.current_view);
            if action == Action::Advance {
                runtime.buffer.update_history(View::Second);
            }
            Ok(ActionOutcome::effect(TuiEffect::RefreshPage))
        }

        fn handle_paste(
            &mut self, text: &str, ctx: ActionContext<App>, state: &mut State,
            runtime: RuntimeContext<'_, App>,
        ) -> Result<ActionOutcome<App>, Self::Error> {
            assert_eq!(runtime.buffer.get_active_view(), Some(&ctx.current_view));
            if !state.accept_paste { return Ok(ActionOutcome::continue_routing()); }
            state.pasted.push(text.to_string());
            Ok(ActionOutcome::effect(TuiEffect::Focus(FocusIntent::Open(FocusTarget::Overlay(())))))
        }
    }

    fn runtime() -> TuiPages<App> {
        TuiPages::<App>::builder(View::First, page, Handler)
            .action_registry(crate::ActionRegistry::from_entries(vec![
                crate::BindableActionInfo::new(Action::Advance, "advance", "Advance"),
                crate::BindableActionInfo::new(Action::Observe, "observe", "Observe"),
            ]))
            .action_macros_toml("[macros]\nmove = [\"advance\", \"observe\"]\n").unwrap()
            .keybindings_toml("[keymap.global]\nmove = [\"x\"]\n").unwrap()
            .build()
    }

    #[test]
    fn handler_workspace_changes_are_visible_to_the_next_macro_action() {
        let mut app = runtime();
        let mut state = State::default();
        app.handle_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE), &mut state).unwrap();
        assert_eq!(state.views, vec![View::First, View::Second]);
        assert_eq!(app.current_view(), &View::Second);
    }

    #[test]
    fn paste_fallback_applies_effects_and_preserves_the_whole_payload() {
        let mut app = runtime();
        let mut state = State { accept_paste: true, ..State::default() };
        let output = app.handle_paste("a\nβ\t", &mut state).unwrap();
        assert_eq!(output.status, TuiPagesStatus::TextHandled);
        assert_eq!(state.pasted, vec!["a\nβ\t"]);
        assert_eq!(app.focus.current(), Some(FocusTarget::Overlay(())));
    }

    #[test]
    fn unconsumed_paste_is_cancelled() {
        let mut app = runtime();
        let mut state = State::default();
        assert_eq!(app.handle_paste("unused", &mut state).unwrap().status, TuiPagesStatus::Cancelled);
        assert!(state.pasted.is_empty());
    }
    #[test]
    fn focus_effect_enters_a_declared_section_and_clamps_its_item() {
        let mut focus = FocusManager::<(), ()>::new();
        focus.register_page(vec![FocusTarget::Section(crate::SectionId(4))]);
        focus.set_section_items(vec![(crate::SectionId(4), 3)]);
        focus.apply_focus_intent(FocusIntent::Set(FocusTarget::SectionItem { section: crate::SectionId(4), item: 99 }));
        assert_eq!(focus.current(), Some(FocusTarget::SectionItem { section: crate::SectionId(4), item: 2 }));
        focus.set_section_items(vec![(crate::SectionId(4), 1)]);
        assert_eq!(focus.current(), Some(FocusTarget::SectionItem { section: crate::SectionId(4), item: 0 }));
    }

    #[test]
    fn focus_effect_does_not_invent_items_for_empty_or_undeclared_sections() {
        for counts in [vec![], vec![(crate::SectionId(4), 0)]] {
            let mut focus = FocusManager::<(), ()>::new();
            focus.register_page(vec![FocusTarget::Section(crate::SectionId(4))]);
            focus.set_section_items(counts);
            focus.apply_focus_intent(FocusIntent::Set(FocusTarget::SectionItem { section: crate::SectionId(4), item: 2 }));
            assert_eq!(focus.current(), Some(FocusTarget::Section(crate::SectionId(4))));
        }
    }

}
