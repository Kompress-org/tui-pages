// examples/canvas/full/src/editor/page.rs
use tui_pages::prelude::*;

use super::logic;
use crate::app::{AppTypes, Action, AppState, Control};

pub fn page_spec(_state: &AppState) -> PageSpec<AppTypes> {
    PageSpec::new()
        .focus(PageFocusBuilder::new().canvas_field(0))
        .button(Control::ClearEditor, Action::ClearEditor)
        .button(Control::BackToForm, Action::GotoForm)
}

pub fn handle(
    action: Action,
    _ctx: &ActionContext<AppTypes>,
    state: &mut AppState,
) -> ActionOutcome<AppTypes> {
    match action {
        Action::ClearEditor => {
            logic::clear_textarea(state);
            ActionOutcome::none()
        }
        _ => ActionOutcome::continue_routing(),
    }
}
