//! The keys of finding: the one that opens the bar, and the ones the bar answers to.
//!
//! Both are pure, so the rules are tested without a window. [`opens`] is for the app's key
//! handler (the code view's or the window's): the primary modifier with F. [`route`] is the
//! bar's own: it says what a key means to a bar that has focus, and whether a held key goes on
//! doing it.
//!
//! | key | does | held |
//! | --- | --- | --- |
//! | Enter | [`Route::Step`] to the next match | steps on every repeat, as editors do |
//! | Shift+Enter | [`Route::Step`] to the previous match | the same |
//! | Escape | [`Route::Close`] | closes once: its repeats are [`Route::Take`]n and do nothing |
//!
//! Only the bare key counts (Shift for Enter's other direction): Cmd+Enter and the like go on to
//! whoever handles them. An input method's composition never reaches the bar's handlers, so its
//! Enter commits and its Escape cancels as it should.

use rune::{Key, KeyEvent};

/// Whether `ev` asks to open the find bar: the primary modifier (⌘ on macOS, Ctrl elsewhere)
/// with F, and no Shift (⇧⌘F is find in files, an app's) or Alt.
pub fn opens(ev: &KeyEvent) -> bool {
    ev.mods.cmd && !ev.mods.shift && !ev.mods.alt && ev.is_command('f')
}

/// What a key means to the find bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// Not the bar's: the key goes on.
    Pass,
    /// The bar's, and nothing to do: a held Escape's repeats, so none reaches whoever handles
    /// Escape next.
    Take,
    /// Go to the next match (`true`) or the previous.
    Step(bool),
    /// Close the bar.
    Close,
}

/// What the bar does with `ev`; `repeat` is whether it is a held key's repeat.
pub fn route(ev: &KeyEvent, repeat: bool) -> Route {
    let m = ev.mods;
    if m.cmd || m.ctrl || m.alt || m.logo {
        return Route::Pass;
    }
    match ev.key {
        Key::Enter => Route::Step(!m.shift),
        Key::Escape if m.shift => Route::Pass,
        Key::Escape if repeat => Route::Take,
        Key::Escape => Route::Close,
        _ => Route::Pass,
    }
}

#[cfg(test)]
mod tests;
