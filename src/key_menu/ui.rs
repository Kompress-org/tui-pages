// src/key_menu/ui.rs
//! Ratatui renderer for [`KeyMenuData`].

use crate::key_menu::{KeyMenuData, KeyMenuEntry};
use crate::theme::ThemeStyles;
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
};
use unicode_width::UnicodeWidthStr;

const MAX_VISIBLE_ROWS: usize = 12;
const COLUMN_GAP: usize = 3;
const LABEL_VALUE_GAP: usize = 2;

/// Colors used by [`render_key_menu`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyMenuTheme {
    pub background: Color,
    pub border: Color,
    pub title: Color,
    pub label: Color,
    pub value: Color,
}

impl Default for KeyMenuTheme {
    fn default() -> Self {
        Self {
            background: Color::Reset,
            border: Color::DarkGray,
            title: Color::Cyan,
            label: Color::Cyan,
            value: Color::Reset,
        }
    }
}

impl KeyMenuTheme {
    pub fn from_theme_styles(styles: &ThemeStyles) -> Self {
        let default = Self::default();
        Self {
            background: styles
                .help
                .bg
                .or(styles.background.bg)
                .unwrap_or(default.background),
            border: styles
                .help
                .fg
                .or(styles.text.fg)
                .unwrap_or(default.border),
            title: styles
                .line_number_selected
                .fg
                .or(styles.menu_selected.fg)
                .or(styles.text_focus.fg)
                .unwrap_or(default.title),
            label: styles
                .line_number_selected
                .fg
                .or(styles.menu_selected.fg)
                .or(styles.info.fg)
                .or(styles.hint.fg)
                .unwrap_or(default.label),
            value: styles.text.fg.unwrap_or(default.value),
        }
    }
}

/// Return the bottom-right area occupied by a key menu.
///
/// Entries flow down first and then into additional columns. The menu grows to
/// at most 12 rows before adding columns, while always staying inside `area`.
pub fn bottom_right_key_menu_area(area: Rect, data: &KeyMenuData) -> Rect {
    if area.width == 0 || area.height == 0 {
        return area;
    }

    let available_rows = area.height.saturating_sub(2) as usize;
    if available_rows == 0 {
        return area;
    }

    let max_rows = available_rows.min(MAX_VISIBLE_ROWS).max(1);
    let initial_columns = data.len().div_ceil(max_rows).max(1);
    let (_, rows, content_width) = (1..=initial_columns)
        .rev()
        .find_map(|columns| {
            let rows = data.len().div_ceil(columns).max(1);
            let width = content_width(data, columns, rows);
            (width.saturating_add(2) <= area.width as usize).then_some((columns, rows, width))
        })
        .unwrap_or((1, data.len().max(1), widest_entry(data)));

    let title_width = UnicodeWidthStr::width(data.title.as_str()).saturating_add(4);
    let width = content_width
        .saturating_add(2)
        .max(title_width)
        .min(area.width as usize) as u16;
    let height = rows.saturating_add(2).min(area.height as usize) as u16;
    let x = area.x + area.width.saturating_sub(width);
    let y = area.y + area.height.saturating_sub(height).saturating_sub(2);
    Rect::new(x, y, width, height)
}

/// Draw a bottom-right, non-selectable prefix-key menu into `area`.
pub fn render_key_menu(
    frame: &mut Frame,
    area: Rect,
    data: &KeyMenuData,
    theme: &KeyMenuTheme,
) {
    if area.width < 4 || area.height < 3 {
        return;
    }

    let menu_area = bottom_right_key_menu_area(area, data);
    let inner_width = menu_area.width.saturating_sub(2) as usize;
    let inner_height = menu_area.height.saturating_sub(2) as usize;
    let columns = fitting_column_count(data, inner_width, inner_height.max(1));
    let rows = data.len().div_ceil(columns).max(1);
    let widths = column_widths(data, columns, rows);

    frame.render_widget(Clear, menu_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border).bg(theme.background))
        .title(format!(" {} ", data.title))
        .title_style(
            Style::default()
                .fg(theme.title)
                .bg(theme.background)
                .add_modifier(Modifier::BOLD),
        )
        .style(Style::default().bg(theme.background));
    let inner = block.inner(menu_area);
    frame.render_widget(block, menu_area);

    let lines = (0..rows.min(inner.height as usize))
        .map(|row| {
            let mut spans = Vec::new();
            for column in 0..columns {
                if column > 0 {
                    spans.push(Span::raw(" ".repeat(COLUMN_GAP)));
                }
                let index = column * rows + row;
                let Some(entry) = data.entries.get(index) else {
                    continue;
                };
                let label_width = UnicodeWidthStr::width(entry.label.as_str());
                spans.push(Span::styled(
                    entry.label.as_str(),
                    Style::default().fg(theme.label).bg(theme.background),
                ));
                spans.push(Span::raw(" ".repeat(LABEL_VALUE_GAP)));
                spans.push(Span::styled(
                    entry.value.as_str(),
                    Style::default()
                        .fg(theme.value)
                        .bg(theme.background),
                ));
                let used = label_width
                    + LABEL_VALUE_GAP
                    + UnicodeWidthStr::width(entry.value.as_str());
                spans.push(Span::raw(" ".repeat(widths[column].saturating_sub(used))));
            }
            Line::from(spans)
        })
        .collect::<Vec<_>>();

    frame.render_widget(
        Paragraph::new(lines).style(Style::default().bg(theme.background)),
        inner,
    );
}

fn fitting_column_count(data: &KeyMenuData, width: usize, height: usize) -> usize {
    let initial = data.len().div_ceil(height).max(1);
    (1..=initial)
        .rev()
        .find(|columns| {
            let rows = data.len().div_ceil(*columns).max(1);
            content_width(data, *columns, rows) <= width
        })
        .unwrap_or(1)
}

fn content_width(data: &KeyMenuData, columns: usize, rows: usize) -> usize {
    column_widths(data, columns, rows).into_iter().sum::<usize>()
        + COLUMN_GAP.saturating_mul(columns.saturating_sub(1))
}

fn column_widths(data: &KeyMenuData, columns: usize, rows: usize) -> Vec<usize> {
    (0..columns)
        .map(|column| {
            let start = column * rows;
            let end = (start + rows).min(data.len());
            data.entries[start..end]
                .iter()
                .map(entry_width)
                .max()
                .unwrap_or(0)
        })
        .collect()
}

fn widest_entry(data: &KeyMenuData) -> usize {
    data.entries.iter().map(entry_width).max().unwrap_or(0)
}

fn entry_width(entry: &KeyMenuEntry) -> usize {
    UnicodeWidthStr::width(entry.label.as_str())
        + LABEL_VALUE_GAP
        + UnicodeWidthStr::width(entry.value.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn border_and_background_use_the_same_help_style_as_completion_descriptions() {
        let mut styles = ThemeStyles::default();
        styles.background = Style::default().bg(Color::Red);
        styles.popup = Style::default().bg(Color::Blue);
        styles.window = Style::default().fg(Color::Magenta);
        styles.text = Style::default().fg(Color::Yellow);
        styles.help = Style::default().fg(Color::White).bg(Color::DarkGray);
        styles.menu_selected = Style::default().fg(Color::LightGreen).bg(Color::Black);
        styles.line_number_selected = Style::default().fg(Color::LightRed);

        let theme = KeyMenuTheme::from_theme_styles(&styles);

        assert_eq!(theme.background, Color::DarkGray);
        assert_eq!(theme.border, Color::White);
        assert_eq!(theme.title, Color::LightRed);
        assert_eq!(theme.label, Color::LightRed);
    }
}
