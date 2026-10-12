// examples/default/cursor/src/ui.rs
use crate::app::{Control, View};
use ratatui::{
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, Paragraph},
    Frame,
};
use tui_pages::FocusTarget;

#[derive(Debug, Clone, Copy)]
pub struct Hitboxes {
    pub buttons: [Rect; 2],
}

pub fn render(frame: &mut Frame, view: View, focus: Option<FocusTarget<Control>>) -> Hitboxes {
    let rows = Layout::vertical([
        Constraint::Length(5),
        Constraint::Length(3),
        Constraint::Min(0),
    ])
    .margin(1)
    .split(frame.area());
    let buttons =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).split(rows[1]);

    let body = match view {
        View::Home => "Home page\nMove the mouse over a button and click it.",
        View::About => "About page\nMouse and keyboard input share tui-pages focus.",
    };
    frame.render_widget(
        Paragraph::new(body)
            .alignment(Alignment::Center)
            .block(Block::bordered().title(" tui-pages cursor + mouse ")),
        rows[0],
    );

    let labels = [
        match view {
            View::Home => "Open About",
            View::About => "Back Home",
        },
        "Quit",
    ];
    for (index, (control, label)) in [Control::Primary, Control::Quit]
        .into_iter()
        .zip(labels)
        .enumerate()
    {
        let focused = focus == Some(FocusTarget::Button(control));
        let style = if focused {
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        };
        frame.render_widget(
            Paragraph::new(label)
                .alignment(Alignment::Center)
                .style(style)
                .block(Block::default().borders(Borders::ALL)),
            buttons[index],
        );
    }

    frame.render_widget(
        Paragraph::new("Mouse: move to focus, left-click to activate, wheel to change focus\nKeyboard: Tab/arrows/hjkl, Enter, Ctrl-C")
            .alignment(Alignment::Center),
        rows[2],
    );

    Hitboxes {
        buttons: [buttons[0], buttons[1]],
    }
}

pub fn button_at(hitboxes: Hitboxes, column: u16, row: u16) -> Option<Control> {
    hitboxes
        .buttons
        .iter()
        .zip([Control::Primary, Control::Quit])
        .find_map(|(area, control)| area.contains((column, row).into()).then_some(control))
}
