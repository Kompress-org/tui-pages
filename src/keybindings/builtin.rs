// src/keybindings/builtin.rs
//! Built-in editor-style presets backed by TOML data files.

use std::fmt;
use std::str::FromStr;

use crate::input::KeyMap;
use crate::runtime::{TuiPagesBuilder, modes};

use super::action::{NavigationAction, navigation_action_outcome, try_standard_navigation_action};
use super::preset::{NavigationPreset, NavigationPresetError, builtin_preset};

/// Alias for [`NavigationAction`] when using the Vim preset.
pub type VimAction = NavigationAction;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum BuiltinNavigationPreset {
    Vim,
    Emacs,
    Helix,
    Vscode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseBuiltinNavigationPresetError {
    name: String,
}

impl ParseBuiltinNavigationPresetError {
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl fmt::Display for ParseBuiltinNavigationPresetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown navigation preset {:?}", self.name)
    }
}

impl std::error::Error for ParseBuiltinNavigationPresetError {}

impl BuiltinNavigationPreset {
    fn as_name(&self) -> &'static str {
        match self {
            BuiltinNavigationPreset::Vim => "vim",
            BuiltinNavigationPreset::Emacs => "emacs",
            BuiltinNavigationPreset::Helix => "helix",
            BuiltinNavigationPreset::Vscode => "vscode",
        }
    }

    pub fn toml(&self) -> &str {
        match self {
            BuiltinNavigationPreset::Vim => include_str!("presets/vim.toml"),
            BuiltinNavigationPreset::Emacs => include_str!("presets/emacs.toml"),
            BuiltinNavigationPreset::Helix => include_str!("presets/helix.toml"),
            BuiltinNavigationPreset::Vscode => include_str!("presets/vscode.toml"),
        }
    }

    pub fn preset(self) -> Result<NavigationPreset, NavigationPresetError> {
        builtin_preset(self.toml())
    }
}

impl FromStr for BuiltinNavigationPreset {
    type Err = ParseBuiltinNavigationPresetError;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "vim" => Ok(BuiltinNavigationPreset::Vim),
            "emacs" => Ok(BuiltinNavigationPreset::Emacs),
            "helix" => Ok(BuiltinNavigationPreset::Helix),
            "vscode" => Ok(BuiltinNavigationPreset::Vscode),
            _ => Err(ParseBuiltinNavigationPresetError {
                name: name.to_string(),
            }),
        }
    }
}

impl fmt::Display for BuiltinNavigationPreset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_name())
    }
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

pub fn vim_preset_toml() -> &'static str {
    include_str!("presets/vim.toml")
}

pub fn emacs_preset_toml() -> &'static str {
    include_str!("presets/emacs.toml")
}

pub fn helix_preset_toml() -> &'static str {
    include_str!("presets/helix.toml")
}

pub fn vscode_preset_toml() -> &'static str {
    include_str!("presets/vscode.toml")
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
    use crate::input::{InputPipeline, InputRegistry};
    use crate::runtime::modes;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum TestAction {
        Nav(NavigationAction),
    }

    impl From<NavigationAction> for TestAction {
        fn from(value: NavigationAction) -> Self {
            TestAction::Nav(value)
        }
    }

    #[test]
    fn preset_names_round_trip_through_traits() {
        for preset in [
            BuiltinNavigationPreset::Vim,
            BuiltinNavigationPreset::Emacs,
            BuiltinNavigationPreset::Helix,
            BuiltinNavigationPreset::Vscode,
        ] {
            assert_eq!(
                preset.to_string().parse::<BuiltinNavigationPreset>(),
                Ok(preset)
            );
            assert_eq!(preset.to_string(), preset.as_name());

            let parsed = preset.preset().unwrap();
            assert_eq!(parsed.sections().len(), 3);
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn serde_uses_config_names() {
        #[derive(Debug, serde::Deserialize, serde::Serialize)]
        struct Config {
            preset: BuiltinNavigationPreset,
        }

        assert_eq!(
            toml::from_str::<Config>("preset = \"helix\"")
                .unwrap()
                .preset,
            BuiltinNavigationPreset::Helix
        );
        assert_eq!(
            toml::to_string(&Config {
                preset: BuiltinNavigationPreset::Emacs,
            })
            .unwrap(),
            "preset = \"emacs\"\n"
        );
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
                NavigationAction::FocusNext,
            )) => {}
            other => panic!("expected FocusNext, got {other:?}"),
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
    fn helix_defaults_bind_hjkl_and_gn() {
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

        let g = KeyEvent::new(KeyCode::Char('g'), KeyModifiers::empty());
        let _ = pipeline.process(g, &[modes::GENERAL], false);
        let n = KeyEvent::new(KeyCode::Char('n'), KeyModifiers::empty());
        match pipeline.process(n, &[modes::GENERAL], false) {
            crate::input::PipelineResponse::Execute(TestAction::Nav(
                NavigationAction::NextBuffer,
            )) => {}
            other => panic!("expected NextBuffer for g n, got {other:?}"),
        }
    }
}
