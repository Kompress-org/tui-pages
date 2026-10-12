// examples/canvas/full/src/form/page.rs
use tui_pages::prelude::*;

use super::logic;
use crate::app::{Action, AppState, AppTypes, Control};

pub fn page_spec(_state: &AppState) -> PageSpec<AppTypes> {
    // The editor owns movement between its fields; buttons are page controls.
    PageSpec::new()
        .focus(
            PageFocusBuilder::new()
                .target(tui_pages::FocusTarget::Component(crate::app::FORM_EDITOR)),
        )
        .button(Control::Login, Action::Login)
        .button(Control::OpenEditor, Action::GotoEditor)
        .button(Control::OpenHelp, Action::GotoHelp)
}

pub fn handle(
    action: Action,
    _ctx: &ActionContext<AppTypes>,
    state: &mut AppState,
) -> ActionOutcome<AppTypes> {
    match action {
        Action::Login => {
            ActionOutcome::effect(TuiEffect::Focus(logic::login_dialog(state).show_intent()))
        }
        _ => ActionOutcome::continue_routing(),
    }
}
