// examples/canvas/minimal/src/bin/form_helix.rs
use anyhow::Result;
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Layout},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Frame, Terminal,
};
use tui_pages::{canvas, canvas::DataProvider, prelude::*};

struct FormData {
    fields: Vec<(&'static str, String)>,
}

impl Default for FormData {
    fn default() -> Self {
        Self {
            fields: vec![
                ("Name", String::new()),
                ("Email", String::new()),
                ("Message", String::new()),
            ],
        }
    }
}

impl canvas::DataProvider for FormData {
    fn field_count(&self) -> usize {
        self.fields.len()
    }

    fn field_name(&self, index: usize) -> &str {
        self.fields[index].0
    }

    fn field_value(&self, index: usize) -> &str {
        &self.fields[index].1
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        self.fields[index].1 = value;
    }
}

struct State {
    editor: canvas::FormEditor<FormData>,
}

impl Default for State {
    fn default() -> Self {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Form,
}

type Action = std::convert::Infallible;

pub(crate) struct AppTypes;

impl TuiApplication for AppTypes {
    type View = View;
    type Action = Action;
    type Control = ();
    type Modal = ();
    type Pages = PageFn<Self, State>;
    type Handler = ();
    type Hooks = CanvasHooks;
}

fn page_spec(_view: &View, state: &State, _focus: Option<&FocusTarget>) -> PageSpec<AppTypes> {
    PageSpec::new()
        .focus(PageFocusBuilder::new().canvas_fields(3))
        .canvas_editor(&state.editor)
}

fn build() -> TuiPages<AppTypes> {
    TuiPages::<AppTypes>::builder(View::Form, page_spec, ())
        .canvas_form_editor_with_preset(0, canvas::BuiltinCanvasKeybindingPreset::Helix)
        .helix_defaults()
        .build()
}

fn render(frame: &mut Frame, state: &State) {
    let chunks = Layout::vertical([Constraint::Min(5), Constraint::Length(3)]).split(frame.area());
    canvas::render_canvas_default(frame, chunks[0], &state.editor);

    let status = format!(
        "mode: {:?}  field: {}/{}  -  Helix form through tui-pages",
        state.editor.mode(),
        state.editor.current_field() + 1,
        state.editor.data_provider().field_count(),
    );
    frame.render_widget(
        Paragraph::new(Line::from(Span::raw(status)))
            .block(Block::default().borders(Borders::ALL).title("form_helix")),
        chunks[1],
    );
}

fn main() -> Result<()> {
    let _guard = tui_pages::terminal::enter()?;
    let mut terminal = Terminal::new(CrosstermBackend::new(std::io::stderr()))?;
    let mut tui = build();
    let mut state = State::default();
    tui.refresh_page(&state);

    loop {
        terminal.draw(|frame| render(frame, &state))?;

        if tui
            .handle_event(crossterm::event::read()?, &mut state)?
            .quit_requested
        {
            break;
        }
    }

    Ok(())
}
