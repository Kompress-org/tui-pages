// src/command/registry.rs
use crate::command::CommandHint;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct CommandRegistry<A> {
    bindings: HashMap<String, (String, A)>,
}

impl<A> Default for CommandRegistry<A> {
    fn default() -> Self {
        Self::new()
    }
}

impl<A> CommandRegistry<A> {
    pub fn new() -> Self {
        Self {
            bindings: HashMap::new(),
        }
    }

    pub fn bind(&mut self, action_name: impl Into<String>, alias: impl Into<String>, action: A) {
        self.bindings
            .insert(alias.into().to_lowercase(), (action_name.into(), action));
    }

    pub fn bind_aliases<I, S>(&mut self, action_name: impl Into<String>, aliases: I, action: A)
    where
        A: Clone,
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let action_name = action_name.into();
        for alias in aliases {
            self.bind(action_name.clone(), alias, action.clone());
        }
    }

    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }

    pub fn len(&self) -> usize {
        self.bindings.len()
    }

    pub fn is_prefix(&self, input: &str) -> bool {
        if input.trim().is_empty() {
            return false;
        }

        let input = input.trim().to_lowercase();
        self.bindings
            .keys()
            .any(|alias| alias.starts_with(&input) && alias != &input)
    }

    pub fn get_hints(&self, input: &str) -> Vec<CommandHint> {
        let input = input.trim().to_lowercase();
        let mut hints = self
            .bindings
            .iter()
            .filter(|(alias, _)| alias.starts_with(&input) && *alias != &input)
            .map(|(alias, (action_name, _))| CommandHint {
                alias: alias.clone(),
                action_name: action_name.clone(),
            })
            .collect::<Vec<_>>();
        hints.sort_by(|left, right| {
            left.alias
                .cmp(&right.alias)
                .then_with(|| left.action_name.cmp(&right.action_name))
        });
        hints
    }

    /// Return every alias matching `input`, including exact matches. Empty
    /// input returns the complete command list. Results are stable and sorted
    /// by alias, making them suitable for a completion menu.
    pub fn completions(&self, input: &str) -> Vec<CommandHint> {
        let input = input.trim().to_lowercase();
        let mut hints = self
            .bindings
            .iter()
            .filter(|(alias, _)| input.is_empty() || alias.starts_with(&input))
            .map(|(alias, (action_name, _))| CommandHint {
                alias: alias.clone(),
                action_name: action_name.clone(),
            })
            .collect::<Vec<_>>();
        hints.sort_by(|left, right| {
            left.alias
                .cmp(&right.alias)
                .then_with(|| left.action_name.cmp(&right.action_name))
        });
        hints
    }

    pub fn all_commands(&self) -> Vec<CommandHint> {
        self.completions("")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completions_include_all_commands_for_empty_input_and_are_sorted() {
        let mut registry = CommandRegistry::new();
        registry.bind("write", "w", ());
        registry.bind("quit", "q", ());
        registry.bind("write", "write", ());

        let aliases = registry
            .completions("")
            .into_iter()
            .map(|hint| hint.alias)
            .collect::<Vec<_>>();
        assert_eq!(aliases, ["q", "w", "write"]);
    }

    #[test]
    fn completions_include_an_exact_match() {
        let mut registry = CommandRegistry::new();
        registry.bind("write", "w", ());
        registry.bind("write", "write", ());

        let aliases = registry
            .completions("w")
            .into_iter()
            .map(|hint| hint.alias)
            .collect::<Vec<_>>();
        assert_eq!(aliases, ["w", "write"]);
    }
}

impl<A: Clone> CommandRegistry<A> {
    pub fn match_action(&self, input: &str) -> Option<A> {
        let input = input.trim().to_lowercase();
        self.bindings.get(&input).map(|(_, action)| action.clone())
    }
}
