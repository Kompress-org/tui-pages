//! Renderer-neutral configuration shared by terminal and graphical clients.
//!
//! This crate deliberately stops at parsed and validated data. It contains no
//! focus manager, page runtime, renderer, event loop, filesystem policy, or
//! application-specific actions.

pub mod keybindings;
pub mod theme;
