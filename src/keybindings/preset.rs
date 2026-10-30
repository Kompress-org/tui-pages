// src/keybindings/preset.rs
use std::collections::HashMap;
use std::fmt;
use toml::Value;

use super::action::NavigationAction;
use super::key::{ParseKeyError, parse_key_sequence};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigationPreset {
    pub(super) sections: Vec<NavigationPresetSection>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigationPresetSection {
    pub name: String,
    pub mode: String,
    pub bindings: Vec<NavigationPresetBinding>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigationPresetBinding {
    pub action: NavigationAction,
    pub keys: Vec<String>,
}

#[derive(Debug)]
pub enum NavigationPresetError {
    Toml(toml::de::Error),
    Serialize(toml::ser::Error),
    Issues(Vec<NavigationPresetIssue>),
    UnknownSection { section: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationPresetIssue {
    RootNotTable,
    SectionNotTable {
        section: String,
    },
    ModeNotString {
        section: String,
    },
    UnknownAction {
        section: String,
        action: String,
    },
    BindingsNotStringList {
        section: String,
        action: String,
    },
    EmptyBindings {
        section: String,
        action: String,
    },
    InvalidBinding {
        section: String,
        action: NavigationAction,
        binding: String,
        source: ParseKeyError,
    },
    DuplicateBinding {
        section: String,
        mode: String,
        binding: String,
        first_action: NavigationAction,
        second_action: NavigationAction,
    },
    ExistingBindingConflict {
        section: String,
        mode: String,
        binding: String,
        action: NavigationAction,
        existing_action: Option<NavigationAction>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationConflictPolicy {
    Allow,
    Deny,
}

impl fmt::Display for NavigationPresetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NavigationPresetError::Toml(err) => write!(f, "invalid TOML: {err}"),
            NavigationPresetError::Serialize(err) => write!(f, "cannot serialize TOML: {err}"),
            NavigationPresetError::Issues(issues) => {
                write!(f, "{} keybinding preset issue(s)", issues.len())?;
                for issue in issues {
                    write!(f, "; {issue}")?;
                }
                Ok(())
            }
            NavigationPresetError::UnknownSection { section } => {
                write!(f, "unknown keybinding section {section:?}")
            }
        }
    }
}

impl fmt::Display for NavigationPresetIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NavigationPresetIssue::RootNotTable => {
                write!(f, "keybinding preset must be a TOML table")
            }
            NavigationPresetIssue::SectionNotTable { section } => {
                write!(f, "keybinding section {section:?} must be a table")
            }
            NavigationPresetIssue::ModeNotString { section } => {
                write!(f, "keybinding section {section:?} has a non-string mode")
            }
            NavigationPresetIssue::UnknownAction { section, action } => {
                write!(
                    f,
                    "unknown navigation action {action:?} in section {section:?}"
                )
            }
            NavigationPresetIssue::BindingsNotStringList { section, action } => {
                write!(
                    f,
                    "bindings for action {action:?} in section {section:?} must be a string or string list"
                )
            }
            NavigationPresetIssue::EmptyBindings { section, action } => {
                write!(
                    f,
                    "action {action:?} in section {section:?} has no bindings"
                )
            }
            NavigationPresetIssue::InvalidBinding {
                section,
                action,
                binding,
                source,
            } => {
                write!(
                    f,
                    "invalid binding {binding:?} for {} in section {section:?}: {source}",
                    action.as_name()
                )
            }
            NavigationPresetIssue::DuplicateBinding {
                section,
                mode,
                binding,
                first_action,
                second_action,
            } => {
                write!(
                    f,
                    "binding {binding:?} in mode {mode:?}, section {section:?} is assigned to both {} and {}",
                    first_action.as_name(),
                    second_action.as_name()
                )
            }
            NavigationPresetIssue::ExistingBindingConflict {
                section,
                mode,
                binding,
                action,
                existing_action,
            } => {
                let existing = existing_action
                    .map(|action| action.info().name)
                    .unwrap_or("an existing application action");
                write!(
                    f,
                    "binding {binding:?} for {} in mode {mode:?}, section {section:?} conflicts with {existing}",
                    action.as_name()
                )
            }
        }
    }
}

impl std::error::Error for NavigationPresetError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            NavigationPresetError::Toml(err) => Some(err),
            NavigationPresetError::Serialize(err) => Some(err),
            _ => None,
        }
    }
}

impl NavigationPreset {
    pub fn from_toml(source: &str) -> Result<Self, NavigationPresetError> {
        let (preset, issues) = Self::from_toml_lenient(source)?;
        if issues.is_empty() {
            return Ok(preset);
        }
        Err(NavigationPresetError::Issues(issues))
    }

    pub(crate) fn from_toml_lenient(
        source: &str,
    ) -> Result<(Self, Vec<NavigationPresetIssue>), NavigationPresetError> {
        if source.trim().is_empty() {
            return Ok((
                Self {
                    sections: Vec::new(),
                },
                Vec::new(),
            ));
        }
        let value = toml::from_str::<Value>(source).map_err(NavigationPresetError::Toml)?;
        let Some(table) = value.as_table() else {
            return Ok((
                Self {
                    sections: Vec::new(),
                },
                vec![NavigationPresetIssue::RootNotTable],
            ));
        };

        let mut sections = Vec::with_capacity(table.len());
        let mut issues = Vec::new();
        for (section_name, section_value) in table {
            let Some(section) = section_value.as_table() else {
                issues.push(NavigationPresetIssue::SectionNotTable {
                    section: section_name.clone(),
                });
                continue;
            };
            let mode = match section.get("mode") {
                Some(value) => value.as_str().map(ToString::to_string).unwrap_or_else(|| {
                    issues.push(NavigationPresetIssue::ModeNotString {
                        section: section_name.clone(),
                    });
                    section_name.clone()
                }),
                None => section_name.clone(),
            };

            let mut bindings = Vec::new();
            for (action_name, bindings_value) in section {
                if action_name == "mode" {
                    continue;
                }

                let Ok(action) = action_name.parse::<NavigationAction>() else {
                    issues.push(NavigationPresetIssue::UnknownAction {
                        section: section_name.clone(),
                        action: action_name.clone(),
                    });
                    continue;
                };

                let Some(keys) =
                    parse_string_list(section_name, action_name, bindings_value, &mut issues)
                else {
                    continue;
                };
                if keys.is_empty() {
                    issues.push(NavigationPresetIssue::EmptyBindings {
                        section: section_name.clone(),
                        action: action_name.clone(),
                    });
                    continue;
                }
                bindings.push(NavigationPresetBinding { action, keys });
            }

            sections.push(NavigationPresetSection {
                name: section_name.clone(),
                mode,
                bindings,
            });
        }

        let preset = Self { sections };
        issues.extend(preset.collect_binding_issues());
        Ok((preset, issues))
    }

    pub fn sections(&self) -> &[NavigationPresetSection] {
        &self.sections
    }

    pub fn section(&self, name: &str) -> Option<&NavigationPresetSection> {
        self.sections.iter().find(|section| section.name == name)
    }

    pub fn validate(&self) -> Result<(), NavigationPresetError> {
        let issues = self.collect_binding_issues();
        if issues.is_empty() {
            Ok(())
        } else {
            Err(NavigationPresetError::Issues(issues))
        }
    }

    pub fn validation_issues(&self) -> Vec<NavigationPresetIssue> {
        self.collect_binding_issues()
    }

    pub(super) fn collect_binding_issues(&self) -> Vec<NavigationPresetIssue> {
        let mut issues = Vec::new();
        let mut seen = HashMap::new();
        for section in &self.sections {
            for binding in &section.bindings {
                for key in &binding.keys {
                    let sequence = match parse_key_sequence(key) {
                        Ok(sequence) => sequence,
                        Err(source) => {
                            issues.push(NavigationPresetIssue::InvalidBinding {
                                section: section.name.clone(),
                                action: binding.action,
                                binding: key.clone(),
                                source,
                            });
                            continue;
                        }
                    };
                    let previous = seen.insert(
                        (section.mode.clone(), sequence.clone()),
                        (section.name.clone(), binding.action),
                    );
                    if let Some((first_section, first_action)) = previous {
                        if first_action != binding.action {
                            issues.push(NavigationPresetIssue::DuplicateBinding {
                                section: section.name.clone(),
                                mode: section.mode.clone(),
                                binding: key.clone(),
                                first_action,
                                second_action: binding.action,
                            });
                            seen.insert(
                                (
                                    section.mode.clone(),
                                    sequence,
                                ),
                                (first_section, first_action),
                            );
                        }
                    }
                }
            }
        }
        issues
    }
}

impl NavigationPresetSection {
    pub fn validate(&self) -> Result<(), NavigationPresetError> {
        let issues = self.validation_issues();
        if issues.is_empty() {
            Ok(())
        } else {
            Err(NavigationPresetError::Issues(issues))
        }
    }

    pub fn validation_issues(&self) -> Vec<NavigationPresetIssue> {
        let preset = NavigationPreset {
            sections: vec![self.clone()],
        };
        preset.collect_binding_issues()
    }
}

pub(crate) fn builtin_preset(source: &str) -> Result<NavigationPreset, NavigationPresetError> {
    let mut value = toml::from_str::<Value>(source).map_err(NavigationPresetError::Toml)?;
    if let Some(table) = value.as_table_mut() {
        table.remove("prompt");
    }
    let navigation_source = toml::to_string(&value).map_err(NavigationPresetError::Serialize)?;
    NavigationPreset::from_toml(&navigation_source)
}

pub(crate) fn parse_string_list(
    section: &str,
    action: &str,
    value: &Value,
    issues: &mut Vec<NavigationPresetIssue>,
) -> Option<Vec<String>> {
    let Some(keys) = parse_string_list_value(value) else {
        issues.push(NavigationPresetIssue::BindingsNotStringList {
            section: section.to_string(),
            action: action.to_string(),
        });
        return None;
    };
    Some(keys)
}

fn parse_string_list_value(value: &Value) -> Option<Vec<String>> {
    if let Some(text) = value.as_str() {
        return Some(vec![text.to_string()]);
    }

    value
        .as_array()?
        .iter()
        .map(|item| item.as_str().map(ToString::to_string))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_preset_reports_unknown_actions() {
        let preset = r#"
[general]
does_not_exist = ["j"]
"#;
        let err = NavigationPreset::from_toml(preset).unwrap_err();
        let NavigationPresetError::Issues(issues) = err else {
            panic!("expected validation issues");
        };
        assert!(
            issues
                .iter()
                .any(|issue| matches!(issue, NavigationPresetIssue::UnknownAction { .. }))
        );
    }

    #[test]
    fn toml_preset_reports_duplicate_bindings() {
        let preset = r#"
[general]
focus_next = ["j"]
focus_prev = ["j"]
"#;
        let err = NavigationPreset::from_toml(preset).unwrap_err();
        let NavigationPresetError::Issues(issues) = err else {
            panic!("expected validation issues");
        };
        assert!(
            issues
                .iter()
                .any(|issue| matches!(issue, NavigationPresetIssue::DuplicateBinding { .. }))
        );
    }

    #[test]
    fn toml_preset_detects_duplicate_binding_aliases() {
        let preset = r#"
[general]
focus_next = ["shift+tab"]
focus_prev = ["backtab"]
"#;
        let err = NavigationPreset::from_toml(preset).unwrap_err();
        let NavigationPresetError::Issues(issues) = err else {
            panic!("expected validation issues");
        };
        assert!(
            issues
                .iter()
                .any(|issue| matches!(issue, NavigationPresetIssue::DuplicateBinding { .. }))
        );
    }
}
