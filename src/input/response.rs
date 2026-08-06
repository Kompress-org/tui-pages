// src/input/response.rs
use crate::input::KeyChord;

/// What a hinted key leads to.
///
/// Hints can come from more than one input layer, and not every layer's actions
/// fit the host's action type — the canvas editor owns motions (`gs`
/// → `goto_first_nonwhitespace`) that have no host-side equivalent. Rather than
/// drop those, a layer that owns actions outside `A` reports them by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HintTarget<A> {
    /// An action in the host's own action type. The host resolves its
    /// description from its action registry.
    Action(A),
    /// An action owned by an input layer whose actions `A` does not cover,
    /// carrying that layer's own action name (for example `"move_line_start"`).
    /// A layer's action names are compile-time constants — an unrecognised name
    /// is a config error caught at load, never a value that reaches a hint.
    Layer(&'static str),
}

impl<A> HintTarget<A> {
    /// The host action, if this hint belongs to the host's own layer.
    pub fn action(&self) -> Option<&A> {
        match self {
            Self::Action(action) => Some(action),
            Self::Layer(_) => None,
        }
    }

    /// The foreign layer's action name, if this hint belongs to one.
    pub fn layer_action(&self) -> Option<&str> {
        match self {
            Self::Action(_) => None,
            Self::Layer(name) => Some(name),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputHint<A> {
    pub key: KeyChord,
    pub action: HintTarget<A>,
}

impl<A> InputHint<A> {
    /// A hint for one of the host's own actions.
    pub fn action(key: KeyChord, action: A) -> Self {
        Self {
            key,
            action: HintTarget::Action(action),
        }
    }

    /// A hint for an action owned by a foreign input layer, named by that layer.
    pub fn layer(key: KeyChord, action_name: &'static str) -> Self {
        Self {
            key,
            action: HintTarget::Layer(action_name),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PipelineResponse<A> {
    Execute(A),
    Type(KeyChord),
    Wait(Vec<InputHint<A>>),
    Cancel,
}
