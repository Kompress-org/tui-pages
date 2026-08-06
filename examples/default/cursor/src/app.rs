// examples/default/cursor/src/app.rs
use tui_pages::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Home,
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Nav(NavigationAction),
}

impl From<NavigationAction> for Action {
    fn from(value: NavigationAction) -> Self {
        Self::Nav(value)
    }
}

pub type App = TuiApp<View, Action, (), Handler>;

pub struct Handler;

impl TuiActionHandler<View, Action, ()> for Handler {
    type Error = std::convert::Infallible;
    type Layer = ();

    fn handle_action(
        &mut self,
        action: Action,
        ctx: ActionContext<View>,
        _state: &mut (),
        _runtime: RuntimeContext<'_, Action>,
    ) -> Result<ActionOutcome<View>, Self::Error> {
        Ok(match action {
            Action::Nav(NavigationAction::Activate) => match ctx.focus {
                Some(FocusTarget::Button(0)) => {
                    let next = match ctx.current_view {
                        View::Home => View::About,
                        View::About => View::Home,
                    };
                    ActionOutcome::effect(TuiEffect::Navigate(next))
                }
                Some(FocusTarget::Button(1)) => ActionOutcome::effect(TuiEffect::Quit),
                _ => ActionOutcome::none(),
            },
            Action::Nav(nav) => ActionOutcome::effect(nav.to_effect()),
        })
    }
}

fn page_spec(_view: &View, _state: &(), _focus: Option<&FocusTarget>) -> PageSpec {
    PageSpec::new().focus(PageFocusBuilder::new().button(0).button(1))
}

pub fn build() -> App {
    let mut app = TuiPages::builder(View::Home)
        .page_fn(page_spec)
        .handler(Handler)
        .vim_defaults()
        .build();
    app.refresh_page(&());
    app
}
