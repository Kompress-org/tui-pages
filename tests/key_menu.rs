#![cfg(feature = "tui")]

use ratatui::{Terminal, backend::TestBackend};
use tui_pages::key_menu::{self, KeyMenuData, KeyMenuTheme, render_key_menu};
use tui_pages::{FocusController, FocusManager, FocusTarget};

#[test]
fn key_menu_opens_as_a_non_selectable_modal() {
    let mut focus: FocusManager<(), KeyMenuData> = FocusManager::new();
    focus.register_page(vec![FocusTarget::Button(0)]);
    focus.apply_focus_intent(
        KeyMenuData::new("goto", [("g", "top"), ("e", "last line")]).show_intent(),
    );

    assert_eq!(focus.current(), Some(FocusTarget::ModalItem(0)));
    let menu = key_menu::current_key_menu(&focus).unwrap();
    assert_eq!(
        menu.entry("e").map(|entry| entry.description.as_str()),
        Some("last line")
    );
}

#[test]
fn key_menu_renders_key_descriptions() {
    let data = KeyMenuData::new(
        "goto",
        [
            ("g", "top"),
            ("e", "last line"),
            ("f", "file start"),
            ("l", "line"),
        ],
    );
    let backend = TestBackend::new(40, 8);
    let mut terminal = Terminal::new(backend).unwrap();

    terminal
        .draw(|frame| render_key_menu(frame, frame.area(), &data, &KeyMenuTheme::default()))
        .unwrap();

    let rendered = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|cell| cell.symbol())
        .collect::<String>();
    assert!(rendered.contains("goto"));
    assert!(rendered.contains("g  top"));
    assert!(rendered.contains("e  last line"));
}
