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
    /// carrying that layer's own name for it and its human description (for
    /// example `"move_line_start"` / `"line start"`). Both borrow: a layer's
    /// action vocabulary is compile-time constant.
    Layer {
        name: &'static str,
        description: &'static str,
    },
}

impl<A> HintTarget<A> {
    /// The host action, if this hint belongs to the host's own layer.
    pub fn action(&self) -> Option<&A> {
        match self {
            Self::Action(action) => Some(action),
            Self::Layer { .. } => None,
        }
    }

    /// The foreign layer's action name, if this hint belongs to one.
    pub fn layer_action(&self) -> Option<&'static str> {
        match self {
            Self::Action(_) => None,
            Self::Layer { name, .. } => Some(name),
        }
    }

    /// Text describing where this hint leads, for a layer that supplies it.
    /// `None` for a host action, whose description lives in the host's own
    /// action registry.
    pub fn layer_description(&self) -> Option<&'static str> {
        match self {
            Self::Action(_) => None,
            Self::Layer { description, .. } => Some(description),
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

    /// A hint for an action owned by a foreign input layer, named and described
    /// by that layer.
    pub fn layer(key: KeyChord, name: &'static str, description: &'static str) -> Self {
        Self {
            key,
            action: HintTarget::Layer { name, description },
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
