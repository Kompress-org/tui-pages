// examples/default/full/src/home/page.rs
use tui_pages::prelude::*;

use crate::app::{Action, AppState, Control, View};

pub fn page_spec(_state: &AppState) -> PageSpec<Action, Control> {
    PageSpec::new()
        .button(Control::OpenNotes, Action::GotoNotes)
        .button(Control::OpenHelp, Action::GotoHelp)
        .modes(vec![modes::GENERAL, modes::GLOBAL])
}

pub fn handle(
    _action: Action,
    _ctx: &ActionContext<View, Control>,
    _state: &mut AppState,
) -> ActionOutcome<View, Control> {
    ActionOutcome::continue_routing()
}
