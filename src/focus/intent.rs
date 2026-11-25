// src/focus/intent.rs
use crate::focus::FocusTarget;

/// `O` is the application's control identity type (see [`FocusTarget`]); `M` is the
/// payload carried by a generic modal overlay (e.g. dialog content under the
/// `dialog` feature). Both default to `()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FocusIntent<O = (), M = ()> {
    Next,
    Prev,
    /// Select a target. Section items require a registered item count and are
    /// clamped to that count; empty or undeclared sections are unchanged.
    Set(FocusTarget<O>),
    Open(FocusTarget<O>),
    Close(FocusTarget<O>),
    Toggle(FocusTarget<O>),
    RegisterPage(Vec<FocusTarget<O>>),
    /// Register a complete page focus declaration before selecting a target.
    RegisterPageSpec {
        targets: Vec<FocusTarget<O>>,
        section_items: Vec<(crate::SectionId, usize)>,
        target: Option<FocusTarget<O>>,
    },
    RegisterPageAndEnterSection {
        targets: Vec<FocusTarget<O>>,
        section: crate::SectionId,
        item_count: usize,
        item: usize,
    },
    /// Open an indexed choice modal ([`OverlayFocus::Modal`](crate::focus::OverlayFocus::Modal))
    /// carrying `data` with `count` selectable items (`0` for a
    /// non-interactive modal such as a loading dialog).
    ShowModal {
        data: M,
        count: usize,
    },
    /// Replace the open modal's data and item count in place. The focused item
    /// is kept, clamped to the new count (`0` when `count` is `0`). Does
    /// nothing when no modal is open.
    UpdateModal {
        data: M,
        count: usize,
    },
    ClearOverlay,
    ExitCanvasForward,
    ExitCanvasBackward,
    EnterSection {
        item_count: usize,
    },
    LeaveSection,
    /// Act on the currently focused target: enter it if it is a section
    /// registered with an item count, otherwise do nothing. Lets an
    /// application route activation (Enter) to the focus manager instead of
    /// matching on focus itself. See [`FocusManager::activate`].
    ///
    /// [`FocusManager::activate`]: crate::FocusManager::activate
    Activate,
}
