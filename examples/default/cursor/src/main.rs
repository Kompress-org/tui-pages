// examples/default/cursor/src/main.rs
//! Mouse-driven focus and a visible terminal cursor with `tui-pages`.
//!
//! Run from this directory with `cargo run`.

mod app;
mod ui;

use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers, MouseEventKind};
use ratatui::{backend::CrosstermBackend, layout::Position, Terminal};
use tui_pages::prelude::*;

fn main() -> Result<()> {
    let _guard = tui_pages::terminal::enter_with_mouse_capture()?;
    let mut terminal = Terminal::new(CrosstermBackend::new(std::io::stderr()))?;
    let mut tui = app::build();
    let mut state = ();
    let mut cursor = Position::new(0, 0);

    loop {
        let mut hitboxes = None;
        terminal.draw(|frame| {
            hitboxes = Some(ui::render(
                frame,
                *tui.current_view(),
                tui.focus.current(),
            ));
            if frame.area().contains(cursor) {
                frame.set_cursor_position(cursor);
            }
        })?;

        let event = event::read()?;
        let quit_requested = match event {
            Event::Mouse(mouse) => {
                cursor = Position::new(mouse.column, mouse.row);
                match mouse.kind {
                    MouseEventKind::Moved | MouseEventKind::Drag(_) => {
                        if let Some(index) = ui::button_at(hitboxes.unwrap(), mouse.column, mouse.row)
                        {
                            tui.focus
                                .apply_focus_intent(FocusIntent::Set(FocusTarget::Button(index)));
                        }
                        false
                    }
                    MouseEventKind::Down(crossterm::event::MouseButton::Left) => {
                        if let Some(index) = ui::button_at(hitboxes.unwrap(), mouse.column, mouse.row)
                        {
                            tui.focus
                                .apply_focus_intent(FocusIntent::Set(FocusTarget::Button(index)));
                            tui.handle_key(
                                KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
                                &mut state,
                            )?
                            .quit_requested
                        } else {
                            false
                        }
                    }
                    MouseEventKind::ScrollDown => {
                        tui.focus.apply_focus_intent(FocusIntent::Next);
                        false
                    }
                    MouseEventKind::ScrollUp => {
                        tui.focus.apply_focus_intent(FocusIntent::Prev);
                        false
                    }
                    _ => false,
                }
            }
            other => tui.handle_event(other, &mut state)?.quit_requested,
        };

        if quit_requested {
            break;
        }
    }

    Ok(())
}
