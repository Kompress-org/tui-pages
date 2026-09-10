// examples/default/minimal_dialog/src/app.rs
// Demonstrates the built-in dialog system (feature = "tui").
//
// The runtime's modal payload type `M` is `DialogData<Purpose>`, so the focus
// manager stores the dialog content and tracks the active button. The handler
// only opens the dialog; the modal itself is driven in the event loop (main.rs)
// using the `dialog::*` helpers.

use tui_pages::prelude::*;
use tui_pages::theme::ThemeManager;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Main,
}

/// Application-owned "which dialog is this" payload. Opaque to the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    ConfirmDelete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Delete,
    Quit,
}

#[derive(Debug, Clone, Copy)]
pub enum Action {
    RequestDelete,
    Quit,
}

#[derive(Debug)]
pub struct AppState {
    pub items: Vec<String>,
    pub message: String,
    pub theme: ThemeManager,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            items: vec!["Apples".into(), "Bananas".into(), "Cherries".into()],
            message: "Highlight \"Delete an item\" and press Enter.".into(),
            theme: ThemeManager::default_search_paths("themes"),
        }
    }
}

// The dialog content (`DialogData<Purpose>`) is the runtime's modal payload `M`.
// Control identifies the page buttons; the modal keeps its own item indices.
pub type App = TuiApp<View, Action, AppState, Handler, Control, DialogData<Purpose>>;

pub struct Handler;

impl TuiActionHandler<View, Action, AppState, Control, DialogData<Purpose>> for Handler {
    type Error = std::convert::Infallible;
    type Layer = ();

    fn handle_action(
        &mut self,
        action: Action,
        _ctx: ActionContext<View, Control>,
        state: &mut AppState,
        _runtime: RuntimeContext<'_, Action, Control, DialogData<Purpose>>,
    ) -> Result<ActionOutcome<View, Control, DialogData<Purpose>>, Self::Error> {
        Ok(match action {
            Action::RequestDelete => {
                if let Some(first) = state.items.first() {
                    let dialog = DialogData::new(
                        "Delete an item?",
                        format!("Delete \"{first}\"?\nThis cannot be undone."),
                        ["Delete", "Cancel"],
                        Purpose::ConfirmDelete,
                    );
                    ActionOutcome::effect(TuiEffect::Focus(dialog.show_intent()))
                } else {
                    state.message = "No items left to delete.".into();
                    ActionOutcome::none()
                }
            }
            Action::Quit => ActionOutcome::effect(TuiEffect::Quit),
        })
    }
}

fn page_spec(_view: &View, _state: &AppState, _focus: Option<&FocusTarget<Control>>) -> PageSpec<Action, Control> {
    PageSpec::new()
        .button(Control::Delete, Action::RequestDelete)
        .button(Control::Quit, Action::Quit)
}

pub fn build() -> App {
    let mut app = TuiPages::builder(View::Main)
        .page_fn(page_spec)
        .handler(Handler)
        // Vim preset covers focus movement (tab/arrows/hjkl), activate (enter),
        // leave section (esc), and quit (ctrl+c). The "Delete" action is the
        // app-specific payload that opens the dialog on activate.
        .vim_defaults()
        .build();
    app.refresh_page(&AppState::default());
    app
}
