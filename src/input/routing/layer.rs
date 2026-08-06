use crate::input::{InputHint, KeyChord};

use super::InputLayerContext;

/// A participant in key routing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LayerOwner {
    Keymap,
    Hook(usize),
}

/// The normalized result of offering one key to one input layer.
pub(crate) enum LayerResult<A, O> {
    Pending(Vec<InputHint<A>>),
    Handled(O),
    Dropped,
    Ignored(Option<KeyChord>, bool),
}

/// Build the precedence order for the current input context.
pub(crate) fn layer_order(
    hook_count: usize,
    focused_hook: Option<(usize, InputLayerContext)>,
    page_accepts_text_input: bool,
) -> Vec<LayerOwner> {
    let mut order = Vec::with_capacity(hook_count + 1);
    let focused_index = focused_hook.map(|(index, _)| index);
    let text_context = page_accepts_text_input
        || matches!(
            focused_hook,
            Some((_, InputLayerContext::Select | InputLayerContext::Text))
        );

    if text_context {
        if let Some(index) = focused_index {
            order.push(LayerOwner::Hook(index));
        } else {
            order.extend((0..hook_count).map(LayerOwner::Hook));
        }
        order.push(LayerOwner::Keymap);
    } else {
        order.push(LayerOwner::Keymap);
        if let Some(index) = focused_index {
            order.push(LayerOwner::Hook(index));
        }
    }

    let remaining = (0..hook_count)
        .map(LayerOwner::Hook)
        .filter(|owner| !order.contains(owner))
        .collect::<Vec<_>>();
    order.extend(remaining);
    order
}
