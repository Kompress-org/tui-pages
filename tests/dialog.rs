// tests/dialog.rs
#![cfg(feature = "tui")]

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tui_pages::dialog::{self, DialogData, DialogKey, DialogKeyBindings, DialogResult};
use tui_pages::{
    BuiltinNavigationPreset, FocusController, FocusIntent, FocusManager, FocusTarget, FocusWrap,
};

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::from(code)
}

fn chord(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
    KeyEvent::new(code, modifiers)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Purpose {
    ConfirmDelete,
}

// Numeric page control IDs; modal buttons keep their own item indices.
type Focus = FocusManager<usize, DialogData<Purpose>>;

#[test]
fn dialog_shows_navigates_and_resolves() {
    let mut focus: Focus = FocusManager::new();
    focus.register_page(vec![FocusTarget::Button(0)]);

    // Show a two-button dialog via the focus intent the dialog builds.
    let data = DialogData::new(
        "Delete?",
        "This cannot be undone.",
        ["Delete", "Cancel"],
        Purpose::ConfirmDelete,
    );
    focus.apply_focus_intent(data.show_intent());

    // The overlay is the dialog; focus reports the active button.
    assert_eq!(focus.current(), Some(FocusTarget::ModalItem(0)));
    assert_eq!(dialog::active_button(&focus), Some(0));
    assert_eq!(
        dialog::current_dialog(&focus).map(|d| d.button_count()),
        Some(2)
    );

    // Next moves between buttons (clamped, no wrap).
    focus.apply_focus_intent(FocusIntent::Next);
    assert_eq!(dialog::active_button(&focus), Some(1));
    focus.apply_focus_intent(FocusIntent::Next);
    assert_eq!(dialog::active_button(&focus), Some(1));

    // Resolve the selection, then close.
    let result = dialog::selection(&focus);
    assert_eq!(
        result,
        Some(DialogResult::Selected {
            purpose: Some(Purpose::ConfirmDelete),
            index: 1,
        })
    );

    focus.apply_focus_intent(FocusIntent::ClearOverlay);
    assert!(dialog::current_dialog(&focus).is_none());
    assert_eq!(focus.current(), Some(FocusTarget::Button(0)));
}

#[test]
fn handle_key_drives_the_conventional_bindings() {
    let mut bindings = DialogKeyBindings::builtin(BuiltinNavigationPreset::Vim).unwrap();
    let mut focus: Focus = FocusManager::new();
    focus.register_page(vec![FocusTarget::Button(0)]);

    // With no dialog open, keys are left untouched for the rest of the loop.
    assert_eq!(
        dialog::handle_key(&mut focus, key(KeyCode::Enter), &mut bindings),
        DialogKey::Ignored
    );

    let data = DialogData::new(
        "Delete?",
        "msg",
        ["Delete", "Cancel"],
        Purpose::ConfirmDelete,
    );
    focus.apply_focus_intent(data.show_intent());

    // The preset's general bindings drive dialog focus too.
    assert_eq!(
        dialog::handle_key(&mut focus, key(KeyCode::Tab), &mut bindings),
        DialogKey::Consumed
    );
    assert_eq!(dialog::active_button(&focus), Some(1));
    assert_eq!(
        dialog::handle_key(&mut focus, key(KeyCode::Char('h')), &mut bindings),
        DialogKey::Consumed
    );
    assert_eq!(dialog::active_button(&focus), Some(0));
    // Unbound keys are swallowed by the modal rather than leaking through.
    assert_eq!(
        dialog::handle_key(&mut focus, key(KeyCode::Char('x')), &mut bindings),
        DialogKey::Consumed
    );

    // Enter resolves to the active button and closes the dialog.
    assert_eq!(
        dialog::handle_key(&mut focus, key(KeyCode::Enter), &mut bindings),
        DialogKey::Resolved(DialogResult::Selected {
            purpose: Some(Purpose::ConfirmDelete),
            index: 0,
        })
    );
    assert!(dialog::current_dialog(&focus).is_none());
    assert_eq!(focus.current(), Some(FocusTarget::Button(0)));

    // Esc dismisses and closes.
    focus.apply_focus_intent(
        DialogData::new("Delete?", "msg", ["Delete"], Purpose::ConfirmDelete).show_intent(),
    );
    assert_eq!(
        dialog::handle_key(&mut focus, key(KeyCode::Esc), &mut bindings),
        DialogKey::Resolved(DialogResult::Dismissed)
    );
    assert!(dialog::current_dialog(&focus).is_none());
}

#[test]
fn dialog_bindings_can_be_loaded_from_preset_toml() {
    let mut focus: Focus = FocusManager::new();
    focus.register_page(vec![FocusTarget::Button(0)]);
    focus.apply_focus_intent(
        DialogData::new(
            "Delete?",
            "msg",
            ["Delete", "Cancel"],
            Purpose::ConfirmDelete,
        )
        .show_intent(),
    );

    let mut bindings = DialogKeyBindings::from_preset_toml(
        r#"
[general]
mode = "general"
focus_next = ["n"]
focus_prev = ["p"]
activate = ["y"]
leave_section = ["q"]
"#,
    )
    .unwrap();

    assert_eq!(
        dialog::handle_key(&mut focus, key(KeyCode::Tab), &mut bindings),
        DialogKey::Consumed
    );
    assert_eq!(dialog::active_button(&focus), Some(0));

    assert_eq!(
        dialog::handle_key(&mut focus, key(KeyCode::Char('n')), &mut bindings),
        DialogKey::Consumed
    );
    assert_eq!(dialog::active_button(&focus), Some(1));

    assert_eq!(
        dialog::handle_key(&mut focus, key(KeyCode::Char('p')), &mut bindings),
        DialogKey::Consumed
    );
    assert_eq!(dialog::active_button(&focus), Some(0));

    assert_eq!(
        dialog::handle_key(&mut focus, key(KeyCode::Char('y')), &mut bindings),
        DialogKey::Resolved(DialogResult::Selected {
            purpose: Some(Purpose::ConfirmDelete),
            index: 0,
        })
    );
}

#[test]
fn emacs_dialog_preset_dismisses_with_ctrl_g() {
    let mut focus: Focus = FocusManager::new();
    focus.register_page(vec![FocusTarget::Button(0)]);
    focus.apply_focus_intent(
        DialogData::new("Delete?", "msg", ["Delete"], Purpose::ConfirmDelete).show_intent(),
    );
    let mut bindings = DialogKeyBindings::builtin(BuiltinNavigationPreset::Emacs).unwrap();

    assert_eq!(
        dialog::handle_key(
            &mut focus,
            chord(KeyCode::Char('g'), KeyModifiers::CONTROL),
            &mut bindings,
        ),
        DialogKey::Resolved(DialogResult::Dismissed)
    );
    assert!(dialog::current_dialog(&focus).is_none());
}

#[test]
fn dialog_buttons_wrap_when_enabled() {
    let mut focus: Focus = FocusManager::new();
    focus.set_focus_wrap(FocusWrap::Wrap);
    let data = DialogData::new("Q", "m", ["A", "B"], Purpose::ConfirmDelete);
    focus.apply_focus_intent(data.show_intent());

    // index 0 -> Next -> 1 -> Next wraps -> 0
    focus.apply_focus_intent(FocusIntent::Next);
    assert_eq!(dialog::active_button(&focus), Some(1));
    focus.apply_focus_intent(FocusIntent::Next);
    assert_eq!(dialog::active_button(&focus), Some(0));
    // Prev off the first wraps to the last.
    focus.apply_focus_intent(FocusIntent::Prev);
    assert_eq!(dialog::active_button(&focus), Some(1));
}

#[test]
fn loading_dialog_has_no_buttons() {
    let mut focus: Focus = FocusManager::new();
    let mut bindings = DialogKeyBindings::builtin(BuiltinNavigationPreset::Vim).unwrap();
    let data = DialogData::loading("Please wait", "Saving…");
    focus.apply_focus_intent(data.show_intent());

    assert_eq!(
        dialog::current_dialog(&focus).map(|d| d.button_count()),
        Some(0)
    );
    assert_eq!(dialog::active_button(&focus), None);
    assert_eq!(dialog::selection(&focus), None);
    assert_eq!(
        dialog::handle_key(&mut focus, key(KeyCode::Enter), &mut bindings),
        DialogKey::Consumed
    );
    assert!(dialog::current_dialog(&focus).is_some());
    assert_eq!(
        dialog::handle_key(&mut focus, key(KeyCode::Esc), &mut bindings),
        DialogKey::Resolved(DialogResult::Dismissed)
    );
    assert!(dialog::current_dialog(&focus).is_none());
}

#[test]
fn dialog_activation_requires_an_index_in_both_the_modal_and_the_buttons() {
    let mut focus: Focus = FocusManager::new();
    let mut bindings = DialogKeyBindings::builtin(BuiltinNavigationPreset::Vim).unwrap();
    let data = DialogData::new("Q", "m", ["A", "B"], Purpose::ConfirmDelete);
    focus.apply_focus_intent(data.clone().show_intent());
    focus.apply_focus_intent(FocusIntent::Next);
    assert_eq!(dialog::active_button(&focus), Some(1));

    let one_button = DialogData::new("Q", "m", ["A"], Purpose::ConfirmDelete);
    for (data, count) in [(one_button, 2), (data, 0)] {
        focus.apply_focus_intent(FocusIntent::UpdateModal { data, count });
        assert_eq!(dialog::active_button(&focus), None);
        assert_eq!(dialog::selection(&focus), None);
        assert_eq!(
            dialog::handle_key(&mut focus, key(KeyCode::Enter), &mut bindings),
            DialogKey::Consumed
        );
        assert!(dialog::current_dialog(&focus).is_some());
    }
}

#[test]
fn dialog_helpers_only_handle_dialog_payloads_inside_custom_modals() {
    use tui_pages::dialog::ModalDialog;

    enum TestModal {
        Dialog(DialogData<Purpose>),
        Wizard,
    }

    impl ModalDialog for TestModal {
        type Purpose = Purpose;

        fn as_dialog(&self) -> Option<&DialogData<Purpose>> {
            match self {
                Self::Dialog(data) => Some(data),
                Self::Wizard => None,
            }
        }
    }

    impl From<DialogData<Purpose>> for TestModal {
        fn from(data: DialogData<Purpose>) -> Self {
            Self::Dialog(data)
        }
    }

    let mut focus = FocusManager::<usize, TestModal>::new();
    let mut bindings = DialogKeyBindings::builtin(BuiltinNavigationPreset::Vim).unwrap();
    let data = DialogData::new("Delete?", "msg", ["Delete", "Cancel"], Purpose::ConfirmDelete);
    focus.apply_focus_intent(data.show_intent_as());
    assert_eq!(dialog::current_dialog(&focus).map(DialogData::button_count), Some(2));
    assert_eq!(dialog::active_button(&focus), Some(0));
    assert_eq!(
        dialog::handle_key(&mut focus, key(KeyCode::Tab), &mut bindings),
        DialogKey::Consumed
    );
    let selected = DialogResult::Selected { purpose: Some(Purpose::ConfirmDelete), index: 1 };
    assert_eq!(dialog::selection(&focus), Some(selected.clone()));
    assert_eq!(
        dialog::handle_key(&mut focus, key(KeyCode::Enter), &mut bindings),
        DialogKey::Resolved(selected)
    );

    focus.apply_focus_intent(FocusIntent::ShowModal { data: TestModal::Wizard, count: 2 });
    assert!(dialog::current_dialog(&focus).is_none());
    assert_eq!(dialog::active_button(&focus), None);
    assert_eq!(dialog::selection(&focus), None);
    assert_eq!(
        dialog::handle_key(&mut focus, key(KeyCode::Enter), &mut bindings),
        DialogKey::Ignored
    );
    assert_eq!(focus.current(), Some(FocusTarget::ModalItem(0)));
}

#[test]
fn show_intent_infers_dialog_payload_type() {
    let mut focus = FocusManager::new();
    focus.register_page(vec![FocusTarget::Button(0)]);
    let data = DialogData::new("Delete?", "msg", ["Delete"], Purpose::ConfirmDelete);
    let intent = data.show_intent();
    focus.apply_focus_intent(intent);
    assert_eq!(dialog::active_button(&focus), Some(0));
}
