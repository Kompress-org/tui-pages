use std::collections::{BTreeMap, HashMap};
use std::fmt;
use toml::{Value, map::Map};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KeybindingDocument {
    pub sections: Vec<KeybindingSection>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeybindingSection {
    pub name: String,
    pub mode: String,
    pub bindings: Vec<Keybinding>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keybinding {
    pub name: String,
    pub keys: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeybindingIssue {
    RootNotTable,
    SectionNotTable {
        section: String,
    },
    ModeNotString {
        section: String,
    },
    BindingsNotStringList {
        section: String,
        action: String,
    },
    EmptyBindings {
        section: String,
        action: String,
    },
}

impl fmt::Display for KeybindingIssue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RootNotTable => write!(formatter, "keybinding document must be a TOML table"),
            Self::SectionNotTable { section } => {
                write!(formatter, "keybinding section {section:?} must be a table")
            }
            Self::ModeNotString { section } => {
                write!(formatter, "keybinding section {section:?} has a non-string mode")
            }
            Self::BindingsNotStringList { section, action } => write!(
                formatter,
                "bindings for action {action:?} in section {section:?} must be a string or string list"
            ),
            Self::EmptyBindings { section, action } => write!(
                formatter,
                "action {action:?} in section {section:?} has no bindings"
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedKeybindings {
    pub document: KeybindingDocument,
    pub issues: Vec<KeybindingIssue>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeybindingConflict {
    pub mode: String,
    pub key: String,
    pub first_action: String,
    pub second_action: String,
}

impl KeybindingDocument {
    pub fn from_toml(source: &str) -> Result<ParsedKeybindings, toml::de::Error> {
        let value = if source.trim().is_empty() {
            Value::Table(Map::new())
        } else {
            toml::from_str::<Value>(source)?
        };
        let Some(root) = value.as_table() else {
            return Ok(ParsedKeybindings {
                document: Self::default(),
                issues: vec![KeybindingIssue::RootNotTable],
            });
        };
        Ok(Self::from_root(root))
    }

    pub fn from_root(root: &Map<String, Value>) -> ParsedKeybindings {
        let (mut document, mut issues) = Self::from_value(root.get("keymap"));
        for (section_name, section_value) in root {
            if matches!(section_name.as_str(), "keymap" | "canvas") {
                continue;
            }
            push_section(
                &mut document.sections,
                section_name,
                section_value,
                &mut issues,
            );
        }
        ParsedKeybindings { document, issues }
    }

    pub fn to_toml(&self) -> Result<String, toml::ser::Error> {
        let mut sections = Map::new();
        for section in &self.sections {
            let mut table = Map::new();
            if section.mode != section.name {
                table.insert("mode".to_string(), Value::String(section.mode.clone()));
            }
            for binding in &section.bindings {
                table.insert(
                    binding.name.clone(),
                    Value::Array(binding.keys.iter().cloned().map(Value::String).collect()),
                );
            }
            sections.insert(section.name.clone(), Value::Table(table));
        }
        let mut root = Map::new();
        root.insert("keymap".to_string(), Value::Table(sections));
        toml::to_string(&Value::Table(root))
    }

    pub fn merged(&self, overlay: &Self) -> Self {
        let mut sections = BTreeMap::<String, KeybindingSection>::new();
        for section in self.sections.iter().chain(&overlay.sections) {
            let target = sections
                .entry(section.name.clone())
                .or_insert_with(|| KeybindingSection {
                    name: section.name.clone(),
                    mode: section.mode.clone(),
                    bindings: Vec::new(),
                });
            target.mode = section.mode.clone();
            for binding in &section.bindings {
                target.bindings.retain(|existing| existing.name != binding.name);
                target.bindings.push(binding.clone());
            }
        }
        Self {
            sections: sections.into_values().collect(),
        }
    }

    pub fn conflicts(&self) -> Vec<KeybindingConflict> {
        let mut conflicts = Vec::new();
        let mut seen = HashMap::<(String, String), String>::new();
        for section in &self.sections {
            for binding in &section.bindings {
                for key in &binding.keys {
                    let lookup = (section.mode.clone(), key.clone());
                    match seen.insert(lookup, binding.name.clone()) {
                        Some(first_action) if first_action != binding.name => {
                            conflicts.push(KeybindingConflict {
                                mode: section.mode.clone(),
                                key: key.clone(),
                                first_action,
                                second_action: binding.name.clone(),
                            });
                        }
                        _ => {}
                    }
                }
            }
        }
        conflicts
    }

    fn from_value(value: Option<&Value>) -> (Self, Vec<KeybindingIssue>) {
        let mut issues = Vec::new();
        let Some(value) = value else {
            return (Self::default(), issues);
        };
        let Some(table) = value.as_table() else {
            issues.push(KeybindingIssue::RootNotTable);
            return (Self::default(), issues);
        };

        let mut sections = Vec::with_capacity(table.len());
        for (section_name, section_value) in table {
            push_section(&mut sections, section_name, section_value, &mut issues);
        }
        (Self { sections }, issues)
    }
}

fn push_section(
    sections: &mut Vec<KeybindingSection>,
    section_name: &str,
    section_value: &Value,
    issues: &mut Vec<KeybindingIssue>,
) {
    let Some(section) = section_value.as_table() else {
        issues.push(KeybindingIssue::SectionNotTable {
            section: section_name.to_string(),
        });
        return;
    };
    let mode = match section.get("mode") {
        Some(value) => value.as_str().map(ToString::to_string).unwrap_or_else(|| {
            issues.push(KeybindingIssue::ModeNotString {
                section: section_name.to_string(),
            });
            section_name.to_string()
        }),
        None => section_name.to_string(),
    };

    let mut bindings = Vec::new();
    for (action, value) in section {
        if action == "mode" {
            continue;
        }
        let Some(keys) = string_list(value) else {
            issues.push(KeybindingIssue::BindingsNotStringList {
                section: section_name.to_string(),
                action: action.clone(),
            });
            continue;
        };
        if keys.is_empty() {
            issues.push(KeybindingIssue::EmptyBindings {
                section: section_name.to_string(),
                action: action.clone(),
            });
            continue;
        }
        bindings.push(Keybinding {
            name: action.clone(),
            keys,
        });
    }
    sections.push(KeybindingSection {
        name: section_name.to_string(),
        mode,
        bindings,
    });
}

fn string_list(value: &Value) -> Option<Vec<String>> {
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
    fn parses_nested_and_legacy_sections() {
        let parsed = KeybindingDocument::from_toml(
            "[keymap.global]\nsave = [\"ctrl+s\"]\n\n[general]\nmode = \"normal\"\nopen = \"enter\"\n",
        )
        .unwrap();

        assert!(parsed.issues.is_empty());
        assert_eq!(parsed.document.sections.len(), 2);
        assert_eq!(parsed.document.sections[0].bindings[0].name, "save");
        assert_eq!(parsed.document.sections[1].mode, "normal");
    }

    #[test]
    fn overlay_replaces_only_the_same_action() {
        let base = KeybindingDocument::from_toml(
            "[keymap.global]\nsave = [\"ctrl+s\"]\nquit = [\"ctrl+q\"]\n",
        )
        .unwrap()
        .document;
        let overlay = KeybindingDocument::from_toml(
            "[keymap.global]\nsave = [\"ctrl+w\"]\n",
        )
        .unwrap()
        .document;

        let merged = base.merged(&overlay);
        assert_eq!(merged.sections[0].bindings.len(), 2);
        assert_eq!(merged.sections[0].bindings[1].keys, vec!["ctrl+w".to_string()]);
    }

    #[test]
    fn reports_conflicting_sequences() {
        let document = KeybindingDocument::from_toml(
            "[keymap.global]\nmode = \"normal\"\nsave = [\"ctrl+s\"]\n\n[keymap.editor]\nmode = \"normal\"\nsend = [\"ctrl+s\"]\n",
        )
        .unwrap()
        .document;

        assert_eq!(document.conflicts().len(), 1);
    }
}
