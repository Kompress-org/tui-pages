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
                clear_form(state);
                ActionOutcome::none()
            }
            Action::Quit => ActionOutcome::effect(TuiEffect::Quit),
        })
    }
}

fn page_spec(
    _view: &View,
    state: &State,
    _focus: Option<&FocusTarget<Control>>,
) -> PageSpec<AppTypes> {
    PageSpec::new()
        .focus(PageFocusBuilder::new().target(tui_pages::FocusTarget::Component(crate::EDITOR_ID)))
        .button(Control::Clear, Action::Clear)
        .button(Control::Quit, Action::Quit)
        .canvas_editor(&state.editor)
}

pub fn build() -> Result<TuiPages<AppTypes>, tui_pages::NavigationPresetError> {
    Ok(TuiPages::<AppTypes>::builder(View::Form, page_spec, Handler)
        // Attach the form editor - it handles canvas actions internally
        // so they never reach our Action type.
        .canvas_form_editor(crate::EDITOR_ID)
        // Vim preset covers the flat focus line (field 0, field 1, Clear, Quit):
        // j/k/h/l plus Tab/Backtab on the page, Enter to activate, Ctrl-C to quit.
        // Inside the form editor, j/k move between fields and the editor hands
        // off at the field boundary — the form editor's own pipeline swallows
        // those keys before they reach our Action type.
        .vim_defaults()?
        .build())
}
