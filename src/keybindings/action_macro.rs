use std::collections::HashMap;
use std::fmt;

use toml::Value;

use super::ActionRegistry;
use crate::interaction::ActionTicket;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindingTarget<A> {
    Action(A),
    Macro { name: String, actions: Vec<A> },
}

impl<A> BindingTarget<A> {
    pub fn first_action(&self) -> &A {
        match self {
            Self::Action(action) => action,
            Self::Macro { actions, .. } => actions
                .first()
                .expect("action macro validation rejects empty action lists"),
        }
    }
}

impl<A> From<crate::keybindings::NavigationAction> for BindingTarget<A>
where
    A: From<crate::keybindings::NavigationAction>,
{
    fn from(action: crate::keybindings::NavigationAction) -> Self {
        Self::Action(A::from(action))
    }
}

#[cfg(feature = "canvas")]
impl<A> From<crate::canvas::CanvasAction> for BindingTarget<A>
where
    A: From<crate::canvas::CanvasAction>,
{
    fn from(action: crate::canvas::CanvasAction) -> Self {
        Self::Action(A::from(action))
    }
}

#[derive(Debug)]
pub enum ActionMacroError {
    Toml(toml::de::Error),
    RootNotTable,
    AliasesNotTable,
    MissingActionRegistry,
    InvalidActions { name: String },
    Empty { name: String },
    NameConflictsWithAction { name: String },
    UnknownAction { alias: String, action: String },
    Cycle { aliases: Vec<String> },
}

impl fmt::Display for ActionMacroError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Toml(error) => write!(formatter, "invalid action alias TOML: {error}"),
            Self::RootNotTable => formatter.write_str("action alias TOML root must be a table"),
            Self::AliasesNotTable => formatter.write_str("[aliases] must be a table"),
            Self::MissingActionRegistry => formatter.write_str(
                "action_registry must be configured before action_macros_toml",
            ),
            Self::InvalidActions { name } => write!(
                formatter,
                "action alias {name:?} must be a string or a non-empty string list"
            ),
            Self::Empty { name } => write!(formatter, "action alias {name:?} has no actions"),
            Self::NameConflictsWithAction { name } => write!(
                formatter,
                "action alias {name:?} conflicts with a registered action name"
            ),
            Self::UnknownAction { alias, action } => write!(
                formatter,
                "action alias {alias:?} references unknown action or alias {action:?}"
            ),
            Self::Cycle { aliases } => {
                write!(formatter, "action alias cycle: {}", aliases.join(" -> "))
            }
        }
    }
}

impl std::error::Error for ActionMacroError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Toml(error) => Some(error),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionMacroRegistry<A> {
    aliases: HashMap<String, Vec<A>>,
}

impl<A> Default for ActionMacroRegistry<A> {
    fn default() -> Self {
        Self {
            aliases: HashMap::new(),
        }
    }
}

impl<A> ActionMacroRegistry<A> {
    pub fn is_empty(&self) -> bool {
        self.aliases.is_empty()
    }

    pub fn contains(&self, name: &str) -> bool {
        self.aliases.contains_key(name)
    }

    pub fn actions(&self, name: &str) -> Option<&[A]> {
        self.aliases.get(name).map(Vec::as_slice)
    }
}

impl<A: Clone> ActionMacroRegistry<A> {
    pub(crate) fn extend_action_registry(
        &self,
        registry: &mut ActionRegistry<BindingTarget<A>>,
    ) {
        for (name, actions) in &self.aliases {
            registry.insert_named(
                name.clone(),
                BindingTarget::Macro {
                    name: name.clone(),
                    actions: actions.clone(),
                },
            );
        }
    }

    pub fn from_toml(
        source: &str,
        actions: &ActionRegistry<A>,
    ) -> Result<Self, ActionMacroError> {
        let value = if source.trim().is_empty() {
            Value::Table(Default::default())
        } else {
            toml::from_str::<Value>(source).map_err(ActionMacroError::Toml)?
        };
        let root = value.as_table().ok_or(ActionMacroError::RootNotTable)?;
        let Some(aliases_value) = root.get("aliases") else {
            return Ok(Self::default());
        };
        let aliases_table = aliases_value
            .as_table()
            .ok_or(ActionMacroError::AliasesNotTable)?;

        let mut raw = HashMap::<String, Vec<String>>::new();
        for (name, value) in aliases_table {
            if actions.resolve(name).is_some() {
                return Err(ActionMacroError::NameConflictsWithAction {
                    name: name.clone(),
                });
            }
            let names = match value {
                Value::String(action) => vec![action.clone()],
                Value::Array(values) => values
                    .iter()
                    .map(Value::as_str)
                    .collect::<Option<Vec<_>>>()
                    .map(|values| values.into_iter().map(ToString::to_string).collect())
                    .ok_or_else(|| ActionMacroError::InvalidActions { name: name.clone() })?,
                _ => {
                    return Err(ActionMacroError::InvalidActions { name: name.clone() });
                }
            };
            if names.is_empty() {
                return Err(ActionMacroError::Empty { name: name.clone() });
            }
            raw.insert(name.clone(), names);
        }

        let mut resolved = HashMap::new();
        for name in raw.keys() {
            let mut visiting = Vec::new();
            resolve_alias(name, name, &raw, actions, &mut resolved, &mut visiting)?;
        }
        Ok(Self { aliases: resolved })
    }
}

fn resolve_alias<A: Clone>(
    root_alias: &str,
    name: &str,
    raw: &HashMap<String, Vec<String>>,
    actions: &ActionRegistry<A>,
    resolved: &mut HashMap<String, Vec<A>>,
    visiting: &mut Vec<String>,
) -> Result<Vec<A>, ActionMacroError> {
    if let Some(actions) = resolved.get(name) {
        return Ok(actions.clone());
    }
    if let Some(cycle_start) = visiting.iter().position(|visited| visited == name) {
        let mut aliases = visiting[cycle_start..].to_vec();
        aliases.push(name.to_string());
        return Err(ActionMacroError::Cycle { aliases });
    }

    visiting.push(name.to_string());
    let mut expanded = Vec::new();
    let names = raw
        .get(name)
        .expect("resolve_alias is only called for declared aliases");
    for action_name in names {
        if raw.contains_key(action_name) {
            expanded.extend(resolve_alias(
                root_alias,
                action_name,
                raw,
                actions,
                resolved,
                visiting,
            )?);
        } else if let Some(action) = actions.resolve(action_name) {
            expanded.push(action);
        } else {
            return Err(ActionMacroError::UnknownAction {
                alias: root_alias.to_string(),
                action: action_name.clone(),
            });
        }
    }
    visiting.pop();
    resolved.insert(name.to_string(), expanded.clone());
    Ok(expanded)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionMacroResume {
    NotFound,
    Cancelled,
    Completed { quit_requested: bool },
    Pending { ticket: ActionTicket },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::BindableActionInfo;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Action {
        Save,
        Exit,
    }

    fn actions() -> ActionRegistry<Action> {
        ActionRegistry::from_entries(vec![
            BindableActionInfo::new(Action::Save, "save", "Save"),
            BindableActionInfo::new(Action::Exit, "exit", "Exit"),
        ])
    }

    #[test]
    fn resolves_nested_aliases_in_order() {
        let aliases = ActionMacroRegistry::from_toml(
            "[aliases]\nsaveandexit = [\"save\", \"exit\"]\ntwice = [\"saveandexit\", \"save\"]\n",
            &actions(),
        )
        .unwrap();

        assert_eq!(
            aliases.actions("twice"),
            Some([Action::Save, Action::Exit, Action::Save].as_slice())
        );
    }

    #[test]
    fn rejects_cycles() {
        let error = ActionMacroRegistry::from_toml(
            "[aliases]\none = [\"two\"]\ntwo = [\"one\"]\n",
            &actions(),
        )
        .unwrap_err();

        assert!(matches!(error, ActionMacroError::Cycle { .. }));
    }

    #[test]
    fn rejects_unknown_actions() {
        let error = ActionMacroRegistry::from_toml(
            "[aliases]\nbroken = [\"missing\"]\n",
            &actions(),
        )
        .unwrap_err();

        assert!(matches!(error, ActionMacroError::UnknownAction { .. }));
    }

    #[test]
    fn rejects_names_that_shadow_actions() {
        let error =
            ActionMacroRegistry::from_toml("[aliases]\nsave = [\"exit\"]\n", &actions())
                .unwrap_err();

        assert!(matches!(
            error,
            ActionMacroError::NameConflictsWithAction { .. }
        ));
    }
}
