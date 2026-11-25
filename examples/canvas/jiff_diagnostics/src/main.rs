// examples/canvas/jiff_diagnostics/src/main.rs
use anyhow::Result;
use ratatui::{backend::CrosstermBackend, Terminal};
use tui_pages::{canvas, canvas::DataProvider, prelude::*, ThemeManager};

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
    theme: ThemeManager,
}

impl State {
    fn new() -> Result<Self> {
        let theme_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("themes");
        Ok(Self {
            editor: canvas::FormEditor::new(FormData::default()),
            theme: ThemeManager::default_search_paths(theme_dir).loaded("catppuccin_macchiato")?,
        })
    }
}

impl canvas::CanvasWidgetState for State {
    fn canvas_form_editor_ref(
        &self,
        id: tui_pages::ComponentId,
    ) -> Option<&dyn canvas::CanvasFormEditorHost> {
        (id == EDITOR_ID).then_some(&self.editor as &dyn canvas::CanvasFormEditorHost)
    }

    fn canvas_form_editor(
        &mut self,
        id: tui_pages::ComponentId,
    ) -> Option<&mut dyn canvas::CanvasFormEditorHost> {
        (id == EDITOR_ID).then_some(&mut self.editor)
    }
}

pub(crate) struct AppTypes;

impl TuiApplication for AppTypes {
    type PaneState = ();
    type View = ();
    type Action = std::convert::Infallible;
    type Control = ();
    type Modal = ();
    type Pages = PageFn<Self, State>;
    type Handler = ();
    type Hooks = CanvasHooks;
}

fn page_spec(_view: &(), state: &State, _focus: Option<&FocusTarget>) -> PageSpec<AppTypes> {
    PageSpec::new()
        .focus(PageFocusBuilder::new().target(tui_pages::FocusTarget::Component(EDITOR_ID)))
        .canvas_editor(&state.editor)
}

fn build() -> Result<TuiPages<AppTypes>, tui_pages::NavigationPresetError> {
    Ok(TuiPages::<AppTypes>::builder((), page_spec, ())
        .canvas_form_editor_with_preset(EDITOR_ID, canvas::BuiltinCanvasKeybindingPreset::Helix)
        .helix_defaults()?
        .build())
}

fn main() -> Result<()> {
    let _guard = tui_pages::terminal::enter()?;
    let mut terminal = Terminal::new(CrosstermBackend::new(std::io::stderr()))?;
    let mut tui = build()?;
    let mut state = State::new()?;
    tui.refresh_page(&state);

    loop {
        terminal.draw(|frame| {
            canvas::render_canvas(frame, frame.area(), &state.editor, state.theme.styles());
        })?;

        if tui
            .handle_event(crossterm::event::read()?, &mut state)?
            .quit_requested
        {
            break;
        }
    }

    Ok(())
}

const EDITOR_ID: tui_pages::ComponentId = tui_pages::ComponentId(0);
