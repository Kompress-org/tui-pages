// src/terminal.rs
//! Panic-safe terminal lifecycle.
//!
//! Every example's `main` opened the alternate screen and enabled raw mode by
//! hand, then restored them after the loop — which means a panic *inside* the
//! loop left the user's terminal wrecked (no echo, stuck in the alternate
//! screen). [`enter`] returns a guard that restores the terminal on drop, so
//! teardown happens on the normal path and while unwinding alike. The crate
//! owns the ceremony; the application owns the draw loop.
//!
//! ```ignore
//! let _guard = tui_pages::terminal::enter()?;
//! let mut terminal = Terminal::new(CrosstermBackend::new(std::io::stderr()))?;
//! loop { /* draw + handle_key */ }
//! // `_guard` restores the terminal here — or if the loop panics.
//! ```
//!
//! The guard targets `stderr`, leaving `stdout` free for piping the app's
//! output. This needs only `crossterm`, which the crate already depends on; no
//! rendering backend is pulled in.

use std::io;

use crossterm::{
    event::{DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};

/// Enable raw mode, switch `stderr` to the alternate screen, and turn on
/// bracketed paste, returning a guard that reverses all three when dropped.
/// Hold the guard for the lifetime of the UI; let it drop (or be dropped by
/// unwinding) to restore the terminal.
///
/// Bracketed paste makes the terminal deliver a paste as a single
/// `Event::Paste(text)` rather than a flood of synthetic key presses, so a text
/// widget can insert it in one shot. Forward terminal events to
/// [`crate::runtime::TuiPages::handle_event`] for the default key and paste
/// routing.
pub fn enter() -> io::Result<TerminalGuard> {
    enable_raw_mode()?;
    if let Err(err) = execute!(io::stderr(), EnterAlternateScreen, EnableBracketedPaste) {
        let _ = restore_terminal(false);
        return Err(err);
    }
    Ok(TerminalGuard {
        mouse_capture: false,
        restored: false,
    })
}

/// Enter the terminal UI like [`enter`], also enabling mouse capture.
///
/// Mouse events remain application-owned: read `Event::Mouse` from crossterm,
/// hit-test it against the rectangles produced by the renderer, and translate
/// it into focus or application actions. The returned guard disables mouse
/// capture along with the other terminal modes when it is dropped.
pub fn enter_with_mouse_capture() -> io::Result<TerminalGuard> {
    enable_raw_mode()?;
    if let Err(err) = execute!(
        io::stderr(),
        EnterAlternateScreen,
        EnableBracketedPaste,
        EnableMouseCapture
    ) {
        let _ = restore_terminal(true);
        return Err(err);
    }
    Ok(TerminalGuard {
        mouse_capture: true,
        restored: false,
    })
}

/// Restores the terminal — leaves the alternate screen and disables raw mode —
/// when dropped. Created by [`enter`] or [`enter_with_mouse_capture`].
#[must_use = "dropping the guard immediately restores the terminal; bind it for the UI's lifetime"]
pub struct TerminalGuard {
    mouse_capture: bool,
    restored: bool,
}

impl TerminalGuard {
    /// Restore the terminal now, surfacing any error instead of swallowing it
    /// as the `Drop` path does. After this the guard is inert.
    pub fn restore(mut self) -> io::Result<()> {
        self.restored = true;
        restore_terminal(self.mouse_capture)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        if self.restored {
            return;
        }
        // Best effort on the teardown path: a terminal we cannot restore is
        // nothing we can report from `drop`.
        let _ = restore_terminal(self.mouse_capture);
    }
}

fn restore_terminal(mouse_capture: bool) -> io::Result<()> {
    let mut first_err = None;
    if mouse_capture
        && let Err(err) = execute!(io::stderr(), DisableMouseCapture)
    {
        first_err = Some(err);
    }
    if let Err(err) = execute!(io::stderr(), DisableBracketedPaste) {
        first_err.get_or_insert(err);
    }
    if let Err(err) = execute!(io::stderr(), LeaveAlternateScreen) {
        first_err.get_or_insert(err);
    }
    if let Err(err) = disable_raw_mode() {
        first_err.get_or_insert(err);
    }
    match first_err {
        Some(err) => Err(err),
        None => Ok(()),
    }
}
