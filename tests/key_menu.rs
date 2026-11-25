// tests/key_menu.rs
#![cfg(feature = "tui")]

use ratatui::{Terminal, backend::TestBackend, layout::Rect};
use tui_pages::key_menu::{
    self, KeyMenuData, KeyMenuTheme, bottom_right_key_menu_area, render_key_menu,
};
use tui_pages::{FocusController, FocusManager, FocusTarget};

#[test]
fn key_menu_opens_as_a_non_selectable_modal() {
    let mut focus: FocusManager<(), KeyMenuData> = FocusManager::new();
    focus.register_page(vec![FocusTarget::Button(())]);
    focus.apply_focus_intent(
        KeyMenuData::new("goto", [("g", "top"), ("e", "last line")]).show_intent(),
    );

    assert_eq!(focus.current(), Some(FocusTarget::ModalItem(0)));
    let menu = key_menu::current_key_menu(&focus).unwrap();
    assert_eq!(
        menu.find_label("e").map(|entry| entry.value.as_str()),
        Some("last line")
    );
}

#[test]
fn key_menu_renders_label_value_pairs() {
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

#[test]
fn key_menu_is_anchored_to_the_bottom_right() {
    let area = Rect::new(5, 3, 80, 24);
    let data = KeyMenuData::new("goto", [("g", "top"), ("e", "last line")]);

    let menu_area = bottom_right_key_menu_area(area, &data);

    assert_eq!(menu_area.right(), area.right());
    assert_eq!(menu_area.bottom(), area.bottom() - 2);
}

#[test]
fn key_menu_entries_are_generic_label_value_pairs() {
    let data = KeyMenuData::new(
        "details",
        [
            ("Name", "Alice"),
            ("Status", "Active"),
            ("Role", "Administrator"),
        ],
    );

    let status = data.find_label("Status").unwrap();
    assert_eq!(status.label, "Status");
    assert_eq!(status.value, "Active");
}
