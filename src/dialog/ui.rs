// src/dialog/ui.rs
//! Ratatui renderer for [`DialogData`].

use crate::dialog::DialogData;
use crate::theme::ThemeStyles;
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Margin, Rect},
    style::{Color, Modifier, Style},
    text::Text,
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap},
};

pub type DialogButtonRenderer<'a> = dyn FnMut(&mut Frame, Rect, &str, bool, &DialogTheme) + 'a;

/// Colors used by [`render_dialog`]. `Default` uses terminal-neutral colors so
/// the dialog looks reasonable on any theme; override fields to match your app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogTheme {
    pub background: Color,
    pub border: Color,
    pub border_active: Color,
    pub title: Color,
    pub text: Color,
    pub button: Color,
    pub button_active: Color,
}

/// Classify a dialog purpose so [`DialogTheme::themed`] can pick semantic colors.
pub enum DialogPurposeClass {
    Success,
    Failure,
    Neutral,
}

/// Implement on your purpose type so the dialog theme can derive colors from it.
///
/// The default returns [`DialogPurposeClass::Neutral`] for all purposes —
/// override [`class`](DialogPurposeStyle::class) to return
/// [`DialogPurposeClass::Failure`] for error states.
pub trait DialogPurposeStyle {
    fn class(&self) -> DialogPurposeClass {
        DialogPurposeClass::Neutral
    }
}

impl DialogTheme {
    fn highlighted_text(styles: &ThemeStyles, fallback: Color) -> Color {
        styles
            .line_number_selected
            .fg
            .or(styles.menu_selected.fg)
            .or(styles.text_focus.fg)
            .unwrap_or(fallback)
    }

    /// Build a [`DialogTheme`] with colors driven by the dialog's purpose.
    ///
    /// `purpose` is classified via [`DialogPurposeStyle`]: `Failure` gets
    /// `error_color`, `Success` gets `success_color`, `Neutral` and `None` get
    /// `text_color`. The chosen foreground is applied to the dialog border,
    /// title, text, and inactive buttons.
    pub fn themed<D: DialogPurposeStyle>(
        text_color: Color,
        error_color: Color,
        success_color: Color,
        background: Color,
        button_active: Color,
        purpose: Option<D>,
    ) -> Self {
        let fg = match purpose.as_ref().map(|p| p.class()) {
            Some(DialogPurposeClass::Success) => success_color,
            Some(DialogPurposeClass::Failure) => error_color,
            _ => text_color,
        };
        Self {
            background,
            border: fg,
            border_active: fg,
            title: fg,
            text: fg,
            button: fg,
            button_active,
        }
    }

    /// Derive dialog colors from typed [`ThemeStyles`].
    ///
    /// Each field picks the most semantically appropriate color from the
    /// theme role cache, falling back to the built-in default when a style
    /// has no color set.
    pub fn from_theme_styles(styles: &ThemeStyles) -> Self {
        let default = Self::default();
        Self {
            background: styles.background.bg.unwrap_or(default.background),
            border: styles
                .muted
                .fg
                .unwrap_or(styles.text.fg.unwrap_or(default.border)),
            border_active: styles.text_focus.fg.unwrap_or(default.border_active),
            title: Self::highlighted_text(styles, default.title),
            text: styles.text.fg.unwrap_or(default.text),
            button: styles.text.fg.unwrap_or(default.button),
            button_active: Self::highlighted_text(styles, default.button_active),
        }
    }

    /// Build a [`DialogTheme`] styled with the `error` role from [`ThemeStyles`].
    ///
    /// The error foreground colour is used for border, title, text, and
    /// inactive buttons. Background and button-active colours follow the same
    /// defaults as [`from_theme_styles`](Self::from_theme_styles).
    pub fn error_styled(styles: &ThemeStyles) -> Self {
        let default = Self::default();
        let fg = styles
            .error
            .fg
            .unwrap_or(styles.text.fg.unwrap_or(default.text));
        Self {
            background: styles.background.bg.unwrap_or(default.background),
            border: fg,
            border_active: fg,
            title: fg,
            text: fg,
            button: fg,
            button_active: Self::highlighted_text(styles, default.button_active),
        }
    }

    /// Build a [`DialogTheme`] styled with the `success` role from [`ThemeStyles`].
    ///
    /// The success foreground colour is used for border, title, text, and
    /// inactive buttons. Background and button-active colours follow the same
    /// defaults as [`from_theme_styles`](Self::from_theme_styles).
    pub fn success_styled(styles: &ThemeStyles) -> Self {
        let default = Self::default();
        let fg = styles
            .success
            .fg
            .unwrap_or(styles.text.fg.unwrap_or(default.text));
        Self {
            background: styles.background.bg.unwrap_or(default.background),
            border: fg,
            border_active: fg,
            title: fg,
            text: fg,
            button: fg,
            button_active: Self::highlighted_text(styles, default.button_active),
        }
    }
}

impl Default for DialogTheme {
    fn default() -> Self {
        Self {
            background: Color::Reset,
            border: Color::DarkGray,
            border_active: Color::Cyan,
            title: Color::Cyan,
            text: Color::Reset,
            button: Color::Gray,
            button_active: Color::Cyan,
        }
    }
}

/// Draw a centered modal dialog into `area`.
///
/// `active_button` is the index of the highlighted button — read it from the
/// focus manager (see [`crate::dialog::active_button`]). The dialog is centered
/// within `area`, so pass the full frame area for a true modal.
pub fn render_dialog<D>(
    f: &mut Frame,
    area: Rect,
    data: &DialogData<D>,
    active_button: usize,
    theme: &DialogTheme,
) {
    render_dialog_with_button_renderer(
        f,
        area,
        data,
        active_button,
        theme,
        &mut render_default_dialog_button,
    );
}

/// Shorthand for [`render_dialog`] that uses the error semantic color from
/// [`ThemeStyles`] for the dialog chrome.
pub fn render_dialog_error<D>(
    f: &mut Frame,
    area: Rect,
    data: &DialogData<D>,
    active_button: usize,
    styles: &ThemeStyles,
) {
    render_dialog(
        f,
        area,
        data,
        active_button,
        &DialogTheme::error_styled(styles),
    );
}

/// Shorthand for [`render_dialog`] that uses the success semantic color from
/// [`ThemeStyles`] for the dialog chrome.
pub fn render_dialog_success<D>(
    f: &mut Frame,
    area: Rect,
    data: &DialogData<D>,
    active_button: usize,
    styles: &ThemeStyles,
) {
    render_dialog(
        f,
        area,
        data,
        active_button,
        &DialogTheme::success_styled(styles),
    );
}

pub fn render_dialog_with_button_renderer<D>(
    f: &mut Frame,
    area: Rect,
    data: &DialogData<D>,
    active_button: usize,
    theme: &DialogTheme,
    render_button: &mut DialogButtonRenderer<'_>,
) {
    let message_height = data.message.lines().count().max(1) as u16;
    let button_row_height = if data.buttons.is_empty() { 0 } else { 3 };
    // borders (2) + inner vertical margin (2) + message + buttons.
    let total_height = (message_height + button_row_height + 4).min(area.height.max(3));

    let width = (area.width * 60 / 100).clamp(20, area.width);
    let x = area.x + (area.width.saturating_sub(width)) / 2;
    let y = area.y + (area.height.saturating_sub(total_height)) / 2;
    let dialog_area = Rect::new(x, y, width, total_height);

    f.render_widget(Clear, dialog_area);
    f.render_widget(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(theme.border_active))
            .title(format!(" {} ", data.title))
            .title_style(
                Style::default()
                    .fg(theme.title)
                    .add_modifier(Modifier::BOLD),
            )
            .style(Style::default().bg(theme.background)),
        dialog_area,
    );

    let inner = dialog_area.inner(Margin {
        horizontal: 2,
        vertical: 1,
    });

    if data.is_loading {
        f.render_widget(
            Paragraph::new(data.message.as_str())
                .style(
                    Style::default()
                        .fg(theme.text)
                        .add_modifier(Modifier::ITALIC),
                )
                .alignment(Alignment::Center)
                .wrap(Wrap { trim: true }),
            inner,
        );
        return;
    }

    let mut constraints = vec![Constraint::Min(message_height.max(1))];
    if button_row_height > 0 {
        constraints.push(Constraint::Length(button_row_height));
    }
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints)
        .split(inner);

    f.render_widget(
        Paragraph::new(Text::from(data.message.as_str()))
            .style(Style::default().fg(theme.text))
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
        chunks[0],
    );

    if data.buttons.is_empty() || chunks.len() < 2 {
        return;
    }

    let count = data.buttons.len();
    let button_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(vec![Constraint::Ratio(1, count as u32); count])
        .horizontal_margin(1)
        .split(chunks[1]);

    for (i, label) in data.buttons.iter().enumerate() {
        let active = i == active_button;
        render_button(f, button_chunks[i], label.as_str(), active, theme);
    }
}

/// Shorthand for [`render_dialog_with_button_renderer`] that uses the
/// error semantic color from [`ThemeStyles`] for the dialog and custom button
/// renderer theme.
pub fn render_dialog_error_with_button_renderer<D>(
    f: &mut Frame,
    area: Rect,
    data: &DialogData<D>,
    active_button: usize,
    styles: &ThemeStyles,
    render_button: &mut DialogButtonRenderer<'_>,
) {
    render_dialog_with_button_renderer(
        f,
        area,
        data,
        active_button,
        &DialogTheme::error_styled(styles),
        render_button,
    );
}

/// Shorthand for [`render_dialog_with_button_renderer`] that uses the
/// success semantic color from [`ThemeStyles`] for the dialog and custom button
/// renderer theme.
pub fn render_dialog_success_with_button_renderer<D>(
    f: &mut Frame,
    area: Rect,
    data: &DialogData<D>,
    active_button: usize,
    styles: &ThemeStyles,
    render_button: &mut DialogButtonRenderer<'_>,
) {
    render_dialog_with_button_renderer(
        f,
        area,
        data,
        active_button,
        &DialogTheme::success_styled(styles),
        render_button,
    );
}

fn render_default_dialog_button(
    f: &mut Frame,
    area: Rect,
    label: &str,
    active: bool,
    theme: &DialogTheme,
) {
    let (text_style, border_style) = if active {
        (
            Style::default()
                .fg(theme.button_active)
                .add_modifier(Modifier::BOLD),
            Style::default().fg(theme.border_active),
        )
    } else {
        (
            Style::default().fg(theme.button),
            Style::default().fg(theme.border),
        )
    };
    f.render_widget(
        Paragraph::new(label)
            .alignment(Alignment::Center)
            .style(text_style)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(border_style),
            ),
        area,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generic_highlighted_text_uses_the_highlighted_line_foreground() {
        let mut styles = ThemeStyles::default();
        styles.text = Style::default().fg(Color::White);
        styles.text_focus = Style::default().fg(Color::Yellow);
        styles.selection = Style::default().bg(Color::Blue);
        styles.menu_selected = Style::default().fg(Color::LightGreen).bg(Color::Black);
        styles.line_number_selected = Style::default().fg(Color::LightRed);

        let theme = DialogTheme::from_theme_styles(&styles);

        assert_eq!(theme.title, Color::LightRed);
        assert_eq!(theme.button_active, Color::LightRed);
        assert_eq!(theme.text, Color::White);
    }

    #[test]
    fn purpose_titles_stay_semantic_while_active_button_text_uses_highlight_color() {
        let mut styles = ThemeStyles::default();
        styles.text = Style::default().fg(Color::White);
        styles.error = Style::default().fg(Color::Red);
        styles.success = Style::default().fg(Color::Green);
        styles.menu_selected = Style::default().fg(Color::LightBlue).bg(Color::Black);
        styles.line_number_selected = Style::default().fg(Color::Yellow);

        let error = DialogTheme::error_styled(&styles);
        assert_eq!(error.title, Color::Red);
        assert_eq!(error.button_active, Color::Yellow);

        let success = DialogTheme::success_styled(&styles);
        assert_eq!(success.title, Color::Green);
        assert_eq!(success.button_active, Color::Yellow);
    }
}
