// examples/default/completion_menu/src/main.rs
use anyhow::Result;
use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    widgets::{Block, Borders, Paragraph},
    Frame, Terminal,
};
use tui_pages::completion_menu::{
    completion_description_height, completion_menu_height, render_completion_description,
    render_completion_menu, CompletionDescriptionTheme, CompletionEntry, CompletionMenuData,
    CompletionMenuTheme,
};

fn source_entries() -> Vec<CompletionEntry> {
    vec![
        CompletionEntry::new("buffer-close-all", "Close every buffer"),
        CompletionEntry::new("buffer-close", "Close the current buffer"),
        CompletionEntry::new("buffer-next", "Select the next buffer"),
        CompletionEntry::new("buffer-previous", "Select the previous buffer"),
        CompletionEntry::new("buffer-reload", "Reload the current buffer"),
        CompletionEntry::new("clipboard-yank", "Copy the selection to the clipboard"),
        CompletionEntry::new("clipboard-paste", "Paste text from the clipboard"),
        CompletionEntry::new("command-log", "Show recently submitted commands"),
        CompletionEntry::new("config-open", "Open the configuration file"),
        CompletionEntry::new("config-reload", "Reload configuration from disk"),
        CompletionEntry::new("cursor-column", "Show the current cursor column"),
        CompletionEntry::new("cursor-line", "Show the current cursor line"),
        CompletionEntry::new("diagnostics", "Show document diagnostics"),
        CompletionEntry::new("diff-open", "Open a document diff"),
        CompletionEntry::new("document-symbols", "List symbols in the current document"),
        CompletionEntry::new("encoding", "Change the document encoding"),
        CompletionEntry::new("file-close", "Close the current file"),
        CompletionEntry::new("file-new", "Create an empty file"),
        CompletionEntry::new("file-open-recent", "Open a recently used file"),
        CompletionEntry::new("file-rename", "Rename the current file"),
        CompletionEntry::new("format", "Format the current document"),
        CompletionEntry::new("format-selection", "Format the selected text"),
        CompletionEntry::new("goto-definition", "Go to the selected symbol definition"),
        CompletionEntry::new("goto-declaration", "Go to the selected symbol declaration"),
        CompletionEntry::new("goto-implementation", "Go to the selected implementation"),
        CompletionEntry::new("goto-line", "Move to a line number"),
        CompletionEntry::new("goto-references", "List references to the selected symbol"),
        CompletionEntry::new("goto-type-definition", "Go to the selected type definition"),
        CompletionEntry::new("help", "Show available commands"),
        CompletionEntry::new("history-clear", "Clear command history"),
        CompletionEntry::new("indent", "Indent the selected lines"),
        CompletionEntry::new("insert-output", "Insert command output into the document"),
        CompletionEntry::new("join-lines", "Join the selected lines"),
        CompletionEntry::new("language-restart", "Restart the language server"),
        CompletionEntry::new("language-stop", "Stop the language server"),
        CompletionEntry::new("line-ending", "Change the document line ending"),
        CompletionEntry::new("macro-play", "Replay the recorded macro"),
        CompletionEntry::new("macro-record", "Start recording a macro"),
        CompletionEntry::new("new", "Create a new buffer"),
        CompletionEntry::new("open", "Open a file"),
        CompletionEntry::new("pane-close", "Close the current pane"),
        CompletionEntry::new("pane-focus-next", "Focus the next pane"),
        CompletionEntry::new("pane-focus-previous", "Focus the previous pane"),
        CompletionEntry::new(
            "pane-split-horizontal",
            "Split the current pane horizontally",
        ),
        CompletionEntry::new("pane-split-vertical", "Split the current pane vertically"),
        CompletionEntry::new("quit", "Exit the application"),
        CompletionEntry::new("quit-all", "Exit and close every buffer"),
        CompletionEntry::new("redo", "Redo the last reverted change"),
        CompletionEntry::new("reload", "Reload the current document"),
        CompletionEntry::new("rename-symbol", "Rename the selected symbol"),
        CompletionEntry::new("replace", "Replace text in the current document"),
        CompletionEntry::new("search", "Search in the current document"),
        CompletionEntry::new("search-global", "Search across the workspace"),
        CompletionEntry::new("select-all", "Select the complete document"),
        CompletionEntry::new("shell", "Run an external shell command"),
        CompletionEntry::new("sort", "Sort the selected lines"),
        CompletionEntry::new("syntax-tree", "Show the parsed syntax tree"),
        CompletionEntry::new("theme-preview", "Preview another theme"),
        CompletionEntry::new("theme", "Change the active theme"),
        CompletionEntry::new("trim-whitespace", "Remove trailing whitespace"),
        CompletionEntry::new("tutorial", "Open the interactive tutorial"),
        CompletionEntry::new("undo", "Undo the last change"),
        CompletionEntry::new("unindent", "Unindent the selected lines"),
        CompletionEntry::new(
            "workspace-diagnostics",
            "Show diagnostics across the workspace",
        ),
        CompletionEntry::new("workspace-symbols", "Search symbols across the workspace"),
        CompletionEntry::new("write-all", "Save every modified document"),
        CompletionEntry::new("write", "Save the current document"),
        CompletionEntry::new("write-quit", "Save and exit"),
        CompletionEntry::new("write-quit-all", "Save everything and exit"),
        CompletionEntry::new("yank-path", "Copy the current document path"),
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
    render_completion_menu(frame, sections[2], menu, &CompletionMenuTheme::default());
    frame.render_widget(Paragraph::new(format!(":{input}")), sections[3]);
    let cursor_x = sections[3]
        .x
        .saturating_add(1)
        .saturating_add(input.chars().count() as u16)
        .min(sections[3].right().saturating_sub(1));
    frame.set_cursor_position((cursor_x, sections[3].y));
}
