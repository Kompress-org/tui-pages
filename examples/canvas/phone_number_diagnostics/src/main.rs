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
    group_has_focus: bool,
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
            group_has_focus: false,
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
    const GROUP_INDEX: usize = 3;

    fn group_field_count(&self) -> usize {
        self.group.visible_field_count(
            &self.number,
            &self.extension,
            self.group_has_focus,
        )
    }

    fn group_member(&self, index: usize) -> Option<canvas::PhoneNumberFieldMember> {
        let group_index = index.checked_sub(Self::GROUP_INDEX)?;
        self.group.visible_member(
            group_index,
            &self.number,
            &self.extension,
            self.group_has_focus,
        )
    }

    fn static_field_index(&self, index: usize) -> Option<usize> {
        if index < Self::GROUP_INDEX {
            Some(index)
        } else if index >= Self::GROUP_INDEX + self.group_field_count() {
            Some(index - self.group_field_count())
        } else {
            None
        }
    }
}

impl DataProvider for FormData {
    fn field_count(&self) -> usize {
        self.fields.len() + self.group_field_count()
    }

    fn field_name(&self, index: usize) -> &str {
        match self.group_member(index) {
            Some(canvas::PhoneNumberFieldMember::Number) => {
                "Slovakia default (international, with extension)"
            }
            Some(canvas::PhoneNumberFieldMember::Extension) => "Extension",
            None => self
                .static_field_index(index)
                .and_then(|index| self.fields.get(index))
                .map(|field| field.name)
                .unwrap_or(""),
        }
    }

    fn field_value(&self, index: usize) -> &str {
        match self.group_member(index) {
            Some(canvas::PhoneNumberFieldMember::Number) => &self.number,
            Some(canvas::PhoneNumberFieldMember::Extension) => &self.extension,
            None => self
                .static_field_index(index)
                .and_then(|index| self.fields.get(index))
                .map(|field| field.value.as_str())
                .unwrap_or(""),
        }
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        match self.group_member(index) {
            Some(canvas::PhoneNumberFieldMember::Number) => self.number = value,
            Some(canvas::PhoneNumberFieldMember::Extension) => self.extension = value,
            None => {
                if let Some(field_index) = self.static_field_index(index) {
                    self.fields[field_index].value = value;
                }
            }
        }
    }

    fn field_semantic(&self, index: usize) -> Option<&dyn canvas::FieldSemantic> {
        match self.group_member(index) {
            Some(canvas::PhoneNumberFieldMember::Number) => Some(self.group.number()),
            Some(canvas::PhoneNumberFieldMember::Extension) => Some(self.group.extension()),
            None => self
                .static_field_index(index)
                .and_then(|index| self.fields.get(index))
                .map(|field| &field.semantic as &dyn canvas::FieldSemantic),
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

    fn sync_phone_group_focus(&mut self, canvas_has_focus: bool) {
        let extension_was_visible = self.editor.data_provider().group_field_count() == 2;
        let group_has_focus = canvas_has_focus
            && self
                .editor
                .data_provider()
                .group_member(self.editor.current_field())
                .is_some();
        self.editor.data_provider_mut().group_has_focus = group_has_focus;
        let extension_is_visible = self.editor.data_provider().group_field_count() == 2;

        if extension_was_visible && !extension_is_visible {
            let current_field = self.editor.current_field();
            if current_field > FormData::GROUP_INDEX {
                let _ = self.editor.transition_to_field(current_field - 1);
            }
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
        .focus(
            PageFocusBuilder::new()
                .canvas_fields(state.editor.data_provider().field_count()),
        )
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
        let canvas_has_focus = tui.focus.current().is_some_and(|focus| focus.is_canvas());
        state.sync_phone_group_focus(canvas_has_focus);
        tui.refresh_page(&state);

        if output.quit_requested {
            break;
        }
    }

    Ok(())
}
