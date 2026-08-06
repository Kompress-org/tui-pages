// src/completion_menu/ui.rs
//! Ratatui renderer for a compact completion list.

use crate::completion_menu::CompletionMenuData;
use crate::theme::ThemeStyles;
use ratatui::{
    Frame,
    layout::{Margin, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
};
use unicode_width::UnicodeWidthChar;

const CELL_PADDING: usize = 2;
const DESCRIPTION_MAX_WIDTH: u16 = 90;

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
                .menu
                .bg
                .or(styles.background.bg)
                .unwrap_or(default.background),
            value: styles.menu.fg.or(styles.text.fg).unwrap_or(default.value),
            selected: if styles.menu_selected == Style::default() {
                default.selected
            } else {
                styles.menu_selected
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
                .help
                .bg
                .or(styles.background.bg)
                .unwrap_or(default.background),
            border: styles.help.fg.or(styles.text.fg).unwrap_or(default.border),
            text: styles.help.fg.or(styles.text.fg).unwrap_or(default.text),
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
    frame.render_widget(
        Block::default().style(Style::default().bg(theme.background)),
        area,
    );
    let rows = area.height as usize;
    let columns = grid_column_count(data, area.width as usize, rows);
    let capacity = rows.saturating_mul(columns).max(1);
    let selected = data.selected_index().unwrap_or(0);
    let page_start = selected / capacity * capacity;
    let base_width = area.width as usize / columns;
    let extra_width = area.width as usize % columns;
    let mut x = area.x;
    for column in 0..columns {
        let cell_width = base_width + usize::from(column < extra_width);
        let cell_width = u16::try_from(cell_width).unwrap_or(u16::MAX);
        for row in 0..rows {
            let index = page_start + column * rows + row;
            let entry = data.entries().get(index);
            let is_selected = entry.is_some() && index == selected;
            let normal_style = Style::default().fg(theme.value).bg(theme.background);
            let style = if is_selected {
                theme.selected
            } else {
                normal_style
            };
            let cell_area = Rect::new(x, area.y.saturating_add(row as u16), cell_width, 1);
            if let Some(entry) = entry {
                frame.render_widget(
                    Paragraph::new(Line::from(Span::styled(
                        clipped_text(&entry.value, cell_width as usize),
                        style,
                    )))
                    .style(normal_style),
                    cell_area,
                );
            }
        }
        x = x.saturating_add(cell_width);
    }
}

fn grid_column_count(data: &CompletionMenuData, width: usize, rows: usize) -> usize {
    if data.is_empty() || width == 0 || rows == 0 {
        return 1;
    }

    let widest_cell = data
        .preferred_value_width()
        .saturating_add(CELL_PADDING)
        .max(1);
    (width / widest_cell).max(1)
}

fn clipped_text(value: &str, width: usize) -> String {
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

    let area = Rect::new(
        area.x,
        area.y,
        area.width.min(DESCRIPTION_MAX_WIDTH),
        area.height,
    );
    frame.render_widget(Clear, area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border).bg(theme.background))
        .style(Style::default().bg(theme.background));
    let inner = block.inner(area).inner(Margin::new(1, 0));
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
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn menu_height_is_bounded_without_a_border() {
        let menu = CompletionMenuData::new([
            CompletionEntry::new("write", "Save"),
            CompletionEntry::new("quit", "Exit"),
            CompletionEntry::new("theme", "Change theme"),
        ]);

        assert_eq!(completion_menu_height(&menu, 2), 2);
        assert_eq!(completion_menu_height(&menu, 10), 3);
        assert_eq!(
            completion_menu_height(&CompletionMenuData::default(), 10),
            0
        );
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

        assert!(grid_column_count(&menu, 40, 4) > 1);
        assert_eq!(grid_column_count(&menu, 2, 4), 1);
    }

    #[test]
    fn one_filtered_entry_keeps_the_full_menu_column_width() {
        let mut menu = CompletionMenuData::new([
            CompletionEntry::new("q", "Quit"),
            CompletionEntry::new("write-quit-all", "Save and exit"),
        ]);
        let full_columns = grid_column_count(&menu, 80, 10);

        menu.set_entries([CompletionEntry::new("q", "Quit")]);

        assert_eq!(grid_column_count(&menu, 80, 10), full_columns);
    }

    #[test]
    fn command_text_is_clipped_to_its_cell_width() {
        assert_eq!(clipped_text("quit", 2), "qu");
        assert_eq!(
            unicode_width::UnicodeWidthStr::width(clipped_text("界界", 3).as_str()),
            2
        );
    }

    #[test]
    fn helix_theme_roles_drive_completion_colors() {
        let mut styles = ThemeStyles::default();
        styles.background = Style::default().bg(Color::Red);
        styles.popup = Style::default().fg(Color::Blue).bg(Color::Blue);
        styles.menu = Style::default().fg(Color::Yellow).bg(Color::Green);
        styles.menu_selected = Style::default().fg(Color::Black).bg(Color::Cyan);
        styles.window = Style::default().fg(Color::Magenta);
        styles.help = Style::default().fg(Color::White).bg(Color::DarkGray);

        let menu = CompletionMenuTheme::from_theme_styles(&styles);
        assert_eq!(menu.background, Color::Green);
        assert_eq!(menu.value, Color::Yellow);
        assert_eq!(menu.selected, styles.menu_selected);

        let description = CompletionDescriptionTheme::from_theme_styles(&styles);
        assert_eq!(description.background, Color::DarkGray);
        assert_eq!(description.border, Color::White);
        assert_eq!(description.text, Color::White);
    }

    #[test]
    fn selection_style_covers_only_the_completion_text() {
        let data = CompletionMenuData::new([CompletionEntry::new("bn", "Next buffer")]);
        let theme = CompletionMenuTheme {
            background: Color::Red,
            value: Color::White,
            selected: Style::default().fg(Color::Black).bg(Color::Cyan),
        };
        let mut terminal = Terminal::new(TestBackend::new(10, 1)).unwrap();

        terminal
            .draw(|frame| render_completion_menu(frame, frame.area(), &data, &theme))
            .unwrap();

        let buffer = terminal.backend().buffer();
        assert_eq!(buffer[(0, 0)].bg, Color::Cyan);
        assert_eq!(buffer[(1, 0)].bg, Color::Cyan);
        assert_eq!(buffer[(2, 0)].bg, Color::Red);
    }

    #[test]
    fn description_uses_rounded_bordered_ninety_column_window_with_inner_margin() {
        let data = CompletionMenuData::new([CompletionEntry::new("write", "Save")]);
        let theme = CompletionDescriptionTheme {
            background: Color::DarkGray,
            border: Color::Yellow,
            text: Color::White,
        };
        let mut terminal = Terminal::new(TestBackend::new(100, 3)).unwrap();

        terminal
            .draw(|frame| render_completion_description(frame, frame.area(), &data, &theme))
            .unwrap();

        let buffer = terminal.backend().buffer();
        assert_eq!(buffer[(0, 0)].symbol(), "╭");
        assert_eq!(buffer[(89, 0)].symbol(), "╮");
        assert_eq!(buffer[(90, 0)].symbol(), " ");
        assert_eq!(buffer[(1, 1)].symbol(), " ");
        assert_eq!(buffer[(2, 1)].symbol(), "S");
        assert_eq!(buffer[(0, 0)].fg, Color::Yellow);
    }
}
