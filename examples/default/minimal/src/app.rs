// examples/default/minimal/src/app.rs
// Everything in this file talks to `tui-pages`. The UI layer (ui.rs) does not.

use tui_pages::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Home,
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Primary,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    GoTo(View),
    Quit,
}

pub(crate) struct AppTypes;

impl TuiApplication for AppTypes {
    type PaneState = ();
    type View = View;
    type Action = Action;
    type Control = Control;
    type Modal = ();
    type Pages = PageFn<Self, ()>;
    type Handler = Handler;
    type Hooks = NoCanvasHooks;
}

pub type App = TuiPages<AppTypes>;

pub struct Handler;

impl TuiActionHandler<AppTypes, ()> for Handler {
    type Error = std::convert::Infallible;
    type Layer = ();

    fn handle_action(
        &mut self,
        action: Action,
        _ctx: ActionContext<AppTypes>,
        _state: &mut (),
        _runtime: RuntimeContext<'_, AppTypes>,
    ) -> Result<ActionOutcome<AppTypes>, Self::Error> {
        Ok(match action {
            Action::GoTo(view) => ActionOutcome::effect(TuiEffect::Navigate(view)),
            Action::Quit => ActionOutcome::effect(TuiEffect::Quit),
        })
    }
}

fn page_spec(
    view: &View,
    _state: &(),
    _focus: Option<&FocusTarget<Control>>,
) -> PageSpec<AppTypes> {
    let destination = match view {
        View::Home => View::About,
        View::About => View::Home,
    };
    PageSpec::new()
        .button(Control::Primary, Action::GoTo(destination))
        .button(Control::Quit, Action::Quit)
}

pub fn build() -> Result<App, tui_pages::NavigationPresetError> {
    let mut app = TuiPages::<AppTypes>::builder(View::Home, page_spec, Handler)
        // Vim preset covers the full surface: focus movement (tab/arrows/hjkl),
        // activate (enter), leave section (esc), and quit (ctrl+c).
        .vim_defaults()?
        .build();
    app.refresh_page(&());
    Ok(app)
}
