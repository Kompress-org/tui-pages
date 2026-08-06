// src/interaction/choice.rs
use crate::{ActionRouting, RoutingOutcome};
use canvas::{ChoiceOutcome, ChoiceSurface, InteractionIntent, Rows, RowsOutcome};

pub fn route_choice<T>(
    choices: &mut ChoiceSurface<T>,
    intent: InteractionIntent,
) -> RoutingOutcome<ChoiceOutcome> {
    let outcome = choices.handle(intent);
    match outcome {
        ChoiceOutcome::Moved { .. }
        | ChoiceOutcome::Selected { .. }
        | ChoiceOutcome::ExitRequested => RoutingOutcome::effect(outcome),
        ChoiceOutcome::Inactive
        | ChoiceOutcome::BoundaryReached { .. }
        | ChoiceOutcome::Unchanged { .. } => RoutingOutcome {
            routing: ActionRouting::Continue,
            effects: vec![outcome],
            execution: crate::ActionExecution::Completed,
        },
    }
}

pub fn route_rows<T>(
    rows: &mut Rows<T>,
    intent: InteractionIntent,
) -> RoutingOutcome<RowsOutcome> {
    let outcome = rows.handle(intent);
    match outcome {
        RowsOutcome::Moved { .. } | RowsOutcome::Selected { .. } | RowsOutcome::ExitRequested => {
            RoutingOutcome::effect(outcome)
        }
        RowsOutcome::BoundaryReached { .. } | RowsOutcome::Unchanged { .. } => RoutingOutcome {
            routing: ActionRouting::Continue,
            effects: vec![outcome],
            execution: crate::ActionExecution::Completed,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use canvas::{InteractionMovement, RowsBoundaryBehavior};

    #[test]
    fn choice_adapter_handles_changes_and_bubbles_boundaries() {
        let mut choices = ChoiceSurface::new(
            Rows::new([1, 2]).with_boundary(RowsBoundaryBehavior::Report),
        );
        choices.activate();

        let moved = route_choice(
            &mut choices,
            InteractionIntent::Move(InteractionMovement::Next),
        );
        assert!(moved.is_handled());

        let boundary = route_choice(
            &mut choices,
            InteractionIntent::Move(InteractionMovement::Next),
        );
        assert_eq!(boundary.routing, ActionRouting::Continue);
    }
}
