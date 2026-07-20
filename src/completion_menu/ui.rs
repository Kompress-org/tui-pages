//! Ratatui renderer for a compact completion list.

use crate::completion_menu::CompletionMenuData;
use crate::theme::ThemeStyles;
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionMenuTheme {
    pub background: Color,
    pub border: Color,
    pub value: Color,
    pub description: Color,
    pub selected: Style,
}

impl Default for CompletionMenuTheme {
    fn default() -> Self {
        Self {
            background: Color::Reset,
            border: Color::DarkGray,
            value: Color::Reset,
            description: Color::DarkGray,
            selected: Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        }
    }
}

impl CompletionMenuTheme {
    pub fn from_theme_styles(styles: &ThemeStyles) -> Self {
        let default = Self::default();
        Self {
            background: styles
                .popup
                .bg
                .or(styles.background.bg)
                .unwrap_or(default.background),
            border: styles
                .window
                .fg
                .or(styles.muted.fg)
                .unwrap_or(default.border),
            value: styles.text.fg.unwrap_or(default.value),
            description: styles.muted.fg.unwrap_or(default.description),
            selected: styles.text_focus,
        }
    }
}

pub fn completion_menu_height(data: &CompletionMenuData, max_rows: u16) -> u16 {
    if data.is_empty() || max_rows == 0 {
        return 0;
    }

    u16::try_from(data.len())
        .unwrap_or(u16::MAX)
        .min(max_rows)
        .saturating_add(2)
}

pub fn render_completion_menu(
    frame: &mut Frame,
    area: Rect,
    data: &CompletionMenuData,
    theme: &CompletionMenuTheme,
) {
    if data.is_empty() || area.width < 4 || area.height < 3 {
        return;
    }

    frame.render_widget(Clear, area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border).bg(theme.background))
        .style(Style::default().bg(theme.background));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let max_rows = inner.height as usize;
    let range = data.visible_range(max_rows);
    let selected = data.selected_index();
    let lines = data.entries()[range.clone()]
        .iter()
        .enumerate()
        .map(|(offset, entry)| {
            let index = range.start + offset;
            let is_selected = selected == Some(index);
            let row_style = is_selected
                .then_some(theme.selected)
                .unwrap_or_else(|| Style::default().bg(theme.background));
            let value_style = if is_selected {
                row_style.add_modifier(Modifier::BOLD)
            } else {
                row_style.fg(theme.value).add_modifier(Modifier::BOLD)
            };
            let description_style = if is_selected {
                row_style
            } else {
                row_style.fg(theme.description)
            };
            Line::from(vec![
                Span::styled(entry.value.as_str(), value_style),
                Span::styled("  ", row_style),
                Span::styled(entry.description.as_str(), description_style),
            ])
            .style(row_style)
        })
        .collect::<Vec<_>>();

    frame.render_widget(
        Paragraph::new(lines).style(Style::default().bg(theme.background)),
        inner,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::completion_menu::CompletionEntry;

    #[test]
    fn height_is_bounded_and_includes_the_border() {
        let menu = CompletionMenuData::new([
            CompletionEntry::new("write", "Save"),
            CompletionEntry::new("quit", "Exit"),
            CompletionEntry::new("theme", "Change theme"),
        ]);

        assert_eq!(completion_menu_height(&menu, 2), 4);
        assert_eq!(completion_menu_height(&menu, 10), 5);
        assert_eq!(completion_menu_height(&CompletionMenuData::default(), 10), 0);
    }
}
