// examples/canvas/full/src/editor/page.rs
use tui_pages::prelude::*;

use super::logic;
use crate::app::{Action, AppState, Control, Purpose, View};

pub fn page_spec(_state: &AppState) -> PageSpec<Action, Control> {
    PageSpec::new()
        .focus(PageFocusBuilder::new().canvas_field(0))
        .button(Control::ClearEditor, Action::ClearEditor)
        .button(Control::BackToForm, Action::GotoForm)
}

pub fn handle(
    action: Action,
    _ctx: &ActionContext<View, Control>,
    state: &mut AppState,
) -> ActionOutcome<View, Control, DialogData<Purpose>> {
    match action {
        Action::ClearEditor => {
            logic::clear_textarea(state);
            ActionOutcome::none()
        }
        _ => ActionOutcome::continue_routing(),
    }
}
