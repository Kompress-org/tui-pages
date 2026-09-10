// examples/canvas/minimal/src/app.rs
//! Everything that talks to `tui-pages`

use crate::{clear_form, State};
use tui_pages::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Form,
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
                clear_form(state);
                ActionOutcome::none()
            }
            Action::Quit => ActionOutcome::effect(TuiEffect::Quit),
        })
    }
}

fn page_spec(_view: &View, state: &State, _focus: Option<&FocusTarget<Control>>) -> PageSpec<Action, Control> {
    PageSpec::new()
        .focus(PageFocusBuilder::new().canvas_fields(2))
        .button(Control::Clear, Action::Clear)
        .button(Control::Quit, Action::Quit)
        .canvas_editor(&state.editor)
}

pub fn build() -> TuiApp<View, Action, State, Handler, Control, (), CanvasHooks> {
    TuiPages::builder(View::Form)
        .page_fn(page_spec)
        .handler(Handler)
        // Attach the form editor - it handles canvas actions internally
        // so they never reach our Action type.
        .canvas_form_editor(0)
        // Vim preset covers the flat focus line (field 0, field 1, Clear, Quit):
        // j/k/h/l plus Tab/Backtab on the page, Enter to activate, Ctrl-C to quit.
        // Inside the form editor, j/k move between fields and the editor hands
        // off at the field boundary — the form editor's own pipeline swallows
        // those keys before they reach our Action type.
        .vim_defaults()
        .build()
}
