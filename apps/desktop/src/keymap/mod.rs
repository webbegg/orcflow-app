//! Effective shortcuts: each command's default keybind, or the user's override from
//! `settings.keybinds` ("none" unbinds; an unreadable override keeps the default).
//!
//! Key dispatch checks overridden commands first, then everyone else's defaults, so a command
//! moved onto a chord takes it and one moved off a chord frees it.

use rune::{Chord, ChordKey, ChordMod, Key, KeyEvent, KeyPlatform, Keybind, Tx};

use crate::App;
use crate::commands::{self, Cmd};

/// The override for `id`, parsed: `Some(kb)` (possibly empty, for "none"), or `None` when
/// there is no usable override.
fn override_for(s: &App, id: &str) -> Option<Keybind> {
    s.settings.keybinds.get(id)?.parse::<Keybind>().ok()
}

/// The keybind `cmd` answers to now.
pub fn effective(s: &App, cmd: &Cmd) -> Option<Keybind> {
    match override_for(s, cmd.id) {
        Some(kb) => (!kb.chords().is_empty()).then_some(kb),
        None => cmd.default.clone().filter(|kb| !kb.chords().is_empty()),
    }
}

/// The spec of command `id`'s effective keybind on this platform ("mod+b"), if it has one.
pub fn spec(s: &App, id: &str) -> Option<String> {
    let cmd = commands::get(s, id)?;
    effective(s, &cmd).map(|kb| kb.spec_on(KeyPlatform::current()))
}

/// The label of `cmd`'s effective shortcut ("Ctrl+B", "⌘B"), or "" when it has none.
pub fn label(s: &App, cmd: &Cmd) -> String {
    effective(s, cmd).map(|kb| kb.label()).unwrap_or_default()
}

/// The command other than `id` whose effective shortcut is `chord`, if any.
pub fn clash(s: &App, id: &str, chord: Chord) -> Option<&'static str> {
    let platform = KeyPlatform::current();
    commands::all(s)
        .into_iter()
        .filter(|c| c.id != id)
        .find(|c| effective(s, c).is_some_and(|kb| kb.chords().iter().any(|k| k.same_keys(&chord, platform))))
        .map(|c| c.id)
}

/// The id of the enabled command `ev` triggers: overridden commands first, then defaults. If
/// the first command on the chord is disabled, nothing runs rather than a second one.
pub fn find(s: &App, ev: &KeyEvent, tx: &Tx) -> Option<&'static str> {
    let plain = !(ev.mods.cmd || ev.mods.ctrl || ev.mods.alt || ev.mods.logo);
    if plain && tx.focused().is_some() {
        return None;
    }
    let all = commands::all(s);
    let overridden = all.iter().find(|c| override_for(s, c.id).is_some_and(|kb| kb.matches_tx(ev, tx)));
    let hit = overridden.or_else(|| {
        all.iter().find(|c| {
            override_for(s, c.id).is_none() && c.default.as_ref().is_some_and(|kb| kb.matches_tx(ev, tx))
        })
    })?;
    hit.enabled.then_some(hit.id)
}

/// The chord a key press makes, for recording: the platform's primary modifier as `mod`, so a
/// shortcut recorded on one platform means the same on the others. `None` for a modifier alone
/// or a key no chord can name.
pub fn chord_of(ev: &KeyEvent) -> Option<Chord> {
    let mac = KeyPlatform::current() == KeyPlatform::Mac;
    let key = match &ev.key {
        Key::Command(c) => ChordKey::Char(*c),
        Key::Text(t) => {
            let mut chars = t.chars();
            let c = chars.next().filter(|_| chars.next().is_none())?;
            ChordKey::Char(c.to_ascii_lowercase())
        }
        Key::Enter => ChordKey::Enter,
        Key::Tab => ChordKey::Tab,
        Key::Backspace => ChordKey::Backspace,
        Key::Delete => ChordKey::Delete,
        Key::Insert => ChordKey::Insert,
        Key::Home => ChordKey::Home,
        Key::End => ChordKey::End,
        Key::PageUp => ChordKey::PageUp,
        Key::PageDown => ChordKey::PageDown,
        Key::Left => ChordKey::Left,
        Key::Right => ChordKey::Right,
        Key::Up => ChordKey::Up,
        Key::Down => ChordKey::Down,
        Key::Function(n) => ChordKey::Function(*n),
        _ => return None,
    };
    let m = ev.mods;
    let mut chord = Chord::new(key);
    if if mac { m.cmd || m.logo } else { m.cmd || m.ctrl } {
        chord = chord.with(ChordMod::Primary);
    }
    if mac && m.ctrl {
        chord = chord.with(ChordMod::Ctrl);
    }
    if !mac && m.logo {
        chord = chord.with(ChordMod::Super);
    }
    if m.alt {
        chord = chord.with(ChordMod::Alt);
    }
    if m.shift {
        chord = chord.with(ChordMod::Shift);
    }
    Some(chord)
}

#[cfg(test)]
mod tests;
