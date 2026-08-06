// src/interaction/mod.rs
//! Ordered semantic-action routing shared by all TUI interaction layers.

#[cfg(feature = "canvas")]
mod choice;
mod outcome;

#[cfg(feature = "canvas")]
pub use choice::{route_choice, route_rows};
pub use outcome::{ActionExecution, ActionRouting, ActionTicket, RoutingOutcome};
