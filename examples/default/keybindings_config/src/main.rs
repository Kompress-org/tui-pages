// examples/default/keybindings_config/src/main.rs
//! An interactive demo of tui-pages owning keybinding load **and** save.
//!
//! Run with `cargo run` from this directory. The app:
//!   * reads its keybindings from `config.toml` (the unified `[keymap.*]`
//!     schema) at startup, resolving names through an [`ActionRegistry`];
//!   * runs a normal ratatui event loop where those bindings drive it —
//!     Tab/arrows move focus, Enter activates, the configured keys toggle the
//!     sidebar and quit;
//!   * rebinds the toggle key at runtime (`cycle_toggle_key`) and writes the
//!     live keybindings back to `config.toml` (`save_config`) via
//!     `export_keybindings_toml()` — so the next launch picks them up.
//!
//! All keybinding plumbing is the crate's; the app just supplies its action
//! names and renders.

mod ui;

use std::path::PathBuf;

use anyhow::{Context, Result};
use ratatui::{backend::CrosstermBackend, Terminal};
use tui_pages::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Main,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    ToggleSidebar,
    SaveConfig,
    CycleToggleKey,
    Quit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Quit,
    ToggleSidebar,
    SaveConfig,
    CycleToggleKey,
}

#[derive(Default)]
pub struct State {
    pub sidebar_open: bool,
    pub status: String,
    /// Set by the handler; performed by the event loop (which can touch the app
    /// and the filesystem, unlike the action handler).
    pub save_requested: bool,
    pub cycle_requested: bool,
}

pub(crate) struct AppTypes;

impl TuiApplication for AppTypes {
    type PaneState = ();
    type View = View;
    type Action = Action;
    type Control = Control;
    type Modal = ();
    type Pages = PageFn<Self, State>;
    type Handler = Handler;
    type Hooks = NoCanvasHooks;
}

struct Handler;

impl TuiActionHandler<AppTypes, State> for Handler {
    type Error = std::convert::Infallible;
    type Layer = ();

    fn handle_action(
        &mut self,
        action: Action,
        _ctx: ActionContext<AppTypes>,
        state: &mut State,
        _runtime: RuntimeContext<'_, AppTypes>,
    ) -> Result<ActionOutcome<AppTypes>, Self::Error> {
        match action {
            Action::ToggleSidebar => {
                toggle_sidebar(state);
                Ok(ActionOutcome::none())
            }
            Action::SaveConfig => {
                state.save_requested = true;
                Ok(ActionOutcome::none())
            }
            Action::CycleToggleKey => {
                state.cycle_requested = true;
                Ok(ActionOutcome::none())
            }
            Action::Quit => Ok(ActionOutcome::effect(TuiEffect::Quit)),
        }
    }
}

fn toggle_sidebar(state: &mut State) {
    state.sidebar_open = !state.sidebar_open;
    state.status = format!(
        "sidebar {}",
        if state.sidebar_open {
            "opened"
        } else {
            "closed"
        }
    );
}

fn page_spec(
    _view: &View,
    _state: &State,
    _focus: Option<&FocusTarget<Control>>,
) -> PageSpec<AppTypes> {
    PageSpec::new()
        .button(Control::ToggleSidebar, Action::ToggleSidebar)
        .button(Control::SaveConfig, Action::SaveConfig)
        .button(Control::CycleToggleKey, Action::CycleToggleKey)
        .button(Control::Quit, Action::Quit)
}

/// The app's vocabulary, tagged with config names for load and save.
/// The runtime registers built-in navigation names automatically.
fn action_registry() -> ActionRegistry<Action> {
    let mut registry = ActionRegistry::from_entries(Vec::new());
    registry.extend([
        BindableActionInfo::new(
            Action::ToggleSidebar,
            "toggle_sidebar",
            "Show/hide the sidebar",
        ),
        BindableActionInfo::new(
            Action::SaveConfig,
            "save_config",
            "Write keybindings to config.toml",
        ),
        BindableActionInfo::new(
            Action::CycleToggleKey,
            "cycle_toggle_key",
            "Rebind the sidebar key",
        ),
    ]);
    registry
}

fn config_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("config.toml")
}

type App = TuiPages<AppTypes>;

fn build_app(config_toml: &str) -> Result<App> {
    let app = TuiPages::<AppTypes>::builder(View::Main, page_spec, Handler)
        // A built-in fallback so Ctrl+C always quits even with an empty config.
        .vim_defaults()?
        .action_registry(action_registry())
        .keybindings_toml(config_toml)
        .context("config.toml has invalid keybindings")?
        .build();
    Ok(app)
}

/// The key currently bound to an action in the live keymap (for the footer).
/// `app.key_for` is the crate's typed "which key does X?" lookup; we just add
/// the display fallback for an unbound action.
fn current_key(app: &App, action: &Action) -> String {
    app.key_for(action)
        .unwrap_or_else(|| "(unbound)".to_string())
}

fn main() -> Result<()> {
    let path = config_path();
    let config_toml = std::fs::read_to_string(&path)
        .with_context(|| format!("failed to read {}", path.display()))?;
    let mut app = build_app(&config_toml)?;
    let mut state = State {
        status: format!("loaded keybindings from {}", path.display()),
        ..State::default()
    };
    app.refresh_page(&state);

    let _guard = tui_pages::terminal::enter()?;
    let mut terminal = Terminal::new(CrosstermBackend::new(std::io::stderr()))?;

    loop {
        let toggle_key = current_key(&app, &Action::ToggleSidebar);
        let save_key = current_key(&app, &Action::SaveConfig);
        let cycle_key = current_key(&app, &Action::CycleToggleKey);
        let quit_key = app
            .key_for_navigation(NavigationAction::Quit)
            .unwrap_or_else(|| "(unbound)".to_string());
        let buttons = [
            (
                Control::ToggleSidebar,
                format!("Toggle sidebar  ({toggle_key})"),
            ),
            (
                Control::SaveConfig,
                format!("Save to config.toml  ({save_key})"),
            ),
            (
                Control::CycleToggleKey,
                format!("Rebind toggle key  ({cycle_key})"),
            ),
            (Control::Quit, format!("Quit  ({quit_key})")),
        ];
        terminal.draw(|frame| {
            ui::render(
                frame,
                &state,
                app.focus.current(),
                &ui::Keys {
                    toggle: toggle_key,
                    save: save_key,
                    cycle: cycle_key,
                    quit: quit_key,
                },
                &buttons,
            )
        })?;

        let crossterm::event::Event::Key(key) = crossterm::event::read()? else {
            continue;
        };

        let output = app.handle_key(key, &mut state)?;

        if std::mem::take(&mut state.cycle_requested) {
            // Move the sidebar toggle between Ctrl+B and Ctrl+G at runtime. The
            // rebind reaches the live keymap immediately (the footer updates).
            let next = if current_key(&app, &Action::ToggleSidebar) == "Ctrl+b" {
                "ctrl+g"
            } else {
                "ctrl+b"
            };
            app.rebind_keymap("global", next, Action::ToggleSidebar)?;
            state.status = format!("rebound toggle_sidebar -> {next}");
        }

        if std::mem::take(&mut state.save_requested) {
            let exported = app.export_keybindings_toml()?;
            std::fs::write(&path, &exported)
                .with_context(|| format!("failed to write {}", path.display()))?;
            state.status = format!("saved keybindings to {}", path.display());
        }

        if output.quit_requested {
            break;
        }
    }

    Ok(())
}
