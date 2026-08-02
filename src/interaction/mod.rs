//! Ordered semantic-action routing shared by all TUI interaction layers.

#[cfg(feature = "canvas")]
mod choice;
mod layers;
mod outcome;

#[cfg(feature = "canvas")]
pub use choice::{route_choice, route_rows};
pub use layers::{ActionLayerIndex, ActionLayerRegistry};
pub use outcome::{ActionRouting, RoutingOutcome};
