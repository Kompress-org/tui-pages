// examples/default/full/src/notes/page.rs
use tui_pages::prelude::*;

use super::logic;
use crate::app::{AppTypes, Action, AppState, Control};

pub fn page_spec(_state: &AppState) -> PageSpec<AppTypes> {
    // The item count rides along with the section, so the runtime can step
    // through the list on its own once it's entered.
    PageSpec::new()
        .focus(
            PageFocusBuilder::new()
                .section_with_items(logic::SECTION, logic::NOTES.len()),
        )
        .button(Control::BackHome, Action::GotoHome)
        .modes(vec![modes::GENERAL, modes::GLOBAL])
}

pub fn handle(
    action: Action,
    ctx: &ActionContext<AppTypes>,
    state: &mut AppState,
) -> ActionOutcome<AppTypes> {
    match action {
        Action::Activate => match &ctx.focus {
            Some(FocusTarget::SectionItem {
                section: logic::SECTION,
                item,
            }) => {
                logic::select(state, *item);
                ActionOutcome::effect(TuiEffect::RefreshPage)
            }
            _ => ActionOutcome::continue_routing(),
        },
        _ => ActionOutcome::continue_routing(),
    }
}
