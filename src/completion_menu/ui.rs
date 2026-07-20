//! Ratatui renderer for a compact completion list.

use crate::completion_menu::CompletionMenuData;
use crate::theme::ThemeStyles;
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionMenuTheme {
    pub background: Color,
    pub value: Color,
    pub selected: Style,
}

impl Default for CompletionMenuTheme {
    fn default() -> Self {
        Self {
            background: Color::Reset,
            value: Color::Reset,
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
            value: styles.text.fg.unwrap_or(default.value),
            selected: styles.text_focus,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionDescriptionTheme {
    pub background: Color,
    pub border: Color,
    pub text: Color,
}

impl Default for CompletionDescriptionTheme {
    fn default() -> Self {
        Self {
            background: Color::Reset,
            border: Color::DarkGray,
            text: Color::Reset,
        }
    }
}

impl CompletionDescriptionTheme {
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
            text: styles.text.fg.unwrap_or(default.text),
        }
    }
}

pub fn completion_menu_height(data: &CompletionMenuData, max_rows: u16) -> u16 {
    if data.is_empty() || max_rows == 0 {
        return 0;
    }

    u16::try_from(data.len()).unwrap_or(u16::MAX).min(max_rows)
}

pub fn completion_description_height(data: &CompletionMenuData) -> u16 {
    data.selected_entry()
        .filter(|entry| !entry.description.is_empty())
        .map(|_| 3)
        .unwrap_or(0)
}

pub fn render_completion_menu(
    frame: &mut Frame,
    area: Rect,
    data: &CompletionMenuData,
    theme: &CompletionMenuTheme,
) {
    if data.is_empty() || area.width == 0 || area.height == 0 {
        return;
    }

    frame.render_widget(Clear, area);
    let max_rows = area.height as usize;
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
            Line::styled(entry.value.as_str(), value_style)
        })
        .collect::<Vec<_>>();

    frame.render_widget(
        Paragraph::new(lines).style(Style::default().bg(theme.background)),
        area,
    );
}

pub fn render_completion_description(
    frame: &mut Frame,
    area: Rect,
    data: &CompletionMenuData,
    theme: &CompletionDescriptionTheme,
) {
    let Some(entry) = data
        .selected_entry()
        .filter(|entry| !entry.description.is_empty())
    else {
        return;
    };
    if area.width < 4 || area.height < 3 {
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
    frame.render_widget(
        Paragraph::new(entry.description.as_str())
            .style(Style::default().fg(theme.text).bg(theme.background)),
        inner,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::completion_menu::CompletionEntry;

    #[test]
    fn menu_height_is_bounded_without_a_border() {
        let menu = CompletionMenuData::new([
            CompletionEntry::new("write", "Save"),
            CompletionEntry::new("quit", "Exit"),
            CompletionEntry::new("theme", "Change theme"),
        ]);

        assert_eq!(completion_menu_height(&menu, 2), 2);
        assert_eq!(completion_menu_height(&menu, 10), 3);
        assert_eq!(completion_menu_height(&CompletionMenuData::default(), 10), 0);
    }

    #[test]
    fn description_has_its_own_bordered_window_height() {
        let menu = CompletionMenuData::new([CompletionEntry::new("write", "Save")]);
        assert_eq!(completion_description_height(&menu), 3);

        let menu = CompletionMenuData::new([CompletionEntry::new("write", "")]);
        assert_eq!(completion_description_height(&menu), 0);
    }
}
