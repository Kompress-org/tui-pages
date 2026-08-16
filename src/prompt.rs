// src/prompt.rs
//! Reusable state and semantic actions for command prompts.

use crate::RoutingOutcome;
use crate::canvas::TextInputState;
use crate::completion_menu::{CompletionEntry, CompletionMenuData};
use crate::input::{KeyMap, try_parse_binding};
use canvas::{History, HistoryOutcome, InteractionIntent, InteractionMovement};
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PromptAction {
    CompletionNext,
    CompletionPrevious,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptEffect {
    SubmitRequested,
    CloseRequested,
}

impl PromptAction {
    pub fn as_name(self) -> &'static str {
        match self {
            Self::CompletionNext => "completion_next",
            Self::CompletionPrevious => "completion_previous",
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
            "completion_next" => Ok(Self::CompletionNext),
            "completion_previous" => Ok(Self::CompletionPrevious),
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
    A: From<PromptAction> + From<InteractionIntent>,
{
    let root = toml::from_str::<toml::Value>(crate::keybindings::helix_preset_toml())
        .expect("built-in Helix prompt preset must be valid TOML");
    let bindings = root
        .get("prompt")
        .and_then(toml::Value::as_table)
        .expect("built-in Helix prompt preset must contain a [prompt] table");

    for (action_name, keys) in bindings {
        let action_name = action_name.replace('-', "_").to_ascii_lowercase();
        let keys = keys
            .as_array()
            .expect("built-in Helix prompt action bindings must be arrays");
        for key in keys {
            let key = key
                .as_str()
                .expect("built-in Helix prompt bindings must be strings");
            let sequence = try_parse_binding(key)
                .expect("built-in Helix prompt bindings must be valid key sequences");
            let action = match action_name.as_str() {
                "move_next" => A::from(InteractionIntent::Move(InteractionMovement::Next)),
                "move_previous" => A::from(InteractionIntent::Move(InteractionMovement::Previous)),
                "select" => A::from(InteractionIntent::Select),
                "exit" => A::from(InteractionIntent::Exit),
                _ => A::from(
                    action_name
                        .parse::<PromptAction>()
                        .expect("built-in Helix prompt preset must use known actions"),
                ),
            };
            map.bind(sequence, action);
        }
    }
}

pub struct PromptData {
    input: TextInputState,
    completions: CompletionMenuData,
    completion_cycle_active: bool,
    history: History<String>,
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

    pub fn is_completion_cycle_active(&self) -> bool {
        self.completion_cycle_active
    }

    pub fn set_completions(&mut self, entries: impl IntoIterator<Item = CompletionEntry>) {
        self.completions.set_entries(entries);
        self.completion_cycle_active = false;
    }

    /// Replace the completion entries without leaving the active completion
    /// cycle. Used when accepting a completion changes the input enough that
    /// the candidates themselves change (for example, completing a command
    /// name exposes the command's arguments) but navigation should stay in
    /// completion mode instead of falling back to history.
    pub fn set_completions_preserving_cycle(
        &mut self,
        entries: impl IntoIterator<Item = CompletionEntry>,
    ) {
        self.completions.set_entries(entries);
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
        let HistoryOutcome::Recalled(command) = self.history.previous(self.text().to_string())
        else {
            return false;
        };
        self.input.set_text(command);
        self.input.enter_edit_mode();
        self.completion_cycle_active = false;
        true
    }

    pub fn history_next(&mut self) -> bool {
        match self.history.next() {
            HistoryOutcome::Recalled(command) | HistoryOutcome::RestoredDraft(command) => {
                self.input.set_text(command);
            }
            HistoryOutcome::Unchanged => return false,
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

    pub fn handle_interaction_intent(
        &mut self,
        intent: InteractionIntent,
    ) -> RoutingOutcome<PromptEffect> {
        match intent {
            InteractionIntent::Move(InteractionMovement::Next) => {
                let changed = if self.completion_cycle_active {
                    self.completion_next()
                } else {
                    self.history_next()
                };
                if changed {
                    RoutingOutcome::none()
                } else {
                    RoutingOutcome::continue_routing()
                }
            }
            InteractionIntent::Move(InteractionMovement::Previous) => {
                let changed = if self.completion_cycle_active {
                    self.completion_previous()
                } else {
                    self.history_previous()
                };
                if changed {
                    RoutingOutcome::none()
                } else {
                    RoutingOutcome::continue_routing()
                }
            }
            InteractionIntent::Move(_) => RoutingOutcome::continue_routing(),
            InteractionIntent::Select => RoutingOutcome::effect(PromptEffect::SubmitRequested),
            InteractionIntent::Exit => RoutingOutcome::effect(PromptEffect::CloseRequested),
        }
    }

    pub fn submit(&mut self) -> String {
        let command = self.text().trim().to_string();
        if !command.is_empty() {
            self.history.push(command.clone());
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
        self.history.reset_navigation();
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
            history: History::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PromptAction, PromptData, bind_helix_prompt_defaults};
    use crate::{
        CompletionEntry, InputPipeline, InteractionIntent, InteractionMovement, KeyMap,
        PipelineResponse,
    };
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum TestAction {
        Intent(InteractionIntent),
        Prompt(PromptAction),
    }

    impl From<InteractionIntent> for TestAction {
        fn from(intent: InteractionIntent) -> Self {
            Self::Intent(intent)
        }
    }

    impl From<PromptAction> for TestAction {
        fn from(action: PromptAction) -> Self {
            Self::Prompt(action)
        }
    }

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
    fn prompt_reports_unhandled_movement_and_typed_owner_effects() {
        let mut prompt = PromptData::default();

        assert_eq!(
            prompt
                .handle_interaction_intent(InteractionIntent::Move(InteractionMovement::Next,))
                .routing,
            crate::ActionRouting::Continue
        );
        let select = prompt.handle_interaction_intent(InteractionIntent::Select);
        assert_eq!(select.routing, crate::ActionRouting::Handled);
        assert_eq!(select.effects, vec![super::PromptEffect::SubmitRequested]);
        let exit = prompt.handle_interaction_intent(InteractionIntent::Exit);
        assert_eq!(exit.routing, crate::ActionRouting::Handled);
        assert_eq!(exit.effects, vec![super::PromptEffect::CloseRequested]);
    }

    // --- Characterization: behaviour the pre-generalization command bar had. ---
    //
    // Before the intent refactor the client drove the command bar through
    // `history_next` / `history_previous` / `completion_next`, each of which
    // returned "did anything happen" so the caller knew whether to refresh the
    // completion list. `handle_interaction_intent` is the only entry point now,
    // so the routing it replaced has to hold here.

    #[test]
    fn move_intent_walks_history_when_no_completion_cycle_is_active() {
        let mut prompt = PromptData::default();
        prompt.input_mut().set_text("write");
        assert_eq!(prompt.submit(), "write");
        prompt.input_mut().set_text("theme gruvbox");
        assert_eq!(prompt.submit(), "theme gruvbox");
        prompt.input_mut().set_text("draft");

        prompt.handle_interaction_intent(InteractionIntent::Move(InteractionMovement::Previous));
        assert_eq!(prompt.text(), "theme gruvbox");
        prompt.handle_interaction_intent(InteractionIntent::Move(InteractionMovement::Previous));
        assert_eq!(prompt.text(), "write");
        prompt.handle_interaction_intent(InteractionIntent::Move(InteractionMovement::Next));
        assert_eq!(prompt.text(), "theme gruvbox");
        prompt.handle_interaction_intent(InteractionIntent::Move(InteractionMovement::Next));
        assert_eq!(prompt.text(), "draft");
    }

    #[test]
    fn move_intent_walks_completions_once_a_cycle_is_active() {
        let mut prompt = PromptData::default();
        prompt.set_completions([
            CompletionEntry::new("first", "").with_insert_text("one"),
            CompletionEntry::new("second", "").with_insert_text("two"),
        ]);

        // Tab (`CompletionNext`) opens the cycle; movement intents must then
        // stay inside it instead of falling through to history.
        assert!(prompt.completion_next());
        assert!(prompt.is_completion_cycle_active());

        prompt.handle_interaction_intent(InteractionIntent::Move(InteractionMovement::Next));
        assert_eq!(prompt.text(), "two");
        prompt.handle_interaction_intent(InteractionIntent::Move(InteractionMovement::Previous));
        assert_eq!(prompt.text(), "one");
        assert!(prompt.is_completion_cycle_active());
    }

    #[test]
    fn preserving_cycle_keeps_navigation_in_completions_after_refresh() {
        let mut prompt = PromptData::default();
        prompt.set_completions([
            CompletionEntry::new("profile", "").with_insert_text("profile "),
        ]);

        // Accepting the command opens the completion cycle.
        assert!(prompt.completion_next());
        assert!(prompt.is_completion_cycle_active());

        // Refreshing the candidates for the now-completed command must not
        // leave the cycle, otherwise Down would walk history instead.
        prompt.set_completions_preserving_cycle([
            CompletionEntry::new("finance", "").with_insert_text("profile finance"),
            CompletionEntry::new("sales", "").with_insert_text("profile sales"),
        ]);

        prompt.handle_interaction_intent(InteractionIntent::Move(InteractionMovement::Next));
        assert_eq!(prompt.text(), "profile sales");
        assert!(prompt.is_completion_cycle_active());
    }

    #[test]
    fn submitting_a_history_entry_leaves_the_completion_cycle() {
        let mut prompt = PromptData::default();
        prompt.input_mut().set_text("write");
        assert_eq!(prompt.submit(), "write");
        prompt.set_completions([CompletionEntry::new("first", "").with_insert_text("one")]);
        assert!(prompt.completion_next());
        assert!(prompt.is_completion_cycle_active());

        prompt.input_changed();
        assert!(!prompt.is_completion_cycle_active());
        prompt.handle_interaction_intent(InteractionIntent::Move(InteractionMovement::Previous));
        assert_eq!(prompt.text(), "write");
    }

    #[test]
    fn move_intent_reports_when_nothing_moved() {
        // `history_previous` returned false on an empty history, and the client
        // used that to skip the completion refresh. The intent protocol has to
        // carry the same signal or the caller has to guess.
        let mut prompt = PromptData::default();

        assert!(!prompt.history_previous());
        assert!(matches!(
            prompt
                .handle_interaction_intent(InteractionIntent::Move(InteractionMovement::Previous,))
                .routing,
            crate::ActionRouting::Continue
        ));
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
    fn helix_defaults_map_general_intents_and_completion_activation() {
        let mut map = KeyMap::new("command");
        bind_helix_prompt_defaults(&mut map);
        let mut registry = crate::InputRegistry::empty();
        registry.maps.insert("command".to_string(), map);
        let mut pipeline = InputPipeline::new(registry);

        let cases = [
            (
                KeyEvent::new(KeyCode::Char('n'), KeyModifiers::CONTROL),
                TestAction::Intent(InteractionIntent::Move(InteractionMovement::Next)),
            ),
            (
                KeyEvent::new(KeyCode::Tab, KeyModifiers::empty()),
                TestAction::Prompt(PromptAction::CompletionNext),
            ),
            (
                KeyEvent::new(KeyCode::Enter, KeyModifiers::empty()),
                TestAction::Intent(InteractionIntent::Select),
            ),
            (
                KeyEvent::new(KeyCode::Esc, KeyModifiers::empty()),
                TestAction::Intent(InteractionIntent::Exit),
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
