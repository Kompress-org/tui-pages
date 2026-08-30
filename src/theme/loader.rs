// ---------------------------------------------------------------------------
// ThemeLoader
// ---------------------------------------------------------------------------

/// Discovers and loads Helix-compatible theme files from one or more
/// directories.
///
/// ```ignore
/// let loader = ThemeLoader::new(["/home/me/.config/helix/themes"]);
/// let theme = loader.load("catppuccin_mocha")?;
/// let style = theme.get("ui.text");
/// ```
#[derive(Debug, Clone)]
pub struct ThemeLoader {
    theme_dirs: Vec<PathBuf>,
}

impl ThemeLoader {
    /// Create a loader that searches `theme_dirs` for `.toml` theme files.
    ///
    /// Directories are searched in order; first match wins.
    pub fn new<I, P>(theme_dirs: I) -> Self
    where
        I: IntoIterator<Item = P>,
        P: Into<PathBuf>,
    {
        Self {
            theme_dirs: theme_dirs.into_iter().map(Into::into).collect(),
        }
    }

    /// Create a loader with app-local themes first, then standard Helix user
    /// config themes (`$XDG_CONFIG_HOME/helix/themes` or
    /// `$HOME/.config/helix/themes`).
    pub fn default_search_paths(app_theme_dir: impl Into<PathBuf>) -> Self {
        let mut theme_dirs = vec![app_theme_dir.into()];
        if let Ok(config_home) = env::var("XDG_CONFIG_HOME") {
            theme_dirs.push(PathBuf::from(config_home).join("helix").join("themes"));
        } else if let Ok(home) = env::var("HOME") {
            theme_dirs.push(
                PathBuf::from(home)
                    .join(".config")
                    .join("helix")
                    .join("themes"),
            );
        }
        Self { theme_dirs }
    }

    /// Load a theme by name (stem without `.toml` extension).
    pub fn load(&self, name: &str) -> Result<Theme, ThemeError> {
        let path = self.find_theme_path(name)?;
        self.load_path(path)
    }

    /// Load a theme by name or explicit file path.
    ///
    /// Names like `"catppuccin_mocha"` are searched as `<dir>/<name>.toml`.
    /// Single-component filenames like `"catppuccin_mocha.toml"` are searched
    /// directly in each configured directory. Absolute paths and relative paths
    /// with separators are loaded as file paths.
    pub fn load_ref(&self, theme_ref: &str) -> Result<Theme, ThemeError> {
        let path = Path::new(theme_ref);
        if path.is_absolute() || path.components().count() > 1 {
            return self.load_path(path);
        }
        if path.extension().is_some() {
            let path = self.find_theme_file(theme_ref)?;
            return self.load_path(path);
        }
        self.load(theme_ref)
    }

    /// Load a theme from an explicit file path.
    pub fn load_path(&self, path: impl AsRef<Path>) -> Result<Theme, ThemeError> {
        let path = path.as_ref();
        let raw = fs::read_to_string(path).map_err(|source| ThemeError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let root = toml::from_str::<toml::Value>(&raw).map_err(|source| ThemeError::ParseToml {
            path: path.to_path_buf(),
            source,
        })?;
        self.theme_from_raw(path, root)
    }

    /// List all available theme names (sorted, deduplicated stems).
    pub fn read_names(&self) -> Vec<String> {
        let mut names = HashSet::new();
        for dir in &self.theme_dirs {
            let Ok(entries) = fs::read_dir(dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let fpath = entry.path();
                if fpath.extension().map_or(false, |e| e == "toml") {
                    if let Some(stem) = fpath.file_stem().and_then(|s| s.to_str()) {
                        names.insert(stem.to_string());
                    }
                }
            }
        }
        let mut sorted: Vec<String> = names.into_iter().collect();
        sorted.sort();
        sorted
    }

    // --- private helpers ---

    fn find_theme_path(&self, name: &str) -> Result<PathBuf, ThemeError> {
        for dir in &self.theme_dirs {
            let candidate = dir.join(format!("{name}.toml"));
            if candidate.exists() {
                return Ok(candidate);
            }
        }
        Err(ThemeError::MissingTheme { name: name.into() })
    }

    fn find_theme_file(&self, file_name: &str) -> Result<PathBuf, ThemeError> {
        for dir in &self.theme_dirs {
            let candidate = dir.join(file_name);
            if candidate.exists() {
                return Ok(candidate);
            }
        }
        Err(ThemeError::MissingTheme {
            name: file_name.into(),
        })
    }

    fn theme_from_raw(&self, path: &Path, root: toml::Value) -> Result<Theme, ThemeError> {
        let merged = self.resolve_inheritance(&root, path)?;
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown")
            .to_string();
        let theme = parse_theme_root(&name, &merged)?;
        Ok(theme)
    }

    fn resolve_inheritance(
        &self,
        root: &toml::Value,
        path: &Path,
    ) -> Result<toml::Value, ThemeError> {
        let mut visited = HashSet::new();
        if let Some(name) = path.file_stem().and_then(|s| s.to_str()) {
            visited.insert(name.to_string());
        }
        self.load_value_inner(root, &mut visited)
    }

    fn load_value_inner(
        &self,
        value: &toml::Value,
        visited: &mut HashSet<String>,
    ) -> Result<toml::Value, ThemeError> {
        let table = value.as_table().ok_or(ThemeError::InvalidThemeRoot)?;

        let mut current = value.clone();

        if let Some(parent_name) = table.get("inherits").and_then(|v| v.as_str()) {
            if !visited.insert(parent_name.to_string()) {
                return Err(ThemeError::InheritanceCycle {
                    name: parent_name.to_string(),
                });
            }
            let parent_path = self.find_theme_path(parent_name)?;
            let parent_raw = fs::read_to_string(&parent_path).map_err(|source| ThemeError::Io {
                path: parent_path.clone(),
                source,
            })?;
            let parent_root = toml::from_str::<toml::Value>(&parent_raw).map_err(|source| {
                ThemeError::ParseToml {
                    path: parent_path.clone(),
                    source,
                }
            })?;
            let parent_resolved = self.load_value_inner(&parent_root, visited)?;
            current = merge_theme_values(parent_resolved, current);
            visited.remove(parent_name);
        }

        Ok(current)
    }
}

// ---------------------------------------------------------------------------
// Final theme parsing from merged TOML
// ---------------------------------------------------------------------------

fn parse_theme_root(name: &str, root: &toml::Value) -> Result<Theme, ThemeError> {
    let theme = ux_config::theme::parse_theme_value(name, root).map_err(theme_config_error)?;
    Ok(Theme {
        name: theme.name().to_string(),
        styles: theme
            .styles()
            .iter()
            .map(|(scope, style)| (scope.clone(), ratatui_style(style)))
            .collect(),
    })
}

fn theme_config_error(error: ux_config::theme::ThemeError) -> ThemeError {
    use ux_config::theme::ThemeError as ConfigError;
    match error {
        ConfigError::Toml(error) => ThemeError::InvalidStyle {
            scope: "<theme>".to_string(),
            reason: error.to_string(),
        },
        ConfigError::InvalidThemeRoot => ThemeError::InvalidThemeRoot,
        ConfigError::InvalidInherits { value } => ThemeError::InvalidInherits { value },
        ConfigError::InvalidPaletteEntry { name, value } => {
            ThemeError::InvalidPaletteEntry { name, value }
        }
        ConfigError::InvalidStyle { scope, reason } => {
            ThemeError::InvalidStyle { scope, reason }
        }
        ConfigError::UnknownKey { scope, key } => ThemeError::UnknownKey { scope, key },
    }
}

fn ratatui_style(style: &ux_config::theme::ThemeStyle) -> Style {
    let mut result = Style::default();
    if let Some(color) = style.foreground {
        result = result.fg(ratatui_color(color));
    }
    if let Some(color) = style.background {
        result = result.bg(ratatui_color(color));
    }
    if let Some(color) = style.underline_color {
        result = result.underline_color(ratatui_color(color));
    }
    for modifier in &style.modifiers {
        result = result.add_modifier(ratatui_modifier(*modifier));
    }
    result
}

fn ratatui_color(color: ux_config::theme::ThemeColor) -> Color {
    use ux_config::theme::ThemeColor;
    match color {
        ThemeColor::Default => Color::Reset,
        ThemeColor::Black => Color::Black,
        ThemeColor::Red => Color::Red,
        ThemeColor::Green => Color::Green,
        ThemeColor::Yellow => Color::Yellow,
        ThemeColor::Blue => Color::Blue,
        ThemeColor::Magenta => Color::Magenta,
        ThemeColor::Cyan => Color::Cyan,
        ThemeColor::Gray => Color::Gray,
        ThemeColor::LightRed => Color::LightRed,
        ThemeColor::LightGreen => Color::LightGreen,
        ThemeColor::LightYellow => Color::LightYellow,
        ThemeColor::LightBlue => Color::LightBlue,
        ThemeColor::LightMagenta => Color::LightMagenta,
        ThemeColor::LightCyan => Color::LightCyan,
        ThemeColor::DarkGray => Color::DarkGray,
        ThemeColor::White => Color::White,
        ThemeColor::Indexed(index) => Color::Indexed(index),
        ThemeColor::Rgb(red, green, blue) => Color::Rgb(red, green, blue),
    }
}

fn ratatui_modifier(modifier: ux_config::theme::ThemeModifier) -> Modifier {
    use ux_config::theme::ThemeModifier;
    match modifier {
        ThemeModifier::Bold => Modifier::BOLD,
        ThemeModifier::Dim => Modifier::DIM,
        ThemeModifier::Italic => Modifier::ITALIC,
        ThemeModifier::Underlined => Modifier::UNDERLINED,
        ThemeModifier::SlowBlink => Modifier::SLOW_BLINK,
        ThemeModifier::RapidBlink => Modifier::RAPID_BLINK,
        ThemeModifier::Reversed => Modifier::REVERSED,
        ThemeModifier::Hidden => Modifier::HIDDEN,
        ThemeModifier::CrossedOut => Modifier::CROSSED_OUT,
    }
}
