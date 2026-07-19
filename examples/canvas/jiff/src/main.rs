use anyhow::Result;
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Layout},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Frame, Terminal,
};
use tui_pages::{canvas, canvas::DataProvider, prelude::*};

struct TemporalField {
    name: &'static str,
    value: String,
    kind: canvas::JiffFieldType,
}

struct FormData {
    fields: Vec<TemporalField>,
}

impl Default for FormData {
    fn default() -> Self {
        Self {
            fields: vec![
                TemporalField {
                    name: "Date",
                    value: "2026-07-19".to_string(),
                    kind: canvas::JiffFieldType::Date,
                },
                TemporalField {
                    name: "Time (milliseconds)",
                    value: "14:30:45.123".to_string(),
                    kind: canvas::JiffFieldType::Time { precision: 3 },
                },
                TemporalField {
                    name: "Raw datetime",
                    value: "2026-07-19 14:30:45.123456".to_string(),
                    kind: canvas::JiffFieldType::RawDateTime { precision: 6 },
                },
                TemporalField {
                    name: "User datetime",
                    value: "2026-07-19T14:30:45+02:00[Europe/Bratislava]".to_string(),
                    kind: canvas::JiffFieldType::UserDateTime { precision: 0 },
                },
                TemporalField {
                    name: "Instant (local input)",
                    value: "2026-07-19T14:30:45+02:00[Europe/Bratislava]".to_string(),
                    kind: canvas::JiffFieldType::Instant { precision: 0 },
                },
            ],
        }
    }
}

impl DataProvider for FormData {
    fn field_count(&self) -> usize {
        self.fields.len()
    }

    fn field_name(&self, index: usize) -> &str {
        self.fields[index].name
    }

    fn field_value(&self, index: usize) -> &str {
        &self.fields[index].value
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        self.fields[index].value = value;
    }

    fn jiff_field_type(&self, index: usize) -> Option<canvas::JiffFieldType> {
        Some(self.fields[index].kind)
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

#[derive(Debug, Clone, PartialEq, Eq)]
enum Action {
    Nav(NavigationAction),
}

impl From<NavigationAction> for Action {
    fn from(value: NavigationAction) -> Self {
        Self::Nav(value)
    }
}

struct Handler;

impl TuiActionHandler<View, Action, State> for Handler {
    type Error = std::convert::Infallible;

    fn handle_action(
        &mut self,
        action: Action,
        _ctx: ActionContext<View>,
        _state: &mut State,
        _runtime: RuntimeContext<'_, Action>,
    ) -> Result<ActionOutcome<View>, Self::Error> {
        Ok(match action {
            Action::Nav(nav) => ActionOutcome::effect(nav.to_effect()),
        })
    }
}

fn page_spec(_view: &View, state: &State, _focus: Option<&FocusTarget>) -> PageSpec {
    PageSpec::new()
        .focus(PageFocusBuilder::new().canvas_fields(5))
        .canvas_editor(&state.editor)
}

fn build() -> TuiApp<View, Action, State, Handler, (), (), CanvasHooks> {
    TuiPages::builder(View::Form)
        .page_fn(page_spec)
        .handler(Handler)
        .canvas_form_editor_with_preset(0, canvas::BuiltinCanvasKeybindingPreset::Vim)
        .vim_defaults()
        .build()
}

fn render(frame: &mut Frame, state: &State) {
    let rows = Layout::vertical([Constraint::Min(12), Constraint::Length(4)]).split(frame.area());
    canvas::render_canvas_default(frame, rows[0], &state.editor);

    let error = state.editor.current_jiff_error().unwrap_or("none");
    let status = vec![
        Line::from(Span::raw(format!(
            "mode: {:?}  field: {}/5  error: {error}",
            state.editor.mode(),
            state.editor.current_field() + 1,
        ))),
        Line::from(Span::raw(
            "i: edit  digits: replace slots  h/l: move  Esc: finish/cancel  Ctrl-C: quit",
        )),
    ];
    frame.render_widget(
        Paragraph::new(status).block(Block::default().borders(Borders::ALL).title("Jiff status")),
        rows[1],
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
