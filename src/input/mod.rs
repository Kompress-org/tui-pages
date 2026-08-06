// src/input/mod.rs
mod key_chord;
mod key_sequence;
mod pipeline;
mod registry;
mod report;
mod response;
pub(crate) mod routing;
mod sequence;

pub use key_chord::KeyChord;
pub use key_sequence::{ParseKeyError, parse_binding, parse_key, try_parse_binding, try_parse_key};
pub use pipeline::InputPipeline;
pub use registry::{InputRegistry, KeyMap};
pub use report::{
    BindableActionInfo, BindingAnalysis, BindingCatalog, BindingConflict, BindingInfo,
    BindingLayer, BindingSource, CanvasRoutingPrecedence, analyze_keymap_bindings,
    navigation_bindable_actions,
};
pub use response::{HintTarget, InputHint, PipelineResponse};
pub use sequence::{ChordSequenceTracker, SequenceTimeout};
