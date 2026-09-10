pub(crate) struct KeyHookOutcome<V, A, O, M> {
    pub status: TuiPagesStatus<A>,
    pub outcome: ActionOutcome<V, O, M>,
    pub routing: KeyHookRouting,
    #[cfg(feature = "canvas")]
    pub canvas_mutation: Option<CanvasMutation>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Both variants are only *constructed* by the canvas key hooks; without the
// `canvas` feature they're still matched in `run_layer` but never built.
#[cfg_attr(not(feature = "canvas"), allow(dead_code))]
pub(crate) enum KeyHookRouting {
    Handled,
    Pending,
}

/// Which input context a focused widget is in. `Command`-context keys are
/// routed to the global keymap first; `Text`-context keys flow to the canvas
/// editing layer first. Exposed so [`crate::canvas::analyze_canvas_overlaps`]
/// can explain which layer wins for an overlapping sequence.
pub use crate::input::routing::InputLayerContext;

#[cfg(feature = "command-line")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandLineAreas {
    pub page: Rect,
    pub command_line: Option<Rect>,
}

#[cfg(feature = "command-line")]
impl CommandLineAreas {
    pub fn split(area: Rect, reserve_command_line: bool) -> Self {
        if !reserve_command_line {
            return Self {
                page: area,
                command_line: None,
            };
        }

        let [page, command_line] =
            Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(area);

        Self {
            page,
            command_line: Some(command_line),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum KeyHookKind {
    #[cfg(feature = "canvas")]
    CanvasFormEditor {
        id: usize,
        profile: CanvasKeybindingProfileHandle,
        installed_generation: Option<u64>,
    },
    #[cfg(feature = "canvas")]
    CanvasTextArea {
        focus_index: usize,
        profile: CanvasKeybindingProfileHandle,
        installed_generation: Option<u64>,
    },
    #[cfg(feature = "canvas")]
    CanvasTextInput {
        focus_index: usize,
        profile: CanvasKeybindingProfileHandle,
        installed_generation: Option<u64>,
    },
}

#[derive(Debug, Clone)]
#[cfg_attr(not(feature = "canvas"), allow(dead_code))]
pub(crate) struct KeyHook {
    pub kind: KeyHookKind,
    /// Set when routing is reset without widget state. The next stateful event
    /// flushes the widget's internal sequence before dispatching anything.
    pub reset_sequence: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NoCanvasHooks;

#[cfg(feature = "canvas")]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CanvasHooks;

pub(crate) trait HookDispatch<S: ?Sized, V, A, O, M> {
    fn focused_hook_context(
        hooks: &[KeyHook],
        ctx: &ActionContext<V, O>,
        state: &S,
    ) -> Option<(usize, InputLayerContext)>;

    #[cfg(feature = "canvas")]
    fn cursor_behavior(
        hooks: &[KeyHook],
        ctx: &ActionContext<V, O>,
        state: &S,
    ) -> crate::canvas::DefaultCursorBehavior;

    fn dispatch_hook(
        hook: &mut KeyHook,
        key: KeyEvent,
        ctx: ActionContext<V, O>,
        state: &mut S,
    ) -> Option<KeyHookOutcome<V, A, O, M>>;

    fn paste_hook(
        hook: &mut KeyHook,
        text: &str,
        ctx: ActionContext<V, O>,
        state: &mut S,
    ) -> Option<KeyHookOutcome<V, A, O, M>>;

    /// Discard whatever partial sequence this hook is holding, without running
    /// it. Called when a competing layer resolved the keys this hook was also
    /// accumulating, so the abandoned prefix cannot leak into the next keystroke.
    fn abandon_hook_sequence(_hook: &mut KeyHook, _state: &mut S) {}
}

impl<S: ?Sized, V, A, O, M> HookDispatch<S, V, A, O, M> for NoCanvasHooks {
    fn focused_hook_context(
        _hooks: &[KeyHook],
        _ctx: &ActionContext<V, O>,
        _state: &S,
    ) -> Option<(usize, InputLayerContext)> {
        None
    }

    #[cfg(feature = "canvas")]
    fn cursor_behavior(
        _hooks: &[KeyHook],
        _ctx: &ActionContext<V, O>,
        _state: &S,
    ) -> crate::canvas::DefaultCursorBehavior {
        crate::canvas::DefaultCursorBehavior::Hidden
    }

    fn dispatch_hook(
        _hook: &mut KeyHook,
        _key: KeyEvent,
        _ctx: ActionContext<V, O>,
        _state: &mut S,
    ) -> Option<KeyHookOutcome<V, A, O, M>> {
        None
    }

    fn paste_hook(
        _hook: &mut KeyHook,
        _text: &str,
        _ctx: ActionContext<V, O>,
        _state: &mut S,
    ) -> Option<KeyHookOutcome<V, A, O, M>> {
        None
    }
}

#[cfg(feature = "canvas")]
impl<S, V, A, O, M> HookDispatch<S, V, A, O, M> for CanvasHooks
where
    S: crate::canvas::CanvasWidgetState + ?Sized,
{
    fn focused_hook_context(
        hooks: &[KeyHook],
        ctx: &ActionContext<V, O>,
        state: &S,
    ) -> Option<(usize, InputLayerContext)> {
        hooks.iter().enumerate().find_map(|(index, hook)| {
            crate::canvas::canvas_hook_context(&hook.kind, ctx, state)
                .map(|context| (index, context))
        })
    }

    fn cursor_behavior(
        hooks: &[KeyHook],
        ctx: &ActionContext<V, O>,
        state: &S,
    ) -> crate::canvas::DefaultCursorBehavior {
        hooks
            .iter()
            .find_map(|hook| crate::canvas::canvas_hook_cursor_behavior(&hook.kind, ctx, state))
            .unwrap_or(crate::canvas::DefaultCursorBehavior::Hidden)
    }

    fn dispatch_hook(
        hook: &mut KeyHook,
        key: KeyEvent,
        ctx: ActionContext<V, O>,
        state: &mut S,
    ) -> Option<KeyHookOutcome<V, A, O, M>> {
        crate::canvas::dispatch_canvas_key_hook(&mut hook.kind, key, ctx, state)
    }

    fn paste_hook(
        hook: &mut KeyHook,
        text: &str,
        ctx: ActionContext<V, O>,
        state: &mut S,
    ) -> Option<KeyHookOutcome<V, A, O, M>> {
        crate::canvas::dispatch_canvas_paste_hook(&mut hook.kind, text, ctx, state)
    }

    fn abandon_hook_sequence(hook: &mut KeyHook, state: &mut S) {
        crate::canvas::abandon_canvas_key_hook_sequence(&hook.kind, state);
    }
}

fn binding_target_registry<A>(actions: InputRegistry<A>) -> InputRegistry<BindingTarget<A>> {
    let mut registry = InputRegistry::empty();
    for map in actions.maps.into_values() {
        for (sequence, action) in map.bindings {
            registry
                .map_mut(map.id.as_str())
                .bind(sequence, BindingTarget::Action(action));
        }
    }
    registry
}

fn runtime_action_registry<A>(
    actions: Option<crate::keybindings::ActionRegistry<A>>,
) -> crate::keybindings::ActionRegistry<BindingTarget<A>> {
    let mut registry = actions
        .unwrap_or_else(|| crate::keybindings::ActionRegistry::from_entries(Vec::new()))
        .map(BindingTarget::Action);
    registry.extend(crate::input::navigation_bindable_actions::<BindingTarget<A>>());
    registry
}
