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
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

const CELL_PADDING: usize = 2;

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
            selected: if styles.text_focus.bg.is_some() {
                styles.text_focus
            } else {
                styles
                    .text_focus
                    .bg(default.selected.bg.unwrap_or(Color::Cyan))
            },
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
    let rows = area.height as usize;
    let columns = grid_column_count(data, area.width as usize, rows);
    let capacity = rows.saturating_mul(columns).max(1);
    let selected = data.selected_index().unwrap_or(0);
    let page_start = selected / capacity * capacity;
    let base_width = area.width as usize / columns;
    let extra_width = area.width as usize % columns;
    let lines = (0..rows)
        .map(|row| {
            let mut spans = Vec::with_capacity(columns);
            for column in 0..columns {
                let cell_width = base_width + usize::from(column < extra_width);
                let index = page_start + column * rows + row;
                let entry = data.entries().get(index);
                let is_selected = entry.is_some() && index == selected;
                let style = if is_selected {
                    theme.selected.add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(theme.value).bg(theme.background)
                };
                let value = entry.map(|entry| entry.value.as_str()).unwrap_or("");
                spans.push(Span::styled(padded_cell(value, cell_width), style));
            }
            Line::from(spans)
        })
        .collect::<Vec<_>>();

    frame.render_widget(
        Paragraph::new(lines).style(Style::default().bg(theme.background)),
        area,
    );
}

fn grid_column_count(data: &CompletionMenuData, width: usize, rows: usize) -> usize {
    if data.is_empty() || width == 0 || rows == 0 {
        return 1;
    }

    let needed_columns = data.len().div_ceil(rows).max(1);
    let widest_cell = data
        .entries()
        .iter()
        .map(|entry| UnicodeWidthStr::width(entry.value.as_str()) + CELL_PADDING)
        .max()
        .unwrap_or(1)
        .max(1);
    (width / widest_cell).max(1).min(needed_columns)
}

fn padded_cell(value: &str, width: usize) -> String {
    let mut text = String::new();
    let mut used: usize = 0;
    for character in value.chars() {
        let character_width = UnicodeWidthChar::width(character).unwrap_or(0);
        if used.saturating_add(character_width) > width {
            break;
        }
        text.push(character);
        used += character_width;
    }
    text.push_str(&" ".repeat(width.saturating_sub(used)));
    text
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

    #[test]
    fn grid_fills_down_before_adding_columns() {
        let menu = CompletionMenuData::new(
            (0..8).map(|index| CompletionEntry::new(index.to_string(), "")),
        );

        assert_eq!(grid_column_count(&menu, 40, 4), 2);
        assert_eq!(grid_column_count(&menu, 2, 4), 1);
    }

    #[test]
    fn cell_text_fills_the_complete_highlight_width() {
        assert_eq!(padded_cell("q", 5), "q    ");
        assert_eq!(UnicodeWidthStr::width(padded_cell("界", 4).as_str()), 4);
    }
}
