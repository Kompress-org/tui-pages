//! Reusable state and semantic actions for command prompts.

use crate::completion_menu::{CompletionEntry, CompletionMenuData};
use crate::canvas::TextInputState;
use crate::input::{KeyMap, try_parse_binding};
use std::fmt;
use std::str::FromStr;
use canvas::{Rows, RowsAction, RowsMovement, RowsSelectionAfterChange};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PromptAction {
    HistoryNext,
    HistoryPrevious,
    CompletionNext,
    CompletionPrevious,
    Submit,
    Close,
}

impl PromptAction {
    pub fn as_name(self) -> &'static str {
        match self {
            Self::HistoryNext => "history_next",
            Self::HistoryPrevious => "history_previous",
            Self::CompletionNext => "completion_next",
            Self::CompletionPrevious => "completion_previous",
            Self::Submit => "submit",
            Self::Close => "close",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsePromptActionError {
    name: String,
}

impl fmt::Display for ParsePromptActionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown prompt action {:?}", self.name)
    }
}

impl std::error::Error for ParsePromptActionError {}

impl FromStr for PromptAction {
    type Err = ParsePromptActionError;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name.replace('-', "_").to_ascii_lowercase().as_str() {
            "history_next" => Ok(Self::HistoryNext),
            "history_previous" => Ok(Self::HistoryPrevious),
            "completion_next" => Ok(Self::CompletionNext),
            "completion_previous" => Ok(Self::CompletionPrevious),
            "submit" => Ok(Self::Submit),
            "close" => Ok(Self::Close),
            _ => Err(ParsePromptActionError {
                name: name.to_string(),
            }),
        }
    }
}

impl fmt::Display for PromptAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_name())
    }
}

pub fn bind_helix_prompt_defaults<A>(map: &mut KeyMap<A>)
where
    A: From<PromptAction>,
{
    let root = toml::from_str::<toml::Value>(crate::keybindings::helix_preset_toml())
        .expect("built-in Helix prompt preset must be valid TOML");
    let bindings = root
        .get("prompt")
        .and_then(toml::Value::as_table)
        .expect("built-in Helix prompt preset must contain a [prompt] table");

    for (action_name, keys) in bindings {
        let action = action_name
            .parse::<PromptAction>()
            .expect("built-in Helix prompt preset must use known prompt actions");
        let keys = keys
            .as_array()
            .expect("built-in Helix prompt action bindings must be arrays");
        for key in keys {
            let key = key
                .as_str()
                .expect("built-in Helix prompt bindings must be strings");
            let sequence = try_parse_binding(key)
                .expect("built-in Helix prompt bindings must be valid key sequences");
            map.bind(sequence, A::from(action));
        }
    }
}

pub struct PromptData {
    input: TextInputState,
    completions: CompletionMenuData,
    completion_cycle_active: bool,
    history: Rows<String>,
    history_draft: String,
}

impl PromptData {
    pub fn text(&self) -> &str {
        self.input.current_text()
    }

    pub fn input(&self) -> &TextInputState {
        &self.input
    }

    pub fn input_mut(&mut self) -> &mut TextInputState {
        &mut self.input
    }

    pub fn completions(&self) -> &CompletionMenuData {
        &self.completions
    }

    pub fn set_completions(&mut self, entries: impl IntoIterator<Item = CompletionEntry>) {
        self.completions.set_entries(entries);
        self.completion_cycle_active = false;
    }

    pub fn clear_completions(&mut self) {
        self.completions.clear();
        self.completion_cycle_active = false;
    }

    pub fn reset(&mut self) {
        self.input.set_text("");
        self.input.enter_edit_mode();
        self.clear_completions();
        self.reset_history_navigation();
    }

    pub fn input_changed(&mut self) {
        self.completion_cycle_active = false;
        self.reset_history_navigation();
    }

    pub fn history_previous(&mut self) -> bool {
        if self.history.is_empty() {
            return false;
        }

        if self.history.selected_visible_index().is_some() {
            self.history
                .handle(RowsAction::Move(RowsMovement::Previous));
        } else {
            self.history_draft = self.text().to_string();
            self.history
                .set_selected_visible_index(Some(self.history.visible_len() - 1));
        }
        let Some(command) = self.history.selected().cloned() else {
            return false;
        };
        self.input.set_text(command);
        self.input.enter_edit_mode();
        self.completion_cycle_active = false;
        true
    }

    pub fn history_next(&mut self) -> bool {
        let Some(index) = self.history.selected_visible_index() else {
            return false;
        };

        if index + 1 < self.history.visible_len() {
            self.history.handle(RowsAction::Move(RowsMovement::Next));
            let Some(command) = self.history.selected().cloned() else {
                return false;
            };
            self.input.set_text(command);
        } else {
            self.history.set_selected_visible_index(None);
            self.input.set_text(self.history_draft.clone());
            self.history_draft.clear();
        }
        self.input.enter_edit_mode();
        self.completion_cycle_active = false;
        true
    }

    pub fn completion_next(&mut self) -> bool {
        if self.completion_cycle_active {
            self.completions.select_next();
        }
        self.apply_selected_completion()
    }

    pub fn completion_previous(&mut self) -> bool {
        self.completions.select_previous();
        self.apply_selected_completion()
    }

    pub fn submit(&mut self) -> String {
        let command = self.text().trim().to_string();
        if !command.is_empty() && self.history.entries().last() != Some(&command) {
            let mut entries = self.history.entries().to_vec();
            entries.push(command.clone());
            self.history
                .replace(entries, RowsSelectionAfterChange::None);
        }
        self.reset_history_navigation();
        command
    }

    fn apply_selected_completion(&mut self) -> bool {
        let Some(insert_text) = self
            .completions
            .selected_entry()
            .map(|entry| entry.insert_text.clone())
        else {
            return false;
        };
        self.input.set_text(insert_text);
        self.input.enter_edit_mode();
        self.completion_cycle_active = true;
        self.reset_history_navigation();
        true
    }

    fn reset_history_navigation(&mut self) {
        self.history.set_selected_visible_index(None);
        self.history_draft.clear();
    }
}

impl Default for PromptData {
    fn default() -> Self {
        let mut input = TextInputState::default();
        input.enter_edit_mode();
        Self {
            input,
            completions: CompletionMenuData::default(),
            completion_cycle_active: false,
            history: Rows::default(),
            history_draft: String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PromptAction, PromptData, bind_helix_prompt_defaults};
    use crate::{CompletionEntry, InputPipeline, KeyMap, PipelineResponse};
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    #[test]
    fn history_moves_backward_and_forward_to_the_draft() {
        let mut prompt = PromptData::default();
        prompt.input_mut().set_text("write");
        assert_eq!(prompt.submit(), "write");
        prompt.input_mut().set_text("theme gruvbox");
        assert_eq!(prompt.submit(), "theme gruvbox");
        prompt.input_mut().set_text("draft");

        assert!(prompt.history_previous());
        assert_eq!(prompt.text(), "theme gruvbox");
        assert!(prompt.history_previous());
        assert_eq!(prompt.text(), "write");
        assert!(prompt.history_next());
        assert_eq!(prompt.text(), "theme gruvbox");
        assert!(prompt.history_next());
        assert_eq!(prompt.text(), "draft");
    }

    #[test]
    fn completion_navigation_applies_insert_text() {
        let mut prompt = PromptData::default();
        prompt.set_completions([
            CompletionEntry::new("first", "").with_insert_text("one"),
            CompletionEntry::new("second", "").with_insert_text("two"),
        ]);

        assert!(prompt.completion_next());
        assert_eq!(prompt.text(), "one");
        assert!(prompt.completion_next());
        assert_eq!(prompt.text(), "two");
        assert!(prompt.completion_previous());
        assert_eq!(prompt.text(), "one");
    }

    #[test]
    fn reset_preserves_history() {
        let mut prompt = PromptData::default();
        prompt.input_mut().set_text("write");
        prompt.submit();

        prompt.reset();

        assert!(prompt.history_previous());
        assert_eq!(prompt.text(), "write");
    }

    #[test]
    fn helix_defaults_map_history_completion_submit_and_close() {
        let mut map = KeyMap::new("command");
        bind_helix_prompt_defaults(&mut map);
        let mut registry = crate::InputRegistry::empty();
        registry.maps.insert("command".to_string(), map);
        let mut pipeline = InputPipeline::new(registry, 1000);

        let cases = [
            (
                KeyEvent::new(KeyCode::Char('n'), KeyModifiers::CONTROL),
                PromptAction::HistoryNext,
            ),
            (
                KeyEvent::new(KeyCode::Tab, KeyModifiers::empty()),
                PromptAction::CompletionNext,
            ),
            (
                KeyEvent::new(KeyCode::Enter, KeyModifiers::empty()),
                PromptAction::Submit,
            ),
            (
                KeyEvent::new(KeyCode::Esc, KeyModifiers::empty()),
                PromptAction::Close,
            ),
        ];

        for (key, expected) in cases {
            assert_eq!(
                pipeline.process(key, &["command"], true),
                PipelineResponse::Execute(expected)
            );
        }
    }
}
