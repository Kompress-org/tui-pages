//! Ordered semantic-action routing shared by all TUI interaction layers.

#[cfg(feature = "canvas")]
mod choice;
mod outcome;

#[cfg(feature = "canvas")]
pub use choice::{route_choice, route_rows};
pub use outcome::{ActionRouting, RoutingOutcome};

pub struct InteractionRouter<A, E> {
    action: A,
    outcome: RoutingOutcome<E>,
}

impl<A, E> InteractionRouter<A, E> {
    pub fn new(action: A) -> Self {
        Self {
            action,
            outcome: RoutingOutcome::continue_routing(),
        }
    }

    pub fn offer(
        &mut self,
        handler: impl FnOnce(&A) -> RoutingOutcome<E>,
    ) -> &mut Self {
        if self.outcome.routing == ActionRouting::Continue {
            let mut next = handler(&self.action);
            self.outcome.effects.append(&mut next.effects);
            self.outcome.routing = next.routing;
        }
        self
    }

    pub fn offer_when(
        &mut self,
        active: bool,
        handler: impl FnOnce(&A) -> RoutingOutcome<E>,
    ) -> &mut Self {
        if active {
            self.offer(handler);
        }
        self
    }

    pub fn finish(self) -> RoutingOutcome<E> {
        self.outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn router_bubbles_automatically_and_stops_after_the_first_handler() {
        let mut visited = Vec::new();
        let mut router = InteractionRouter::new("exit");
        router.offer(|_| {
            visited.push("choice");
            RoutingOutcome::continue_routing()
        });
        router.offer(|_| {
            visited.push("focus");
            RoutingOutcome::effect("closed overlay")
        });
        router.offer(|_| {
            visited.push("application");
            RoutingOutcome::none()
        });

        let outcome = router.finish();
        assert_eq!(visited, vec!["choice", "focus"]);
        assert_eq!(outcome.effects, vec!["closed overlay"]);
        assert!(outcome.is_handled());
    }
}
