# TODO rewrite: remove crossterm from tui-pages and tui-canvas

Status: skipped for now, not started.

Start point: tag `v0.8.69`. That tag has the first step: the canvas key
engine runs on a plain key type (`tui-canvas/src/keybindings/key.rs`) and
`canvas-keybindings` works without crossterm. Look at the changes there first.

## Goal

The libraries know no terminal backend. The app (client/) owns crossterm and
hands plain keys in. The libraries still do everything automatically.

## Plan

1. One plain key type. Today there are three: tui-canvas `KeyStroke`,
   tui-pages `KeyStroke` (config strings) and tui-pages `KeyChord` (crossterm,
   used by the whole input pipeline). Merge them into one, probably in
   `ux-config`, which both libraries can reach and which only depends on
   `toml`. The engine, input pipeline, dialogs, prompt and text widgets all
   take it.
2. One plain input event: a key or pasted text. Mouse stays app-owned.
3. The translator from crossterm events to the plain event lives in client/.
   It drops key repeats and releases.
4. The terminal switch (raw mode, alternate screen, bracketed paste, restore
   on exit) moves to client/. There are two today:
   tui-canvas `integration/crossterm_input.rs` (`CrosstermInputSession`, the
   one client/ uses) and tui-pages `terminal.rs`.
5. Cursor stays automatic. The library decides a plain cursor style (shape,
   visible or hidden) and calls a function the app registers once; client/
   registers one that calls crossterm. Covers tui-canvas `CursorManager` and
   tui-pages `update_default_cursor_style`. No handwritten escape codes.
6. The libraries use ratatui without its crossterm part; only client/ turns
   it on (today the workspace turns it on for everyone).
7. Follow-ups: drop tui-canvas's `crossterm` feature, `cursor-style` stops
   needing crossterm, tui-pages `serde` stops pulling crossterm's serde,
   library tests use the plain key.

## Open questions

- Is `ux-config` the right home for the one key type?
- Cursor hook: one global set-once function, or passed per editor?

## Existing reference worktree (`embedded-pages`)

`/home/priec/Documents/programming/embedded-pages/tui-pages` (branch `embedded-pages`,
based on `59eb654`, Oct 2026, uncommitted) is an earlier experiment kept **for
reference only — do not merge as-is**:

- Makes the full `tui-pages` runtime + `ux-config` compile under `no_std` + `alloc`
  (`hashbrown`, `bitflags`, `std` feature, `src/command/resolver_std.rs` clock split,
  `src/runtime/std.rs` terminal entry points).
- Introduces a library-owned `KeyEvent`/`KeyCode`/`KeyModifiers` (`src/input/event.rs`)
  and a Crossterm adapter (`src/input/crossterm.rs`, untracked) with conversion and
  pending-sequence tests.
- Out of date vs `main` (predates `v0.8.69` plain canvas `KeyStroke`, so its
  `src/canvas/bindings.rs` bridge won't compile against current `../tui-canvas`), and
  narrower than the rewrite plan above (keeps Crossterm adapters, `TerminalGuard`, and
  cursor escape commands inside the library).
