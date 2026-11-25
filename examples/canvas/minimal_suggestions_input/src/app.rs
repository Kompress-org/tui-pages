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

pub(crate) struct AppTypes;

impl TuiApplication for AppTypes {
    type PaneState = ();
    type View = View;
    type Action = Action;
    type Control = Control;
    type Modal = ();
    type Pages = PageFn<Self, State>;
    type Handler = Handler;
    type Hooks = CanvasHooks;
}

pub struct Handler;

impl TuiActionHandler<AppTypes, State> for Handler {
    type Error = std::convert::Infallible;
    type Layer = ();

    fn handle_action(
        &mut self,
        action: Action,
        _ctx: ActionContext<AppTypes>,
        state: &mut State,
        _runtime: RuntimeContext<'_, AppTypes>,
    ) -> Result<ActionOutcome<AppTypes>, Self::Error> {
        Ok(match action {
            Action::Clear => {
                clear_input(state);
                ActionOutcome::none()
            }
            Action::Quit => ActionOutcome::effect(TuiEffect::Quit),
        })
    }
}

fn page_spec(
    _view: &View,
    _state: &State,
    _focus: Option<&FocusTarget<Control>>,
) -> PageSpec<AppTypes> {
    PageSpec::new()
        .focus(PageFocusBuilder::new().target(FocusTarget::Component(crate::EDITOR_ID)))
        .button(Control::Clear, Action::Clear)
        .button(Control::Quit, Action::Quit)
}

pub fn build() -> Result<TuiPages<AppTypes>, tui_pages::NavigationPresetError> {
    Ok(TuiPages::<AppTypes>::builder(View::Input, page_spec, Handler)
        // Attach the text input widget - it handles enter/edit/exit and the
        // inline suggestion suffix internally.
        .canvas_textinput_widget(crate::EDITOR_ID)
        // Vim preset covers the focus line: j/k/h/l on the un-entered input
        // (a single stop) and stepping through the buttons, Tab/Backtab,
        // Enter to activate, Ctrl-C to quit.
        .vim_defaults()?
        .build())
}
