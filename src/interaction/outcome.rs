#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionRouting {
    Handled,
    Continue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingOutcome<E> {
    pub routing: ActionRouting,
    pub effects: Vec<E>,
}

impl<E> Default for RoutingOutcome<E> {
    fn default() -> Self {
        Self {
            routing: ActionRouting::Handled,
            effects: Vec::new(),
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
        }
    }

    pub fn effect(effect: E) -> Self {
        Self {
            routing: ActionRouting::Handled,
            effects: vec![effect],
        }
    }

    pub fn effects(effects: impl IntoIterator<Item = E>) -> Self {
        Self {
            routing: ActionRouting::Handled,
            effects: effects.into_iter().collect(),
        }
    }

    pub fn push(&mut self, effect: E) {
        self.effects.push(effect);
    }

    pub fn is_handled(&self) -> bool {
        self.routing == ActionRouting::Handled
    }
}
