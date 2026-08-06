// src/interaction/outcome.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ActionTicket(pub(crate) u64);

impl ActionTicket {
    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActionExecution {
    #[default]
    Completed,
    Pending(ActionTicket),
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionRouting {
    Handled,
    Continue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingOutcome<E> {
    pub routing: ActionRouting,
    pub effects: Vec<E>,
    pub execution: ActionExecution,
}

impl<E> Default for RoutingOutcome<E> {
    fn default() -> Self {
        Self {
            routing: ActionRouting::Handled,
            effects: Vec::new(),
            execution: ActionExecution::Completed,
        }
    }
}

impl<E> RoutingOutcome<E> {
    pub fn none() -> Self {
        Self::default()
    }

    pub fn continue_routing() -> Self {
        Self {
            routing: ActionRouting::Continue,
            effects: Vec::new(),
            execution: ActionExecution::Completed,
        }
    }

    pub fn effect(effect: E) -> Self {
        Self {
            routing: ActionRouting::Handled,
            effects: vec![effect],
            execution: ActionExecution::Completed,
        }
    }

    pub fn effects(effects: impl IntoIterator<Item = E>) -> Self {
        Self {
            routing: ActionRouting::Handled,
            effects: effects.into_iter().collect(),
            execution: ActionExecution::Completed,
        }
    }

    pub fn pending(ticket: ActionTicket) -> Self {
        Self {
            execution: ActionExecution::Pending(ticket),
            ..Self::default()
        }
    }

    pub fn failed() -> Self {
        Self {
            execution: ActionExecution::Failed,
            ..Self::default()
        }
    }

    pub fn with_execution(mut self, execution: ActionExecution) -> Self {
        self.execution = execution;
        self
    }

    pub fn push(&mut self, effect: E) {
        self.effects.push(effect);
    }

    pub fn is_handled(&self) -> bool {
        self.routing == ActionRouting::Handled
    }
}
