// src/keybindings/action_macro.rs
use std::collections::HashMap;
use std::fmt;

use toml::Value;

use super::ActionRegistry;
use crate::interaction::ActionTicket;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ActionMacro<A> {
    name: String,
    first: A,
    remaining: Vec<A>,
}

impl<A> ActionMacro<A> {
    fn from_actions(name: String, actions: Vec<A>) -> Option<Self> {
        let mut actions = actions.into_iter();
        let first = actions.next()?;
        Some(Self {
            name,
            first,
            remaining: actions.collect(),
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn first_action(&self) -> &A {
        &self.first
    }

    pub fn actions(&self) -> impl Iterator<Item = &A> {
        std::iter::once(&self.first).chain(self.remaining.iter())
    }

    pub fn into_actions(self) -> impl Iterator<Item = A> {
        std::iter::once(self.first).chain(self.remaining)
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum BindingTarget<A> {
    Action(A),
    Macro(ActionMacro<A>),
}

impl<A> BindingTarget<A> {
    pub fn first_action(&self) -> &A {
        match self {
            Self::Action(action) => action,
            Self::Macro(action_macro) => action_macro.first_action(),
        }
    }
}

/// Targets appear inside keybinding notices, which format actions with `{:?}`.
/// Deriving `Debug` there would dump a macro's whole expanded action list into
/// every diagnostic, so a macro reports its name and an ordinary action
/// forwards to the application's own `Debug`.
impl<A: fmt::Debug> fmt::Debug for BindingTarget<A> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Action(action) => fmt::Debug::fmt(action, formatter),
            Self::Macro(action_macro) => write!(formatter, "macro {:?}", action_macro.name()),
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
    MacrosNotTable,
    MissingActionRegistry,
    InvalidActions { name: String },
    Empty { name: String },
    NameConflictsWithAction { name: String },
    UnknownAction { macro_name: String, action: String },
    Cycle { macros: Vec<String> },
}

impl fmt::Display for ActionMacroError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Toml(error) => write!(formatter, "invalid action macro TOML: {error}"),
            Self::RootNotTable => formatter.write_str("action macro TOML root must be a table"),
            Self::MacrosNotTable => formatter.write_str("[macros] must be a table"),
            Self::MissingActionRegistry => formatter.write_str(
                "action_registry must be configured before action_macros_toml",
            ),
            Self::InvalidActions { name } => write!(
                formatter,
                "action macro {name:?} must be a string or a non-empty string list"
            ),
            Self::Empty { name } => write!(formatter, "action macro {name:?} has no actions"),
            Self::NameConflictsWithAction { name } => write!(
                formatter,
                "action macro {name:?} conflicts with a registered action name"
            ),
            Self::UnknownAction { macro_name, action } => write!(
                formatter,
                "action macro {macro_name:?} references unknown action or macro {action:?}"
            ),
            Self::Cycle { macros } => {
                write!(formatter, "action macro cycle: {}", macros.join(" -> "))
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
    macros: HashMap<String, ActionMacro<A>>,
}

impl<A> Default for ActionMacroRegistry<A> {
    fn default() -> Self {
        Self {
            macros: HashMap::new(),
        }
    }
}

impl<A> ActionMacroRegistry<A> {
    pub fn is_empty(&self) -> bool {
        self.macros.is_empty()
    }

    pub fn contains(&self, name: &str) -> bool {
        self.macros.contains_key(name)
    }

    pub fn actions(&self, name: &str) -> Option<impl Iterator<Item = &A>> {
        self.macros.get(name).map(ActionMacro::actions)
    }
}

impl<A: Clone> ActionMacroRegistry<A> {
    pub(crate) fn extend_action_registry(
        &self,
        registry: &mut ActionRegistry<BindingTarget<A>>,
    ) {
        for (name, action_macro) in &self.macros {
            registry.insert_named(name.clone(), BindingTarget::Macro(action_macro.clone()));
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
        let Some(macros_value) = root.get("macros") else {
            return Ok(Self::default());
        };
        let macros_table = macros_value
            .as_table()
            .ok_or(ActionMacroError::MacrosNotTable)?;

        let mut raw = HashMap::<String, Vec<String>>::new();
        for (name, value) in macros_table {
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
            resolve_macro(name, name, &raw, actions, &mut resolved, &mut visiting)?;
        }
        let macros = resolved
            .into_iter()
            .map(|(name, actions)| {
                ActionMacro::from_actions(name.clone(), actions)
                    .map(|action_macro| (name.clone(), action_macro))
                    .ok_or(ActionMacroError::Empty { name })
            })
            .collect::<Result<_, _>>()?;
        Ok(Self { macros })
    }
}

fn resolve_macro<A: Clone>(
    root_macro: &str,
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
        let mut macros = visiting[cycle_start..].to_vec();
        macros.push(name.to_string());
        return Err(ActionMacroError::Cycle { macros });
    }

    visiting.push(name.to_string());
    let mut expanded = Vec::new();
    let names = raw
        .get(name)
        .expect("resolve_macro is only called for declared macros");
    for action_name in names {
        if raw.contains_key(action_name) {
            expanded.extend(resolve_macro(
                root_macro,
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
                macro_name: root_macro.to_string(),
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
    fn resolves_nested_macros_in_order() {
        let macros = ActionMacroRegistry::from_toml(
            "[macros]\nsaveandexit = [\"save\", \"exit\"]\ntwice = [\"saveandexit\", \"save\"]\n",
            &actions(),
        )
        .unwrap();

        assert_eq!(
            macros.actions("twice").unwrap().copied().collect::<Vec<_>>(),
            vec![Action::Save, Action::Exit, Action::Save]
        );
    }

    #[test]
    fn rejects_cycles() {
        let error = ActionMacroRegistry::from_toml(
            "[macros]\none = [\"two\"]\ntwo = [\"one\"]\n",
            &actions(),
        )
        .unwrap_err();

        assert!(matches!(error, ActionMacroError::Cycle { .. }));
    }

    #[test]
    fn rejects_unknown_actions() {
        let error = ActionMacroRegistry::from_toml(
            "[macros]\nbroken = [\"missing\"]\n",
            &actions(),
        )
        .unwrap_err();

        assert!(matches!(error, ActionMacroError::UnknownAction { .. }));
    }

    #[test]
    fn rejects_names_that_shadow_actions() {
        let error =
            ActionMacroRegistry::from_toml("[macros]\nsave = [\"exit\"]\n", &actions())
                .unwrap_err();

        assert!(matches!(
            error,
            ActionMacroError::NameConflictsWithAction { .. }
        ));
    }

    #[test]
    fn empty_action_macro_cannot_be_constructed() {
        assert!(ActionMacro::<Action>::from_actions("empty".to_string(), Vec::new()).is_none());
    }
}
