// src/keybindings/binding.rs
//! Binds presets and navigation actions into the terminal runtime.

use std::collections::HashSet;

use tracing::warn;

use crate::focus::FocusIntent;
use crate::input::{InputRegistry, KeyMap, try_parse_binding};
use crate::runtime::{ActionOutcome, TuiEffect, TuiPages, TuiPagesBuilder, modes};

use super::action::NavigationAction;
use super::builtin::{BuiltinNavigationPreset, VimAction};
use super::preset::{
    NavigationConflictPolicy, NavigationPreset, NavigationPresetError, NavigationPresetIssue,
    NavigationPresetSection,
};

impl NavigationAction {
    pub fn to_effect<C: crate::TuiApplication>(self) -> TuiEffect<C> {
        match self {
            // Spatial page handlers consume directional actions before this linear fallback.
            NavigationAction::FocusDown
            | NavigationAction::FocusRight
            | NavigationAction::FocusNext => TuiEffect::Focus(FocusIntent::Next),
            NavigationAction::FocusUp
            | NavigationAction::FocusLeft
            | NavigationAction::FocusPrev => TuiEffect::Focus(FocusIntent::Prev),
            NavigationAction::Activate => TuiEffect::Focus(FocusIntent::Activate),
            NavigationAction::LeaveSection => TuiEffect::Focus(FocusIntent::LeaveSection),
            NavigationAction::Quit => TuiEffect::Quit,
            NavigationAction::NextBuffer => TuiEffect::NextBuffer,
            NavigationAction::PrevBuffer => TuiEffect::PreviousBuffer,
            NavigationAction::CloseBuffer => TuiEffect::CloseBuffer,
            NavigationAction::NextPane => TuiEffect::NextPane,
            NavigationAction::PrevPane => TuiEffect::PreviousPane,
            NavigationAction::ClosePane => TuiEffect::ClosePane,
            NavigationAction::SplitVertical => {
                TuiEffect::SplitPane(crate::navigation::PaneSplit::Vertical)
            }
            NavigationAction::SplitHorizontal => {
                TuiEffect::SplitPane(crate::navigation::PaneSplit::Horizontal)
            }
        }
    }
}

pub fn navigation_action_outcome<C: crate::TuiApplication>(
    action: NavigationAction,
) -> ActionOutcome<C> {
    ActionOutcome::effect(action.to_effect())
}

/// Dispatch when `action` encodes a [`NavigationAction`] via a one-to-one [`From`] impl.
pub fn try_standard_navigation_action<C: crate::TuiApplication>(
    action: &C::Action,
) -> Option<ActionOutcome<C>>
where
    C::Action: PartialEq + From<NavigationAction>,
{
    for nav in NavigationAction::all() {
        if *action == C::Action::from(nav) {
            return Some(navigation_action_outcome(nav));
        }
    }
    None
}

impl NavigationPreset {
    pub fn apply_to_registry<A>(
        &self,
        registry: &mut InputRegistry<A>,
    ) -> Result<(), NavigationPresetError>
    where
        A: From<NavigationAction>,
    {
        self.validate()?;
        for section in &self.sections {
            section.bind_validated_to_map(registry.map_mut(section.mode.as_str()))?;
        }
        Ok(())
    }

    pub fn apply_to_registry_checked<A>(
        &self,
        registry: &mut InputRegistry<A>,
    ) -> Result<(), NavigationPresetError>
    where
        A: From<NavigationAction> + PartialEq,
    {
        self.validate_against_registry(registry, NavigationConflictPolicy::Deny, false)?;
        for section in &self.sections {
            section.bind_validated_to_map(registry.map_mut(section.mode.as_str()))?;
        }
        Ok(())
    }

    pub fn remap_registry<A>(
        &self,
        registry: &mut InputRegistry<A>,
    ) -> Result<(), NavigationPresetError>
    where
        A: From<NavigationAction> + PartialEq,
    {
        self.validate_against_registry(registry, NavigationConflictPolicy::Deny, true)?;
        let mut cleared = HashSet::new();
        for section in &self.sections {
            for binding in &section.bindings {
                if cleared.insert((section.mode.clone(), binding.action)) {
                    registry
                        .map_mut(section.mode.as_str())
                        .unbind_action(&A::from(binding.action));
                }
            }
        }

        for section in &self.sections {
            section.bind_validated_to_map(registry.map_mut(section.mode.as_str()))?;
        }
        Ok(())
    }

    pub fn bind_section_to_map<A>(
        &self,
        name: &str,
        map: &mut KeyMap<A>,
    ) -> Result<(), NavigationPresetError>
    where
        A: From<NavigationAction>,
    {
        let section = self
            .section(name)
            .ok_or_else(|| NavigationPresetError::UnknownSection {
                section: name.to_string(),
            })?;
        section.bind_to_map(map)
    }

    pub fn validate_against_registry<A>(
        &self,
        registry: &InputRegistry<A>,
        conflict_policy: NavigationConflictPolicy,
        remap: bool,
    ) -> Result<(), NavigationPresetError>
    where
        A: From<NavigationAction> + PartialEq,
    {
        let mut issues = self.collect_binding_issues();
        if conflict_policy == NavigationConflictPolicy::Deny {
            issues.extend(self.collect_registry_conflicts(registry, remap));
        }
        if issues.is_empty() {
            Ok(())
        } else {
            Err(NavigationPresetError::Issues(issues))
        }
    }
    fn collect_registry_conflicts<A>(
        &self,
        registry: &InputRegistry<A>,
        remap: bool,
    ) -> Vec<NavigationPresetIssue>
    where
        A: From<NavigationAction> + PartialEq,
    {
        let mut replaced = HashSet::new();
        if remap {
            for section in &self.sections {
                for binding in &section.bindings {
                    replaced.insert((section.mode.clone(), binding.action));
                }
            }
        }

        let mut issues = Vec::new();
        for section in &self.sections {
            let Some(map) = registry.maps.get(section.mode.as_str()) else {
                continue;
            };
            for binding in &section.bindings {
                for key in &binding.keys {
                    let Ok(sequence) = try_parse_binding(key) else {
                        continue;
                    };
                    let Some(existing) = map.bindings.get(&sequence) else {
                        continue;
                    };
                    if *existing == A::from(binding.action) {
                        continue;
                    }

                    let existing_action = navigation_action_for(existing);
                    if let Some(existing_action) = existing_action {
                        if replaced.contains(&(section.mode.clone(), existing_action)) {
                            continue;
                        }
                    }

                    issues.push(NavigationPresetIssue::ExistingBindingConflict {
                        section: section.name.clone(),
                        mode: section.mode.clone(),
                        binding: key.clone(),
                        action: binding.action,
                        existing_action,
                    });
                }
            }
        }
        issues
    }
}

impl NavigationPresetSection {
    pub fn bind_to_map<A>(&self, map: &mut KeyMap<A>) -> Result<(), NavigationPresetError>
    where
        A: From<NavigationAction>,
    {
        self.validate()?;
        self.bind_validated_to_map(map)
    }

    fn bind_validated_to_map<A>(&self, map: &mut KeyMap<A>) -> Result<(), NavigationPresetError>
    where
        A: From<NavigationAction>,
    {
        for binding in &self.bindings {
            for key in &binding.keys {
                let sequence = try_parse_binding(key).map_err(|source| NavigationPresetError::Issues(vec![
                    NavigationPresetIssue::InvalidBinding {
                        section: self.name.clone(),
                        action: binding.action,
                        binding: key.clone(),
                        source,
                    },
                ]))?;
                map.bind(sequence, A::from(binding.action));
            }
        }
        Ok(())
    }
}

pub fn apply_navigation_preset_toml<A>(
    registry: &mut InputRegistry<A>,
    source: &str,
) -> Result<(), NavigationPresetError>
where
    A: From<NavigationAction> + PartialEq,
{
    let preset = parse_user_preset_toml(source)?;
    if let Err(err) = preset.apply_to_registry_checked(registry) {
        warn!(error = %err, "failed to apply navigation keybinding preset");
        return Err(err);
    }
    Ok(())
}

pub fn remap_navigation_preset_toml<A>(
    registry: &mut InputRegistry<A>,
    source: &str,
) -> Result<(), NavigationPresetError>
where
    A: From<NavigationAction> + PartialEq,
{
    let preset = parse_user_preset_toml(source)?;
    if let Err(err) = preset.remap_registry(registry) {
        warn!(error = %err, "failed to remap navigation keybinding preset");
        return Err(err);
    }
    Ok(())
}

impl<C: crate::TuiApplication> TuiPagesBuilder<C>
where
    C::Action: PartialEq,
{
    pub fn navigation_preset_toml(mut self, source: &str) -> Result<Self, NavigationPresetError> {
        apply_navigation_preset_toml(&mut self.input_registry, source)?;
        Ok(self)
    }
}

impl<C: crate::TuiApplication> TuiPagesBuilder<C>
where
    C::Action: PartialEq,
{
    pub fn remap_navigation_preset_toml(
        mut self,
        source: &str,
    ) -> Result<Self, NavigationPresetError> {
        remap_navigation_preset_toml(&mut self.input_registry, source)?;
        Ok(self)
    }
}

impl<C: crate::TuiApplication> TuiPages<C>
where
    C::Action: PartialEq,
{
    pub fn apply_navigation_preset_toml(
        &mut self,
        source: &str,
    ) -> Result<(), NavigationPresetError> {
        apply_navigation_preset_toml(&mut self.input.registry, source)?;
        self.clear_input_routing();
        Ok(())
    }
}

impl<C: crate::TuiApplication> TuiPages<C>
where
    C::Action: PartialEq,
{
    pub fn remap_navigation_preset_toml(
        &mut self,
        source: &str,
    ) -> Result<(), NavigationPresetError> {
        remap_navigation_preset_toml(&mut self.input.registry, source)?;
        self.clear_input_routing();
        Ok(())
    }
}

fn parse_user_preset_toml(source: &str) -> Result<NavigationPreset, NavigationPresetError> {
    match NavigationPreset::from_toml(source) {
        Ok(preset) => Ok(preset),
        Err(err) => {
            warn!(error = %err, "failed to parse navigation keybinding preset");
            Err(err)
        }
    }
}

fn navigation_action_for<A>(action: &A) -> Option<NavigationAction>
where
    A: From<NavigationAction> + PartialEq,
{
    for nav in NavigationAction::all() {
        if *action == A::from(nav) {
            return Some(nav);
        }
    }
    None
}

pub fn try_standard_vim_action<C: crate::TuiApplication>(
    action: &C::Action,
) -> Option<crate::runtime::ActionOutcome<C>>
where
    C::Action: PartialEq + From<VimAction>,
{
    try_standard_navigation_action::<C>(action)
}

pub fn vim_action_outcome<C: crate::TuiApplication>(
    action: VimAction,
) -> crate::runtime::ActionOutcome<C> {
    navigation_action_outcome(action)
}

pub fn bind_builtin_general_defaults<A>(preset: BuiltinNavigationPreset, map: &mut KeyMap<A>) -> Result<(), NavigationPresetError>
where
    A: From<NavigationAction>,
{
    preset.preset()?.bind_section_to_map("general", map)
}

pub fn bind_builtin_global_defaults<A>(preset: BuiltinNavigationPreset, map: &mut KeyMap<A>) -> Result<(), NavigationPresetError>
where
    A: From<NavigationAction>,
{
    preset.preset()?.bind_section_to_map("global", map)
}

pub fn bind_builtin_navigation_defaults<A>(preset: BuiltinNavigationPreset, map: &mut KeyMap<A>) -> Result<(), NavigationPresetError>
where
    A: From<NavigationAction>,
{
    preset
        .preset()?
        .bind_section_to_map("navigation", map)
}

pub fn bind_vim_general_defaults<A>(map: &mut KeyMap<A>) -> Result<(), NavigationPresetError>
where
    A: From<NavigationAction>,
{
    bind_builtin_general_defaults(BuiltinNavigationPreset::Vim, map)
}

pub fn bind_vim_global_defaults<A>(map: &mut KeyMap<A>) -> Result<(), NavigationPresetError>
where
    A: From<NavigationAction>,
{
    bind_builtin_global_defaults(BuiltinNavigationPreset::Vim, map)
}

pub fn bind_vim_navigation_defaults<A>(map: &mut KeyMap<A>) -> Result<(), NavigationPresetError>
where
    A: From<NavigationAction>,
{
    bind_builtin_navigation_defaults(BuiltinNavigationPreset::Vim, map)
}

pub fn bind_emacs_general_defaults<A>(map: &mut KeyMap<A>) -> Result<(), NavigationPresetError>
where
    A: From<NavigationAction>,
{
    bind_builtin_general_defaults(BuiltinNavigationPreset::Emacs, map)
}

pub fn bind_emacs_global_defaults<A>(map: &mut KeyMap<A>) -> Result<(), NavigationPresetError>
where
    A: From<NavigationAction>,
{
    bind_builtin_global_defaults(BuiltinNavigationPreset::Emacs, map)
}

pub fn bind_emacs_navigation_defaults<A>(map: &mut KeyMap<A>) -> Result<(), NavigationPresetError>
where
    A: From<NavigationAction>,
{
    bind_builtin_navigation_defaults(BuiltinNavigationPreset::Emacs, map)
}

pub fn bind_helix_general_defaults<A>(map: &mut KeyMap<A>) -> Result<(), NavigationPresetError>
where
    A: From<NavigationAction>,
{
    bind_builtin_general_defaults(BuiltinNavigationPreset::Helix, map)
}

pub fn bind_helix_global_defaults<A>(map: &mut KeyMap<A>) -> Result<(), NavigationPresetError>
where
    A: From<NavigationAction>,
{
    bind_builtin_global_defaults(BuiltinNavigationPreset::Helix, map)
}

pub fn bind_helix_navigation_defaults<A>(map: &mut KeyMap<A>) -> Result<(), NavigationPresetError>
where
    A: From<NavigationAction>,
{
    bind_builtin_navigation_defaults(BuiltinNavigationPreset::Helix, map)
}

pub fn bind_vscode_general_defaults<A>(map: &mut KeyMap<A>) -> Result<(), NavigationPresetError>
where
    A: From<NavigationAction>,
{
    bind_builtin_general_defaults(BuiltinNavigationPreset::Vscode, map)
}

pub fn bind_vscode_global_defaults<A>(map: &mut KeyMap<A>) -> Result<(), NavigationPresetError>
where
    A: From<NavigationAction>,
{
    bind_builtin_global_defaults(BuiltinNavigationPreset::Vscode, map)
}

pub fn bind_vscode_navigation_defaults<A>(map: &mut KeyMap<A>) -> Result<(), NavigationPresetError>
where
    A: From<NavigationAction>,
{
    bind_builtin_navigation_defaults(BuiltinNavigationPreset::Vscode, map)
}

impl<C: crate::TuiApplication> TuiPagesBuilder<C> {
    pub fn builtin_navigation_defaults(mut self, preset: BuiltinNavigationPreset) -> Result<Self, NavigationPresetError> {
        bind_builtin_general_defaults(preset, self.input_registry.map_mut(modes::GENERAL.as_str()))?;
        bind_builtin_global_defaults(preset, self.input_registry.map_mut(modes::GLOBAL.as_str()))?;
        Ok(self)
    }

    pub fn builtin_workspace_navigation_defaults(
        mut self,
        preset: BuiltinNavigationPreset,
    ) -> Result<Self, NavigationPresetError> {
        bind_builtin_navigation_defaults(
            preset,
            self.input_registry.map_mut(modes::GENERAL.as_str()),
        )?;
        Ok(self)
    }

    pub fn vim_defaults(self) -> Result<Self, NavigationPresetError> {
        self.builtin_navigation_defaults(BuiltinNavigationPreset::Vim)
    }

    pub fn vim_navigation_defaults(self) -> Result<Self, NavigationPresetError> {
        self.builtin_workspace_navigation_defaults(BuiltinNavigationPreset::Vim)
    }

    pub fn emacs_defaults(self) -> Result<Self, NavigationPresetError> {
        self.builtin_navigation_defaults(BuiltinNavigationPreset::Emacs)
    }

    pub fn emacs_navigation_defaults(self) -> Result<Self, NavigationPresetError> {
        self.builtin_workspace_navigation_defaults(BuiltinNavigationPreset::Emacs)
    }

    pub fn helix_defaults(self) -> Result<Self, NavigationPresetError> {
        self.builtin_navigation_defaults(BuiltinNavigationPreset::Helix)
    }

    pub fn helix_navigation_defaults(self) -> Result<Self, NavigationPresetError> {
        self.builtin_workspace_navigation_defaults(BuiltinNavigationPreset::Helix)
    }

    pub fn vscode_defaults(self) -> Result<Self, NavigationPresetError> {
        self.builtin_navigation_defaults(BuiltinNavigationPreset::Vscode)
    }

    pub fn vscode_navigation_defaults(self) -> Result<Self, NavigationPresetError> {
        self.builtin_workspace_navigation_defaults(BuiltinNavigationPreset::Vscode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::InputPipeline;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum TestAction {
        Nav(NavigationAction),
        Custom,
    }

    impl From<NavigationAction> for TestAction {
        fn from(v: NavigationAction) -> Self {
            TestAction::Nav(v)
        }
    }

    struct AppTypes;

    impl crate::TuiApplication for AppTypes {
        type View = ();
        type Action = TestAction;
        type Control = ();
        type Modal = ();
        type Pages = crate::PageFn<Self, ()>;
        type Handler = Handler;
        type Hooks = crate::NoCanvasHooks;
    }

    struct Handler;

    impl crate::TuiActionHandler<AppTypes, ()> for Handler {
        type Error = std::convert::Infallible;
        type Layer = ();

        fn handle_action(
            &mut self,
            _action: TestAction,
            _ctx: crate::ActionContext<AppTypes>,
            _state: &mut (),
            _runtime: crate::RuntimeContext<'_, AppTypes>,
        ) -> Result<ActionOutcome<AppTypes>, Self::Error> {
            Ok(ActionOutcome::none())
        }
    }

    #[test]
    fn directional_actions_fall_back_to_linear_focus() {
        for (action, intent) in [
            (NavigationAction::FocusUp, FocusIntent::Prev),
            (NavigationAction::FocusLeft, FocusIntent::Prev),
            (NavigationAction::FocusDown, FocusIntent::Next),
            (NavigationAction::FocusRight, FocusIntent::Next),
        ] {
            let outcome: ActionOutcome<AppTypes> = navigation_action_outcome(action);
            assert_eq!(outcome.effects, vec![TuiEffect::Focus(intent)]);
        }
    }

    #[test]
    fn try_standard_navigation_action_dispatches_effects() {
        let action = TestAction::Nav(NavigationAction::FocusNext);
        let outcome: ActionOutcome<AppTypes> =
            try_standard_navigation_action(&action).expect("nav action");
        assert_eq!(outcome.effects, vec![TuiEffect::Focus(FocusIntent::Next)]);
        assert!(try_standard_navigation_action::<AppTypes>(&TestAction::Custom).is_none());
    }

    #[test]
    fn vim_defaults_bind_focus_and_quit() {
        let mut registry = InputRegistry::empty();
        bind_vim_general_defaults(registry.map_mut(modes::GENERAL.as_str())).unwrap();
        bind_vim_global_defaults(registry.map_mut(modes::GLOBAL.as_str())).unwrap();
        let mut pipeline = InputPipeline::new(registry);

        let j = KeyEvent::new(KeyCode::Char('j'), KeyModifiers::empty());
        match pipeline.process(j, &[modes::GENERAL], false) {
            crate::input::PipelineResponse::Execute(TestAction::Nav(
                NavigationAction::FocusDown,
            )) => {}
            other => panic!("expected FocusDown, got {other:?}"),
        }

        let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        match pipeline.process(ctrl_c, &[modes::GLOBAL], false) {
            crate::input::PipelineResponse::Execute(TestAction::Nav(NavigationAction::Quit)) => {}
            other => panic!("expected Quit, got {other:?}"),
        }
    }

    #[test]
    fn vscode_defaults_bind_focus_and_quit_and_next_pane() {
        let mut registry = InputRegistry::empty();
        bind_vscode_general_defaults(registry.map_mut(modes::GENERAL.as_str())).unwrap();
        bind_vscode_global_defaults(registry.map_mut(modes::GLOBAL.as_str())).unwrap();
        bind_vscode_navigation_defaults(registry.map_mut(modes::GENERAL.as_str())).unwrap();
        let mut pipeline = InputPipeline::new(registry);

        for (key, modifiers, mode, action) in [
            (KeyCode::Down, KeyModifiers::empty(), modes::GENERAL, NavigationAction::FocusDown),
            (KeyCode::Char('q'), KeyModifiers::CONTROL, modes::GLOBAL, NavigationAction::Quit),
        ] {
            assert_eq!(
                pipeline.process(KeyEvent::new(key, modifiers), &[mode], false),
                crate::input::PipelineResponse::Execute(TestAction::Nav(action))
            );
        }

        let ctrl_k = KeyEvent::new(KeyCode::Char('k'), KeyModifiers::CONTROL);
        let _ = pipeline.process(ctrl_k, &[modes::GENERAL], false);
        let ctrl_right = KeyEvent::new(KeyCode::Right, KeyModifiers::CONTROL);
        assert_eq!(
            pipeline.process(ctrl_right, &[modes::GENERAL], false),
            crate::input::PipelineResponse::Execute(TestAction::Nav(NavigationAction::NextPane))
        );
    }

    #[test]
    fn emacs_defaults_bind_ctrl_n_and_ctrl_x_ctrl_c() {
        let mut registry = InputRegistry::empty();
        bind_emacs_general_defaults(registry.map_mut(modes::GENERAL.as_str())).unwrap();
        bind_emacs_global_defaults(registry.map_mut(modes::GLOBAL.as_str())).unwrap();
        let mut pipeline = InputPipeline::new(registry);

        let ctrl_n = KeyEvent::new(KeyCode::Char('n'), KeyModifiers::CONTROL);
        match pipeline.process(ctrl_n, &[modes::GENERAL], false) {
            crate::input::PipelineResponse::Execute(TestAction::Nav(
                NavigationAction::FocusDown,
            )) => {}
            other => panic!("expected FocusDown, got {other:?}"),
        }

        let ctrl_x = KeyEvent::new(KeyCode::Char('x'), KeyModifiers::CONTROL);
        let _ = pipeline.process(ctrl_x, &[modes::GLOBAL], false);
        let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        match pipeline.process(ctrl_c, &[modes::GLOBAL], false) {
            crate::input::PipelineResponse::Execute(TestAction::Nav(NavigationAction::Quit)) => {}
            other => panic!("expected Quit after C-x C-c, got {other:?}"),
        }
    }

    #[test]
    fn helix_defaults_bind_hjkl_and_space_b_n() {
        let mut registry = InputRegistry::empty();
        bind_helix_general_defaults(registry.map_mut(modes::GENERAL.as_str())).unwrap();
        bind_helix_navigation_defaults(registry.map_mut(modes::GENERAL.as_str())).unwrap();
        let mut pipeline = InputPipeline::new(registry);

        for (key, action) in [
            (KeyCode::Char('j'), NavigationAction::FocusDown),
            (KeyCode::Char('k'), NavigationAction::FocusUp),
            (KeyCode::Char('h'), NavigationAction::FocusLeft),
            (KeyCode::Char('l'), NavigationAction::FocusRight),
            (KeyCode::Left, NavigationAction::FocusLeft),
            (KeyCode::Right, NavigationAction::FocusRight),
            (KeyCode::Tab, NavigationAction::FocusNext),
        ] {
            assert_eq!(
                pipeline.process(
                    KeyEvent::new(key, KeyModifiers::empty()),
                    &[modes::GENERAL],
                    false
                ),
                crate::input::PipelineResponse::Execute(TestAction::Nav(action))
            );
        }

        for key in [' ', 'b'] {
            let key = KeyEvent::new(KeyCode::Char(key), KeyModifiers::empty());
            let _ = pipeline.process(key, &[modes::GENERAL], false);
        }
        let n = KeyEvent::new(KeyCode::Char('n'), KeyModifiers::empty());
        match pipeline.process(n, &[modes::GENERAL], false) {
            crate::input::PipelineResponse::Execute(TestAction::Nav(
                NavigationAction::NextBuffer,
            )) => {}
            other => panic!("expected NextBuffer for space b n, got {other:?}"),
        }

        let g = KeyEvent::new(KeyCode::Char('g'), KeyModifiers::empty());
        let _ = pipeline.process(g, &[modes::GENERAL], false);
        let p = KeyEvent::new(KeyCode::Char('p'), KeyModifiers::empty());
        match pipeline.process(p, &[modes::GENERAL], false) {
            crate::input::PipelineResponse::Execute(TestAction::Nav(
                NavigationAction::PrevBuffer,
            )) => {}
            other => panic!("expected PrevBuffer for g p, got {other:?}"),
        }
    }

    #[test]
    fn toml_preset_applies_to_registry_modes() {
        let preset = r#"
[general]
mode = "general"
focus_next = ["j"]

[global]
mode = "global"
quit = "ctrl+c"
"#;
        let mut registry = InputRegistry::empty();
        apply_navigation_preset_toml::<TestAction>(&mut registry, preset).unwrap();
        let mut pipeline = InputPipeline::new(registry);

        let j = KeyEvent::new(KeyCode::Char('j'), KeyModifiers::empty());
        match pipeline.process(j, &[modes::GENERAL], false) {
            crate::input::PipelineResponse::Execute(TestAction::Nav(
                NavigationAction::FocusNext,
            )) => {}
            other => panic!("expected FocusNext, got {other:?}"),
        }

        let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        match pipeline.process(ctrl_c, &[modes::GLOBAL], false) {
            crate::input::PipelineResponse::Execute(TestAction::Nav(NavigationAction::Quit)) => {}
            other => panic!("expected Quit, got {other:?}"),
        }
    }

    #[test]
    fn toml_preset_collects_multiple_issues() {
        let preset = r#"
[general]
does_not_exist = ["j"]
focus_next = ["ctrl+shft+j"]
focus_prev = []
"#;
        let mut registry = InputRegistry::empty();
        let err = apply_navigation_preset_toml::<TestAction>(&mut registry, preset).unwrap_err();
        let NavigationPresetError::Issues(issues) = err else {
            panic!("expected validation issues");
        };
        assert_eq!(issues.len(), 3);
        assert!(
            issues
                .iter()
                .any(|issue| matches!(issue, NavigationPresetIssue::UnknownAction { .. }))
        );
        assert!(
            issues
                .iter()
                .any(|issue| matches!(issue, NavigationPresetIssue::InvalidBinding { .. }))
        );
        assert!(
            issues
                .iter()
                .any(|issue| matches!(issue, NavigationPresetIssue::EmptyBindings { .. }))
        );
    }

    #[test]
    fn toml_remap_replaces_actions_it_mentions() {
        let mut registry = InputRegistry::empty();
        registry.map_mut(modes::GENERAL.as_str()).bind(
            try_parse_binding("j").unwrap(),
            TestAction::Nav(NavigationAction::FocusNext),
        );

        let preset = r#"
[general]
mode = "general"
focus_next = ["ctrl+n"]
"#;
        remap_navigation_preset_toml::<TestAction>(&mut registry, preset).unwrap();
        let mut pipeline = InputPipeline::new(registry);

        let j = KeyEvent::new(KeyCode::Char('j'), KeyModifiers::empty());
        match pipeline.process(j, &[modes::GENERAL], false) {
            crate::input::PipelineResponse::Type(_) => {}
            other => panic!("expected j to be unbound, got {other:?}"),
        }

        let ctrl_n = KeyEvent::new(KeyCode::Char('n'), KeyModifiers::CONTROL);
        match pipeline.process(ctrl_n, &[modes::GENERAL], false) {
            crate::input::PipelineResponse::Execute(TestAction::Nav(
                NavigationAction::FocusNext,
            )) => {}
            other => panic!("expected FocusNext, got {other:?}"),
        }
    }

    #[test]
    fn toml_remap_rejects_conflicts_with_remaining_defaults() {
        let mut registry = InputRegistry::empty();
        registry.map_mut(modes::GENERAL.as_str()).bind(
            try_parse_binding("ctrl+n").unwrap(),
            TestAction::Nav(NavigationAction::NextPane),
        );

        let preset = r#"
[general]
mode = "general"
focus_next = ["ctrl+n"]
"#;
        let err = remap_navigation_preset_toml::<TestAction>(&mut registry, preset).unwrap_err();
        let NavigationPresetError::Issues(issues) = err else {
            panic!("expected validation issues");
        };
        assert!(
            issues.iter().any(|issue| matches!(
                issue,
                NavigationPresetIssue::ExistingBindingConflict { .. }
            ))
        );

        let mut pipeline = InputPipeline::new(registry);
        let ctrl_n = KeyEvent::new(KeyCode::Char('n'), KeyModifiers::CONTROL);
        match pipeline.process(ctrl_n, &[modes::GENERAL], false) {
            crate::input::PipelineResponse::Execute(TestAction::Nav(
                NavigationAction::NextPane,
            )) => {}
            other => panic!("expected existing NextPane binding to remain, got {other:?}"),
        }
    }
}
