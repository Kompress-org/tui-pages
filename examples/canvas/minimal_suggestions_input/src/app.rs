// examples/canvas/minimal_suggestions_input/src/app.rs
//! Everything that talks to `tui-pages`.
//!
//! A single-line `TextInput` is registered as a canvas widget. As you type, the
//! runtime asks the app for an inline completion suffix
//! (`canvas_textinput_suggestion_suffix`) and renders it as ghost text; `Tab`
//! accepts it. The widget builder handles enter/edit/exit flow internally.

use crate::{clear_input, State};
use tui_pages::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Input,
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
                clear_input(state);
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
    TuiPages::builder(View::Input)
        .page_fn(page_spec)
        .handler(Handler)
        // Attach the text input widget - it handles enter/edit/exit and the
        // inline suggestion suffix internally.
        .canvas_textinput_widget(0)
        // Vim preset covers the focus line: j/k/h/l on the un-entered input
        // (a single stop) and stepping through the buttons, Tab/Backtab,
        // Enter to activate, Ctrl-C to quit.
        .vim_defaults()
        .build()
}
