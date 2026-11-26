// examples/default/buffers/src/app.rs
// Demonstrates the buffer / pane API of `tui-pages`.
//
// Everything here talks to the library; ui.rs only *reads* the resulting
// `BufferState`. The buffer model has two layers:
//
//   * the **buffer history** — the list of open views you cycle through, and
//   * the **workspace** — how the active area is split into panes.
//
// The handler never touches `BufferState` directly: it returns `TuiEffect`s
// (Navigate / NextBuffer / SplitPane / …) and the runtime applies them to
// `tui.buffer`. That is the whole point — you describe intent, the runtime
// owns the buffer state machine.

use tui_pages::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Editor,
    Terminal,
    Docs,
}

impl View {
    pub fn name(self) -> &'static str {
        match self {
            View::Editor => "Editor",
            View::Terminal => "Terminal",
            View::Docs => "Docs",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Open(View),
}

pub(crate) struct AppTypes;

impl TuiApplication for AppTypes {
    type PaneState = ();
    type View = View;
    type Action = Action;
    type Control = ();
    type Modal = ();
    type Pages = PageFn<Self, ()>;
    type Handler = Handler;
    type Hooks = NoCanvasHooks;
}

pub type App = TuiPages<AppTypes>;

pub struct Handler;

impl TuiActionHandler<AppTypes, ()> for Handler {
    type Error = std::convert::Infallible;
    type Layer = ();

    fn handle_action(
        &mut self,
        action: Action,
        _ctx: ActionContext<AppTypes>,
        _state: &mut (),
        _runtime: RuntimeContext<'_, AppTypes>,
    ) -> Result<ActionOutcome<AppTypes>, Self::Error> {
        let effect = match action {
            Action::Open(view) => TuiEffect::Navigate(view),
        };
        Ok(ActionOutcome::effect(effect))
    }
}

// This example is about buffers, not focus, so the page declares no focus
// targets — just the modes its key bindings live in.
fn page_spec(_view: &View, _state: &(), _focus: Option<&FocusTarget>) -> PageSpec<AppTypes> {
    PageSpec::new().modes(vec![modes::GENERAL, modes::GLOBAL])
}

pub fn build() -> Result<App, tui_pages::NavigationPresetError> {
    let mut app = TuiPages::<AppTypes>::builder(View::Editor, page_spec, Handler)
        // Buffer and pane cycling honor the wrap policy too: with Wrap, NextBuffer
        // off the last buffer returns to the first (try it at the ends).
        .focus_wrap(FocusWrap::Wrap)
        // Vim preset covers the standard navigation: next/prev/close buffer
        // (]/[/x), next/prev/close pane (ctrl+n/ctrl+p/ctrl+w), vertical and
        // horizontal splits (ctrl+s/ctrl+d), and quit (ctrl+c). The 1/2/3
        // shortcuts to open a specific view are app-specific and stay below.
        .vim_defaults()?
        .vim_navigation_defaults()?
        .bind(modes::GENERAL, "1", Action::Open(View::Editor))
        .bind(modes::GENERAL, "2", Action::Open(View::Terminal))
        .bind(modes::GENERAL, "3", Action::Open(View::Docs))
        .build();
    app.refresh_page(&());
    Ok(app)
}
