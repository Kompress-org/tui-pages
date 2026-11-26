mod hook_dispatch {
    use super::*;

    pub struct KeyHookOutcome<C: TuiApplication> {
        pub(crate) status: TuiPagesStatus<C::Action>,
        pub(crate) outcome: ActionOutcome<C>,
        pub(crate) routing: KeyHookRouting,
        #[cfg(feature = "canvas")]
        pub(crate) canvas_mutation: Option<CanvasMutation>,
    }

    #[derive(Debug, Clone)]
    #[cfg_attr(not(feature = "canvas"), allow(dead_code))]
    pub struct KeyHook {
        pub(crate) kind: KeyHookKind,
        /// Set when routing is reset without widget state. The next stateful event
        /// flushes the widget's internal sequence before dispatching anything.
        pub(crate) reset_sequence: bool,
    }

    pub trait HookDispatch<C: TuiApplication, S: ?Sized> {
        fn focused_hook_context(
            hooks: &[KeyHook],
            ctx: &ActionContext<C>,
            state: &S,
        ) -> Option<(usize, InputLayerContext)>;

        #[cfg(feature = "canvas")]
        fn cursor_behavior(
            hooks: &[KeyHook],
            ctx: &ActionContext<C>,
            state: &S,
        ) -> crate::canvas::DefaultCursorBehavior;

        fn dispatch_hook(
            hook: &mut KeyHook,
            key: KeyEvent,
            ctx: ActionContext<C>,
            state: &mut S,
        ) -> Option<KeyHookOutcome<C>>;

        fn paste_hook(
            hook: &mut KeyHook,
            text: &str,
            ctx: ActionContext<C>,
            state: &mut S,
        ) -> Option<KeyHookOutcome<C>>;

        /// Discard whatever partial sequence this hook is holding, without running
        /// it. Called when a competing layer resolved the keys this hook was also
        /// accumulating, so the abandoned prefix cannot leak into the next keystroke.
        fn abandon_hook_sequence(_hook: &mut KeyHook, _state: &mut S) {}
    }
}

pub(crate) use hook_dispatch::{HookDispatch, KeyHook, KeyHookOutcome};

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
#[allow(clippy::enum_variant_names)]
pub(crate) enum KeyHookKind {
    #[cfg(feature = "canvas")]
    CanvasFormEditor {
        id: crate::ComponentId,
        profile: CanvasKeybindingProfileHandle,
        installed_generation: Option<u64>,
    },
    #[cfg(feature = "canvas")]
    CanvasTextArea {
        focus_index: crate::ComponentId,
        profile: CanvasKeybindingProfileHandle,
        installed_generation: Option<u64>,
    },
    #[cfg(feature = "canvas")]
    CanvasTextInput {
        focus_index: crate::ComponentId,
        profile: CanvasKeybindingProfileHandle,
        installed_generation: Option<u64>,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NoCanvasHooks;

/// Enables canvas widget dispatch for state implementing `CanvasWidgetState`.
/// Widget registration stores configuration; incompatible state is rejected
/// when passed to a runtime operation:
///
/// ```compile_fail
/// use tui_pages::prelude::*;
/// struct MyApp;
/// impl TuiApplication for MyApp {
///     type View = ();
///     type Action = std::convert::Infallible;
///     type Control = ();
///     type Modal = ();
///     type Pages = PageFn<Self, ()>;
///     type Handler = ();
///     type Hooks = CanvasHooks;
///     type PaneState = ();
/// }
/// fn page(_: &(), _: &(), _: Option<&FocusTarget<()>>) -> PageSpec<MyApp> {
///     PageSpec::new()
/// }
/// let mut app = TuiPages::<MyApp>::builder((), page, ())
///     .canvas_form_editor(tui_pages::ComponentId(0)).build();
/// let key = crossterm::event::KeyEvent::new(
///     crossterm::event::KeyCode::Enter, crossterm::event::KeyModifiers::NONE,
/// );
/// app.handle_key(key, &mut ()).unwrap(); // () does not implement CanvasWidgetState
/// ```
#[cfg(feature = "canvas")]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CanvasHooks;

/// A supported hook mode for the state supplied to an operation. This trait is sealed;
/// choose [`NoCanvasHooks`] or, with canvas support, `CanvasHooks`.
/// `CanvasHooks` requires `S: CanvasWidgetState`; `NoCanvasHooks` supports any `S`.
pub trait TuiHooks<C: TuiApplication, S: ?Sized>: hook_dispatch::HookDispatch<C, S> {}

impl<C: TuiApplication, S: ?Sized> TuiHooks<C, S> for NoCanvasHooks {}

#[cfg(feature = "canvas")]
impl<C: TuiApplication, S: ?Sized> TuiHooks<C, S> for CanvasHooks
where
    S: crate::canvas::CanvasWidgetState,
{}

impl<C: TuiApplication, S: ?Sized> HookDispatch<C, S> for NoCanvasHooks {
    fn focused_hook_context(
        _hooks: &[KeyHook],
        _ctx: &ActionContext<C>,
        _state: &S,
    ) -> Option<(usize, InputLayerContext)> {
        None
    }

    #[cfg(feature = "canvas")]
    fn cursor_behavior(
        _hooks: &[KeyHook],
        _ctx: &ActionContext<C>,
        _state: &S,
    ) -> crate::canvas::DefaultCursorBehavior {
        crate::canvas::DefaultCursorBehavior::Hidden
    }

    fn dispatch_hook(
        _hook: &mut KeyHook,
        _key: KeyEvent,
        _ctx: ActionContext<C>,
        _state: &mut S,
    ) -> Option<KeyHookOutcome<C>> {
        None
    }

    fn paste_hook(
        _hook: &mut KeyHook,
        _text: &str,
        _ctx: ActionContext<C>,
        _state: &mut S,
    ) -> Option<KeyHookOutcome<C>> {
        None
    }
}

#[cfg(feature = "canvas")]
impl<C: TuiApplication, S: ?Sized> HookDispatch<C, S> for CanvasHooks
where
    S: crate::canvas::CanvasWidgetState,
{
    fn focused_hook_context(
        hooks: &[KeyHook],
        ctx: &ActionContext<C>,
        state: &S,
    ) -> Option<(usize, InputLayerContext)> {
        hooks.iter().enumerate().find_map(|(index, hook)| {
            crate::canvas::canvas_hook_context(&hook.kind, ctx, state)
                .map(|context| (index, context))
        })
    }

    fn cursor_behavior(
        hooks: &[KeyHook],
        ctx: &ActionContext<C>,
        state: &S,
    ) -> crate::canvas::DefaultCursorBehavior {
        use crate::canvas::DefaultCursorBehavior;
        let mut fallback = DefaultCursorBehavior::Hidden;
        for hook in hooks {
            match crate::canvas::canvas_hook_cursor_behavior(&hook.kind, ctx, state) {
                Some(active @ DefaultCursorBehavior::Active { .. }) => return active,
                Some(DefaultCursorBehavior::InactiveUnderscore) => {
                    fallback = DefaultCursorBehavior::InactiveUnderscore;
                }
                _ => {}
            }
        }
        fallback
    }

    fn dispatch_hook(
        hook: &mut KeyHook,
        key: KeyEvent,
        ctx: ActionContext<C>,
        state: &mut S,
    ) -> Option<KeyHookOutcome<C>> {
        crate::canvas::dispatch_canvas_key_hook(&mut hook.kind, key, ctx, state)
    }

    fn paste_hook(
        hook: &mut KeyHook,
        text: &str,
        ctx: ActionContext<C>,
        state: &mut S,
    ) -> Option<KeyHookOutcome<C>> {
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
