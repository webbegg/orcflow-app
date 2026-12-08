//! The view's handlers: what Rune's events do to the app's [`Pane`].
//!
//! Each takes the app's state and a [`Pick`] that finds the pane in it, and turns the event into
//! a call on the pane (which holds the rules and is tested without a window). What needs Rune's
//! `Tx` stays here: the clipboard, the modifiers, the keys that belong to the app.

use std::rc::Rc;

use rune::{ClipboardContent, Drag, Key, KeyEvent, Mods, Phase as DragPhase, PointerButton, PointerEvent, Tx, WheelEvent};

use crate::input::Button;
use crate::pane::{Gesture, LINES_PER_NOTCH, Pane, Phase};
use crate::terminal::Command;

/// Where the app keeps the pane.
pub type Pick<S> = Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut Pane>;

/// Whether `ev` is the platform's copy or paste chord for `letter`: Cmd+letter on macOS, where
/// Ctrl is the program's, and Ctrl+Shift+letter elsewhere, where Ctrl+letter is.
fn is_chord(ev: &KeyEvent, letter: char) -> bool {
    let m = ev.mods;
    ev.is_command(letter) && if cfg!(target_os = "macos") { m.logo && !m.ctrl && !m.alt && !m.shift } else { m.ctrl && m.shift && !m.alt }
}

/// With Option as Meta on macOS, Option+B is Escape and `b`, not the `∫` the layout makes of it:
/// the key as it is without Option's character.
fn as_meta(pane: &Pane, ev: &KeyEvent, tx: &Tx) -> KeyEvent {
    let m = ev.mods;
    let meta = cfg!(target_os = "macos") && pane.option_as_meta() && m.alt && !m.ctrl && !m.logo && matches!(ev.key, Key::Text(_));
    match tx.key_base().filter(|c| meta && !c.is_control()) {
        Some(base) => KeyEvent { key: Key::Text(if m.shift { base.to_uppercase().collect() } else { base.to_string() }), mods: m },
        None => ev.clone(),
    }
}

/// A key press. False when the app should have the key: the F6 that leaves the terminal (Ctrl+F6
/// is the program's), Command chords on macOS, keys with no encoding.
pub fn key<S: 'static>(pick: &Pick<S>, s: &mut S, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let pane = pick(s);
    let m = ev.mods;
    let mac = cfg!(target_os = "macos");
    // The keyboard is never trapped: F6 goes on to the next pane.
    if ev.key == Key::Function(6) && !m.ctrl {
        return false;
    }
    if is_chord(ev, 'c') {
        return match pane.selected_text() {
            Some(text) => {
                tx.copy(text);
                true
            }
            // ⌘C with nothing selected is the app's; Ctrl+Shift+C is not a program's key.
            None => !mac,
        };
    }
    if is_chord(ev, 'v') {
        let pick = pick.clone();
        tx.read_clipboard(move |s: &mut S, content: &ClipboardContent, _: &mut Tx| {
            let text = content.text();
            if !text.is_empty() {
                pick(s).paste(text);
            }
        });
        return true;
    }
    let snap = pane.snapshot();
    // Shift with Page Up, Page Down, Home and End scrolls the history; the alternate screen has
    // none, and its program gets the keys.
    if m.shift && !m.ctrl && !m.alt && !snap.modes.alt_screen {
        let page = i32::from(snap.rows.saturating_sub(2).max(1));
        let command = match ev.key {
            Key::PageUp => Some(Command::Scroll(page)),
            Key::PageDown => Some(Command::Scroll(-page)),
            Key::Home => Some(Command::ScrollToTop),
            Key::End => Some(Command::ScrollToBottom),
            _ => None,
        };
        if let Some(command) = command {
            pane.terminal().command(command);
            return true;
        }
    }
    let ev = as_meta(pane, ev, tx);
    pane.press_key(&ev)
}

fn button_of(button: PointerButton) -> Option<Button> {
    match button {
        PointerButton::Primary => Some(Button::Left),
        PointerButton::Middle => Some(Button::Middle),
        _ => None,
    }
}

/// A press, drag or release on the screen.
pub fn drag(pane: &mut Pane, d: &Drag, tx: &mut Tx) {
    tx.instant();
    let Some(button) = button_of(tx.button()) else { return };
    let phase = match d.phase {
        DragPhase::Down => Phase::Down,
        DragPhase::Move => Phase::Move,
        DragPhase::Up => Phase::Up,
    };
    pane.drag(Gesture { phase, button, x: d.x, y: d.y, travel: d.dx.hypot(d.dy), clicks: d.clicks, mods: tx.mods() });
}

/// The pointer moved over the screen.
pub fn hover(pane: &mut Pane, p: PointerEvent, mods: Mods, tx: &mut Tx) {
    if !p.pressing {
        pane.hover(p.x, p.y, mods);
    }
    // Nothing on screen changed.
    tx.live_only();
}

/// The wheel turned over the view, `pad` points in from its edge to the screen.
pub fn wheel(pane: &mut Pane, ev: &WheelEvent, pad: f32, tx: &mut Tx) -> bool {
    tx.instant();
    let (_, cell_h) = pane.cell_handle().get();
    // A notch is three lines; a trackpad moves as far as the fingers do.
    let lines = ev.ticks.map_or(ev.dy / cell_h, |ticks| ticks * LINES_PER_NOTCH);
    pane.wheel(lines, ev.x - pad, ev.y - pad, ev.mods)
}

/// A press or a drag on the scroll bar's track `h` tall: the view goes where the pointer points.
pub fn scroll_to(pane: &mut Pane, d: &Drag, h: f32, tx: &mut Tx) {
    tx.instant();
    let snap = pane.snapshot();
    if d.phase != DragPhase::Up {
        pane.scroll_to(crate::scrollbar::offset_at(snap.history, usize::from(snap.rows), h, d.y));
    }
}
