use anyhow::Result;
use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::{
    Frame, Terminal,
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    widgets::{Block, Borders, Paragraph},
};
use tui_pages::completion_menu::{
    CompletionDescriptionTheme, CompletionEntry, CompletionMenuData, CompletionMenuTheme,
    completion_description_height, completion_menu_height, render_completion_description,
    render_completion_menu,
};

fn source_entries() -> Vec<CompletionEntry> {
    vec![
        CompletionEntry::new("buffer-close", "Close the current buffer"),
        CompletionEntry::new("quit", "Exit the application"),
        CompletionEntry::new("theme", "Change the active theme"),
        CompletionEntry::new("write", "Save the current document"),
        CompletionEntry::new("write-quit", "Save and exit"),
    ]
}

fn refresh(menu: &mut CompletionMenuData, input: &str) {
    let query = input.to_lowercase();
    menu.set_entries(
        source_entries()
            .into_iter()
            .filter(|entry| entry.value.starts_with(&query)),
    );
}

fn main() -> Result<()> {
    let _guard = tui_pages::terminal::enter()?;
    let mut terminal = Terminal::new(CrosstermBackend::new(std::io::stderr()))?;
    let mut input = String::new();
    let mut menu = CompletionMenuData::default();
    let mut tab_active = false;
    let mut message = String::from("Type a command, use Up/Down and Tab, or press Esc to quit.");
    refresh(&mut menu, &input);

    loop {
        terminal.draw(|frame| render(frame, &input, &menu, &message))?;

        let Event::Key(key) = crossterm::event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }

        match key.code {
            KeyCode::Esc => break,
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => break,
            KeyCode::Up => {
                menu.select_previous();
                tab_active = false;
            }
            KeyCode::Down => {
                menu.select_next();
                tab_active = false;
            }
            KeyCode::Tab => {
                if tab_active {
                    menu.select_next();
                }
                if let Some(entry) = menu.selected_entry() {
                    input.clone_from(&entry.insert_text);
                    tab_active = true;
                }
            }
            KeyCode::Enter => {
                message = format!("Submitted: :{input}");
            }
            KeyCode::Backspace => {
                input.pop();
                refresh(&mut menu, &input);
                tab_active = false;
            }
            KeyCode::Char(ch) => {
                input.push(ch);
                refresh(&mut menu, &input);
                tab_active = false;
            }
            _ => {}
        }
    }

    Ok(())
}

fn render(frame: &mut Frame, input: &str, menu: &CompletionMenuData, message: &str) {
    let area = frame.area();
    let height = completion_menu_height(menu, 8);
    let description_height = completion_description_height(menu);
    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(1),
            Constraint::Length(description_height),
            Constraint::Length(height),
            Constraint::Length(1),
        ])
        .split(area);

    frame.render_widget(
        Paragraph::new(message).block(Block::default().borders(Borders::ALL)),
        sections[0],
    );
    render_completion_description(
        frame,
        sections[1],
        menu,
        &CompletionDescriptionTheme::default(),
    );
    render_completion_menu(
        frame,
        sections[2],
        menu,
        &CompletionMenuTheme::default(),
    );
    frame.render_widget(Paragraph::new(format!(":{input}")), sections[3]);
    let cursor_x = sections[3]
        .x
        .saturating_add(1)
        .saturating_add(input.chars().count() as u16)
        .min(sections[3].right().saturating_sub(1));
    frame.set_cursor_position((cursor_x, sections[3].y));
}
