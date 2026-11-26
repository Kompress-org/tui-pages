// src/runtime/report.rs
//! Application-facing view of the diagnostics a keymap load or rebind produces.
//!
//! Internally the runtime keys its keymap on a routing target that can be
//! either a single action or an expanded action macro. That distinction is an
//! implementation detail, so reports are handed out through this facade: the
//! notices stay readable and orderable, but applications never name — or
//! pattern-match on — the internal target type.

use std::fmt;

use crate::keybindings::{BindingNotice, BindingTarget, KeybindingReport};

/// Keybinding notices collected while loading or rebinding a keymap:
/// user bindings overriding defaults, same-layer conflicts, cross-layer
/// overlaps, and entries that were skipped as invalid.
///
/// Obtained from [`TuiPages::take_keybinding_report`](crate::TuiPages::take_keybinding_report)
/// and from the methods that install bindings;
/// [`TuiPages::keybinding_report`](crate::TuiPages::keybinding_report) reads
/// the pending report without consuming it. The usual use is to log them:
///
/// ```ignore
/// if let Some(report) = app.take_keybinding_report() {
///     for notice in report.notices() {
///         tracing::warn!("keybinding: {notice}");
///     }
/// }
/// ```
#[derive(Clone)]
pub struct RuntimeKeybindingReport<A> {
    inner: KeybindingReport<BindingTarget<A>>,
}

impl<A> RuntimeKeybindingReport<A> {
    pub(crate) fn new(inner: KeybindingReport<BindingTarget<A>>) -> Self {
        Self { inner }
    }

    /// True when the keymap loaded with nothing worth reporting.
    pub fn is_empty(&self) -> bool {
        self.inner.notices.is_empty()
    }

    /// How many notices the report carries.
    pub fn len(&self) -> usize {
        self.inner.notices.len()
    }

    /// Every notice, in the order the keymap produced them. Each item formats
    /// itself for display; see [`RuntimeBindingNotice`].
    pub fn notices(&self) -> impl ExactSizeIterator<Item = RuntimeBindingNotice<'_, A>> + '_ {
        self.inner
            .notices
            .iter()
            .map(|inner| RuntimeBindingNotice { inner })
    }
}

impl<A: fmt::Debug> fmt::Debug for RuntimeKeybindingReport<A> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_list()
            .entries(self.notices().map(DisplayAsDebug))
            .finish()
    }
}

/// Every notice on one line each, newline-separated; empty for an empty report.
impl<A: fmt::Debug> fmt::Display for RuntimeKeybindingReport<A> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, notice) in self.notices().enumerate() {
            if index > 0 {
                formatter.write_str("\n")?;
            }
            write!(formatter, "{notice}")?;
        }
        Ok(())
    }
}

/// A single keybinding diagnostic. Opaque by design — it renders itself but
/// exposes no internal routing detail.
#[derive(Clone, Copy)]
pub struct RuntimeBindingNotice<'a, A> {
    inner: &'a BindingNotice<BindingTarget<A>>,
}

impl<A: fmt::Debug> fmt::Display for RuntimeBindingNotice<'_, A> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.inner, formatter)
    }
}

impl<A: fmt::Debug> fmt::Debug for RuntimeBindingNotice<'_, A> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

/// Renders a `Display` value inside `Debug` output without quoting it.
struct DisplayAsDebug<T>(T);

impl<T: fmt::Display> fmt::Debug for DisplayAsDebug<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, formatter)
    }
}
