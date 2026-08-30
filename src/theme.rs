// src/theme.rs
//! Helix-compatible theme loader.
//!
//! Reads Helix theme TOML files and exposes parsed [`ratatui::style::Style`]
//! values keyed by scope name. Supports `inherits` for theme layering and
//! dot-delimited scope fallback (`ui.text.focus` → `ui.text` → `ui`).

use std::collections::{HashMap, HashSet};
use std::env;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use ratatui::style::{Color, Modifier, Style};

// ---------------------------------------------------------------------------
// Error
// ---------------------------------------------------------------------------

/// Errors that can occur during theme loading.
#[derive(Debug)]
pub enum ThemeError {
    /// An I/O error reading a theme file.
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    /// A TOML syntax error.
    ParseToml {
        path: PathBuf,
        source: toml::de::Error,
    },
    /// The requested theme name was not found in any search directory.
    MissingTheme { name: String },
    /// Inheritance cycle detected (A inherits B inherits A).
    InheritanceCycle { name: String },
    /// The TOML root is not a table.
    InvalidThemeRoot,
    /// The `inherits` key has an unexpected type.
    InvalidInherits { value: toml::Value },
    /// A `[palette]` entry is not a valid color string.
    InvalidPaletteEntry { name: String, value: toml::Value },
    /// A style scope entry is malformed.
    InvalidStyle { scope: String, reason: String },
    /// Unknown keys in a style or underline table.
    UnknownKey { scope: String, key: String },
}

impl fmt::Display for ThemeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => {
                write!(f, "failed to read {}: {}", path.display(), source)
            }
            Self::ParseToml { path, source } => {
                write!(f, "failed to parse {}: {}", path.display(), source)
            }
            Self::MissingTheme { name } => {
                write!(f, "theme {name:?} not found in any search directory")
            }
            Self::InheritanceCycle { name } => {
                write!(f, "inheritance cycle detected for theme {name:?}")
            }
            Self::InvalidThemeRoot => {
                write!(f, "theme root must be a TOML table")
            }
            Self::InvalidInherits { value } => {
                write!(f, "inherits must be a string, got {:?}", value.type_str())
            }
            Self::InvalidPaletteEntry { name, value } => {
                write!(
                    f,
                    "invalid palette entry {name:?}: expected a string, got {:?}",
                    value.type_str()
                )
            }
            Self::InvalidStyle { scope, reason } => {
                write!(f, "invalid style for scope {scope:?}: {reason}")
            }
            Self::UnknownKey { scope, key } => {
                write!(f, "unknown key {key:?} in style table for scope {scope:?}")
            }
        }
    }
}

impl std::error::Error for ThemeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::ParseToml { source, .. } => Some(source),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// TOML merging for inheritance
// ---------------------------------------------------------------------------

/// Merge child theme TOML into parent TOML for inheritance.
///
/// Rules:
/// - Child keys (except `palette`) overwrite parent keys.
/// - `[palette]` tables are merged entry-by-entry so the child can override
///   individual colors without dropping unrelated parent entries.
/// - Metadata such as `inherits` remains in the merged document and is ignored
///   by final style parsing.
fn merge_theme_values(parent: toml::Value, child: toml::Value) -> toml::Value {
    ux_config::theme::merge_theme_values(parent, child)
}

// ---------------------------------------------------------------------------
// Theme (the parsed result)
// ---------------------------------------------------------------------------

/// A parsed Helix-compatible theme.
///
/// Contains resolved [`Style`]s keyed by scope name (e.g. `"ui.text"`).
#[derive(Debug, Clone)]
pub struct Theme {
    name: String,
    styles: HashMap<String, Style>,
}

impl Theme {
    /// Create an empty theme with no styles. Useful as a placeholder for
    /// built-in / fallback theme structs.
    pub fn empty() -> Self {
        Self {
            name: String::new(),
            styles: HashMap::new(),
        }
    }

    /// The theme name (filename stem, e.g. `"catppuccin_mocha"`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Look up a style by exact scope name. Returns [`Style::default()`] if
    /// not found.
    pub fn get(&self, scope: &str) -> Style {
        self.try_get(scope).unwrap_or_default()
    }

    /// Look up a style with dot-delimited fallback:
    /// `ui.text.focus` → `ui.text` → `ui` → none.
    pub fn try_get(&self, scope: &str) -> Option<Style> {
        let mut current = scope;
        loop {
            if let Some(style) = self.try_get_exact(current) {
                return Some(style);
            }
            let Some((parent, _)) = current.rsplit_once('.') else {
                return None;
            };
            current = parent;
        }
    }

    /// Look up a style by exact scope name with no fallback.
    pub fn try_get_exact(&self, scope: &str) -> Option<Style> {
        self.styles.get(scope).copied()
    }

    /// Borrow the full styles map.
    pub fn styles(&self) -> &HashMap<String, Style> {
        &self.styles
    }

    /// Resolve the first usable style for a typed theme role.
    pub fn role(&self, role: ThemeRole) -> Style {
        let style = self.style_from_scopes(role.scopes());
        match role {
            // These roles color markers, gutters, and message text. Their
            // `diagnostic.*` fallback scopes carry Helix's in-text undercurl,
            // which must not leak onto plain UI text.
            ThemeRole::Warning
            | ThemeRole::Error
            | ThemeRole::Info
            | ThemeRole::Hint
            | ThemeRole::Success => style.remove_modifier(Modifier::UNDERLINED),
            _ => style,
        }
    }

    /// Resolve the first usable style across a fallback list of Helix scopes.
    ///
    /// Later scopes patch earlier missing fields only; lookup stops once both
    /// foreground and background are known.
    pub fn style_from_scopes(&self, scopes: &[&str]) -> Style {
        let mut style = Style::default();
        for scope in scopes {
            if let Some(found) = self.try_get(scope) {
                style = patch_missing_style(style, found);
                if style.fg.is_some() && style.bg.is_some() {
                    break;
                }
            }
        }
        style
    }
}

fn patch_missing_style(mut style: Style, fallback: Style) -> Style {
    if style.fg.is_none() {
        style.fg = fallback.fg;
    }
    if style.bg.is_none() {
        style.bg = fallback.bg;
    }
    if style.add_modifier.is_empty() && style.sub_modifier.is_empty() {
        style.add_modifier = fallback.add_modifier;
        style.sub_modifier = fallback.sub_modifier;
    }
    style
}

// ---------------------------------------------------------------------------
// Typed roles and runtime theme state
// ---------------------------------------------------------------------------

/// Common typed Helix UI roles.
///
/// These are intentionally close to Helix's own UI scope names, so callers can
/// avoid raw string literals while still deciding where each role is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemeRole {
    Background,
    Text,
    TextFocus,
    TextInactive,
    Muted,
    LineNumberSelected,
    Selection,
    Menu,
    MenuSelected,
    Window,
    Popup,
    Help,
    Statusline,
    StatuslineInactive,
    StatuslineNormal,
    StatuslineInsert,
    StatuslineSelect,
    Cursor,
    CursorNormal,
    CursorInsert,
    CursorSelect,
    Cursorline,
    Warning,
    Error,
    Info,
    Hint,
    Success,
}

impl ThemeRole {
    /// Helix scopes used to resolve this role, in fallback order.
    pub fn scopes(self) -> &'static [&'static str] {
        match self {
            Self::Background => &["ui.background"],
            Self::Text => &["ui.text"],
            Self::TextFocus => &["ui.text.focus", "ui.text"],
            Self::TextInactive => &["ui.text.inactive", "ui.virtual", "comment"],
            Self::Muted => &["ui.linenr", "ui.virtual", "comment"],
            Self::LineNumberSelected => {
                &["ui.linenr.selected", "ui.linenr", "ui.virtual", "comment"]
            }
            Self::Selection => &["ui.selection.primary", "ui.selection"],
            Self::Menu => &["ui.menu", "ui.popup"],
            Self::MenuSelected => &["ui.menu.selected", "ui.selection"],
            Self::Window => &["ui.window"],
            Self::Popup => &["ui.popup"],
            Self::Help => &["ui.help", "ui.popup"],
            Self::Statusline => &["ui.statusline"],
            Self::StatuslineInactive => &["ui.statusline.inactive", "ui.statusline"],
            Self::StatuslineNormal => &["ui.statusline.normal", "ui.statusline"],
            Self::StatuslineInsert => &["ui.statusline.insert", "ui.statusline"],
            Self::StatuslineSelect => &["ui.statusline.select", "ui.statusline"],
            Self::Cursor => &["ui.cursor"],
            Self::CursorNormal => &["ui.cursor.primary.normal", "ui.cursor.normal", "ui.cursor"],
            Self::CursorInsert => &["ui.cursor.primary.insert", "ui.cursor.insert", "ui.cursor"],
            Self::CursorSelect => &["ui.cursor.primary.select", "ui.cursor.select", "ui.cursor"],
            Self::Cursorline => &["ui.cursorline.primary", "ui.cursorline"],
            Self::Warning => &["warning", "diagnostic.warning"],
            Self::Error => &["error", "diagnostic.error"],
            Self::Info => &["info", "diagnostic.info"],
            Self::Hint => &["hint", "diagnostic.hint"],
            Self::Success => &["diagnostic.hint", "info"],
        }
    }
}

/// Cached styles for the common typed Helix UI roles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeStyles {
    pub background: Style,
    pub text: Style,
    pub text_focus: Style,
    pub text_inactive: Style,
    pub muted: Style,
    pub line_number_selected: Style,
    pub selection: Style,
    pub menu: Style,
    pub menu_selected: Style,
    pub window: Style,
    pub popup: Style,
    pub help: Style,
    pub statusline: Style,
    pub statusline_inactive: Style,
    pub statusline_normal: Style,
    pub statusline_insert: Style,
    pub statusline_select: Style,
    pub cursor: Style,
    pub cursor_normal: Style,
    pub cursor_insert: Style,
    pub cursor_select: Style,
    pub cursorline: Style,
    pub warning: Style,
    pub error: Style,
    pub info: Style,
    pub hint: Style,
    pub success: Style,
}

impl ThemeStyles {
    /// Resolve all typed roles from a raw Helix theme.
    pub fn from_theme(theme: &Theme) -> Self {
        Self {
            background: theme.role(ThemeRole::Background),
            text: theme.role(ThemeRole::Text),
            text_focus: theme.role(ThemeRole::TextFocus),
            text_inactive: theme.role(ThemeRole::TextInactive),
            muted: theme.role(ThemeRole::Muted),
            line_number_selected: theme.role(ThemeRole::LineNumberSelected),
            selection: theme.role(ThemeRole::Selection),
            menu: theme.role(ThemeRole::Menu),
            menu_selected: theme.role(ThemeRole::MenuSelected),
            window: theme.role(ThemeRole::Window),
            popup: theme.role(ThemeRole::Popup),
            help: theme.role(ThemeRole::Help),
            statusline: theme.role(ThemeRole::Statusline),
            statusline_inactive: theme.role(ThemeRole::StatuslineInactive),
            statusline_normal: theme.role(ThemeRole::StatuslineNormal),
            statusline_insert: theme.role(ThemeRole::StatuslineInsert),
            statusline_select: theme.role(ThemeRole::StatuslineSelect),
            cursor: theme.role(ThemeRole::Cursor),
            cursor_normal: theme.role(ThemeRole::CursorNormal),
            cursor_insert: theme.role(ThemeRole::CursorInsert),
            cursor_select: theme.role(ThemeRole::CursorSelect),
            cursorline: theme.role(ThemeRole::Cursorline),
            warning: theme.role(ThemeRole::Warning),
            error: theme.role(ThemeRole::Error),
            info: theme.role(ThemeRole::Info),
            hint: theme.role(ThemeRole::Hint),
            success: theme.role(ThemeRole::Success),
        }
    }

    /// Access a role dynamically when field access is not ergonomic.
    pub fn get(&self, role: ThemeRole) -> Style {
        match role {
            ThemeRole::Background => self.background,
            ThemeRole::Text => self.text,
            ThemeRole::TextFocus => self.text_focus,
            ThemeRole::TextInactive => self.text_inactive,
            ThemeRole::Muted => self.muted,
            ThemeRole::LineNumberSelected => self.line_number_selected,
            ThemeRole::Selection => self.selection,
            ThemeRole::Menu => self.menu,
            ThemeRole::MenuSelected => self.menu_selected,
            ThemeRole::Window => self.window,
            ThemeRole::Popup => self.popup,
            ThemeRole::Help => self.help,
            ThemeRole::Statusline => self.statusline,
            ThemeRole::StatuslineInactive => self.statusline_inactive,
            ThemeRole::StatuslineNormal => self.statusline_normal,
            ThemeRole::StatuslineInsert => self.statusline_insert,
            ThemeRole::StatuslineSelect => self.statusline_select,
            ThemeRole::Cursor => self.cursor,
            ThemeRole::CursorNormal => self.cursor_normal,
            ThemeRole::CursorInsert => self.cursor_insert,
            ThemeRole::CursorSelect => self.cursor_select,
            ThemeRole::Cursorline => self.cursorline,
            ThemeRole::Warning => self.warning,
            ThemeRole::Error => self.error,
            ThemeRole::Info => self.info,
            ThemeRole::Hint => self.hint,
            ThemeRole::Success => self.success,
        }
    }
}

impl Default for ThemeStyles {
    fn default() -> Self {
        Self::from_theme(&Theme::empty())
    }
}

/// Owns the current Helix theme and cached typed role styles.
#[derive(Debug, Clone)]
pub struct ThemeManager {
    loader: ThemeLoader,
    current: Theme,
    styles: ThemeStyles,
}

impl ThemeManager {
    /// Create a manager with an empty current theme.
    pub fn new(loader: ThemeLoader) -> Self {
        let current = Theme::empty();
        let styles = ThemeStyles::from_theme(&current);
        Self {
            loader,
            current,
            styles,
        }
    }

    /// Create a manager from a loader and initial theme.
    pub fn with_theme(loader: ThemeLoader, current: Theme) -> Self {
        let styles = ThemeStyles::from_theme(&current);
        Self {
            loader,
            current,
            styles,
        }
    }

    /// Create a manager with app-local themes first, then standard Helix user
    /// config themes.
    pub fn default_search_paths(app_theme_dir: impl Into<PathBuf>) -> Self {
        Self::new(ThemeLoader::default_search_paths(app_theme_dir))
    }

    /// Load a theme name or file path and replace the current theme. Cached
    /// typed role styles are refreshed atomically after a successful load.
    pub fn load_ref(&mut self, theme_ref: &str) -> Result<(), ThemeError> {
        let next = self.loader.load_ref(theme_ref)?;
        self.styles = ThemeStyles::from_theme(&next);
        self.current = next;
        Ok(())
    }

    /// Load a theme name or file path and return a manager initialized with it.
    pub fn loaded(mut self, theme_ref: &str) -> Result<Self, ThemeError> {
        self.load_ref(theme_ref)?;
        Ok(self)
    }

    /// Borrow the current raw Helix theme.
    pub fn current(&self) -> &Theme {
        &self.current
    }

    /// Borrow the cached typed role styles for the current theme.
    pub fn styles(&self) -> &ThemeStyles {
        &self.styles
    }

    /// Get a typed role from the refreshed style cache.
    pub fn get(&self, role: ThemeRole) -> Style {
        self.styles.get(role)
    }

    /// Raw scope lookup against the current theme.
    pub fn scope(&self, scope: &str) -> Style {
        self.current.get(scope)
    }

    /// Raw scope lookup with a list of fallbacks against the current theme.
    pub fn style_from_scopes(&self, scopes: &[&str]) -> Style {
        self.current.style_from_scopes(scopes)
    }
}

include!("theme/loader.rs");

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
include!("theme/tests.rs");
