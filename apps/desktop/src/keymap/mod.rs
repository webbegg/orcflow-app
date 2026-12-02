//! Effective shortcuts: each command's default keybind, or the user's override from
//! `settings.keybinds` ("none" unbinds; an unreadable override keeps the default).
//!
//! Key dispatch checks overridden commands first, then everyone else's defaults, so a command
//! moved onto a chord takes it and one moved off a chord frees it.

use orcflow_kernel::CommandEntry;
use rune::{Chord, ChordKey, ChordMod, Key, KeyEvent, KeyPlatform, Keybind, Tx};

use crate::App;

/// The override for `id`, parsed: `Some(kb)` (possibly empty, for "none"), or `None` when
/// there is no usable override.
fn override_for(s: &App, id: &str) -> Option<Keybind> {
    s.settings.keybinds.get(id)?.parse::<Keybind>().ok()
}

/// The keybind `cmd` answers to now.
pub fn effective(s: &App, cmd: &CommandEntry<App>) -> Option<Keybind> {
    match override_for(s, cmd.id) {
        Some(kb) => (!kb.chords().is_empty()).then_some(kb),
        None => cmd.parsed_keybind(),
    }
}

/// The spec of command `id`'s effective keybind on this platform ("mod+b"), if it has one.
pub fn spec(s: &App, id: &str) -> Option<String> {
    let cmd = s.kernel.commands.get(id)?;
    effective(s, cmd).map(|kb| kb.spec_on(KeyPlatform::current()))
}

/// The label of `cmd`'s effective shortcut ("Ctrl+B", "⌘B"), or "" when it has none.
pub fn label(s: &App, cmd: &CommandEntry<App>) -> String {
    effective(s, cmd).map(|kb| kb.label()).unwrap_or_default()
}

/// The command other than `id` whose effective shortcut is `chord`, if any.
pub fn clash(s: &App, id: &str, chord: Chord) -> Option<&'static str> {
    let platform = KeyPlatform::current();
    s.kernel
        .commands
        .iter()
        .filter(|c| c.id != id)
        .find(|c| effective(s, c).is_some_and(|kb| kb.chords().iter().any(|k| k.same_keys(&chord, platform))))
        .map(|c| c.id)
}

/// The enabled command `ev` triggers: overridden commands first, then defaults.
pub fn find(s: &App, ev: &KeyEvent, tx: &Tx) -> Option<CommandEntry<App>> {
    let plain = !(ev.mods.cmd || ev.mods.ctrl || ev.mods.alt || ev.mods.logo);
    if plain && tx.focused().is_some() {
        return None;
    }
    let overridden = s.kernel.commands.iter().find(|c| {
        override_for(s, c.id).is_some_and(|kb| kb.matches_tx(ev, tx))
    });
    if let Some(cmd) = overridden {
        return cmd.is_enabled(s).then_some(*cmd);
    }
    s.kernel.commands.find_default_key(s, ev, tx, |id| override_for(s, id).is_some())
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
