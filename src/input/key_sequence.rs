// src/input/key_sequence.rs
use crate::input::KeyChord;
pub use crate::keybindings::ParseKeyError;
use crate::keybindings::key::parse_key_sequence_token;
use crate::keybindings::{Key, KeyStroke, parse_key_sequence, parse_key_stroke};
use crossterm::event::{KeyCode, KeyModifiers};

impl From<KeyStroke> for KeyChord {
    fn from(stroke: KeyStroke) -> Self {
        let code = match stroke.key {
            Key::Char(c) => KeyCode::Char(c),
            Key::F(number) => KeyCode::F(number),
            Key::Enter => KeyCode::Enter,
            Key::Tab => KeyCode::Tab,
            Key::BackTab => KeyCode::BackTab,
            Key::Esc => KeyCode::Esc,
            Key::Backspace => KeyCode::Backspace,
            Key::Up => KeyCode::Up,
            Key::Down => KeyCode::Down,
            Key::Left => KeyCode::Left,
            Key::Right => KeyCode::Right,
            Key::Home => KeyCode::Home,
            Key::End => KeyCode::End,
            Key::PageUp => KeyCode::PageUp,
            Key::PageDown => KeyCode::PageDown,
            Key::Delete => KeyCode::Delete,
            Key::Insert => KeyCode::Insert,
        };
        let mut modifiers = KeyModifiers::empty();
        if stroke.ctrl {
            modifiers |= KeyModifiers::CONTROL;
        }
        if stroke.alt {
            modifiers |= KeyModifiers::ALT;
        }
        if stroke.shift {
            modifiers |= KeyModifiers::SHIFT;
        }
        KeyChord::new(code, modifiers)
    }
}

/// Parse a whitespace-separated chord sequence (e.g. `"ctrl+shift+x z"`),
/// silently dropping any token that does not parse.
///
/// Convenient for trusted, in-code bindings. For user-supplied config where a
/// typo should surface rather than vanish, use [`try_parse_binding`].
pub fn parse_binding(binding: &str) -> Vec<KeyChord> {
    binding
        .split_whitespace()
        .flat_map(|token| parse_key_sequence_token(token).unwrap_or_default())
        .map(KeyChord::from)
        .collect()
}

/// Parse a single chord token (e.g. `"ctrl+s"`), returning `None` if it is not
/// recognised. The strict variant is [`try_parse_key`].
pub fn parse_key(token: &str) -> Option<KeyChord> {
    try_parse_key(token).ok()
}

/// Parse a whitespace-separated chord sequence, returning [`ParseKeyError`] on
/// the first unrecognised token (or if the string has no tokens).
///
/// Use this when binding from a user-editable config or a remap UI so a typo
/// like `"ctrl+shft+x"` is reported instead of silently ignored.
pub fn try_parse_binding(binding: &str) -> Result<Vec<KeyChord>, ParseKeyError> {
    Ok(parse_key_sequence(binding)?
        .into_iter()
        .map(KeyChord::from)
        .collect())
}

/// Parse a single chord token, returning [`ParseKeyError`] when it is not
/// recognised. The lenient variant is [`parse_key`].
pub fn try_parse_key(token: &str) -> Result<KeyChord, ParseKeyError> {
    parse_key_stroke(token).map(KeyChord::from)
}
