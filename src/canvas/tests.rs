mod report_tests {
    use super::*;
    use crate::input::InputRegistry;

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
}
