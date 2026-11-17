// src/focus_wrap.rs

/// How navigation behaves at the ends of a list — the single policy shared by
/// page focus, modal items, buffer switching, and pane switching.
///
/// The crate does not hardcode a policy — you choose, and it applies
/// uniformly. The default is [`Clamp`](FocusWrap::Clamp), which stops at the
/// first/last element. Set it on the builder with `TuiPagesBuilder::focus_wrap`
/// or at runtime with `FocusManager::set_focus_wrap`; the runtime reads it back
/// for buffer and pane cycling as well.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum FocusWrap {
    /// Stop at the first/last element; `Next` on the last (or `Prev` on the
    /// first) is a no-op.
    #[default]
    Clamp,
    /// Wrap around: `Next` on the last element moves to the first, and `Prev`
    /// on the first moves to the last.
    Wrap,
}

impl FocusWrap {
    /// Step `index` one position within `0..len` in the given direction,
    /// applying this policy. `forward == true` advances, `false` retreats.
    ///
    /// This is the single shared definition of "what happens at the ends of a
    /// list", used for page focus, modal items, buffers, and panes alike. `len`
    /// must be greater than zero (callers guard empty lists).
    pub fn step(self, index: usize, len: usize, forward: bool) -> usize {
        match (self, forward) {
            (FocusWrap::Wrap, true) => (index + 1) % len,
            (FocusWrap::Wrap, false) => (index + len - 1) % len,
            (FocusWrap::Clamp, true) => (index + 1).min(len - 1),
            (FocusWrap::Clamp, false) => index.saturating_sub(1),
        }
    }
}
