// examples/default/full/src/help/page.rs
use tui_pages::prelude::*;

use crate::app::{Action, AppState, AppTypes};

// Help has nothing to focus and no actions of its own — it only declares the
// modes its keys live in.
pub fn page_spec(_state: &AppState) -> PageSpec<AppTypes> {
    PageSpec::new().modes(vec![modes::GENERAL, modes::GLOBAL])
}

pub fn handle(
    _action: Action,
    _ctx: &ActionContext<AppTypes>,
    _state: &mut AppState,
) -> ActionOutcome<AppTypes> {
    ActionOutcome::none()
}
