// examples/canvas/full/src/form/page.rs
use tui_pages::prelude::*;

use super::logic;
use crate::app::{Action, AppState, Control, Purpose, View};

pub fn page_spec(_state: &AppState) -> PageSpec<Action, Control> {
    // The editor owns movement between its fields; buttons are page controls.
    PageSpec::new()
        .focus(PageFocusBuilder::new().canvas_fields(3))
        .button(Control::Login, Action::Login)
        .button(Control::OpenEditor, Action::GotoEditor)
        .button(Control::OpenHelp, Action::GotoHelp)
}

pub fn handle(
    action: Action,
    _ctx: &ActionContext<View, Control>,
    state: &mut AppState,
) -> ActionOutcome<View, Control, DialogData<Purpose>> {
    match action {
        Action::Login => {
            ActionOutcome::effect(TuiEffect::Focus(logic::login_dialog(state).show_intent()))
        }
        _ => ActionOutcome::continue_routing(),
    }
}
