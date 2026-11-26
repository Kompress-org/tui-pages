// examples/default/full/src/app.rs
// The wiring layer. Shared types, the key bindings, and two routers that fan
// out to the per-page modules. No page logic lives here — each page owns that in
// its own folder (home/, notes/, help/).

use tui_pages::prelude::*;

use crate::{help, home, notes};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Control {
    CommandBar,
    OpenNotes,
    OpenHelp,
    BackHome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Home,
    Notes,
    Help,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Activate an item inside the Notes section.
    Activate,
    Quit,
    GotoHome,
    GotoNotes,
    GotoHelp,
    OpenPalette,
}

#[derive(Debug, Default)]
pub struct AppState {
    pub selected_note: Option<usize>,
    pub message: String,
    pub palette_open: bool,
    pub palette_input: String,
}

pub(crate) struct AppTypes;

impl TuiApplication for AppTypes {
    type PaneState = ();
    type View = View;
    type Action = Action;
    type Control = Control;
    type Modal = ();
    type Pages = PageFn<Self, AppState>;
    type Handler = Handler;
    type Hooks = NoCanvasHooks;
}

pub type App = TuiPages<AppTypes>;

pub struct Handler;

impl TuiActionHandler<AppTypes, AppState> for Handler {
    type Error = std::convert::Infallible;
    type Layer = ();

    fn handle_action(
        &mut self,
        action: Action,
        ctx: ActionContext<AppTypes>,
        state: &mut AppState,
        _runtime: RuntimeContext<'_, AppTypes>,
    ) -> Result<ActionOutcome<AppTypes>, Self::Error> {
        // Actions that mean the same thing everywhere are handled once; the
        // rest are routed to whatever page we're on.
        if let Some(outcome) = global_action(action, state) {
            return Ok(outcome);
        }

        Ok(match ctx.current_view {
            View::Home => home::handle(action, &ctx, state),
            View::Notes => notes::handle(action, &ctx, state),
            View::Help => help::handle(action, &ctx, state),
        })
    }
}

fn global_action(action: Action, state: &mut AppState) -> Option<ActionOutcome<AppTypes>> {
    let outcome = match action {
        Action::Activate => return None,
        Action::Quit => ActionOutcome::effect(TuiEffect::Quit),
        Action::GotoHome => ActionOutcome::effect(TuiEffect::Navigate(View::Home)),
        Action::GotoNotes => ActionOutcome::effect(TuiEffect::Navigate(View::Notes)),
        Action::GotoHelp => ActionOutcome::effect(TuiEffect::Navigate(View::Help)),
        Action::OpenPalette => {
            state.palette_open = true;
            state.palette_input.clear();
            ActionOutcome::effect(TuiEffect::Focus(FocusIntent::Open(FocusTarget::Overlay(
                Control::CommandBar,
            ))))
        }
    };
    Some(outcome)
}

fn page_spec(
    view: &View,
    state: &AppState,
    _focus: Option<&FocusTarget<Control>>,
) -> PageSpec<AppTypes> {
    match view {
        View::Home => home::page_spec(state),
        View::Notes => notes::page_spec(state),
        View::Help => help::page_spec(state),
    }
}

pub fn build() -> Result<App, tui_pages::NavigationPresetError> {
    let mut app = TuiPages::<AppTypes>::builder(View::Home, page_spec, Handler)
        .on_navigation(NavigationAction::Activate, Action::Activate)
        // Vim preset covers the standard navigation: focus movement (j/k/l/h,
        // arrows, tab), activate (enter), leave section (esc), quit (ctrl+c),
        // and the workspace operations (next/prev/close buffer, next/close
        // pane, vertical/horizontal split). Anything the preset doesn't cover
        // is bound explicitly below.
        .vim_defaults()?
        .vim_navigation_defaults()?
        // App-specific bindings: g h / g n / g ? switch views, : opens the
        // command palette. The preset has no notion of either, so they live
        // here.
        .bind(modes::GENERAL, "g h", Action::GotoHome)
        .bind(modes::GENERAL, "g n", Action::GotoNotes)
        .bind(modes::GENERAL, "g ?", Action::GotoHelp)
        .bind(modes::GENERAL, ":", Action::OpenPalette)
        .command("Go to Home", ["h", "home"], Action::GotoHome)
        .command("Go to Notes", ["n", "notes"], Action::GotoNotes)
        .command("Go to Help", ["?", "help"], Action::GotoHelp)
        .command("Quit", ["q", "quit"], Action::Quit)
        .build();

    app.refresh_page(&AppState::default());
    Ok(app)
}
