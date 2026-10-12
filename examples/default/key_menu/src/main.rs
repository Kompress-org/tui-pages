// examples/default/key_menu/src/main.rs
use anyhow::Result;
use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::{
    backend::CrosstermBackend,
    layout::Alignment,
    widgets::{Block, Borders, Paragraph},
    Frame, Terminal,
};
use tui_pages::key_menu::{self, KeyMenuData, KeyMenuTheme};
use tui_pages::{FocusController, FocusIntent, FocusManager};

fn goto_menu() -> KeyMenuData {
    KeyMenuData::new(
        "goto",
        [
            ("g", "go to first line"),
            ("e", "go to last line"),
            ("f", "go to file start"),
            ("l", "go to line"),
            ("d", "go to definition"),
            ("t", "go to type definition"),
            ("r", "go to references"),
            ("b", "go to previous buffer"),
        ],
    )
}

fn main() -> Result<()> {
    let _guard = tui_pages::terminal::enter()?;
    let mut terminal = Terminal::new(CrosstermBackend::new(std::io::stderr()))?;
    let mut focus: FocusManager<(), KeyMenuData> = FocusManager::new();
    let mut message = String::from("Press g to open the goto key menu. Press q to quit.");

    loop {
        terminal.draw(|frame| render(frame, &focus, &message))?;

        let Event::Key(key) = crossterm::event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }

        if key_menu::current_key_menu(&focus).is_some() {
            match key.code {
                KeyCode::Esc => {
                    focus.apply_focus_intent(FocusIntent::ClearOverlay);
                    message = String::from("Key menu dismissed.");
                }
                KeyCode::Char(ch) => {
                    let selected = key_menu::current_key_menu(&focus)
                        .and_then(|menu| menu.find_label(&ch.to_string()))
                        .cloned();
                    focus.apply_focus_intent(FocusIntent::ClearOverlay);
                    message = selected.map_or_else(
                        || format!("No goto command is bound to {ch:?}."),
                        |entry| format!("Selected: {} — {}", entry.label, entry.value),
                    );
                }
                _ => {}
            }
            continue;
        }

        match key.code {
            KeyCode::Char('g') => focus.apply_focus_intent(goto_menu().show_intent()),
            KeyCode::Char('q') => break,
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => break,
            _ => {}
        }
    }

    Ok(())
}

fn render(frame: &mut Frame, focus: &FocusManager<(), KeyMenuData>, message: &str) {
    let area = frame.area();
    frame.render_widget(
        Paragraph::new(message).alignment(Alignment::Center).block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Key menu example "),
        ),
        area,
    );

    if let Some(menu) = key_menu::current_key_menu(focus) {
        key_menu::render_key_menu(frame, area, menu, &KeyMenuTheme::default());
    }
}
