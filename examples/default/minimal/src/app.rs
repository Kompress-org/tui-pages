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

pub type App = TuiApp<View, Action, (), Handler, Control>;

pub struct Handler;

impl TuiActionHandler<View, Action, (), Control> for Handler {
    type Error = std::convert::Infallible;
    type Layer = ();

    fn handle_action(
        &mut self,
        action: Action,
        _ctx: ActionContext<View, Control>,
        _state: &mut (),
        _runtime: RuntimeContext<'_, Action, Control>,
    ) -> Result<ActionOutcome<View, Control>, Self::Error> {
        Ok(match action {
            Action::GoTo(view) => ActionOutcome::effect(TuiEffect::Navigate(view)),
            Action::Quit => ActionOutcome::effect(TuiEffect::Quit),
        })
    }
}

fn page_spec(view: &View, _state: &(), _focus: Option<&FocusTarget<Control>>) -> PageSpec<Action, Control> {
    let destination = match view {
        View::Home => View::About,
        View::About => View::Home,
    };
    PageSpec::new()
        .button(Control::Primary, Action::GoTo(destination))
        .button(Control::Quit, Action::Quit)
}

pub fn build() -> App {
    let mut app = TuiPages::builder(View::Home)
        .page_fn(page_spec)
        .handler(Handler)
        // Vim preset covers the full surface: focus movement (tab/arrows/hjkl),
        // activate (enter), leave section (esc), and quit (ctrl+c).
        .vim_defaults()
        .build();
    app.refresh_page(&());
    app
}
