// src/dialog/mod.rs
//! Built-in modal dialog system (feature = `tui`).
//!
//! The crate's focus manager already tracks an open dialog overlay, the active
//! button index, and button navigation. This module adds the missing pieces of
//! a turnkey dialog: a [`DialogData`] content type, a [`DialogResult`], and a
//! ratatui [`render_dialog`] renderer.
//!
//! Usage with [`TuiPages`](crate::TuiPages) (with the dialog content as the
//! runtime's modal payload `M`, e.g.
//! `type Modal = DialogData<MyPurpose>` in your `TuiApplication` implementation):
//!
//! - **Show** — return `TuiEffect::Focus(data.show_intent())` from your handler.
//! - **Navigate** — `FocusIntent::Next` / `Prev` move between buttons (handled
//!   by the focus manager automatically).
//! - **Confirm** — on your activate key, read [`selection`] to get the chosen
//!   button + purpose, act on it, then return
//!   `TuiEffect::Focus(FocusIntent::ClearOverlay)` to close.
//! - **Render** — `render_dialog(frame, area, data, active_button, &theme)`,
//!   pulling `data`/`active_button` from [`current_dialog`] / [`active_button`].
//!
//! The helpers work with any modal payload that implements [`ModalDialog`].
//! `DialogData` itself does; an application whose modal is a sum type of
//! several modal kinds implements it on that type and opens dialogs with
//! [`DialogData::show_intent_as`]:
//!
//! ```
//! use tui_pages::{DialogData, FocusManager, ModalDialog, dialog};
//!
//! enum Modal {
//!     Dialog(DialogData<Purpose>),
//!     Wizard(usize),
//! }
//! #[derive(Clone)]
//! enum Purpose { Delete }
//!
//! impl From<DialogData<Purpose>> for Modal {
//!     fn from(data: DialogData<Purpose>) -> Self { Self::Dialog(data) }
//! }
//! impl ModalDialog for Modal {
//!     type Purpose = Purpose;
//!     fn as_dialog(&self) -> Option<&DialogData<Purpose>> {
//!         match self { Self::Dialog(data) => Some(data), Self::Wizard(_) => None }
//!     }
//! }
//!
//! use tui_pages::FocusController;
//! let mut focus: FocusManager<(), Modal> = FocusManager::new();
//! let data = DialogData::new("Delete?", "", ["Delete", "Cancel"], Purpose::Delete);
//! focus.apply_focus_intent(data.show_intent_as());
//! assert_eq!(dialog::current_dialog(&focus).map(|d| d.button_count()), Some(2));
//!
//! // Another modal kind is not a dialog to the helpers.
//! focus.apply_focus_intent(tui_pages::FocusIntent::ShowModal { data: Modal::Wizard(0), count: 3 });
//! assert!(dialog::current_dialog(&focus).is_none());
//! ```

mod state;
mod ui;

pub use state::{DialogData, DialogResult};
pub use ui::{
    DialogButtonRenderer, DialogPurposeClass, DialogPurposeStyle, DialogTheme, render_dialog,
    render_dialog_error, render_dialog_error_with_button_renderer, render_dialog_success,
    render_dialog_success_with_button_renderer, render_dialog_with_button_renderer,
};

use crate::focus::{FocusController, FocusIntent, FocusManager, OverlayFocus};
use crate::input::{InputPipeline, InputRegistry, KeyMap, PipelineResponse};
use crate::keybindings::{
    BuiltinNavigationPreset, NavigationAction, NavigationPreset, NavigationPresetError,
};
use crossterm::event::KeyEvent;

pub const GENERAL_KEYBINDING_SECTION: &str = "general";
pub const DIALOG_MODE: &str = "dialog";

/// A modal payload that may hold a [`DialogData`], so the dialog helpers
/// ([`current_dialog`], [`active_button`], [`selection`], [`handle_key`]) work
/// with it.
///
/// `DialogData<D>` implements it. Implement it on an application's own modal
/// type (for example an enum of several modal kinds), returning `None` for
/// modals that are not dialogs; add `From<DialogData<D>>` to open dialogs with
/// [`DialogData::show_intent_as`]. See the [module docs](self).
pub trait ModalDialog {
    /// The dialog's purpose payload `D`.
    type Purpose;

    /// The dialog this modal holds, or `None` when it holds another kind of modal.
    fn as_dialog(&self) -> Option<&DialogData<Self::Purpose>>;
}

impl<D> ModalDialog for DialogData<D> {
    type Purpose = D;

    fn as_dialog(&self) -> Option<&DialogData<D>> {
        Some(self)
    }
}

impl<D> DialogData<D> {
    /// The focus intent that opens this dialog as a modal overlay. Wrap it in
    /// [`TuiEffect::Focus`](crate::TuiEffect::Focus) (or apply it directly to a
    /// [`FocusManager`]). `O` is the app's control identity type and is inferred from
    /// the surrounding runtime.
    pub fn show_intent<O>(self) -> FocusIntent<O, DialogData<D>> {
        self.show_intent_as()
    }

    /// Like [`show_intent`](Self::show_intent), for a modal type `M` that
    /// wraps dialogs, such as an enum of modal kinds implementing
    /// `From<DialogData<D>>` and [`ModalDialog`]. `M` is inferred from the
    /// surrounding runtime.
    pub fn show_intent_as<O, M: From<DialogData<D>>>(self) -> FocusIntent<O, M> {
        let buttons = self.buttons.len();
        FocusIntent::ShowModal {
            data: M::from(self),
            count: buttons,
        }
    }
}

/// The open modal's dialog and focused button, if the open modal is a dialog.
fn open_dialog<O, M: ModalDialog>(
    focus: &FocusManager<O, M>,
) -> Option<(&DialogData<M::Purpose>, Option<usize>)> {
    match focus.overlay() {
        Some(OverlayFocus::Modal { data, index, count }) => {
            let dialog = data.as_dialog()?;
            let button = (*index < *count && *index < dialog.buttons.len()).then_some(*index);
            Some((dialog, button))
        }
        _ => None,
    }
}

/// The dialog currently shown by the focus manager, if any.
pub fn current_dialog<O, D>(
    focus: &FocusManager<O, impl ModalDialog<Purpose = D>>,
) -> Option<&DialogData<D>> {
    open_dialog(focus).map(|(data, _)| data)
}

/// The active (highlighted) button index of the shown dialog, if any.
pub fn active_button<O, D>(focus: &FocusManager<O, impl ModalDialog<Purpose = D>>) -> Option<usize> {
    open_dialog(focus).and_then(|(_, index)| index)
}

/// Resolve the current dialog into a [`DialogResult`] describing the selected
/// button and the dialog's purpose. Returns `None` when there is no active button.
pub fn selection<O, D: Clone>(
    focus: &FocusManager<O, impl ModalDialog<Purpose = D>>,
) -> Option<DialogResult<D>> {
    let (data, index) = open_dialog(focus)?;
    let index = index?;
    Some(DialogResult::Selected {
        purpose: data.purpose.clone(),
        index,
    })
}

/// What [`handle_key`] did with a key event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogKey<D> {
    /// No dialog was open, so the key was left untouched. Forward it to the
    /// rest of your input handling (e.g. `tui.handle_key(key, state)`).
    Ignored,
    /// The dialog consumed the key and stays open.
    Consumed,
    /// The dialog was answered and has been closed for you. Act on the result.
    Resolved(DialogResult<D>),
}

#[derive(Debug, Clone)]
pub struct DialogKeyBindings {
    input: InputPipeline<NavigationAction>,
}

impl DialogKeyBindings {
    pub fn builtin(preset: BuiltinNavigationPreset) -> Result<Self, NavigationPresetError> {
        let mut map = KeyMap::new(DIALOG_MODE);
        preset.preset()?.bind_section_to_map(GENERAL_KEYBINDING_SECTION, &mut map)?;

        let mut registry = InputRegistry::empty();
        registry.add_map(map);
        Ok(Self { input: InputPipeline::new(registry) })
    }

    pub fn from_preset_toml(source: &str) -> Result<Self, NavigationPresetError> {
        let preset = NavigationPreset::from_toml(source)?;
        let mut map = KeyMap::new(DIALOG_MODE);
        preset.bind_section_to_map(GENERAL_KEYBINDING_SECTION, &mut map)?;

        let mut registry = InputRegistry::empty();
        registry.add_map(map);
        Ok(Self {
            input: InputPipeline::new(registry),
        })
    }

    pub fn remap_preset_toml(&mut self, source: &str) -> Result<(), NavigationPresetError> {
        *self = Self::from_preset_toml(source)?;
        Ok(())
    }
}

/// Drive an open modal dialog from a raw key event, using the `[general]`
/// bindings of the preset behind `bindings`:
///
/// - `focus_next`, `focus_down` and `focus_right` move to the next button;
///   `focus_prev`, `focus_up` and `focus_left` to the previous one (clamped,
///   no wrap — matching the focus manager).
/// - `activate` selects the active button and closes the dialog, returning
///   [`DialogKey::Resolved`] with [`DialogResult::Selected`]. Without an active
///   button, it returns [`DialogKey::Consumed`] and leaves the dialog open.
/// - `leave_section` dismisses the dialog and returns [`DialogResult::Dismissed`].
///
/// When no dialog is open — no modal, or a modal whose [`ModalDialog::as_dialog`]
/// is `None` — it returns [`DialogKey::Ignored`] and does nothing, so the
/// typical event loop is:
///
/// ```ignore
/// let mut bindings = DialogKeyBindings::builtin(preset)?;
/// // ...
/// match dialog::handle_key(&mut tui.focus, key, &mut bindings) {
///     DialogKey::Ignored => { tui.handle_key(key, state)?; }
///     DialogKey::Consumed => {}
///     DialogKey::Resolved(result) => apply(result, state),
/// }
/// ```
pub fn handle_key<O: Clone + PartialEq, D: Clone>(
    focus: &mut FocusManager<O, impl ModalDialog<Purpose = D>>,
    key: KeyEvent,
    bindings: &mut DialogKeyBindings,
) -> DialogKey<D> {
    if current_dialog(focus).is_none() {
        return DialogKey::Ignored;
    }

    match bindings.input.process(key, &[DIALOG_MODE], false) {
        PipelineResponse::Execute(
            NavigationAction::FocusNext | NavigationAction::FocusDown | NavigationAction::FocusRight,
        ) => {
            focus.apply_focus_intent(FocusIntent::Next);
            DialogKey::Consumed
        }
        PipelineResponse::Execute(
            NavigationAction::FocusPrev | NavigationAction::FocusUp | NavigationAction::FocusLeft,
        ) => {
            focus.apply_focus_intent(FocusIntent::Prev);
            DialogKey::Consumed
        }
        PipelineResponse::Execute(NavigationAction::Activate) => {
            let Some(result) = selection(focus) else {
                return DialogKey::Consumed;
            };
            focus.apply_focus_intent(FocusIntent::ClearOverlay);
            DialogKey::Resolved(result)
        }
        PipelineResponse::Execute(NavigationAction::LeaveSection) => {
            focus.apply_focus_intent(FocusIntent::ClearOverlay);
            DialogKey::Resolved(DialogResult::Dismissed)
        }
        PipelineResponse::Wait(_) | PipelineResponse::Cancel => DialogKey::Consumed,
        // A modal swallows everything else while it is open.
        _ => DialogKey::Consumed,
    }
}
