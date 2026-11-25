// examples/canvas/minimal/src/bin/textarea_helix_minimal.rs
use anyhow::Result;
use ratatui::{backend::CrosstermBackend, widgets::Block, Frame, Terminal};
use tui_pages::{canvas, prelude::*};

struct State {
    textarea: canvas::TextAreaState<canvas::TextAreaProvider>,
    entered: bool,
}

impl Default for State {
    fn default() -> Self {
        let mut textarea = canvas::TextAreaState::from_text("A simple Helix textarea.\nType here.");
        textarea.use_wrap();
        textarea.use_default_commandline();
        Self {
            textarea,
            entered: false,
        }
    }
}

impl canvas::CanvasWidgetState for State {
    fn canvas_textarea_ref(
        &self,
        focus_index: tui_pages::ComponentId,
    ) -> Option<&dyn canvas::CanvasTextAreaHost> {
        (focus_index == EDITOR_ID).then_some(&self.textarea as &dyn canvas::CanvasTextAreaHost)
    }

    fn canvas_textarea(
        &mut self,
        focus_index: tui_pages::ComponentId,
    ) -> Option<&mut dyn canvas::CanvasTextAreaHost> {
        (focus_index == EDITOR_ID).then_some(&mut self.textarea)
    }

    fn canvas_textarea_entered(
        &mut self,
        focus_index: tui_pages::ComponentId,
    ) -> Option<&mut bool> {
        (focus_index == EDITOR_ID).then_some(&mut self.entered)
    }

    fn canvas_textarea_entered_ref(&self, focus_index: tui_pages::ComponentId) -> Option<&bool> {
        (focus_index == EDITOR_ID).then_some(&self.entered)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Editor,
}

type Action = std::convert::Infallible;

pub(crate) struct AppTypes;

impl TuiApplication for AppTypes {
    type PaneState = ();
    type View = View;
    type Action = Action;
    type Control = ();
    type Modal = ();
    type Pages = PageFn<Self, State>;
    type Handler = ();
    type Hooks = CanvasHooks;
}

fn page_spec(_view: &View, _state: &State, _focus: Option<&FocusTarget>) -> PageSpec<AppTypes> {
    PageSpec::new()
        .focus(PageFocusBuilder::new().target(tui_pages::FocusTarget::Component(EDITOR_ID)))
}

fn build() -> Result<TuiPages<AppTypes>, tui_pages::NavigationPresetError> {
    Ok(TuiPages::<AppTypes>::builder(View::Editor, page_spec, ())
        .canvas_textarea_widget_with_preset(EDITOR_ID, canvas::BuiltinCanvasKeybindingPreset::Helix)
        .helix_defaults()?
        .build())
}

fn render(frame: &mut Frame, state: &mut State) {
    let area = frame.area();
    let block = Block::bordered().title("textarea_helix_minimal");
    frame.render_stateful_widget(
        canvas::TextArea::default().block(block.clone()),
        area,
        &mut state.textarea,
    );
    let (x, y) = state.textarea.cursor_with_commandline(area, Some(&block));
    frame.set_cursor_position((x, y));
}

fn main() -> Result<()> {
    let _guard = tui_pages::terminal::enter()?;
    let mut terminal = Terminal::new(CrosstermBackend::new(std::io::stderr()))?;
    let mut tui = build()?;
    let mut state = State::default();
    tui.refresh_page(&state);

    loop {
        terminal.draw(|frame| render(frame, &mut state))?;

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
