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
                    value: String::new(),
                    kind: canvas::JiffFieldType::Date,
                },
                TemporalField {
                    name: "Time (milliseconds)",
                    value: String::new(),
                    kind: canvas::JiffFieldType::Time { precision: 3 },
                },
                TemporalField {
                    name: "Raw datetime",
                    value: String::new(),
                    kind: canvas::JiffFieldType::RawDateTime { precision: 6 },
                },
                TemporalField {
                    name: "User datetime",
                    value: String::new(),
                    kind: canvas::JiffFieldType::UserDateTime { precision: 0 },
                },
                TemporalField {
                    name: "Instant (local input)",
                    value: String::new(),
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

    fn field_semantic(&self, index: usize) -> Option<&dyn canvas::FieldSemantic> {
        Some(&self.fields[index].kind)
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
        .canvas_form_editor_with_preset(0, canvas::BuiltinCanvasKeybindingPreset::Helix)
        .helix_defaults()
        .build()
}

fn render(frame: &mut Frame, state: &State) {
    let rows = Layout::vertical([Constraint::Min(14), Constraint::Length(4)]).split(frame.area());
    canvas::render_canvas_default(frame, rows[0], &state.editor);

    let status = vec![
        Line::from(Span::raw(format!(
            "mode: {:?}  field: {}/5",
            state.editor.mode(),
            state.editor.current_field() + 1,
        ))),
        Line::from(Span::raw(
            "Try abc!20260231extra then Esc: independent errors stack below the field",
        )),
    ];
    frame.render_widget(
        Paragraph::new(status).block(
            Block::default()
                .borders(Borders::ALL)
                .title("Jiff validation diagnostics"),
        ),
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
