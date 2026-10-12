use std::collections::{HashMap, HashSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemeColor {
    Default,
    Black,
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    Gray,
    LightRed,
    LightGreen,
    LightYellow,
    LightBlue,
    LightMagenta,
    LightCyan,
    DarkGray,
    White,
    Indexed(u8),
    Rgb(u8, u8, u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemeModifier {
    Bold,
    Dim,
    Italic,
    Underlined,
    SlowBlink,
    RapidBlink,
    Reversed,
    Hidden,
    CrossedOut,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ThemeStyle {
    pub foreground: Option<ThemeColor>,
    pub background: Option<ThemeColor>,
    pub underline_color: Option<ThemeColor>,
    pub modifiers: Vec<ThemeModifier>,
}

#[derive(Debug, Clone)]
pub struct Theme {
    name: String,
    styles: HashMap<String, ThemeStyle>,
}

impl Theme {
    pub fn empty() -> Self {
        Self {
            name: String::new(),
            styles: HashMap::new(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn get(&self, scope: &str) -> ThemeStyle {
        self.try_get(scope).unwrap_or_default()
    }

    pub fn try_get(&self, scope: &str) -> Option<ThemeStyle> {
        let mut current = scope;
        loop {
            if let Some(style) = self.styles.get(current) {
                return Some(style.clone());
            }
            let Some((parent, _)) = current.rsplit_once('.') else {
                return None;
            };
            current = parent;
        }
    }

    pub fn try_get_exact(&self, scope: &str) -> Option<&ThemeStyle> {
        self.styles.get(scope)
    }

    pub fn styles(&self) -> &HashMap<String, ThemeStyle> {
        &self.styles
    }

    pub fn style_from_scopes(&self, scopes: &[&str]) -> ThemeStyle {
        let mut style = ThemeStyle::default();
        for scope in scopes {
            if let Some(found) = self.try_get(scope) {
                if style.foreground.is_none() {
                    style.foreground = found.foreground;
                }
                if style.background.is_none() {
                    style.background = found.background;
                }
                if style.underline_color.is_none() {
                    style.underline_color = found.underline_color;
                }
                if style.modifiers.is_empty() {
                    style.modifiers = found.modifiers;
                }
                if style.foreground.is_some() && style.background.is_some() {
                    break;
                }
            }
        }
        style
    }
}

#[derive(Debug)]
pub enum ThemeError {
    Toml(toml::de::Error),
    InvalidThemeRoot,
    InvalidInherits { value: toml::Value },
    InvalidPaletteEntry { name: String, value: toml::Value },
    InvalidStyle { scope: String, reason: String },
    UnknownKey { scope: String, key: String },
}

impl fmt::Display for ThemeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Toml(error) => write!(formatter, "invalid theme TOML: {error}"),
            Self::InvalidThemeRoot => write!(formatter, "theme root must be a TOML table"),
            Self::InvalidInherits { value } => {
                write!(
                    formatter,
                    "inherits must be a string, got {:?}",
                    value.type_str()
                )
            }
            Self::InvalidPaletteEntry { name, value } => write!(
                formatter,
                "invalid palette entry {name:?}: expected a color string, got {:?}",
                value.type_str()
            ),
            Self::InvalidStyle { scope, reason } => {
                write!(formatter, "invalid style for scope {scope:?}: {reason}")
            }
            Self::UnknownKey { scope, key } => {
                write!(formatter, "unknown key {key:?} in style {scope:?}")
            }
        }
    }
}

impl std::error::Error for ThemeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Toml(error) => Some(error),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub enum ThemeInheritanceError<E> {
    Theme(ThemeError),
    Source { name: String, source: E },
    Cycle { name: String },
}

pub fn parse_theme(name: &str, source: &str) -> Result<Theme, ThemeError> {
    let value = toml::from_str::<toml::Value>(source).map_err(ThemeError::Toml)?;
    parse_theme_value(name, &value)
}

pub fn parse_theme_value(name: &str, root: &toml::Value) -> Result<Theme, ThemeError> {
    let table = root.as_table().ok_or(ThemeError::InvalidThemeRoot)?;
    let mut palette = builtin_palette();
    if let Some(entries) = table.get("palette").and_then(toml::Value::as_table) {
        for (key, value) in entries {
            let color_name = value
                .as_str()
                .ok_or_else(|| ThemeError::InvalidPaletteEntry {
                    name: key.clone(),
                    value: value.clone(),
                })?;
            let color = resolve_color(color_name, &palette).ok_or_else(|| {
                ThemeError::InvalidPaletteEntry {
                    name: key.clone(),
                    value: value.clone(),
                }
            })?;
            palette.insert(key.clone(), color);
        }
    }

    let mut styles = HashMap::new();
    for (scope, value) in table {
        if matches!(scope.as_str(), "palette" | "inherits" | "rainbow") {
            continue;
        }
        styles.insert(scope.clone(), parse_style(scope, value, &palette)?);
    }
    Ok(Theme {
        name: name.to_string(),
        styles,
    })
}

pub fn resolve_inheritance<E>(
    name: &str,
    root: &toml::Value,
    mut load_parent: impl FnMut(&str) -> Result<toml::Value, E>,
) -> Result<toml::Value, ThemeInheritanceError<E>> {
    let mut visited = HashSet::new();
    visited.insert(name.to_string());
    resolve_inheritance_inner(root, &mut visited, &mut load_parent)
}

fn resolve_inheritance_inner<E>(
    root: &toml::Value,
    visited: &mut HashSet<String>,
    load_parent: &mut impl FnMut(&str) -> Result<toml::Value, E>,
) -> Result<toml::Value, ThemeInheritanceError<E>> {
    let table = root
        .as_table()
        .ok_or(ThemeInheritanceError::Theme(ThemeError::InvalidThemeRoot))?;
    let parent_name = match table.get("inherits") {
        Some(toml::Value::String(name)) => Some(name.as_str()),
        Some(value) => {
            return Err(ThemeInheritanceError::Theme(ThemeError::InvalidInherits {
                value: value.clone(),
            }));
        }
        None => None,
    };
    let Some(parent_name) = parent_name else {
        return Ok(root.clone());
    };
    if !visited.insert(parent_name.to_string()) {
        return Err(ThemeInheritanceError::Cycle {
            name: parent_name.to_string(),
        });
    }
    let parent = load_parent(parent_name).map_err(|source| ThemeInheritanceError::Source {
        name: parent_name.to_string(),
        source,
    })?;
    let parent = resolve_inheritance_inner(&parent, visited, load_parent)?;
    visited.remove(parent_name);
    Ok(merge_theme_values(parent, root.clone()))
}

pub fn merge_theme_values(mut parent: toml::Value, child: toml::Value) -> toml::Value {
    let Some(parent_table) = parent.as_table_mut() else {
        return child;
    };
    let Some(child_table) = child.as_table() else {
        return parent;
    };
    let mut palette = parent_table
        .get("palette")
        .and_then(toml::Value::as_table)
        .cloned()
        .unwrap_or_default();
    if let Some(child_palette) = child_table.get("palette").and_then(toml::Value::as_table) {
        for (key, value) in child_palette {
            palette.insert(key.clone(), value.clone());
        }
    }
    for (key, value) in child_table {
        if key == "palette" {
            parent_table.insert(key.clone(), toml::Value::Table(palette.clone()));
        } else {
            parent_table.insert(key.clone(), value.clone());
        }
    }
    parent
}

fn builtin_palette() -> HashMap<String, ThemeColor> {
    [
        ("default", ThemeColor::Default),
        ("black", ThemeColor::Black),
        ("red", ThemeColor::Red),
        ("green", ThemeColor::Green),
        ("yellow", ThemeColor::Yellow),
        ("blue", ThemeColor::Blue),
        ("magenta", ThemeColor::Magenta),
        ("cyan", ThemeColor::Cyan),
        ("gray", ThemeColor::Gray),
        ("light-red", ThemeColor::LightRed),
        ("light-green", ThemeColor::LightGreen),
        ("light-yellow", ThemeColor::LightYellow),
        ("light-blue", ThemeColor::LightBlue),
        ("light-magenta", ThemeColor::LightMagenta),
        ("light-cyan", ThemeColor::LightCyan),
        ("light-gray", ThemeColor::DarkGray),
        ("white", ThemeColor::White),
    ]
    .into_iter()
    .map(|(name, color)| (name.to_string(), color))
    .collect()
}

fn parse_color(raw: &str) -> Option<ThemeColor> {
    if let Some(hex) = raw.strip_prefix('#') {
        if hex.len() != 6 {
            return None;
        }
        return Some(ThemeColor::Rgb(
            u8::from_str_radix(&hex[0..2], 16).ok()?,
            u8::from_str_radix(&hex[2..4], 16).ok()?,
            u8::from_str_radix(&hex[4..6], 16).ok()?,
        ));
    }
    raw.parse::<u8>().ok().map(ThemeColor::Indexed)
}

fn resolve_color(raw: &str, palette: &HashMap<String, ThemeColor>) -> Option<ThemeColor> {
    palette.get(raw).copied().or_else(|| parse_color(raw))
}

fn parse_modifier(raw: &str) -> Option<ThemeModifier> {
    match raw {
        "bold" => Some(ThemeModifier::Bold),
        "dim" => Some(ThemeModifier::Dim),
        "italic" => Some(ThemeModifier::Italic),
        "underlined" => Some(ThemeModifier::Underlined),
        "slow_blink" | "slow-blink" => Some(ThemeModifier::SlowBlink),
        "rapid_blink" | "rapid-blink" => Some(ThemeModifier::RapidBlink),
        "reversed" => Some(ThemeModifier::Reversed),
        "hidden" => Some(ThemeModifier::Hidden),
        "crossed_out" | "crossed-out" => Some(ThemeModifier::CrossedOut),
        _ => None,
    }
}

fn parse_style(
    scope: &str,
    value: &toml::Value,
    palette: &HashMap<String, ThemeColor>,
) -> Result<ThemeStyle, ThemeError> {
    match value {
        toml::Value::String(color) => Ok(ThemeStyle {
            foreground: Some(resolve_color(color, palette).ok_or_else(|| {
                ThemeError::InvalidStyle {
                    scope: scope.to_string(),
                    reason: format!("unknown color {color:?}"),
                }
            })?),
            ..ThemeStyle::default()
        }),
        toml::Value::Table(table) => parse_style_table(scope, table, palette),
        _ => Err(ThemeError::InvalidStyle {
            scope: scope.to_string(),
            reason: format!("expected string or table, got {:?}", value.type_str()),
        }),
    }
}

fn parse_style_table(
    scope: &str,
    table: &toml::map::Map<String, toml::Value>,
    palette: &HashMap<String, ThemeColor>,
) -> Result<ThemeStyle, ThemeError> {
    for key in table.keys() {
        if !matches!(key.as_str(), "fg" | "bg" | "modifiers" | "underline") {
            return Err(ThemeError::UnknownKey {
                scope: scope.to_string(),
                key: key.clone(),
            });
        }
    }
    let color = |field: &str| -> Result<Option<ThemeColor>, ThemeError> {
        let Some(name) = table.get(field).and_then(toml::Value::as_str) else {
            return Ok(None);
        };
        resolve_color(name, palette)
            .map(Some)
            .ok_or_else(|| ThemeError::InvalidStyle {
                scope: scope.to_string(),
                reason: format!("unknown {field} color {name:?}"),
            })
    };
    let mut style = ThemeStyle {
        foreground: color("fg")?,
        background: color("bg")?,
        ..ThemeStyle::default()
    };
    if let Some(modifiers) = table.get("modifiers").and_then(toml::Value::as_array) {
        for modifier in modifiers {
            let Some(name) = modifier.as_str() else {
                return Err(ThemeError::InvalidStyle {
                    scope: scope.to_string(),
                    reason: "modifiers must be strings".to_string(),
                });
            };
            style.modifiers.push(
                parse_modifier(name).ok_or_else(|| ThemeError::InvalidStyle {
                    scope: scope.to_string(),
                    reason: format!("unknown modifier {name:?}"),
                })?,
            );
        }
    }
    if let Some(underline) = table.get("underline").and_then(toml::Value::as_table) {
        for key in underline.keys() {
            if !matches!(key.as_str(), "color" | "style") {
                return Err(ThemeError::UnknownKey {
                    scope: scope.to_string(),
                    key: format!("underline.{key}"),
                });
            }
        }
        if let Some(name) = underline.get("color").and_then(toml::Value::as_str) {
            style.underline_color =
                Some(
                    resolve_color(name, palette).ok_or_else(|| ThemeError::InvalidStyle {
                        scope: scope.to_string(),
                        reason: format!("unknown underline color {name:?}"),
                    })?,
                );
        }
        if !style.modifiers.contains(&ThemeModifier::Underlined) {
            style.modifiers.push(ThemeModifier::Underlined);
        }
    }
    Ok(style)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_neutral_theme_styles() {
        let theme = parse_theme(
            "sample",
            "\"ui.background\" = { bg = \"#112233\" }\n\"ui.text\" = \"white\"\n\"ui.text.focus\" = { fg = \"2\", modifiers = [\"bold\"] }\n",
        )
        .unwrap();

        assert_eq!(
            theme.get("ui.background").background,
            Some(ThemeColor::Rgb(17, 34, 51))
        );
        assert_eq!(
            theme.get("ui.text.focus").foreground,
            Some(ThemeColor::Indexed(2))
        );
        assert_eq!(theme.get("ui.text.focus").modifiers, [ThemeModifier::Bold]);
    }

    #[test]
    fn resolves_inheritance_from_a_caller_source() {
        let child = toml::from_str::<toml::Value>(
            "inherits = \"parent\"\n\"ui.text\" = \"blue\"\n[palette]\naccent = \"#abcdef\"\n",
        )
        .unwrap();
        let parent = toml::from_str::<toml::Value>(
            "\"ui.background\" = { bg = \"black\" }\n\"ui.text\" = \"white\"\n",
        )
        .unwrap();
        let resolved = resolve_inheritance("child", &child, |name| {
            assert_eq!(name, "parent");
            Ok::<_, ()>(parent.clone())
        })
        .unwrap();
        let theme = parse_theme_value("child", &resolved).unwrap();

        assert_eq!(theme.get("ui.text").foreground, Some(ThemeColor::Blue));
        assert_eq!(
            theme.get("ui.background").background,
            Some(ThemeColor::Black)
        );
    }
}
