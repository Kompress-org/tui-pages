// examples/canvas/full/src/form/page.rs
use tui_pages::prelude::*;

use super::logic;
use crate::app::{Action, AppState, Overlay, Purpose, View};

pub fn page_spec(_state: &AppState) -> PageSpec<Overlay> {
    // Three canvas fields for the form (Name, Email, Role), then the three
    // buttons. The editor owns movement *between* its fields; focus collapses
    // the canvas targets into one stop and hands off at the boundary.
    PageSpec::new().focus(
        PageFocusBuilder::new()
            .canvas_fields(3)
            .button(0)
            .button(1)
            .button(2),
    )
}

pub fn handle(
    action: Action,
    ctx: &ActionContext<View, Overlay>,
    state: &mut AppState,
) -> ActionOutcome<View, Overlay, DialogData<Purpose>> {
    match action {
        Action::Nav(NavigationAction::Activate) => match ctx.focus {
            // Login: open a modal dialog previewing the data being posted.
            // `show_intent` turns the dialog into a focus effect; the focus
            // manager owns it until the event loop resolves it.
            Some(FocusTarget::Button(0)) => {
                ActionOutcome::effect(TuiEffect::Focus(logic::login_dialog(state).show_intent()))
            }
            Some(FocusTarget::Button(1)) => {
                ActionOutcome::effect(TuiEffect::Navigate(View::Editor))
            }
            Some(FocusTarget::Button(2)) => ActionOutcome::effect(TuiEffect::Navigate(View::Help)),
            _ => ActionOutcome::none(),
        },
        _ => ActionOutcome::none(),
    }
}
