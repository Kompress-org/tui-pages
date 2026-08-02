use super::{ActionRouting, RoutingOutcome};

/// An ordered, reusable declaration of semantic interaction layers.
///
/// Applications declare the order once. For every action, `route` offers it to
/// each layer until one returns `Handled`; `Continue` bubbles to the next layer.
#[derive(Debug, Clone, Copy)]
pub struct ActionLayers<L: 'static> {
    layers: &'static [L],
}

impl<L: 'static> ActionLayers<L> {
    pub const fn new(layers: &'static [L]) -> Self {
        Self { layers }
    }

    pub const fn layers(&self) -> &'static [L] {
        self.layers
    }

    pub fn route<A, E>(
        &self,
        action: &A,
        mut handle: impl FnMut(&L, &A) -> RoutingOutcome<E>,
    ) -> RoutingOutcome<E> {
        let mut effects = Vec::new();

        for layer in self.layers {
            let mut outcome = handle(layer, action);
            effects.append(&mut outcome.effects);
            if outcome.routing == ActionRouting::Handled {
                return RoutingOutcome {
                    routing: ActionRouting::Handled,
                    effects,
                };
            }
        }

        RoutingOutcome {
            routing: ActionRouting::Continue,
            effects,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Layer {
        Choice,
        Focus,
        Application,
    }

    const LAYERS: ActionLayers<Layer> = ActionLayers::new(&[
        Layer::Choice,
        Layer::Focus,
        Layer::Application,
    ]);

    #[test]
    fn bubbling_stops_at_the_first_handler() {
        let mut visited = Vec::new();
        let outcome = LAYERS.route(&"exit", |layer, _| {
            visited.push(*layer);
            match layer {
                Layer::Choice => RoutingOutcome::continue_routing(),
                Layer::Focus => RoutingOutcome::effect("closed overlay"),
                Layer::Application => RoutingOutcome::none(),
            }
        });

        assert_eq!(visited, vec![Layer::Choice, Layer::Focus]);
        assert_eq!(outcome.effects, vec!["closed overlay"]);
        assert!(outcome.is_handled());
    }

    #[test]
    fn unhandled_action_bubbles_past_every_layer() {
        let outcome: RoutingOutcome<()> =
            LAYERS.route(&"unknown", |_, _| RoutingOutcome::continue_routing());

        assert_eq!(outcome.routing, ActionRouting::Continue);
    }
}
