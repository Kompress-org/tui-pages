// src/keybindings/canvas_keybindings.rs
//! The canvas editor's keybindings from tui-pages' plain data: its profile from
//! a keymap, and its key strokes from [`KeyStroke`]s. No terminal backend.

use ::canvas::keybindings::{
    CanvasKeyAction, CanvasKeybindingPresetError, KeyCode as CanvasKeyCode,
    KeyModifiers as CanvasKeyModifiers, KeyStroke as CanvasKeyStroke,
};
use ::canvas::{BuiltinCanvasKeybindingPreset, CanvasKeybindingProfile};
use toml::{Value, map::Map};
use ux_config::keybindings::KeybindingDocument;

use super::{Key, KeyStroke};

/// The canvas editor's keybinding profile for `keymap`: `preset` plus the
/// canvas-action bindings written in the keymap's `nor`/`ins`/`sel` sections,
/// the same profile `KeybindingConfig::canvas_profile` builds from that keymap.
pub fn canvas_profile_from_keymap(
    keymap: &KeybindingDocument,
    preset: BuiltinCanvasKeybindingPreset,
) -> Result<CanvasKeybindingProfile, CanvasKeybindingPresetError> {
    let mut keymap = keymap.clone();
    let mut overrides = Map::new();
    fold_keymap_canvas_overrides(&mut keymap, &mut overrides);
    CanvasKeybindingProfile::with_overrides(preset, &overrides)
}

/// Whether an action *name* belongs to the canvas modal editor rather than the
/// navigation keymap. `exit` / `enter_decider` are excluded: they are canvas
/// vocabulary, but the keymap owns them (an app typically binds `exit` to quit),
/// so they stay keymap bindings. Mirrors the routing the client used to do.
fn is_canvas_override_action(name: &str) -> bool {
    use CanvasKeyAction as C;
    !matches!(
        C::from_name(name),
        None | Some(C::Exit) | Some(C::EnterDecider)
    )
}

/// Move canvas-action bindings out of the keymap's modal sections
/// (`nor`/`ins`/`sel`) and into `overrides`, keyed by mode name — the schema
/// `CanvasKeybindingProfile::with_overrides_toml` expects. Non-canvas bindings
/// (and the keymap-owned `exit`/`enter_decider`) are left in the keymap.
pub(crate) fn fold_keymap_canvas_overrides(
    keymap: &mut KeybindingDocument,
    overrides: &mut Map<String, Value>,
) {
    for section in &mut keymap.sections {
        if !matches!(section.mode.as_str(), "nor" | "ins" | "sel") {
            continue;
        }
        let mut i = 0;
        while i < section.bindings.len() {
            if !is_canvas_override_action(&section.bindings[i].name) {
                i += 1;
                continue;
            }
            let binding = section.bindings.remove(i);
            let mode_table = overrides
                .entry(section.mode.clone())
                .or_insert_with(|| Value::Table(Map::new()));
            if let Value::Table(table) = mode_table {
                table.insert(
                    binding.name,
                    Value::Array(binding.keys.into_iter().map(Value::String).collect()),
                );
            }
        }
    }
}

impl From<KeyStroke> for CanvasKeyStroke {
    fn from(stroke: KeyStroke) -> Self {
        let code = match stroke.key {
            Key::Char(ch) => CanvasKeyCode::Char(ch),
            Key::F(number) => CanvasKeyCode::F(number),
            Key::Enter => CanvasKeyCode::Enter,
            Key::Tab => CanvasKeyCode::Tab,
            Key::BackTab => CanvasKeyCode::BackTab,
            Key::Esc => CanvasKeyCode::Esc,
            Key::Backspace => CanvasKeyCode::Backspace,
            Key::Up => CanvasKeyCode::Up,
            Key::Down => CanvasKeyCode::Down,
            Key::Left => CanvasKeyCode::Left,
            Key::Right => CanvasKeyCode::Right,
            Key::Home => CanvasKeyCode::Home,
            Key::End => CanvasKeyCode::End,
            Key::PageUp => CanvasKeyCode::PageUp,
            Key::PageDown => CanvasKeyCode::PageDown,
            Key::Delete => CanvasKeyCode::Delete,
            Key::Insert => CanvasKeyCode::Insert,
        };
        let mut modifiers = CanvasKeyModifiers::NONE;
        if stroke.ctrl {
            modifiers.insert(CanvasKeyModifiers::CONTROL);
        }
        if stroke.alt {
            modifiers.insert(CanvasKeyModifiers::ALT);
        }
        if stroke.shift {
            modifiers.insert(CanvasKeyModifiers::SHIFT);
        }
        CanvasKeyStroke { code, modifiers }
    }
}
