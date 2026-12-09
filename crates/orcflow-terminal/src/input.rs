//! What a program is sent: key presses, paste and mouse reports, as bytes.
//!
//! Pure functions of the event and the terminal's [`Modes`], so they are tested without a
//! window. The encodings are xterm's (what `TERM=xterm-256color` promises): arrows and Home and
//! End as `ESC [` or, in application cursor mode (1), `ESC O`; a modifier as the parameter
//! `1 + shift + 2·alt + 4·ctrl`; Alt as an `ESC` prefix; Ctrl with a letter as its control
//! character. Adapted from opencode-rune's `terminal` crate, which asks Ghostty's encoder.

use rune::{Key, KeyEvent, Mods};

use crate::snapshot::Modes;

const ESC: u8 = 0x1b;

/// `1 + shift + 2·alt + 4·ctrl`: the parameter xterm gives a modified key; 1 is none.
fn modifier(mods: Mods) -> u8 {
    1 + u8::from(mods.shift) + 2 * u8::from(mods.alt) + 4 * u8::from(mods.ctrl)
}

/// The control character of `c`: `a`..`z` and `[ \ ] ^ _` map to 1..31, space and `@` to NUL,
/// `?` to DEL.
fn control(c: char) -> Option<u8> {
    match c.to_ascii_lowercase() {
        c @ 'a'..='z' => Some(c as u8 - b'a' + 1),
        ' ' | '@' | '2' => Some(0),
        '[' | '3' => Some(0x1b),
        '\\' | '4' => Some(0x1c),
        ']' | '5' => Some(0x1d),
        '^' | '6' => Some(0x1e),
        '_' | '7' | '/' => Some(0x1f),
        '?' | '8' => Some(0x7f),
        _ => None,
    }
}

/// `ESC [ <final>` or, with a modifier, `ESC [ 1 ; <m> <final>`; `ESC O <final>` in application
/// cursor mode with none.
fn cursor_key(final_byte: u8, mods: Mods, app: bool) -> Vec<u8> {
    match (modifier(mods), app) {
        (1, true) => vec![ESC, b'O', final_byte],
        (1, false) => vec![ESC, b'[', final_byte],
        (m, _) => format!("\x1b[1;{m}{}", final_byte as char).into_bytes(),
    }
}

/// `ESC [ <n> ~`, with the modifier as `ESC [ <n> ; <m> ~`.
fn tilde_key(n: u8, mods: Mods) -> Vec<u8> {
    match modifier(mods) {
        1 => format!("\x1b[{n}~").into_bytes(),
        m => format!("\x1b[{n};{m}~").into_bytes(),
    }
}

/// F1 to F12 (and what xterm sends for them).
fn function_key(n: u8, mods: Mods) -> Option<Vec<u8>> {
    let m = modifier(mods);
    match n {
        1..=4 => {
            let final_byte = b"PQRS"[usize::from(n - 1)];
            Some(if m == 1 { vec![ESC, b'O', final_byte] } else { format!("\x1b[1;{m}{}", final_byte as char).into_bytes() })
        }
        5..=12 => Some(tilde_key([15, 17, 18, 19, 20, 21, 23, 24][usize::from(n - 5)], mods)),
        _ => None,
    }
}

/// `body` with `ESC` before it when Alt is held.
fn meta(mods: Mods, mut body: Vec<u8>) -> Vec<u8> {
    if mods.alt {
        body.insert(0, ESC);
    }
    body
}

/// The bytes a key press sends in `modes`; none for a key a program is not sent (a Super or
/// Command chord, a modifier on its own, a key with no encoding).
pub fn encode_key(ev: &KeyEvent, modes: &Modes) -> Option<Vec<u8>> {
    let mods = ev.mods;
    if mods.logo {
        return None;
    }
    let app = modes.app_cursor;
    Some(match &ev.key {
        Key::Enter => meta(mods, b"\r".to_vec()),
        Key::Tab if mods.shift => vec![ESC, b'[', b'Z'],
        Key::Tab => meta(mods, b"\t".to_vec()),
        Key::Escape => meta(mods, vec![ESC]),
        Key::Backspace => meta(mods, vec![if mods.ctrl { 0x08 } else { 0x7f }]),
        Key::Delete => tilde_key(3, mods),
        Key::Insert => tilde_key(2, mods),
        Key::PageUp => tilde_key(5, mods),
        Key::PageDown => tilde_key(6, mods),
        Key::Up => cursor_key(b'A', mods, app),
        Key::Down => cursor_key(b'B', mods, app),
        Key::Right => cursor_key(b'C', mods, app),
        Key::Left => cursor_key(b'D', mods, app),
        Key::Home => cursor_key(b'H', mods, app),
        Key::End => cursor_key(b'F', mods, app),
        Key::Function(n) => function_key(*n, mods)?,
        // Off macOS, Ctrl with a character arrives as a command key.
        Key::Command(c) if mods.ctrl => meta(mods, vec![control(*c)?]),
        Key::Text(text) if mods.ctrl && mods.alt && !cfg!(target_os = "macos") => text.clone().into_bytes(),
        Key::Text(text) if mods.ctrl => {
            let mut chars = text.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) if (c as u32) < 0x20 || c as u32 == 0x7f => meta(mods, vec![c as u8]),
                (Some(c), None) => meta(mods, vec![control(c)?]),
                _ => return None,
            }
        }
        Key::Text(text) if !text.is_empty() => meta(mods, text.clone().into_bytes()),
        _ => return None,
    })
}

/// The bytes a paste of `text` sends: line breaks as the Return key sends them, no escape
/// characters (a paste cannot end its own bracket or start a sequence), and in `ESC [200~`
/// and `ESC [201~` when the program asked for bracketed paste.
pub fn encode_paste(text: &str, bracketed: bool) -> Vec<u8> {
    if text.is_empty() {
        return Vec::new();
    }
    let body = text.replace("\r\n", "\r").replace('\n', "\r").replace('\x1b', "");
    let mut out = Vec::with_capacity(body.len() + 12);
    if bracketed {
        out.extend_from_slice(b"\x1b[200~");
    }
    out.extend_from_slice(body.as_bytes());
    if bracketed {
        out.extend_from_slice(b"\x1b[201~");
    }
    out
}

/// A button as a report names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Middle,
    Right,
    /// The wheel turned away from the user: the content moves down.
    WheelUp,
    WheelDown,
    /// No button: motion with none held.
    None,
}

/// What happened to the button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Press,
    Release,
    Motion,
}

/// A mouse event over a cell, as a program that asked for the mouse is told of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report {
    pub action: Action,
    pub button: Button,
    /// The cell, from 0.
    pub col: u16,
    pub row: u16,
    pub alt: bool,
    pub ctrl: bool,
}

/// The longest coordinate the old report form can carry.
const X10_MAX: u16 = 222;

/// The bytes a mouse report sends in `modes`, or none when the program did not ask for this
/// event: with no mouse mode nothing is reported; mode 1000 reports presses, releases and the
/// wheel; 1002 adds motion while a button is held, and 1003 all motion. The report is SGR
/// (`ESC [ < b ; x ; y M`, `m` for a release) when mode 1006 is set, else the X10 form
/// (`ESC [ M` and three bytes, no coordinate past 223).
pub fn encode_mouse(r: &Report, modes: &Modes) -> Option<Vec<u8>> {
    let wheel = matches!(r.button, Button::WheelUp | Button::WheelDown);
    let held = !matches!(r.button, Button::None);
    let wanted = match r.action {
        Action::Press | Action::Release => modes.mouse_reporting() && !(wheel && r.action == Action::Release),
        Action::Motion if held => modes.mouse_drag || modes.mouse_motion,
        Action::Motion => modes.mouse_motion,
    };
    if !wanted {
        return None;
    }
    let button = match r.button {
        Button::Left => 0,
        Button::Middle => 1,
        Button::Right => 2,
        Button::None => 3,
        Button::WheelUp => 64,
        Button::WheelDown => 65,
    };
    let flags = if r.action == Action::Motion { 32 } else { 0 } + if r.alt { 8 } else { 0 } + if r.ctrl { 16 } else { 0 };
    if modes.mouse_sgr {
        let end = if r.action == Action::Release { 'm' } else { 'M' };
        return Some(format!("\x1b[<{};{};{}{end}", button + flags, r.col + 1, r.row + 1).into_bytes());
    }
    if r.col > X10_MAX || r.row > X10_MAX {
        return None;
    }
    // X10 has no button for a release: it says "none".
    let code = if r.action == Action::Release { 3 } else { button } + flags;
    Some(vec![ESC, b'[', b'M', 32 + code, 33 + r.col as u8, 33 + r.row as u8])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: Key, mods: Mods) -> KeyEvent {
        KeyEvent { key, mods }
    }

    fn none() -> Mods {
        Mods::default()
    }

    fn enc(key: Key, mods: Mods, modes: &Modes) -> Option<Vec<u8>> {
        encode_key(&KeyEvent { key, mods }, modes)
    }

    fn text(s: &str) -> Key {
        Key::Text(s.to_owned())
    }

    #[test]
    fn terminal_keys_encode_the_editing_keys() {
        let m = Modes::default();
        assert_eq!(enc(Key::Enter, none(), &m), Some(b"\r".to_vec()));
        assert_eq!(enc(Key::Backspace, none(), &m), Some(vec![0x7f]));
        assert_eq!(enc(Key::Tab, none(), &m), Some(b"\t".to_vec()));
        assert_eq!(enc(Key::Tab, Mods { shift: true, ..none() }, &m), Some(b"\x1b[Z".to_vec()));
        assert_eq!(enc(Key::Escape, none(), &m), Some(vec![0x1b]));
        assert_eq!(enc(Key::Delete, none(), &m), Some(b"\x1b[3~".to_vec()));
        assert_eq!(enc(Key::PageUp, none(), &m), Some(b"\x1b[5~".to_vec()));
        assert_eq!(enc(Key::PageDown, none(), &m), Some(b"\x1b[6~".to_vec()));
        assert_eq!(enc(text("é"), none(), &m), Some("é".as_bytes().to_vec()), "text is its UTF-8");
        assert_eq!(enc(Key::Function(1), none(), &m), Some(b"\x1bOP".to_vec()));
        assert_eq!(enc(Key::Function(5), none(), &m), Some(b"\x1b[15~".to_vec()));
        assert_eq!(enc(Key::Function(12), none(), &m), Some(b"\x1b[24~".to_vec()));
        assert_eq!(enc(Key::Function(13), none(), &m), None);
        assert_eq!(enc(Key::CapsLock, none(), &m), None);
    }

    #[test]
    fn terminal_keys_arrows_follow_application_cursor_mode() {
        let normal = Modes::default();
        let app = Modes { app_cursor: true, ..Modes::default() };
        for (k, last) in [(Key::Up, b'A'), (Key::Down, b'B'), (Key::Right, b'C'), (Key::Left, b'D'), (Key::Home, b'H'), (Key::End, b'F')] {
            assert_eq!(enc(k.clone(), none(), &normal), Some(vec![0x1b, b'[', last]));
            assert_eq!(enc(k.clone(), none(), &app), Some(vec![0x1b, b'O', last]));
            // A modifier is always the CSI form.
            let ctrl = Mods { ctrl: true, ..none() };
            assert_eq!(enc(k, ctrl, &app), Some(format!("\x1b[1;5{}", last as char).into_bytes()));
        }
        assert_eq!(enc(Key::Up, Mods { shift: true, alt: true, ..none() }, &normal), Some(b"\x1b[1;4A".to_vec()));
        assert_eq!(enc(Key::PageUp, Mods { ctrl: true, ..none() }, &normal), Some(b"\x1b[5;5~".to_vec()));
    }

    #[test]
    fn terminal_keys_ctrl_letters_are_control_characters_and_alt_is_an_escape_prefix() {
        let m = Modes::default();
        let ctrl = Mods { ctrl: true, ..none() };
        let alt = Mods { alt: true, ..none() };
        // On macOS Ctrl+C is text with Ctrl; elsewhere it is a command key.
        assert_eq!(enc(text("c"), ctrl, &m), Some(vec![3]));
        assert_eq!(enc(Key::Command('c'), ctrl, &m), Some(vec![3]));
        assert_eq!(enc(text("d"), ctrl, &m), Some(vec![4]));
        assert_eq!(enc(text("["), ctrl, &m), Some(vec![0x1b]));
        assert_eq!(enc(text(" "), ctrl, &m), Some(vec![0]));
        assert_eq!(enc(text("\u{3}"), ctrl, &m), Some(vec![3]), "a control character already");
        assert_eq!(enc(text("é"), ctrl, &m), None, "no control character for it");
        assert_eq!(enc(text("b"), alt, &m), Some(b"\x1bb".to_vec()));
        assert_eq!(enc(Key::Enter, alt, &m), Some(b"\x1b\r".to_vec()));
        assert_eq!(enc(Key::Backspace, alt, &m), Some(vec![0x1b, 0x7f]));
        assert!(enc(text("b"), Mods { ctrl: true, alt: true, ..none() }, &m).is_some(), "AltGr text, or Ctrl and Meta");
        assert_eq!(enc(text("c"), Mods { logo: true, ..none() }, &m), None, "a Command chord is the app's");
        assert_eq!(encode_key(&key(Key::Command('v'), Mods { cmd: true, logo: true, ..none() }), &m), None);
    }

    #[test]
    fn terminal_paste_is_plain_or_bracketed_and_cannot_escape_its_bracket() {
        assert_eq!(encode_paste("ls -l", false), b"ls -l");
        assert_eq!(encode_paste("a\nb\r\nc", false), b"a\rb\rc", "line breaks as Return sends them");
        assert_eq!(encode_paste("ls -l", true), b"\x1b[200~ls -l\x1b[201~");
        assert_eq!(encode_paste("x\x1b[201~rm -rf /", true), b"\x1b[200~x[201~rm -rf /\x1b[201~", "no escape inside the bracket");
        assert_eq!(encode_paste("", true), b"", "nothing to paste, nothing sent");
    }

    fn click(button: Button, action: Action, col: u16, row: u16) -> Report {
        Report { action, button, col, row, alt: false, ctrl: false }
    }

    #[test]
    fn terminal_mouse_sgr_reports_carry_the_button_the_cell_and_the_release() {
        let sgr = Modes { mouse_click: true, mouse_sgr: true, ..Modes::default() };
        assert_eq!(encode_mouse(&click(Button::Left, Action::Press, 4, 9), &sgr), Some(b"\x1b[<0;5;10M".to_vec()));
        assert_eq!(encode_mouse(&click(Button::Left, Action::Release, 4, 9), &sgr), Some(b"\x1b[<0;5;10m".to_vec()));
        assert_eq!(encode_mouse(&click(Button::Right, Action::Press, 0, 0), &sgr), Some(b"\x1b[<2;1;1M".to_vec()));
        assert_eq!(encode_mouse(&click(Button::WheelUp, Action::Press, 1, 1), &sgr), Some(b"\x1b[<64;2;2M".to_vec()));
        assert_eq!(encode_mouse(&click(Button::WheelDown, Action::Press, 1, 1), &sgr), Some(b"\x1b[<65;2;2M".to_vec()));
        let held = Report { alt: true, ctrl: true, ..click(Button::Left, Action::Press, 0, 0) };
        assert_eq!(encode_mouse(&held, &sgr), Some(b"\x1b[<24;1;1M".to_vec()), "alt 8 and ctrl 16");
    }

    #[test]
    fn terminal_mouse_x10_reports_use_three_bytes_and_stop_at_the_edge() {
        let x10 = Modes { mouse_click: true, ..Modes::default() };
        assert_eq!(encode_mouse(&click(Button::Left, Action::Press, 0, 0), &x10), Some(vec![0x1b, b'[', b'M', 32, 33, 33]));
        assert_eq!(
            encode_mouse(&click(Button::Left, Action::Release, 2, 3), &x10),
            Some(vec![0x1b, b'[', b'M', 35, 35, 36]),
            "a release is button 3"
        );
        assert_eq!(encode_mouse(&click(Button::Left, Action::Press, 223, 0), &x10), None, "past what a byte holds");
    }

    #[test]
    fn terminal_mouse_motion_is_reported_only_in_the_modes_that_ask_for_it() {
        let drag = Modes { mouse_click: true, mouse_drag: true, mouse_sgr: true, ..Modes::default() };
        let all = Modes { mouse_click: true, mouse_motion: true, mouse_sgr: true, ..Modes::default() };
        let click_only = Modes { mouse_click: true, mouse_sgr: true, ..Modes::default() };
        let held = click(Button::Left, Action::Motion, 3, 3);
        let loose = click(Button::None, Action::Motion, 3, 3);
        assert_eq!(encode_mouse(&held, &drag), Some(b"\x1b[<32;4;4M".to_vec()));
        assert_eq!(encode_mouse(&loose, &drag), None, "1002 reports motion with a button held only");
        assert_eq!(encode_mouse(&loose, &all), Some(b"\x1b[<35;4;4M".to_vec()));
        assert_eq!(encode_mouse(&held, &click_only), None, "1000 reports no motion");
        assert_eq!(encode_mouse(&click(Button::WheelUp, Action::Release, 0, 0), &click_only), None, "a wheel notch has no release");
    }

    #[test]
    fn terminal_mouse_nothing_is_reported_when_no_mouse_mode_is_set() {
        let off = Modes { mouse_sgr: true, ..Modes::default() };
        for action in [Action::Press, Action::Release, Action::Motion] {
            assert_eq!(encode_mouse(&click(Button::Left, action, 1, 1), &off), None, "{action:?}");
        }
        assert_eq!(encode_mouse(&click(Button::WheelUp, Action::Press, 1, 1), &off), None);
    }
}
