// examples/default/full/src/home/page.rs
use tui_pages::prelude::*;

use crate::app::{AppTypes, Action, AppState, Control};

pub fn page_spec(_state: &AppState) -> PageSpec<AppTypes> {
    PageSpec::new()
        .button(Control::OpenNotes, Action::GotoNotes)
        .button(Control::OpenHelp, Action::GotoHelp)
        .modes(vec![modes::GENERAL, modes::GLOBAL])
}

pub fn handle(
    _action: Action,
    _ctx: &ActionContext<AppTypes>,
    _state: &mut AppState,
) -> ActionOutcome<AppTypes> {
    ActionOutcome::continue_routing()
}
