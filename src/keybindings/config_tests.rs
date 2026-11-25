mod tests {
    use super::*;
    use crate::keybindings::NavigationAction;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum TestAction {
        Nav(NavigationAction),
    }

    impl From<NavigationAction> for TestAction {
        fn from(value: NavigationAction) -> Self {
            Self::Nav(value)
        }
    }

    fn seq(binding: &str) -> Vec<KeyChord> {
        try_parse_binding(binding).unwrap()
    }

    #[test]
    fn keymap_resolves_app_specific_action_names_via_registry() {
        // A name the crate has never heard of resolves through the app-supplied
        // registry — the whole point of the registry indirection.
        #[derive(Debug, Clone, PartialEq, Eq)]
        enum App {
            DoTheThing,
            Nav(NavigationAction),
        }
        impl From<NavigationAction> for App {
            fn from(value: NavigationAction) -> Self {
                App::Nav(value)
            }
        }

        let registry = ActionRegistry::from_entries(vec![crate::input::BindableActionInfo {
            action: App::DoTheThing,
            name: "do_the_thing",
            description: "",
            modes: &["global"],
        }]);
        let config = KeybindingConfig::from_toml(
            r#"
[keymap.global]
do_the_thing = "ctrl+t"
"#,
        )
        .unwrap();
        let builtin = InputRegistry::<App>::empty();
        let (_store, registry_out, report) =
            BindingStore::with_user_config(&builtin, &config, &registry).unwrap();

        assert_eq!(
            registry_out
                .maps
                .get("global")
                .unwrap()
                .bindings
                .get(&seq("ctrl+t")),
            Some(&App::DoTheThing)
        );
        assert!(
            report
                .notices
                .iter()
                .all(|notice| !matches!(notice, BindingNotice::InvalidEntry(_)))
        );
    }

    #[test]
    fn parses_keymap_section_from_unified_toml() {
        let config = KeybindingConfig::from_toml(
            r#"
[keymap.global]
quit = "ctrl+q"

[keymap.general]
focus_next = ["j", "down"]
"#,
        )
        .unwrap();

        let global = config
            .keymap
            .sections
            .iter()
            .find(|section| section.name == "global")
            .unwrap();
        assert_eq!(global.bindings.first().unwrap().name, "quit");
    }

    #[test]
    fn ignores_root_mode_sections_from_unified_toml() {
        let config = KeybindingConfig::from_toml(
            r#"
[global]
quit = "ctrl+q"

[general]
focus_next = ["j", "down"]
"#,
        )
        .unwrap();

        assert!(config.keymap.sections.is_empty());
    }

    #[test]
    fn reports_user_override_default_and_effective_registry_uses_user_binding() {
        let mut builtin = InputRegistry::empty();
        builtin
            .map_mut("global")
            .bind(seq("ctrl+c"), TestAction::Nav(NavigationAction::Quit));

        let config = KeybindingConfig::from_toml(
            r#"
[keymap.global]
quit = "ctrl+q"
"#,
        )
        .unwrap();

        let (store, registry, report) = BindingStore::<TestAction>::with_user_config(
            &builtin,
            &config,
            &ActionRegistry::navigation(),
        )
        .unwrap();

        assert_eq!(
            registry
                .maps
                .get("global")
                .unwrap()
                .bindings
                .get(&seq("ctrl+q")),
            Some(&TestAction::Nav(NavigationAction::Quit))
        );
        assert!(
            !registry
                .maps
                .get("global")
                .unwrap()
                .bindings
                .contains_key(&seq("ctrl+c"))
        );
        assert!(report.notices.iter().any(|notice| matches!(
            notice,
            BindingNotice::UserOverridesDefault {
                mode,
                sequence,
                default_action: TestAction::Nav(NavigationAction::Quit),
                user_action: TestAction::Nav(NavigationAction::Quit),
            } if mode == "global" && *sequence == seq("ctrl+q")
        )));
        assert_eq!(store.effective_registry().total_bindings(), 1);
    }

    #[test]
    fn inherited_keybinding_follows_source_user_override() {
        #[derive(Debug, Clone, PartialEq, Eq)]
        enum App {
            Select,
            Execute,
        }

        let actions = ActionRegistry::from_entries(vec![
            crate::input::BindableActionInfo {
                action: App::Select,
                name: "nav_select",
                description: "",
                modes: &["general"],
            },
            crate::input::BindableActionInfo {
                action: App::Execute,
                name: "command_execute",
                description: "",
                modes: &["command"],
            },
        ]);
        let mut builtin = InputRegistry::empty();
        builtin.map_mut("general").bind(seq("enter"), App::Select);
        builtin.map_mut("command").bind(seq("ctrl+x"), App::Execute);
        let config = KeybindingConfig::from_toml(
            r#"
[keymap.general]
nav_select = "ctrl+j"
"#,
        )
        .unwrap();

        let (_store, registry, _report) = BindingStore::with_user_config_and_inheritances(
            &builtin,
            &config,
            &actions,
            [KeybindingInheritance::new(
                crate::runtime::modes::COMMAND,
                App::Execute,
                crate::runtime::modes::GENERAL,
                App::Select,
            )],
        )
        .unwrap();

        let command = registry.maps.get("command").unwrap();
        assert_eq!(command.bindings.get(&seq("ctrl+j")), Some(&App::Execute));
        assert!(!command.bindings.contains_key(&seq("ctrl+x")));
    }

    #[test]
    fn inherited_keybinding_does_not_replace_explicit_target() {
        #[derive(Debug, Clone, PartialEq, Eq)]
        enum App {
            Select,
            Execute,
        }

        let actions = ActionRegistry::from_entries(vec![
            crate::input::BindableActionInfo {
                action: App::Select,
                name: "nav_select",
                description: "",
                modes: &["general"],
            },
            crate::input::BindableActionInfo {
                action: App::Execute,
                name: "command_execute",
                description: "",
                modes: &["command"],
            },
        ]);
        let mut builtin = InputRegistry::empty();
        builtin.map_mut("general").bind(seq("enter"), App::Select);
        builtin.map_mut("command").bind(seq("ctrl+x"), App::Execute);
        let config = KeybindingConfig::from_toml(
            r#"
[keymap.general]
nav_select = "ctrl+j"

[keymap.command]
command_execute = "-"
"#,
        )
        .unwrap();

        let (_store, registry, _report) = BindingStore::with_user_config_and_inheritances(
            &builtin,
            &config,
            &actions,
            [KeybindingInheritance::new(
                crate::runtime::modes::COMMAND,
                App::Execute,
                crate::runtime::modes::GENERAL,
                App::Select,
            )],
        )
        .unwrap();

        let command = registry.maps.get("command").unwrap();
        assert_eq!(command.bindings.get(&seq("-")), Some(&App::Execute));
        assert!(!command.bindings.contains_key(&seq("ctrl+j")));
        assert!(!command.bindings.contains_key(&seq("ctrl+x")));
    }

    #[test]
    fn invalid_navigation_entries_are_not_all_or_nothing() {
        let mut builtin = InputRegistry::empty();
        builtin
            .map_mut("global")
            .bind(seq("ctrl+c"), TestAction::Nav(NavigationAction::Quit));

        let config = KeybindingConfig::from_toml(
            r#"
[keymap.global]
quit = "ctrl+q"
not_real = "x"

[keymap.general]
focus_next = "not+a+key"
"#,
        )
        .unwrap();

        let (_store, registry, report) = BindingStore::<TestAction>::with_user_config(
            &builtin,
            &config,
            &ActionRegistry::navigation(),
        )
        .unwrap();

        assert_eq!(
            registry
                .maps
                .get("global")
                .unwrap()
                .bindings
                .get(&seq("ctrl+q")),
            Some(&TestAction::Nav(NavigationAction::Quit))
        );
        assert!(
            report
                .notices
                .iter()
                .any(|notice| matches!(notice, BindingNotice::InvalidEntry(_)))
        );
    }

    /// Canvas-action names written in a modal keymap section are routed to the
    /// canvas profile, not the navigation keymap — so a consumer can remap a
    /// canvas key by editing `[keymap.nor]`. Non-canvas names in the same section
    /// stay in the keymap, and explicit `[canvas.bindings]` still works.
    #[cfg(feature = "canvas")]
    #[test]
    fn modal_section_canvas_actions_route_to_canvas_profile() {
        let config = KeybindingConfig::from_toml(
            r#"
[keymap.nor]
undo = ["ctrl+z"]
previous_entry = ["q"]

[canvas]
preset = "helix"

[canvas.bindings.nor]
redo = ["ctrl+y"]
"#,
        )
        .unwrap();

        // `undo` (canvas) was pulled out of the keymap; `previous_entry` (not a
        // canvas action) stays.
        let nor = config
            .keymap
            .sections
            .iter()
            .find(|section| section.mode == "nor")
            .expect("nor keymap section survives");
        assert!(nor.bindings.iter().any(|b| b.name == "previous_entry"));
        assert!(nor.bindings.iter().all(|b| b.name != "undo"));

        // The canvas profile reflects both the keymap-sourced `undo` remap and
        // the explicit `[canvas.bindings]` `redo` override.
        let overrides = config.canvas_profile().unwrap().overrides_toml();
        assert!(overrides.contains("undo"), "overrides: {overrides}");
        assert!(overrides.contains("redo"), "overrides: {overrides}");
    }

    #[cfg(feature = "canvas")]
    #[test]
    fn canvas_overlap_report_uses_effective_bindings() {
        let mut builtin = InputRegistry::empty();
        for binding in ["u", "Q", "f9", "h", "left", "k"] {
            builtin
                .map_mut("global")
                .bind(seq(binding), TestAction::Nav(NavigationAction::Quit));
        }
        let config = KeybindingConfig::from_toml(
            r#"
[canvas.bindings.nor]
undo = ["Q"]
move_left = ["Left"]
move_up = []
"#,
        )
        .unwrap();
        let (mut store, _, report) =
            BindingStore::with_user_config(&builtin, &config, &ActionRegistry::navigation()).unwrap();
        let has_overlap = |report: &KeybindingReport<TestAction>, key: &str, action: CanvasAction| {
            let key_sequence = seq(key);
            report.notices.iter().any(|notice| matches!(
                notice,
                BindingNotice::CrossLayerOverlap(BindingConflict::CanvasOverlap {
                    mode, sequence, canvas_action, ..
                }) if mode == "nor" && *sequence == key_sequence && *canvas_action == action
            ))
        };

        assert!(!has_overlap(&report, "u", CanvasAction::Undo));
        assert!(has_overlap(&report, "Q", CanvasAction::Undo));
        assert!(!has_overlap(&report, "h", CanvasAction::MoveLeft));
        assert!(has_overlap(&report, "left", CanvasAction::MoveLeft));
        assert!(!has_overlap(&report, "k", CanvasAction::MoveUp));

        store.runtime_canvas.push(BindingInfo {
            layer: BindingLayer::Canvas,
            mode: "nor".to_string(),
            sequence: seq("f9"),
            action: CanvasAction::Undo,
            source: BindingSource::Runtime,
        });
        let report = store.report(&["global", "nor"]);
        assert!(!has_overlap(&report, "u", CanvasAction::Undo));
        assert!(!has_overlap(&report, "Q", CanvasAction::Undo));
        assert!(has_overlap(&report, "f9", CanvasAction::Undo));
    }

    #[cfg(feature = "canvas")]
    #[test]
    fn root_modal_sections_split_canvas_and_app_actions() {
        #[derive(Debug, Clone, PartialEq, Eq)]
        enum App {
            MyAppAction,
        }

        let actions = ActionRegistry::from_entries(vec![crate::input::BindableActionInfo {
            action: App::MyAppAction,
            name: "my_app_action",
            description: "",
            modes: &["nor"],
        }]);
        let config = KeybindingConfig::from_toml(
            r#"
[keymap.nor]
undo = ["ctrl+z"]
my_app_action = ["x"]
"#,
        )
        .unwrap();
        let builtin = InputRegistry::<App>::empty();
        let (_store, registry, report) =
            BindingStore::with_user_config(&builtin, &config, &actions).unwrap();

        assert_eq!(
            registry.maps.get("nor").unwrap().bindings.get(&seq("x")),
            Some(&App::MyAppAction)
        );
        assert!(
            report
                .notices
                .iter()
                .all(|notice| !matches!(notice, BindingNotice::InvalidEntry(_)))
        );

        let overrides = config.canvas_profile().unwrap().overrides_toml();
        assert!(
            overrides.contains("undo = [\"Ctrl+z\"]"),
            "overrides: {overrides}"
        );
    }
}
