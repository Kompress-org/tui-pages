// examples/canvas/phone_number_diagnostics/src/main.rs
use anyhow::Result;
use ratatui::{Terminal, backend::CrosstermBackend};
use tui_pages::{ThemeManager, canvas, canvas::DataProvider, prelude::*};

struct PhoneField {
    name: &'static str,
    value: String,
    semantic: canvas::PhoneNumberField,
}

struct FormData {
    group: canvas::PhoneNumberFieldGroup,
    number: String,
    extension: String,
    fields: Vec<PhoneField>,
}

impl Default for FormData {
    fn default() -> Self {
        use canvas::{PhoneNumberCountry as Country, PhoneNumberDisplayMode as DisplayMode};

        Self {
            group: canvas::PhoneNumberFieldGroup::new(
                canvas::PhoneNumberField::with_default_country(Country::SK),
            ),
            number: String::new(),
            extension: String::new(),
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

impl FormData {
    const FIELD_COUNT: usize = 8;
    const NUMBER_INDEX: usize = 3;
    const EXTENSION_INDEX: usize = 4;

    fn static_field_index(&self, index: usize) -> Option<usize> {
        match index {
            0..=2 => Some(index),
            5..=7 => Some(index - 2),
            _ => None,
        }
    }
}

impl DataProvider for FormData {
    fn field_count(&self) -> usize {
        Self::FIELD_COUNT
    }

    fn field_name(&self, index: usize) -> &str {
        match index {
            Self::NUMBER_INDEX => {
                "Slovakia default (international, with extension)"
            }
            Self::EXTENSION_INDEX => "Extension",
            _ => self
                .static_field_index(index)
                .and_then(|index| self.fields.get(index))
                .map(|field| field.name)
                .unwrap_or(""),
        }
    }

    fn field_value(&self, index: usize) -> &str {
        match index {
            Self::NUMBER_INDEX => &self.number,
            Self::EXTENSION_INDEX => &self.extension,
            _ => self
                .static_field_index(index)
                .and_then(|index| self.fields.get(index))
                .map(|field| field.value.as_str())
                .unwrap_or(""),
        }
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        match index {
            Self::NUMBER_INDEX => self.number = value,
            Self::EXTENSION_INDEX => self.extension = value,
            _ => {
                if let Some(field_index) = self.static_field_index(index) {
                    self.fields[field_index].value = value;
                }
            }
        }
    }

    fn field_semantic(&self, index: usize) -> Option<&dyn canvas::FieldSemantic> {
        match index {
            Self::NUMBER_INDEX => Some(self.group.number()),
            Self::EXTENSION_INDEX => Some(self.group.extension()),
            _ => self
                .static_field_index(index)
                .and_then(|index| self.fields.get(index))
                .map(|field| &field.semantic as &dyn canvas::FieldSemantic),
        }
    }

    fn field_visibility(
        &self,
        index: usize,
        context: canvas::FieldVisibilityContext,
    ) -> canvas::FieldVisibility {
        if index == Self::EXTENSION_INDEX {
            self.group.extension_visibility(
                &self.number,
                &self.extension,
                context,
                Self::NUMBER_INDEX,
                Self::EXTENSION_INDEX,
            )
        } else {
            canvas::FieldVisibility::Visible
        }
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
    let focus = PageFocusBuilder::new().canvas_form_editor();
    PageSpec::new()
        .focus(focus)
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

        let output = tui.handle_event(crossterm::event::read()?, &mut state)?;
        tui.refresh_page(&state);

        if output.quit_requested {
            break;
        }
    }

    Ok(())
}
