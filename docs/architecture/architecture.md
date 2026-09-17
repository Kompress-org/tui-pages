# tui-pages Architecture

`tui-pages` is a coordination runtime for keyboard-driven, page-based TUI
applications. There is one architecture: the `TuiPages` runtime facade. The
lower-level primitives it is built from (`InputPipeline`, `CommandResolver`,
`FocusManager`, `BufferState`, `WorkspaceState`, `NavigationCoordinator`) are
exported for advanced callers who want to wire the flow themselves, but the
facade is the intended entry point.

## Core Idea

The application owns its actions.

```rust
enum AppAction {
    Save,
    OpenSettings,
    MoveSelectionDown,
    Quit,
}
```

The library does not know what application actions mean. Key maps resolve
keys to either application actions or runtime-owned navigation actions.
Commands resolve command input to application actions. Presets install
runtime navigation directly; applications do not need to wrap or forward it.

The application handler interprets those actions and returns library effects.

```rust
match action {
    AppAction::OpenSettings => ActionOutcome::effect(TuiEffect::Navigate(AppView::Settings)),
    AppAction::MoveSelectionDown => ActionOutcome::effect(TuiEffect::Focus(FocusIntent::Next)),
    AppAction::Quit => ActionOutcome::effect(TuiEffect::Quit),
    AppAction::Save => {
        save(state);
        ActionOutcome::none()
    }
}
```

This keeps action names fully application-owned while the library coordinates
focus, navigation, buffers, panes, overlays, and command handling. The library
classifies nothing as "page" / "canvas" / "global" — if an application wants
that distinction it encodes it in its own `AppAction` or handler logic, using
the focus available in `ActionContext`.

## Runtime Flow

```mermaid
flowchart TB
    KE[KeyEvent] --> RT[TuiPages runtime]

    RT --> VIEW[Current AppView]
    RT --> FQ[FocusManager current focus]
    VIEW --> PP[PageProvider]
    FQ --> PP
    STATE[AppState] --> PP

    PP -->|PageSpec| SPEC[focus targets + active modes + text input flag]
    SPEC --> RT

    RT -->|register focus targets if changed| FM[FocusManager]
    RT -->|KeyEvent + modes + text flag| IP[InputPipeline]

    IP -->|Execute AppAction| AH[TuiActionHandler]
    IP -->|Type KeyChord| AH
    IP -->|Wait hints| OUT[Runtime Output]
    IP -->|Cancel| OUT

    CMD[Command input string] --> RT
    RT --> CR[CommandResolver]
    CR -->|Execute AppAction| AH
    CR -->|Incomplete / Unknown / Empty| OUT

    AH -->|ActionOutcome Vec TuiEffect| RT

    RT -->|Focus effect| FM
    RT -->|Navigate / buffer / pane effects| BUF[BufferState + WorkspaceState]
    RT -->|RefreshPage| PP
    RT -->|Quit| OUT

    FM --> RENDER[Application render code queries runtime state]
    BUF --> RENDER
    STATE --> RENDER
```

## Action And Effect Flow

```mermaid
flowchart TB
    subgraph USER_DEFINED[User Defined]
        AA[AppAction enum]
        AV[AppView enum]
        AS[AppState]
        HANDLER[TuiActionHandler implementation]
    end

    subgraph LIBRARY_DEFINED[Library Defined]
        TE[TuiEffect]
        FI[FocusIntent]
        PS[PageSpec]
        RT[TuiPages runtime]
    end

    KEY[Key binding] --> AA
    COMMAND[Command alias] --> AA

    AA --> HANDLER
    AS --> HANDLER
    HANDLER -->|returns| TE

    TE -->|Focus| FI
    TE -->|Navigate| AV
    TE -->|Buffer / Pane / Quit| RT

    RT -->|applies effects| STATEFUL[FocusManager / BufferState / WorkspaceState]
```

## Primitive Layer

The facade composes these primitives. They are documented in their own
diagrams for advanced callers:

- [`input_pipeline.mermaid`](input_pipeline.mermaid) — key chords, sequence
  tracking, key maps, and pipeline responses.
- [`focus.mermaid`](focus.mermaid) — focus target registration and the single
  source of focus truth.
- [`navigation_coordinator.mermaid`](navigation_coordinator.mermaid) — the
  lower-level buffer/router/focus synchronization used when an application
  drives navigation manually instead of through `TuiEffect`.

## What The Application Registers

The application feeds the runtime:

- initial view
- fallback view (optional)
- page provider
- action handler
- key maps
- commands

```rust
struct MyApp;

impl TuiApplication for MyApp {
    type View = AppView;
    type Action = AppAction;
    type Control = Control;
    type Modal = ();
    type Pages = MyPages;
    type Handler = MyHandler;
    type Hooks = NoCanvasHooks;
}

let mut runtime = TuiPages::<MyApp>::builder(AppView::Home, MyPages, MyHandler)
    .bind(modes::GENERAL, "tab", AppAction::FocusNext)
    .bind(modes::GENERAL, "s", AppAction::OpenSettings)
    .command("Quit", ["q", "quit"], AppAction::Quit)
    .build();
```

`TuiApplication` declares the application's fixed type relationships once. Its
page provider implements `PageProvider<MyApp, S>` and returns `PageSpec<MyApp>`;
its handler implements `TuiActionHandler<MyApp, S>` and uses
`ActionContext<MyApp>`, `RuntimeContext<'_, MyApp>`, and `ActionOutcome<MyApp>`.
`PageFn<Self, AppState>` is the common provider for a free function over one
state type. A custom provider can support multiple state adapters.

The runtime stores the provider and handler by value. Each stateful operation
is generic over `S: ?Sized`, so callers can pass freshly borrowed contexts and
use different adapters for events and rendering. Key handling requires
`C::Pages: PageProvider<C, S>`, `C::Handler: TuiActionHandler<C, S>`, and
`C::Hooks: TuiHooks<C, S>`; cursor updates require only the provider and hook
bounds. Canvas registration requires `Hooks = CanvasHooks`, while the supplied
state must implement `CanvasWidgetState` when using canvas hooks. Standalone
focus and command primitives retain their own small type parameters.

Any key or command can map to any action. The library does not define
application actions. Built-in navigation executes directly unless overridden
with `.on_navigation(NavigationAction::Activate, AppAction::Activate)`.
Overrides use the normal action handler; a handled outcome replaces the
built-in behavior, while `continue_routing()` requests the default effect.

## Modes

Modes are plain identifiers (`ModeId`). The `modes` module provides common
presets (`GENERAL`, `GLOBAL`, `COMMAND`, `INSERT`, …) but applications can
define their own with `ModeId::owned`. The set of active modes for a key event
comes from the current page's `PageSpec`, so focus and state drive which
bindings are live. Focus targets do not dictate modes.

## What The Runtime Owns

`TuiPages` owns:

- `InputPipeline<AppAction>`
- `CommandResolver<AppAction>`
- `FocusManager`
- `BufferState<AppView>` (with `WorkspaceState` panes)
- page provider
- action handler

The runtime applies these effects:

- `TuiEffect::Focus`
- `TuiEffect::Navigate`
- `TuiEffect::NextBuffer`
- `TuiEffect::PreviousBuffer`
- `TuiEffect::CloseBuffer`
- `TuiEffect::SplitPane`
- `TuiEffect::ClosePane`
- `TuiEffect::NextPane`
- `TuiEffect::PreviousPane`
- `TuiEffect::RefreshPage`
- `TuiEffect::Quit`

Rendering, side effects, editor/canvas behavior, dialog/picker payloads, and
all application data remain application-owned.

## Error Model

Applications keep their own handler error type:

```rust
impl TuiActionHandler<MyApp, AppState> for MyHandler {
    type Error = MyAppError;
}
```

Event methods return the application result alias (other operations can specify
a different success type as `TuiPagesResult<MyApp, AppState, T>`):

```rust
TuiPagesResult<MyApp, AppState>
```

which derives the error from the handler implementation for `AppState` and is
an alias for:

```rust
Result<TuiPagesOutput<AppAction>, TuiPagesError<MyAppError>>
```

The runtime error type is intentionally small:

```rust
pub enum TuiPagesError<E> {
    Handler(E),
}
```

This gives consumers one stable result shape while keeping application failures
application-owned. More runtime variants should only be added when the runtime
has real fallible states that should not be represented as no-ops.

### Declarative button activation

`PageSpec<MyApp>::button(Control::Save, Action::Save)` registers a
focus target and its activation action. `Control` also identifies custom
controls and named overlays. The runtime dispatches the focused button's action
through normal action layers and the application handler. Registration order
sets navigation order; `tui.is_focused(Control::Save)` queries identity.

An `on_navigation(NavigationAction::Activate, ...)` override runs first. A handled
outcome consumes activation; `continue_routing()` defers to the button action,
then built-in focus activation if the action also continues. Overlay and modal
focus cannot activate a background button.
