// examples/canvas/email_address_diagnostics/src/main.rs
use anyhow::Result;
use ratatui::{Terminal, backend::CrosstermBackend};
use tui_pages::{canvas, canvas::DataProvider, prelude::*};

struct FormData {
    email_address: String,
    semantic: canvas::EmailAddressField,
}

impl Default for FormData {
    fn default() -> Self {
        Self {
            email_address: String::new(),
            semantic: canvas::EmailAddressField::new(),
        }
    }
}

impl DataProvider for FormData {
    fn field_count(&self) -> usize {
        1
    }

    fn field_name(&self, _index: usize) -> &str {
        "Email address"
    }

    fn field_value(&self, _index: usize) -> &str {
        &self.email_address
    }

    fn set_field_value(&mut self, _index: usize, value: String) {
        self.email_address = value;
    }

    fn field_semantic(&self, _index: usize) -> Option<&dyn canvas::FieldSemantic> {
        Some(&self.semantic)
    }
}

struct State {
    editor: canvas::FormEditor<FormData>,
}

impl State {
    fn new() -> Self {
        Self {
            editor: canvas::FormEditor::new(FormData::default()),
        }
    }
}

impl canvas::CanvasWidgetState for State {
    fn canvas_form_editor_ref(&self, id: usize) -> Option<&dyn canvas::CanvasFormEditorHost> {
        (id == 0).then_some(&self.editor as &dyn canvas::CanvasFormEditorHost)
    }

    fn canvas_form_editor(&mut self, id: usize) -> Option<&mut dyn canvas::CanvasFormEditorHost> {
        (id == 0).then_some(&mut self.editor)
    }
}

struct Handler;

impl TuiActionHandler<(), NavigationAction, State> for Handler {
    type Error = std::convert::Infallible;
    type Layer = ();

    fn handle_action(
        &mut self,
        action: NavigationAction,
        _ctx: ActionContext<()>,
        _state: &mut State,
        _runtime: RuntimeContext<'_, NavigationAction>,
    ) -> Result<ActionOutcome<()>, Self::Error> {
        Ok(ActionOutcome::effect(action.to_effect()))
    }
}

fn page_spec(_view: &(), state: &State, _focus: Option<&FocusTarget>) -> PageSpec {
    PageSpec::new()
        .focus(PageFocusBuilder::new().canvas_form_editor())
        .canvas_editor(&state.editor)
}

fn build() -> TuiApp<(), NavigationAction, State, Handler, (), (), CanvasHooks> {
    TuiPages::builder(())
        .page_fn(page_spec)
        .handler(Handler)
        .canvas_form_editor_with_preset(0, canvas::BuiltinCanvasKeybindingPreset::Helix)
        .helix_defaults()
        .build()
}

fn main() -> Result<()> {
    let _guard = tui_pages::terminal::enter()?;
    let mut terminal = Terminal::new(CrosstermBackend::new(std::io::stderr()))?;
    let mut tui = build();
    let mut state = State::new();
    tui.refresh_page(&state);

    loop {
        terminal.draw(|frame| {
            canvas::render_canvas_default(frame, frame.area(), &state.editor);
        })?;

        let output = tui.handle_event(crossterm::event::read()?, &mut state)?;
        tui.refresh_page(&state);

        if output.quit_requested {
            break;
        }
    }

    Ok(())
}
