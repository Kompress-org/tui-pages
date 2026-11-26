// src/runtime/keymap_view.rs
//! Read-only view of the runtime's live keymap.
//!
//! Internally every keymap binding routes to a crate-private target that is
//! either a single action, a built-in navigation action, or an expanded action
//! macro. This module projects those targets into public, borrowed types so
//! help screens, `:bindings` panels, and which-key style menus can show exactly
//! what each key does — and where the binding came from — without naming the
//! internal routing type.

use std::fmt;

use crate::input::{BindingSource, KeyChord};
use crate::keybindings::{ActionMacro, BindingTarget, NavigationAction};

/// What a live keybinding fires.
///
/// Obtained through [`LiveBinding::target`], from
/// [`TuiPages::live_bindings`](crate::TuiPages::live_bindings) and
/// [`TuiPages::live_bindings_in_mode`](crate::TuiPages::live_bindings_in_mode).
#[derive(PartialEq, Eq)]
pub enum LiveBindingTarget<'a, A> {
    /// One of the application's own actions.
    Action(&'a A),
    /// A built-in navigation action. If the application overrides it, the
    /// runtime first dispatches the override instead; see
    /// [`TuiPages::navigation_override`](crate::TuiPages::navigation_override).
    Navigation(NavigationAction),
    /// A named action macro that runs several actions in order.
    Macro(LiveActionMacro<'a, A>),
}

impl<'a, A> LiveBindingTarget<'a, A> {
    pub(crate) fn from_target(target: &'a BindingTarget<A>) -> Self {
        match target {
            BindingTarget::Action(action) => Self::Action(action),
            BindingTarget::Navigation(action) => Self::Navigation(*action),
            BindingTarget::Macro(inner) => Self::Macro(LiveActionMacro { inner }),
        }
    }
}

impl<A> Clone for LiveBindingTarget<'_, A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for LiveBindingTarget<'_, A> {}

impl<A: fmt::Debug> fmt::Debug for LiveBindingTarget<'_, A> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Action(action) => formatter.debug_tuple("Action").field(action).finish(),
            Self::Navigation(action) => formatter.debug_tuple("Navigation").field(action).finish(),
            Self::Macro(action_macro) => {
                formatter.debug_tuple("Macro").field(action_macro).finish()
            }
        }
    }
}

/// A bound action macro: its configured name and the actions it expands to.
pub struct LiveActionMacro<'a, A> {
    inner: &'a ActionMacro<A>,
}

impl<'a, A> LiveActionMacro<'a, A> {
    /// The name the macro was declared under in `[macros]`.
    pub fn name(&self) -> &'a str {
        self.inner.name()
    }

    /// The fully expanded actions, in the order the macro runs them. Nested
    /// macros are already flattened. Never empty.
    pub fn actions(&self) -> impl Iterator<Item = &'a A> + 'a {
        self.inner.actions()
    }
}

impl<A> Clone for LiveActionMacro<'_, A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for LiveActionMacro<'_, A> {}

impl<A: PartialEq> PartialEq for LiveActionMacro<'_, A> {
    fn eq(&self, other: &Self) -> bool {
        self.inner == other.inner
    }
}

impl<A: Eq> Eq for LiveActionMacro<'_, A> {}

impl<A: fmt::Debug> fmt::Debug for LiveActionMacro<'_, A> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LiveActionMacro")
            .field("name", &self.name())
            .field("actions", &self.actions().collect::<Vec<_>>())
            .finish()
    }
}

/// One binding in the runtime's live keymap: the mode that owns it, the exact
/// chord sequence, what it fires, and where it came from.
///
/// The keymap is the effective one the runtime routes keys through — built-in
/// defaults, user configuration, and runtime rebinds already merged.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct LiveBinding<'a, A> {
    /// The mode owning the binding, e.g. `"global"` or a custom mode name.
    /// Compare against a [`ModeId`](crate::ModeId) with `ModeId::as_str`.
    pub mode: &'a str,
    /// The chord sequence that triggers the binding.
    pub sequence: &'a [KeyChord],
    /// What the binding fires.
    pub target: LiveBindingTarget<'a, A>,
    /// Which layer supplied the binding: [`BindingSource::Builtin`] for
    /// defaults, [`BindingSource::Config`] for user configuration,
    /// [`BindingSource::Runtime`] for runtime rebinds, and
    /// [`BindingSource::Unknown`] for bindings added outside the layered store
    /// (for example builder `bind` calls made after a keymap was loaded).
    pub source: BindingSource,
}

impl<A> LiveBinding<'_, A> {
    /// The sequence formatted for display, in the same format the runtime's
    /// `keys_for*` lookups return (e.g. `"Ctrl+b"`, or `"g d"`).
    pub fn display_sequence(&self) -> String {
        display_sequence(self.sequence)
    }
}

impl<A> Clone for LiveBinding<'_, A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for LiveBinding<'_, A> {}

pub(crate) fn display_sequence(sequence: &[KeyChord]) -> String {
    sequence
        .iter()
        .map(|chord| chord.display_string())
        .collect::<Vec<_>>()
        .join(" ")
}
