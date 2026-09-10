// examples/canvas/textarea/src/app.rs
//! Everything that talks to `tui-pages`
//!
//! The textarea is a single top-level focus stop. By default `j`/`k` treat it
//! as one stop and step straight to the buttons; you press Enter to *enter* it,
//! and only then do the modal `nor`/`ins` keys move the cursor line-by-line.
//! `Esc` in NORMAL leaves it again.
//!
//! The `canvas_textarea_widget` builder handles enter/edit/exit flow internally.
//! INSERT mode typing is handled in `main.rs` by the textarea's own editor.

use crate::{clear_textarea, State};
use tui_pages::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Editor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Clear,
    Quit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Clear,
    Quit,
}

pub struct Handler;

impl TuiActionHandler<View, Action, State, Control> for Handler {
    type Error = std::convert::Infallible;
    type Layer = ();

    fn handle_action(
        &mut self,
        action: Action,
        _ctx: ActionContext<View, Control>,
        state: &mut State,
        _runtime: RuntimeContext<'_, Action, Control>,
    ) -> Result<ActionOutcome<View, Control>, Self::Error> {
        Ok(match action {
            Action::Clear => {
                clear_textarea(state);
                ActionOutcome::none()
            }
            Action::Quit => ActionOutcome::effect(TuiEffect::Quit),
        })
    }
}

fn page_spec(_view: &View, _state: &State, _focus: Option<&FocusTarget<Control>>) -> PageSpec<Action, Control> {
    PageSpec::new()
        .focus(PageFocusBuilder::new().canvas_field(0))
        .button(Control::Clear, Action::Clear)
        .button(Control::Quit, Action::Quit)
}

pub fn build() -> TuiApp<View, Action, State, Handler, Control, (), CanvasHooks> {
    TuiPages::builder(View::Editor)
        .page_fn(page_spec)
        .handler(Handler)
        // Attach the textarea widget - it handles enter/edit/exit flow internally.
        // Canvas actions (i/a for modes, j/k/h/l for movement) are handled by
        // the builder and never reach our Action type.
        .canvas_textarea_widget(0)
        // Vim preset covers button navigation and the un-entered textarea as a
        // single focus stop: j/k/h/l + Tab/Backtab, Enter to activate, Ctrl-C
        // to quit. The widget builder turns j/k into a canvas-boundary exit.
        .vim_defaults()
        .build()
}
