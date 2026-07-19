use anyhow::Result;
use ratatui::{Terminal, backend::CrosstermBackend};
use tui_pages::{ThemeManager, canvas, canvas::DataProvider, prelude::*};

struct PhoneField {
    name: &'static str,
    value: String,
    semantic: canvas::PhoneNumberField,
}

struct FormData {
    fields: Vec<PhoneField>,
}

impl Default for FormData {
    fn default() -> Self {
        use canvas::{PhoneNumberCountry as Country, PhoneNumberDisplayMode as DisplayMode};

        Self {
            fields: vec![
                PhoneField {
                    name: "International (country code required)",
                    value: String::new(),
                    semantic: canvas::PhoneNumberField::international(),
                },
                PhoneField {
                    name: "Slovakia (international display)",
                    value: String::new(),
                    semantic: canvas::PhoneNumberField::with_default_country(Country::SK),
                },
                PhoneField {
                    name: "Slovakia (national display)",
                    value: String::new(),
                    semantic: canvas::PhoneNumberField::with_default_country(Country::SK)
                        .display_mode(DisplayMode::National),
                },
                PhoneField {
                    name: "United States (international display)",
                    value: String::new(),
                    semantic: canvas::PhoneNumberField::with_default_country(Country::US),
                },
                PhoneField {
                    name: "United Kingdom (E.164 display)",
                    value: String::new(),
                    semantic: canvas::PhoneNumberField::with_default_country(Country::GB)
                        .display_mode(DisplayMode::E164),
                },
                PhoneField {
                    name: "France (RFC 3966 display)",
                    value: String::new(),
                    semantic: canvas::PhoneNumberField::with_default_country(Country::FR)
                        .display_mode(DisplayMode::Rfc3966),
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
        Some(&self.fields[index].semantic)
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
        .focus(PageFocusBuilder::new().canvas_fields(6))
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
