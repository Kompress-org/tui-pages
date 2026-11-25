mod report_tests {
    use super::*;
    use crate::input::{InputPipeline, InputRegistry, PipelineResponse, try_parse_binding};

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum AppAction {
        Canvas(CanvasAction),
    }

    impl From<CanvasAction> for AppAction {
        fn from(action: CanvasAction) -> Self {
            AppAction::Canvas(action)
        }
    }

    #[test]
    fn default_catalog_carries_canvas_layer_and_source() {
        let catalog: BindingCatalog<AppAction> =
            canvas_default_binding_catalog(BuiltinCanvasKeybindingPreset::Vim);
        assert!(!catalog.bindings.is_empty());
        assert!(catalog.bindings.iter().all(|b| {
            b.layer == BindingLayer::Canvas && b.source == BindingSource::CanvasBuiltin
        }));
    }

    #[test]
    fn canvas_strokes_and_terminal_events_match_keymap_chords() {
        let uppercase_o = try_parse_binding("O").unwrap()[0];
        let canvas_o = try_parse_canvas_binding("O").unwrap();
        assert_eq!(canvas_key_stroke_to_chord(&canvas_o[0]), uppercase_o);

        for (code, modifiers, binding) in [
            (KeyCode::Char('O'), KeyModifiers::NONE, "O"),
            (KeyCode::Char('O'), KeyModifiers::SHIFT, "O"),
            (KeyCode::Char('$'), KeyModifiers::SHIFT, "$"),
            (KeyCode::BackTab, KeyModifiers::SHIFT, "backtab"),
            (
                KeyCode::Char('K'),
                KeyModifiers::CONTROL | KeyModifiers::SHIFT,
                "ctrl+shift+k",
            ),
            (
                KeyCode::Char('K'),
                KeyModifiers::ALT | KeyModifiers::SHIFT,
                "alt+shift+k",
            ),
        ] {
            let event = KeyEvent::new(code, modifiers);
            assert_eq!(
                KeyChord::from_event(&event),
                try_parse_binding(binding).unwrap()[0],
            );
        }
    }

    #[test]
    fn non_press_events_leave_the_pending_keymap_sequence_intact() {
        let mut registry = InputRegistry::empty();
        registry.map_mut("global").bind(
            try_parse_binding("g d").unwrap(),
            AppAction::Canvas(CanvasAction::Undo),
        );
        let mut pipeline = InputPipeline::new(registry);
        let modes = ["global"];
        let prefix = KeyEvent::new(KeyCode::Char('g'), KeyModifiers::NONE);
        let suffix = KeyEvent::new(KeyCode::Char('d'), KeyModifiers::NONE);
        assert!(matches!(
            pipeline.process(prefix, &modes, false),
            PipelineResponse::Wait(_)
        ));

        for kind in [KeyEventKind::Release, KeyEventKind::Repeat] {
            let event = KeyEvent::new_with_kind(KeyCode::Char('d'), KeyModifiers::NONE, kind);
            assert_eq!(pipeline.process(event, &modes, false), PipelineResponse::Cancel);
            assert!(pipeline.active());
        }

        assert_eq!(
            pipeline.process(suffix, &modes, false),
            PipelineResponse::Execute(AppAction::Canvas(CanvasAction::Undo)),
        );
    }

    #[test]
    fn key_action_catalog_includes_widget_owned_bindings() {
        let catalog = canvas_key_default_binding_catalog(BuiltinCanvasKeybindingPreset::Vim);
        for (key, action) in [
            ("d", CanvasKeyAction::OperatorDelete),
            (".", CanvasKeyAction::RepeatLastEdit),
        ] {
            let sequence = try_parse_binding(key).unwrap();
            assert!(catalog.bindings.iter().any(|binding| {
                binding.mode == "nor" && binding.sequence == sequence && binding.action == action
            }));
        }
    }

    #[test]
    fn interaction_defaults_cover_ins_and_sel() {
        let bindings: Vec<BindingInfo<AppAction>> = canvas_interaction_default_bindings();
        assert_eq!(bindings.len(), 10);
        assert!(bindings.iter().any(|b| b.mode == "ins"));
        assert!(bindings.iter().any(|b| b.mode == "sel"));
    }

    #[test]
    fn bindable_actions_have_names() {
        let actions: Vec<BindableActionInfo<AppAction>> = canvas_bindable_actions();
        assert!(
            actions
                .iter()
                .any(|a| a.name == "move_next" && a.modes == CANVAS_INTERACTION_MODES)
        );
        assert!(actions.iter().all(|a| !a.name.is_empty()));
    }

    // Every action we advertise as bindable has to survive the round trip a
    // config file makes it take: action → name → `CanvasKeyAction` → action.
    // Names that cannot come back are names a user can write and never see
    // take effect.
    #[test]
    fn every_bindable_action_name_round_trips_through_the_key_action() {
        use ::canvas::keybindings::CanvasKeyAction;

        let actions: Vec<BindableActionInfo<AppAction>> = canvas_bindable_actions();
        let mut lost = Vec::new();

        for info in &actions {
            let Some(parsed) = CanvasKeyAction::from_name(info.name) else {
                lost.push(format!("{} → (not a canvas key action)", info.name));
                continue;
            };
            match parsed.to_canvas_action() {
                Some(action) if canvas_action_name(&action) == Some(info.name) => {}
                Some(action) => lost.push(format!(
                    "{} → {:?} → {:?}",
                    info.name,
                    parsed,
                    canvas_action_name(&action)
                )),
                None => lost.push(format!("{} → {parsed:?} → (no canvas action)", info.name)),
            }
        }

        assert!(
            lost.is_empty(),
            "bindable names that do not round trip: {lost:#?}"
        );
    }

    #[test]
    fn overlap_routing_depends_on_context() {
        let mut registry = InputRegistry::<AppAction>::empty();
        // Bind `u` in `nor` in the keymap; canvas vim also binds `u` -> undo.
        registry.map_mut("nor").bind(
            vec![KeyChord::new(KeyCode::Char('u'), KeyModifiers::empty())],
            AppAction::Canvas(CanvasAction::Undo),
        );
        let keymap_catalog = BindingCatalog::from_registry(&registry, BindingSource::Config);
        let canvas_catalog: BindingCatalog<CanvasAction> =
            canvas_default_binding_catalog(BuiltinCanvasKeybindingPreset::Vim);

        let command =
            analyze_canvas_overlaps(&keymap_catalog, &canvas_catalog, InputLayerContext::Command);
        assert!(command.iter().any(|c| matches!(
            c,
            BindingConflict::CanvasOverlap {
                routing: CanvasRoutingPrecedence::KeymapFirst,
                ..
            }
        )));

        let text =
            analyze_canvas_overlaps(&keymap_catalog, &canvas_catalog, InputLayerContext::Text);
        assert!(text.iter().any(|c| matches!(
            c,
            BindingConflict::CanvasOverlap {
                routing: CanvasRoutingPrecedence::CanvasFirst,
                ..
            }
        )));
    }

    #[test]
    fn overlaps_include_uppercase_bindings_in_simultaneously_active_modes() {
        let mut registry = InputRegistry::empty();
        for (mode, binding) in [("global", "O"), ("common", "O"), ("general", "G")] {
            registry.map_mut(mode).bind(
                try_parse_binding(binding).unwrap(),
                AppAction::Canvas(CanvasAction::Undo),
            );
        }
        let keymap = BindingCatalog::from_registry(&registry, BindingSource::Config);
        let canvas = canvas_default_binding_catalog(BuiltinCanvasKeybindingPreset::Vim);
        let overlap = |key, canvas_action, routing| BindingConflict::CanvasOverlap {
            mode: "nor".to_string(),
            sequence: try_parse_binding(key).unwrap(),
            keymap_action: AppAction::Canvas(CanvasAction::Undo),
            canvas_action,
            routing,
        };

        let command = analyze_canvas_overlaps(&keymap, &canvas, InputLayerContext::Command);
        assert_eq!(command.len(), 2);
        assert!(command.contains(&overlap(
            "O", CanvasAction::OpenLineAbove, CanvasRoutingPrecedence::KeymapFirst,
        )));
        assert!(command.contains(&overlap(
            "G", CanvasAction::MoveLastLine, CanvasRoutingPrecedence::KeymapFirst,
        )));
        assert_eq!(
            analyze_canvas_overlaps(&keymap, &canvas, InputLayerContext::Text),
            vec![overlap(
                "O", CanvasAction::OpenLineAbove, CanvasRoutingPrecedence::CanvasFirst,
            )],
        );
    }

    #[test]
    fn canvas_overlap_reports_prefixes_in_both_directions() {
        for (keymap_keys, canvas_keys) in [("g", "g d"), ("g d", "g")] {
            let sequence = try_parse_binding(keymap_keys).unwrap();
            let keymap_action = AppAction::Canvas(CanvasAction::Undo);
            let mut registry = InputRegistry::empty();
            registry.map_mut("nor").bind(sequence.clone(), keymap_action.clone());
            let keymap = BindingCatalog::from_registry(&registry, BindingSource::Config);
            let canvas = BindingCatalog {
                bindings: vec![BindingInfo {
                    layer: BindingLayer::Canvas,
                    mode: "nor".to_string(),
                    sequence: try_parse_binding(canvas_keys).unwrap(),
                    action: CanvasAction::MoveDown,
                    source: BindingSource::CanvasBuiltin,
                }],
            };

            assert_eq!(
                analyze_canvas_overlaps(&keymap, &canvas, InputLayerContext::Command),
                vec![BindingConflict::CanvasOverlap {
                    mode: "nor".to_string(),
                    sequence,
                    keymap_action,
                    canvas_action: CanvasAction::MoveDown,
                    routing: CanvasRoutingPrecedence::KeymapFirst,
                }],
            );
        }
    }
}
