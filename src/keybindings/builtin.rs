// src/keybindings/builtin.rs
//! Built-in editor-style presets backed by TOML data files.

use std::fmt;
use std::str::FromStr;

use super::action::NavigationAction;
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
