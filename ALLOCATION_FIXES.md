# Allocation fixes: real waste, once per keypress

## 1. Keybinding profile is deep-cloned on every key

`src/canvas/hooks.rs` — `canvas_profile_generation_and_bindings` clones the whole
`CanvasKeyBindings` (three `Vec<Binding>`, each binding owning a `Vec<KeyStroke>`)
before checking whether the generation changed. In the common case nothing changed
and the clone is dropped.

Fix: borrow, compare the generation, clone only when reinstalling.

```rust
let profile = profile.borrow();
if *installed_generation != Some(profile.generation) || !editor.has_keybindings() {
    editor.install_keybindings(profile.profile.current().clone());
    *installed_generation = Some(profile.generation);
}
```

Applies to `install_form_editor_profile`, `install_textarea_profile` and
`install_textinput_profile`.

## 2. Whole form content is captured twice per key

`src/canvas/hooks.rs` (`KeyHookKind::CanvasFormEditor` arm of
`dispatch_canvas_key_hook`) — `capture_content() -> Vec<String>` runs before and
after `input_key` and the two are compared to detect a content change. That is two
copies of every field per keypress. The editor already knows whether it mutated.

Options, cheapest first:

- Have `input_key` / `CanvasKeyDispatchOutcome::Consumed` report whether content
  changed.
- Keep a mutation counter on `EditorCore` (bumped in `set_field_value` and the
  history paths) and compare two `u64`s.

## 3. Custom formatter allocates an `Arc` for a zero-sized mapper

`tui-canvas/src/validation/formatting.rs` — `FormattingResult::success()` and
`warning()` call `Arc::new(DefaultPositionMapper)`. `Arc::new` allocates the
refcount header even for a ZST. This runs on display paths
(`tui-canvas/src/editor/display.rs`) every render of a formatted field, and two of
those three call sites discard the mapper.

Fix: `Option<Arc<dyn PositionMapper>>` where `None` means default, or a mapper enum
with a `Default` variant.

## 4. Regex character filter allocates per typed character

`tui-canvas/tui-canvas-validation-core/src/config.rs` —
`regex.is_match(&ch.to_string())` allocates for every character checked.

Fix: `ch.encode_utf8(&mut [0u8; 4])` gives a `&str` with no allocation. Better
still, add a `CharacterFilter::Regex(Regex)` variant instead of wrapping the regex
in an `Arc<dyn Fn>` closure: `Regex` is already cheap to clone, gets a real
`Debug`, and keeps the filter typed.
