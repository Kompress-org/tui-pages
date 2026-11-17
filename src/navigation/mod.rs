// src/navigation/mod.rs
mod buffer;
#[cfg(feature = "default")]
mod coordinator;
mod workspace;

pub use buffer::BufferState;
#[cfg(feature = "default")]
pub use coordinator::{NavigationCoordinator, NavigationEvent, NavigationResult, NavigationRouter};
pub use workspace::{PaneId, PaneSession, PaneSplit, ViewBuffer, WorkspaceState};
