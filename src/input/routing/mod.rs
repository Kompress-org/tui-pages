mod coordinator;
mod layer;

pub(crate) use coordinator::{InputRouter, RoutingResult};
pub(crate) use layer::{LayerOwner, LayerResult, layer_order};

/// The input context of a focused layer. Command contexts prefer application
/// bindings; selection and text contexts prefer the focused editing layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputLayerContext {
    Command,
    Select,
    Text,
}
