// src/keybindings/config.rs
use std::fmt;

use toml::{Value, map::Map};

use crate::input::{
    BindingCatalog, BindingConflict, BindingInfo, BindingLayer, BindingSource, InputRegistry,
    KeyChord, ParseKeyError, analyze_keymap_bindings, try_parse_binding,
};
#[cfg(feature = "canvas")]
use crate::runtime::InputLayerContext;
use crate::runtime::ModeId;

use super::{ActionRegistry, NavigationPresetError, NavigationPresetIssue};
#[cfg(feature = "canvas-keybindings")]
use super::canvas_keybindings::fold_keymap_canvas_overrides;

#[cfg(feature = "canvas")]
use crate::canvas::{CanvasAction, analyze_canvas_overlaps, canvas_default_binding_catalog};
#[cfg(feature = "canvas-keybindings")]
use ::canvas::keybindings::CanvasKeybindingPresetError;
#[cfg(feature = "canvas-keybindings")]
use ::canvas::{BuiltinCanvasKeybindingPreset, CanvasKeybindingProfile};

#[derive(Debug)]
pub enum KeybindingConfigError {
    Toml(toml::de::Error),
    Serialize(toml::ser::Error),
    Navigation(NavigationPresetError),
    KeyBinding(ParseKeyError),
    CanvasPreset {
        preset: String,
    },
    CanvasAction {
        action: String,
    },
    #[cfg(feature = "canvas-keybindings")]
    Canvas(CanvasKeybindingPresetError),
}

impl fmt::Display for KeybindingConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Toml(err) => write!(f, "invalid keybinding TOML: {err}"),
            Self::Serialize(err) => write!(f, "failed to serialize keybinding TOML section: {err}"),
            Self::Navigation(err) => write!(f, "invalid navigation keybindings: {err}"),
            Self::KeyBinding(err) => write!(f, "invalid keybinding: {err}"),
            Self::CanvasPreset { preset } => {
                write!(f, "unknown canvas keybinding preset {preset:?}")
            }
            Self::CanvasAction { action } => {
                write!(f, "unknown canvas keybinding action {action:?}")
            }
            #[cfg(feature = "canvas-keybindings")]
            Self::Canvas(err) => write!(f, "invalid canvas keybindings: {err}"),
        }
    }
}

impl std::error::Error for KeybindingConfigError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Toml(err) => Some(err),
            Self::Serialize(err) => Some(err),
            Self::Navigation(err) => Some(err),
            Self::KeyBinding(err) => Some(err),
            #[cfg(feature = "canvas-keybindings")]
            Self::Canvas(err) => Some(err),
            Self::CanvasPreset { .. } => None,
            Self::CanvasAction { .. } => None,
        }
    }
}

/// A mode keybinding table parsed but **not** yet resolved to an action type. The
/// schema names actions as strings; resolution to the application's `A` happens
/// later via an [`ActionRegistry`], so an app can bind its own action names —
/// not just the built-in navigation ones.
pub type RawKeymap = ux_config::keybindings::KeybindingDocument;
pub type RawKeymapSection = ux_config::keybindings::KeybindingSection;
pub type RawKeymapBinding = ux_config::keybindings::Keybinding;

fn keybinding_issue(issue: ux_config::keybindings::KeybindingIssue) -> NavigationPresetIssue {
    use ux_config::keybindings::KeybindingIssue;
    match issue {
        KeybindingIssue::RootNotTable => NavigationPresetIssue::RootNotTable,
        KeybindingIssue::SectionNotTable { section } => {
            NavigationPresetIssue::SectionNotTable { section }
        }
        KeybindingIssue::ModeNotString { section } => {
            NavigationPresetIssue::ModeNotString { section }
        }
        KeybindingIssue::BindingsNotStringList { section, action } => {
            NavigationPresetIssue::BindingsNotStringList { section, action }
        }
        KeybindingIssue::EmptyBindings { section, action } => {
            NavigationPresetIssue::EmptyBindings { section, action }
        }
    }
}

/// Parsed keybindings ready to be resolved against an application's action
/// registry.
///
/// Use [`Self::from_toml`] for tui-pages' generic TOML format. If an upstream
/// parser already produced a renderer-neutral [`RawKeymap`], use
/// [`Self::from_keymap`] or `from_keymap_with_canvas_preset` instead.
/// Applications with their own configuration schema should parse that schema
/// outside tui-pages and use the structured constructors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeybindingConfig {
    pub keymap: RawKeymap,
    pub keymap_issues: Vec<NavigationPresetIssue>,
    #[cfg(feature = "canvas-keybindings")]
    pub canvas_preset: BuiltinCanvasKeybindingPreset,
    #[cfg(feature = "canvas-keybindings")]
    pub canvas_overrides_toml: String,
}

impl KeybindingConfig {
    /// Parse tui-pages' generic `[keymap.*]` and optional `[canvas]` TOML.
    ///
    /// Use this when the source is already in the public tui-pages format. Do
    /// not first serialize an existing [`RawKeymap`] just to call this method;
    /// use [`Self::from_keymap`] for already-parsed data.
    pub fn from_toml(source: &str) -> Result<Self, KeybindingConfigError> {
        let value = if source.trim().is_empty() {
            Value::Table(Map::new())
        } else {
            toml::from_str::<Value>(source).map_err(KeybindingConfigError::Toml)?
        };
        let root = value.as_table().cloned().unwrap_or_else(Map::new);

        let parsed = RawKeymap::from_root(&root);
        let keymap = parsed.document;
        let keymap_issues = parsed.issues.into_iter().map(keybinding_issue).collect();

        #[cfg(feature = "canvas-keybindings")]
        {
            let canvas = root.get("canvas").and_then(Value::as_table);
            let canvas_preset = canvas
                .and_then(|table| table.get("preset"))
                .and_then(Value::as_str)
                .map(|preset| {
                    preset
                        .parse::<BuiltinCanvasKeybindingPreset>()
                        .map_err(|err| KeybindingConfigError::CanvasPreset {
                            preset: err.name().to_string(),
                        })
                })
                .transpose()?
                .unwrap_or(BuiltinCanvasKeybindingPreset::Vim);

            // Canvas overrides come from two places, merged into one table:
            //   * the explicit `[canvas.bindings.<mode>]` sections, and
            //   * canvas-action bindings written in modal keymap sections
            //     (`[keymap.nor]`, `[keymap.ins]`, `[keymap.sel]`). The latter
            //     let a consumer remap a canvas key in the same place it binds
            //     everything else; we move them out of the keymap here so they
            //     drive the canvas profile rather than the navigation keymap.
            let canvas_overrides: Map<String, Value> = canvas
                .and_then(|table| table.get("bindings"))
                .and_then(Value::as_table)
                .cloned()
                .unwrap_or_default();

            Self::from_keymap_parts(keymap, keymap_issues, canvas_preset, canvas_overrides)
        }

        #[cfg(not(feature = "canvas-keybindings"))]
        {
            Ok(Self {
                keymap,
                keymap_issues,
            })
        }
    }

    /// Build configuration from an already-parsed renderer-neutral keymap.
    ///
    /// Use this for structured integrations and non-TOML application schemas.
    /// Canvas-enabled builds use the Vim preset unless another is supplied via
    /// `from_keymap_with_canvas_preset`.
    pub fn from_keymap(keymap: RawKeymap) -> Result<Self, KeybindingConfigError> {
        #[cfg(feature = "canvas-keybindings")]
        {
            Self::from_keymap_with_canvas_preset(keymap, BuiltinCanvasKeybindingPreset::Vim)
        }

        #[cfg(not(feature = "canvas-keybindings"))]
        {
            Ok(Self {
                keymap,
                keymap_issues: Vec::new(),
            })
        }
    }

    /// Build configuration from an already-parsed renderer-neutral keymap and
    /// an explicitly selected canvas editing preset.
    ///
    /// Use this instead of generating `[canvas] preset = "..."` TOML when the
    /// host application already stores the preset as structured data.
    #[cfg(feature = "canvas-keybindings")]
    pub fn from_keymap_with_canvas_preset(
        keymap: RawKeymap,
        canvas_preset: BuiltinCanvasKeybindingPreset,
    ) -> Result<Self, KeybindingConfigError> {
        Self::from_keymap_parts(keymap, Vec::new(), canvas_preset, Map::new())
    }

    #[cfg(feature = "canvas-keybindings")]
    fn from_keymap_parts(
        mut keymap: RawKeymap,
        keymap_issues: Vec<NavigationPresetIssue>,
        canvas_preset: BuiltinCanvasKeybindingPreset,
        mut canvas_overrides: Map<String, Value>,
    ) -> Result<Self, KeybindingConfigError> {
        fold_keymap_canvas_overrides(&mut keymap, &mut canvas_overrides);
        let canvas_overrides_toml = if canvas_overrides.is_empty() {
            String::new()
        } else {
            toml::to_string(&Value::Table(canvas_overrides))
                .map_err(KeybindingConfigError::Serialize)?
        };

        Ok(Self {
            keymap,
            keymap_issues,
            canvas_preset,
            canvas_overrides_toml,
        })
    }

    #[cfg(feature = "canvas-keybindings")]
    pub fn canvas_profile(&self) -> Result<CanvasKeybindingProfile, KeybindingConfigError> {
        CanvasKeybindingProfile::with_overrides_toml(
            self.canvas_preset,
            &self.canvas_overrides_toml,
        )
        .map_err(KeybindingConfigError::Canvas)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindingNotice<A> {
    UserOverridesDefault {
        mode: String,
        sequence: Vec<KeyChord>,
        default_action: A,
        user_action: A,
    },
    RuntimeOverrides {
        mode: String,
        sequence: Vec<KeyChord>,
        previous_source: BindingSource,
        previous_action: A,
        runtime_action: A,
    },
    SameLayerConflict(BindingConflict<A>),
    CrossLayerOverlap(BindingConflict<A>),
    InvalidEntry(NavigationPresetIssue),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeybindingReport<A> {
    pub notices: Vec<BindingNotice<A>>,
}

impl<A> Default for KeybindingReport<A> {
    fn default() -> Self {
        Self {
            notices: Vec::new(),
        }
    }
}

impl<A> KeybindingReport<A> {
    pub fn is_empty(&self) -> bool {
        self.notices.is_empty()
    }
}

impl<A: fmt::Debug> fmt::Display for BindingNotice<A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UserOverridesDefault {
                mode,
                sequence,
                default_action,
                user_action,
            } => write!(
                f,
                "user binding {sequence:?} in mode {mode:?} overrides default {default_action:?} with {user_action:?}"
            ),
            Self::RuntimeOverrides {
                mode,
                sequence,
                previous_source,
                previous_action,
                runtime_action,
            } => write!(
                f,
                "runtime binding {sequence:?} in mode {mode:?} overrides {previous_source:?} {previous_action:?} with {runtime_action:?}"
            ),
            Self::SameLayerConflict(conflict) => write!(f, "keybinding conflict: {conflict:?}"),
            Self::CrossLayerOverlap(conflict) => {
                write!(f, "cross-layer keybinding overlap: {conflict:?}")
            }
            Self::InvalidEntry(issue) => write!(f, "invalid keybinding entry skipped: {issue}"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct KeybindingInheritance<A> {
    pub target_mode: ModeId,
    pub target_action: A,
    pub source_mode: ModeId,
    pub source_action: A,
}

impl<A> KeybindingInheritance<A> {
    pub fn new(
        target_mode: impl Into<ModeId>,
        target_action: A,
        source_mode: impl Into<ModeId>,
        source_action: A,
    ) -> Self {
        Self {
            target_mode: target_mode.into(),
            target_action,
            source_mode: source_mode.into(),
            source_action,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BindingStore<A> {
    pub builtin_keymap: BindingCatalog<A>,
    pub user_keymap: BindingCatalog<A>,
    pub runtime_keymap: BindingCatalog<A>,
    keymap_inheritances: Vec<KeybindingInheritance<A>>,
    #[cfg(feature = "canvas")]
    pub builtin_canvas: BindingCatalog<CanvasAction>,
    #[cfg(feature = "canvas")]
    /// User overrides. An empty sequence removes all lower-priority keys for the action and mode.
    pub user_canvas: BindingCatalog<CanvasAction>,
    #[cfg(feature = "canvas")]
    /// Runtime overrides, with the same empty-sequence convention as `user_canvas`.
    pub runtime_canvas: BindingCatalog<CanvasAction>,
}

pub(crate) type KeybindingSources<A> = InputRegistry<(A, BindingSource)>;

impl<A> Default for BindingStore<A> {
    fn default() -> Self {
        Self {
            builtin_keymap: BindingCatalog::new(),
            user_keymap: BindingCatalog::new(),
            runtime_keymap: BindingCatalog::new(),
            keymap_inheritances: Vec::new(),
            #[cfg(feature = "canvas")]
            builtin_canvas: BindingCatalog::new(),
            #[cfg(feature = "canvas")]
            user_canvas: BindingCatalog::new(),
            #[cfg(feature = "canvas")]
            runtime_canvas: BindingCatalog::new(),
        }
    }
}

impl<A> BindingStore<A>
where
    A: Clone + PartialEq,
{
    pub fn from_registries(
        builtin_keymap: &InputRegistry<A>,
        user_keymap: &InputRegistry<A>,
    ) -> Self {
        Self {
            builtin_keymap: BindingCatalog::from_registry(builtin_keymap, BindingSource::Builtin),
            user_keymap: BindingCatalog::from_registry(user_keymap, BindingSource::Config),
            ..Self::default()
        }
    }

    pub fn effective_registry(&self) -> InputRegistry<A> {
        self.effective_registry_with_sources().0
    }

    pub(crate) fn effective_registry_with_sources(
        &self,
    ) -> (InputRegistry<A>, KeybindingSources<A>) {
        let mut sources = InputRegistry::empty();
        apply_catalog_to_registry(&mut sources, &self.builtin_keymap, |binding| {
            (binding.action.clone(), binding.source)
        });
        remap_catalog_to_registry(&mut sources, &self.user_keymap);
        remap_catalog_to_registry(&mut sources, &self.runtime_keymap);
        apply_keymap_inheritances(
            &mut sources,
            &self.user_keymap,
            &self.runtime_keymap,
            &self.keymap_inheritances,
        );

        let mut registry = InputRegistry::empty();
        for (mode, map) in &sources.maps {
            let target_map = registry.map_mut(mode.as_str());
            for (sequence, (action, _)) in &map.bindings {
                target_map.bind(sequence.clone(), action.clone());
            }
        }
        (registry, sources)
    }

    pub fn builtin_registry(&self) -> InputRegistry<A> {
        let mut registry = InputRegistry::empty();
        apply_catalog_to_registry(&mut registry, &self.builtin_keymap, |binding| {
            binding.action.clone()
        });
        registry
    }

    pub fn report(&self, active_modes: &[impl AsRef<str>]) -> KeybindingReport<A> {
        let mut notices = Vec::new();
        notices.extend(user_override_notices(
            &self.builtin_keymap,
            &self.user_keymap,
        ));
        notices.extend(runtime_override_notices(
            &self.builtin_keymap,
            &self.user_keymap,
            &self.runtime_keymap,
        ));

        let effective =
            BindingCatalog::from_registry(&self.effective_registry(), BindingSource::Unknown);
        notices.extend(
            analyze_keymap_bindings(&effective, active_modes)
                .conflicts
                .into_iter()
                .map(BindingNotice::SameLayerConflict),
        );

        #[cfg(feature = "canvas")]
        {
            let mut canvas = self.builtin_canvas.clone();
            for overrides in [&self.user_canvas, &self.runtime_canvas] {
                canvas.bindings.retain(|binding| {
                    !overrides.bindings.iter().any(|override_binding| {
                        override_binding.mode == binding.mode
                            && override_binding.action == binding.action
                    })
                });
                canvas.bindings.extend(
                    overrides
                        .bindings
                        .iter()
                        .filter(|binding| !binding.sequence.is_empty())
                        .cloned(),
                );
            }
            notices.extend(
                analyze_canvas_overlaps(&effective, &canvas, InputLayerContext::Command)
                    .into_iter()
                    .chain(analyze_canvas_overlaps(
                        &effective,
                        &canvas,
                        InputLayerContext::Text,
                    ))
                    .map(BindingNotice::CrossLayerOverlap),
            );
        }

        KeybindingReport { notices }
    }
}

impl<A> BindingStore<A>
where
    A: Clone + PartialEq,
{
    /// Build the layered store from a parsed config, resolving `[keymap.*]`
    /// action names through `actions`. Unknown names become `InvalidEntry`
    /// notices rather than aborting the load.
    pub fn with_user_config(
        builtin_keymap: &InputRegistry<A>,
        config: &KeybindingConfig,
        actions: &ActionRegistry<A>,
    ) -> Result<(Self, InputRegistry<A>, KeybindingReport<A>), KeybindingConfigError> {
        Self::with_user_config_and_inheritances(
            builtin_keymap,
            config,
            actions,
            Vec::<KeybindingInheritance<A>>::new(),
        )
    }

    pub fn with_user_config_and_inheritances(
        builtin_keymap: &InputRegistry<A>,
        config: &KeybindingConfig,
        actions: &ActionRegistry<A>,
        keymap_inheritances: impl IntoIterator<Item = KeybindingInheritance<A>>,
    ) -> Result<(Self, InputRegistry<A>, KeybindingReport<A>), KeybindingConfigError> {
        let (store, report) =
            Self::load_user_config(builtin_keymap, config, actions, keymap_inheritances)?;
        let registry = store.effective_registry();
        Ok((store, registry, report))
    }

    pub(crate) fn load_user_config(
        builtin_keymap: &InputRegistry<A>,
        config: &KeybindingConfig,
        actions: &ActionRegistry<A>,
        keymap_inheritances: impl IntoIterator<Item = KeybindingInheritance<A>>,
    ) -> Result<(Self, KeybindingReport<A>), KeybindingConfigError> {
        let (user_keymap, unknown_issues) =
            resolve_raw_keymap(&config.keymap, actions, BindingSource::Config);
        #[cfg(feature = "canvas")]
        let (builtin_canvas, user_canvas) = {
            let profile = config.canvas_profile()?;
            (
                canvas_default_binding_catalog(config.canvas_preset),
                canvas_profile_overrides_catalog(&profile),
            )
        };
        let store = Self {
            builtin_keymap: BindingCatalog::from_registry(builtin_keymap, BindingSource::Builtin),
            keymap_inheritances: keymap_inheritances.into_iter().collect(),
            user_keymap,
            #[cfg(feature = "canvas")]
            builtin_canvas,
            #[cfg(feature = "canvas")]
            user_canvas,
            ..Self::default()
        };

        let mut report = store.report(&["global", "general", "nor", "ins", "sel"]);
        report.notices.extend(
            config
                .keymap_issues
                .iter()
                .cloned()
                .chain(unknown_issues)
                .map(BindingNotice::InvalidEntry),
        );
        Ok((store, report))
    }
}

fn apply_catalog_to_registry<A, B>(
    registry: &mut InputRegistry<B>,
    catalog: &BindingCatalog<A>,
    target: impl Fn(&BindingInfo<A>) -> B,
) {
    for binding in &catalog.bindings {
        registry
            .map_mut(binding.mode.as_str())
            .bind(binding.sequence.clone(), target(binding));
    }
}

fn remap_catalog_to_registry<A>(registry: &mut KeybindingSources<A>, catalog: &BindingCatalog<A>)
where
    A: Clone + PartialEq,
{
    let mut cleared = Vec::<(String, A)>::new();
    for binding in &catalog.bindings {
        if cleared
            .iter()
            .any(|(mode, action)| mode == &binding.mode && action == &binding.action)
        {
            continue;
        }
        registry
            .map_mut(binding.mode.as_str())
            .bindings
            .retain(|_, (action, _)| action != &binding.action);
        cleared.push((binding.mode.clone(), binding.action.clone()));
    }
    apply_catalog_to_registry(registry, catalog, |binding| {
        (binding.action.clone(), binding.source)
    });
}

fn catalog_has_action<A: PartialEq>(
    catalog: &BindingCatalog<A>,
    mode: &ModeId,
    action: &A,
) -> bool {
    catalog
        .bindings
        .iter()
        .any(|binding| binding.mode == mode.as_str() && &binding.action == action)
}

fn apply_keymap_inheritances<A: Clone + PartialEq>(
    registry: &mut KeybindingSources<A>,
    user_keymap: &BindingCatalog<A>,
    runtime_keymap: &BindingCatalog<A>,
    inheritances: &[KeybindingInheritance<A>],
) {
    for inheritance in inheritances {
        if catalog_has_action(
            user_keymap,
            &inheritance.target_mode,
            &inheritance.target_action,
        ) || catalog_has_action(
            runtime_keymap,
            &inheritance.target_mode,
            &inheritance.target_action,
        ) {
            continue;
        }

        let Some(source_map) = registry.maps.get(inheritance.source_mode.as_str()) else {
            continue;
        };
        let source_bindings: Vec<_> = source_map
            .bindings
            .iter()
            .filter(|(_, (action, _))| action == &inheritance.source_action)
            .map(|(sequence, (_, source))| (sequence.clone(), *source))
            .collect();
        if source_bindings.is_empty() {
            continue;
        }

        let target_map = registry.map_mut(inheritance.target_mode.as_str());
        target_map
            .bindings
            .retain(|_, (action, _)| action != &inheritance.target_action);
        for (sequence, source) in source_bindings {
            target_map.bind(sequence, (inheritance.target_action.clone(), source));
        }
    }
}

fn resolve_raw_keymap<A>(
    keymap: &RawKeymap,
    actions: &ActionRegistry<A>,
    source: BindingSource,
) -> (BindingCatalog<A>, Vec<NavigationPresetIssue>)
where
    A: Clone,
{
    let mut catalog = BindingCatalog::new();
    let mut issues = Vec::new();
    for section in &keymap.sections {
        for binding in &section.bindings {
            let Some(action) = actions.resolve(&binding.name) else {
                issues.push(NavigationPresetIssue::UnknownAction {
                    section: section.name.clone(),
                    action: binding.name.clone(),
                });
                continue;
            };
            for key in &binding.keys {
                let Ok(sequence) = try_parse_binding(key) else {
                    continue;
                };
                catalog.push(BindingInfo {
                    layer: BindingLayer::Keymap,
                    mode: section.mode.clone(),
                    sequence,
                    action: action.clone(),
                    source,
                });
            }
        }
    }
    (catalog, issues)
}

fn user_override_notices<A>(
    builtin: &BindingCatalog<A>,
    user: &BindingCatalog<A>,
) -> Vec<BindingNotice<A>>
where
    A: Clone + PartialEq,
{
    let mut notices = Vec::new();
    for user_binding in &user.bindings {
        let mut emitted = false;
        for default_binding in
            builtin.bindings_for_sequence(&user_binding.mode, &user_binding.sequence)
        {
            if default_binding.action != user_binding.action {
                notices.push(BindingNotice::UserOverridesDefault {
                    mode: user_binding.mode.clone(),
                    sequence: user_binding.sequence.clone(),
                    default_action: default_binding.action.clone(),
                    user_action: user_binding.action.clone(),
                });
                emitted = true;
            }
        }
        if emitted {
            continue;
        }

        for default_binding in builtin.bindings_for_action(&user_binding.action) {
            if default_binding.mode == user_binding.mode
                && default_binding.sequence != user_binding.sequence
            {
                notices.push(BindingNotice::UserOverridesDefault {
                    mode: user_binding.mode.clone(),
                    sequence: user_binding.sequence.clone(),
                    default_action: default_binding.action.clone(),
                    user_action: user_binding.action.clone(),
                });
            }
        }
    }
    notices
}

fn runtime_override_notices<A>(
    builtin: &BindingCatalog<A>,
    user: &BindingCatalog<A>,
    runtime: &BindingCatalog<A>,
) -> Vec<BindingNotice<A>>
where
    A: Clone + PartialEq,
{
    let mut notices = Vec::new();
    for runtime_binding in &runtime.bindings {
        for previous in builtin
            .bindings_for_sequence(&runtime_binding.mode, &runtime_binding.sequence)
            .into_iter()
            .chain(user.bindings_for_sequence(&runtime_binding.mode, &runtime_binding.sequence))
        {
            if previous.action != runtime_binding.action {
                notices.push(BindingNotice::RuntimeOverrides {
                    mode: runtime_binding.mode.clone(),
                    sequence: runtime_binding.sequence.clone(),
                    previous_source: previous.source,
                    previous_action: previous.action.clone(),
                    runtime_action: runtime_binding.action.clone(),
                });
            }
        }
    }
    notices
}

#[cfg(feature = "canvas")]
fn canvas_profile_overrides_catalog(
    profile: &CanvasKeybindingProfile,
) -> BindingCatalog<CanvasAction> {
    let mut catalog = BindingCatalog::new();
    let default_entries = profile.defaults().entries();
    let current_entries = profile.current().entries();
    let mut seen = Vec::new();
    for entry in default_entries.iter().chain(&current_entries) {
        let Some(action) = entry.action.to_canvas_action() else {
            continue;
        };
        if seen.contains(&(entry.mode, &entry.action)) {
            continue;
        }
        seen.push((entry.mode, &entry.action));

        let defaults = profile.defaults().bindings_for(entry.mode, &entry.action);
        let mut current = profile.current().bindings_for(entry.mode, &entry.action);
        if current.len() == defaults.len() && current.iter().all(|sequence| defaults.contains(sequence))
        {
            continue;
        }
        if current.is_empty() {
            // An empty sequence marks an action whose bindings were removed.
            current.push(Vec::new());
        }
        let mode = crate::canvas::mode_for_app_mode(entry.mode);
        for sequence in current {
            catalog.push(BindingInfo {
                layer: BindingLayer::Canvas,
                mode: mode.as_str().to_string(),
                sequence: crate::canvas::canvas_key_strokes_to_chords(&sequence),
                action: action.clone(),
                source: BindingSource::Config,
            });
        }
    }
    catalog
}

/// Serialize the live override layers back to the unified TOML schema, the exact
/// inverse of [`KeybindingConfig::from_toml`]. Only the user + runtime keymap
/// overrides and the canvas preset-diff are emitted (builtin defaults come from
/// the preset/registry on reload), so the document round-trips through
/// `from_toml`. `actions` provides the action → name mapping.
pub fn export_to_toml<A>(
    store: &BindingStore<A>,
    actions: &ActionRegistry<A>,
    #[cfg(feature = "canvas")] profile: &CanvasKeybindingProfile,
) -> Result<String, KeybindingConfigError>
where
    A: Clone + PartialEq,
{
    use std::collections::{BTreeMap, BTreeSet, HashSet};

    // mode -> action_name -> key strings.
    let mut keymap: BTreeMap<String, BTreeMap<String, Vec<String>>> = BTreeMap::new();
    // (mode, name) pairs a runtime rebind owns, so the stale user binding for the
    // same action is dropped rather than emitted alongside the new one.
    let mut runtime_owned: BTreeSet<(String, String)> = BTreeSet::new();
    // (mode, sequence) pairs already claimed by a higher-precedence binding, so
    // a displaced action does not also emit the stolen shortcut and reclaim it
    // on reload when TOML keys are serialized in alphabetical order.
    let mut claimed_sequences: HashSet<(String, Vec<KeyChord>)> = HashSet::new();

    let mut record = |binding: &BindingInfo<A>| {
        let Some(name) = actions.name_of(&binding.action) else {
            return;
        };
        let sequence = binding
            .sequence
            .iter()
            .map(KeyChord::display_string)
            .collect::<Vec<_>>()
            .join(" ");
        keymap
            .entry(binding.mode.clone())
            .or_default()
            .entry(name.to_string())
            .or_default()
            .push(sequence);
    };

    for binding in store.runtime_keymap.bindings.iter().rev() {
        if let Some(name) = actions.name_of(&binding.action) {
            runtime_owned.insert((binding.mode.clone(), name.to_string()));
        }
        if !claimed_sequences.insert((binding.mode.clone(), binding.sequence.clone())) {
            continue;
        }
        record(binding);
    }
    for binding in store.user_keymap.bindings.iter().rev() {
        if let Some(name) = actions.name_of(&binding.action)
            && runtime_owned.contains(&(binding.mode.clone(), name.to_string()))
        {
            continue;
        }
        if !claimed_sequences.insert((binding.mode.clone(), binding.sequence.clone())) {
            continue;
        }
        record(binding);
    }
    for actions_map in keymap.values_mut() {
        for keys in actions_map.values_mut() {
            keys.reverse();
        }
    }

    let mut root = Map::new();
    let mut keymap_table = Map::new();
    for (mode, actions_map) in keymap {
        let mut section = Map::new();
        for (name, keys) in actions_map {
            section.insert(
                name,
                Value::Array(keys.into_iter().map(Value::String).collect()),
            );
        }
        keymap_table.insert(mode, Value::Table(section));
    }
    if !keymap_table.is_empty() {
        root.insert("keymap".to_string(), Value::Table(keymap_table));
    }

    #[cfg(feature = "canvas")]
    {
        let mut canvas_table = Map::new();
        if profile.preset() != BuiltinCanvasKeybindingPreset::Vim {
            canvas_table.insert(
                "preset".to_string(),
                Value::String(profile.preset().to_string()),
            );
        }
        let overrides = profile.overrides_toml();
        if !overrides.trim().is_empty() {
            let parsed =
                toml::from_str::<Value>(&overrides).map_err(KeybindingConfigError::Toml)?;
            if let Some(table) = parsed.as_table()
                && !table.is_empty()
            {
                canvas_table.insert("bindings".to_string(), Value::Table(table.clone()));
            }
        }
        if !canvas_table.is_empty() {
            root.insert("canvas".to_string(), Value::Table(canvas_table));
        }
    }

    toml::to_string(&Value::Table(root)).map_err(KeybindingConfigError::Serialize)
}

#[cfg(test)]
include!("config_tests.rs");
