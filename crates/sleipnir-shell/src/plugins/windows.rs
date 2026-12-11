//! `ctx.ListWindows()`, for plugins whose manifest asks for [`Permission::Windows`]: every app's
//! open windows, front to back.
//!
//! The system's list ([`sleipnir_window_list`]) has every window of every app (minimized ones and
//! those on other desktops among them) and also the menu-bar strips and placeholders apps keep;
//! [`keep`] leaves the ones a user would call windows. macOS empties other apps' titles until
//! the app may record the screen (`titles` says whether it may).
//!
//! [`Permission::Windows`]: sleipnir_plugin::Permission::Windows

use serde_json::{Value, json};

pub use sleipnir_window_list::{Raw, Window};

/// Windows one list holds, and characters kept of an app's name or a window's title.
pub const MAX_WINDOWS: usize = 500;
pub const MAX_TEXT: usize = 200;
/// The smallest side of an untitled window that counts as one: below it, a placeholder.
const MIN_SIDE: f64 = 100.0;

/// What `ctx.ListWindows()` returns.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub windows: Vec<Window>,
    /// Whether the system shows other apps' titles (Screen Recording access).
    pub titles: bool,
    /// Whether windows were left out to keep the list under its caps.
    pub truncated: bool,
}

/// Where a plugin's list comes from: the system's, or a test's.
#[derive(Clone, Copy)]
pub struct Lister(pub fn() -> Result<Snapshot, String>);

impl Default for Lister {
    fn default() -> Self {
        Lister(list)
    }
}

/// The system's windows now.
pub fn list() -> Result<Snapshot, String> {
    let all = sleipnir_window_list::system()?;
    let mut s = snapshot(all.entries, all.titles);
    s.truncated |= all.truncated;
    Ok(s)
}

/// Whether the system's entry is a window of an app: at the apps' layer, visible, and either
/// titled or showing at a window's size.
pub fn keep(raw: &Raw) -> bool {
    let w = &raw.window;
    let sized = w.w >= 1.0 && w.h >= 1.0;
    let titled = !w.title.trim().is_empty();
    raw.layer == 0 && raw.alpha > 0.0 && sized && (titled || (w.on_screen && w.w >= MIN_SIDE && w.h >= MIN_SIDE))
}

/// The windows of `raw` that [`keep`] keeps, in order, their text made safe to show. The text
/// is cleaned first, so a title of only hidden characters counts as none, as the plugin sees it.
pub fn snapshot(raw: impl IntoIterator<Item = Raw>, titles: bool) -> Snapshot {
    let mut windows: Vec<Window> = raw
        .into_iter()
        .map(|r| Raw { window: Window { app: one_line(&r.window.app), title: one_line(&r.window.title), ..r.window }, ..r })
        .filter(keep)
        .map(|r| r.window)
        .take(MAX_WINDOWS + 1)
        .collect();
    let truncated = windows.len() > MAX_WINDOWS;
    windows.truncate(MAX_WINDOWS);
    Snapshot { windows, titles, truncated }
}

/// `s` on one line, without characters that reorder text, trimmed, cut to [`MAX_TEXT`].
fn one_line(s: &str) -> String {
    let clean: String = s.chars().filter(|c| !super::page::reorders(*c)).map(|c| if c.is_control() { ' ' } else { c }).collect();
    super::ctx::cut(clean.trim().to_owned(), MAX_TEXT)
}

impl Snapshot {
    /// As the plugin gets it: `{ windows: [{ id, app, pid, title, x, y, w, h, onScreen }], titles, truncated }`,
    /// the frame in whole points.
    pub fn to_json(&self) -> Value {
        let windows: Vec<Value> = self
            .windows
            .iter()
            .map(|w| {
                json!({
                    "id": w.id,
                    "app": w.app,
                    "pid": w.pid,
                    "title": w.title,
                    "x": w.x.round(),
                    "y": w.y.round(),
                    "w": w.w.round(),
                    "h": w.h.round(),
                    "onScreen": w.on_screen,
                })
            })
            .collect();
        json!({ "windows": windows, "titles": self.titles, "truncated": self.truncated })
    }
}
