// src/keybindings/key.rs
//! Key binding strings parsed into plain data, independent of any terminal backend.

use std::fmt;

/// Why a binding string failed to parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseKeyError {
    /// The binding string was empty or contained no tokens.
    Empty,
    /// A token could not be recognised as a key (a typo, or a multi-character
    /// name that is not a known key). Carries the offending token.
    UnknownKey(String),
}

impl fmt::Display for ParseKeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseKeyError::Empty => write!(f, "empty key binding"),
            ParseKeyError::UnknownKey(token) => write!(f, "unrecognised key token: {token:?}"),
        }
    }
}

impl std::error::Error for ParseKeyError {}

/// A key a binding string can name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    Char(char),
    F(u8),
    Enter,
    Tab,
    BackTab,
    Esc,
    Backspace,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Delete,
    Insert,
}

/// One key press with its modifiers. `meta` in a binding string means `alt`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyStroke {
    pub key: Key,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

/// Parse a whitespace-separated sequence (e.g. `"ctrl+shift+x z"`), returning
/// [`ParseKeyError`] on the first unrecognised token or if it has no tokens.
pub fn parse_key_sequence(binding: &str) -> Result<Vec<KeyStroke>, ParseKeyError> {
    let strokes = binding
        .split_whitespace()
        .map(parse_key_sequence_token)
        .collect::<Result<Vec<_>, _>>()?;
    let strokes = strokes.into_iter().flatten().collect::<Vec<_>>();
    if strokes.is_empty() {
        return Err(ParseKeyError::Empty);
    }
    Ok(strokes)
}

/// Parse one whitespace-free token, which may itself be a `+`-joined sequence.
pub(crate) fn parse_key_sequence_token(token: &str) -> Result<Vec<KeyStroke>, ParseKeyError> {
    if token == "+" {
        return parse_key_stroke(token).map(|key| vec![key]);
    }
    if let Some(prefix) = token.strip_suffix("++") {
        if prefix.is_empty() {
            return Err(ParseKeyError::UnknownKey(token.to_string()));
        }
        // Only modifiers before `++` (e.g. `ctrl++`) form a single chord; otherwise treat
        // the prefix as a `+`-joined sequence ending with a literal `+` (e.g. `space++`).
        if prefix.split('+').all(is_modifier) {
            return parse_key_stroke(token).map(|key| vec![key]);
        }
        let mut strokes = parse_key_sequence_token(prefix)
            .map_err(|_| ParseKeyError::UnknownKey(token.to_string()))?;
        strokes.push(parse_key_stroke("+")?);
        return Ok(strokes);
    }
    let parts = token.split('+').collect::<Vec<_>>();
    if parts.len() <= 1 || is_modifier_sequence(&parts) {
        return parse_key_stroke(token).map(|key| vec![key]);
    }

    parts
        .into_iter()
        .map(parse_key_stroke)
        .collect::<Result<Vec<_>, _>>()
        // A failure here means the token is neither a valid chord nor a valid
        // sequence (e.g. a typo'd modifier like `ctrl+shft+x`). Report the whole
        // token the user wrote, not the fragment that happened to fail first.
        .map_err(|_| ParseKeyError::UnknownKey(token.to_string()))
}

fn is_modifier_sequence(parts: &[&str]) -> bool {
    parts
        .iter()
        .take(parts.len().saturating_sub(1))
        .all(|part| is_modifier(part))
}

fn is_modifier(part: &str) -> bool {
    matches!(
        part.to_ascii_lowercase().as_str(),
        "ctrl" | "control" | "alt" | "meta" | "shift"
    )
}

/// Parse a single chord token, returning [`ParseKeyError`] when it is not recognised.
pub fn parse_key_stroke(token: &str) -> Result<KeyStroke, ParseKeyError> {
    let (mut ctrl, mut alt, mut shift) = (false, false, false);
    let mut key = token.trim();
    if key.is_empty() {
        return Err(ParseKeyError::Empty);
    }

    while let Some((prefix, rest)) = key.split_once('+') {
        match prefix.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => ctrl = true,
            "alt" | "meta" => alt = true,
            "shift" => shift = true,
            // Not a modifier — the remainder (including this prefix, e.g. the
            // literal `+` key) is the key code.
            _ => break,
        }
        key = rest;
    }

    let unknown = || ParseKeyError::UnknownKey(token.to_string());
    let key = match key.to_ascii_lowercase().as_str() {
        "enter" | "return" => Key::Enter,
        "tab" => Key::Tab,
        "backtab" => Key::BackTab,
        "esc" | "escape" => Key::Esc,
        "backspace" | "bs" => Key::Backspace,
        "space" => Key::Char(' '),
        "plus" => Key::Char('+'),
        "up" => Key::Up,
        "down" => Key::Down,
        "left" => Key::Left,
        "right" => Key::Right,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" | "page_up" => Key::PageUp,
        "pagedown" | "page_down" => Key::PageDown,
        "delete" | "del" => Key::Delete,
        "insert" | "ins" => Key::Insert,
        // Function keys `f1`..`f12`. A bare `f` falls through to the single
        // character branch below so it can still be bound as the letter.
        text if text.starts_with('f') && text.len() > 1 => {
            let number = text[1..].parse().map_err(|_| unknown())?;
            Key::F(number)
        }
        _ => {
            let mut chars = key.chars();
            let first = chars.next().ok_or_else(unknown)?;
            if chars.next().is_some() {
                return Err(unknown());
            }
            // A capital letter is its shifted key: `G` is `shift+g`.
            shift |= first.is_ascii_uppercase();
            Key::Char(first.to_ascii_lowercase())
        }
    };

    let (key, shift) = if key == Key::Tab && shift {
        (Key::BackTab, false)
    } else {
        (key, shift)
    };

    Ok(KeyStroke {
        key,
        ctrl,
        alt,
        shift,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stroke(key: Key) -> KeyStroke {
        KeyStroke {
            key,
            ctrl: false,
            alt: false,
            shift: false,
        }
    }

    #[test]
    fn parses_chords_and_sequences() {
        assert_eq!(
            parse_key_sequence("ctrl+shift+x z").unwrap(),
            vec![
                KeyStroke {
                    ctrl: true,
                    shift: true,
                    ..stroke(Key::Char('x'))
                },
                stroke(Key::Char('z')),
            ]
        );
        assert_eq!(
            parse_key_sequence("space+b+n").unwrap(),
            vec![
                stroke(Key::Char(' ')),
                stroke(Key::Char('b')),
                stroke(Key::Char('n')),
            ]
        );
        assert_eq!(parse_key_sequence("f12").unwrap(), vec![stroke(Key::F(12))]);
        assert_eq!(
            parse_key_sequence("meta+.").unwrap(),
            vec![KeyStroke {
                alt: true,
                ..stroke(Key::Char('.'))
            }]
        );
    }

    #[test]
    fn c_m_and_s_are_plain_letters() {
        for letter in ['c', 'm', 's'] {
            assert_eq!(
                parse_key_sequence(&format!("{letter}+e")).unwrap(),
                vec![stroke(Key::Char(letter)), stroke(Key::Char('e'))]
            );
        }
    }

    #[test]
    fn a_capital_letter_is_its_shifted_key() {
        assert_eq!(parse_key_sequence("G"), parse_key_sequence("shift+g"));
        assert_eq!(parse_key_sequence("g G"), parse_key_sequence("g shift+g"));
        assert_eq!(parse_key_sequence("Home"), parse_key_sequence("home"));
    }

    #[test]
    fn shift_tab_is_backtab() {
        assert_eq!(
            parse_key_sequence("shift+tab").unwrap(),
            vec![stroke(Key::BackTab)]
        );
    }

    #[test]
    fn parses_literal_plus_key() {
        assert_eq!(parse_key_sequence("+").unwrap(), vec![stroke(Key::Char('+'))]);
        assert_eq!(parse_key_sequence("plus").unwrap(), vec![stroke(Key::Char('+'))]);
        assert_eq!(
            parse_key_sequence("ctrl++").unwrap(),
            vec![KeyStroke {
                ctrl: true,
                ..stroke(Key::Char('+'))
            }]
        );
        assert_eq!(
            parse_key_sequence("ctrl+shift++").unwrap(),
            vec![KeyStroke {
                ctrl: true,
                shift: true,
                ..stroke(Key::Char('+'))
            }]
        );
        assert_eq!(parse_key_sequence("ctrl+plus"), parse_key_sequence("ctrl++"));
        assert_eq!(
            parse_key_sequence("space++").unwrap(),
            vec![stroke(Key::Char(' ')), stroke(Key::Char('+'))]
        );
        assert_eq!(
            parse_key_sequence("space+b++").unwrap(),
            vec![stroke(Key::Char(' ')), stroke(Key::Char('b')), stroke(Key::Char('+'))]
        );
        assert_eq!(parse_key_sequence("space+plus"), parse_key_sequence("space++"));
        assert_eq!(
            parse_key_sequence("++"),
            Err(ParseKeyError::UnknownKey("++".to_string()))
        );
        assert_eq!(
            parse_key_sequence("ctrl+shft++"),
            Err(ParseKeyError::UnknownKey("ctrl+shft++".to_string()))
        );
    }

    #[test]
    fn rejects_empty_and_unknown_keys() {
        assert_eq!(parse_key_sequence("  "), Err(ParseKeyError::Empty));
        assert_eq!(
            parse_key_sequence("ctrl+shft+x"),
            Err(ParseKeyError::UnknownKey("ctrl+shft+x".to_string()))
        );
        assert_eq!(
            parse_key_sequence("notakey"),
            Err(ParseKeyError::UnknownKey("notakey".to_string()))
        );
    }
}
