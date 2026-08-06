// src/command/mod.rs
mod registry;
mod resolver;
mod response;

pub use registry::CommandRegistry;
pub use resolver::CommandResolver;
pub use response::{CommandHint, CommandResponse};
