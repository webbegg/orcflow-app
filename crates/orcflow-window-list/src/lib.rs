//! The system's list of windows, every app's, as it reports them: the one crate of Orcflow's
//! that talks to the OS's window server. Which entries count as windows, and what a plugin
//! sees of them, is up to the app.
//!
//! On macOS the list is CoreGraphics' (`CGWindowListCopyWindowInfo`): every window of every
//! app, minimized ones and those on other desktops among them, along with the menu-bar strips
//! and placeholders apps keep. macOS empties other apps' titles until the app may record the
//! screen.
//!
//! Reading CoreFoundation's untyped collections takes two `unsafe` casts, kept here so the app
//! itself stays free of `unsafe`.

/// A window as the system lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    /// The system's id for it.
    pub id: u32,
    /// The app it belongs to, and that app's process id.
    pub app: String,
    pub pid: i64,
    /// Empty when it has none, or the system hides it.
    pub title: String,
    /// Its frame in points, from the top left of the main display.
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// Showing now: not minimized, hidden, or on another desktop.
    pub on_screen: bool,
}

/// One entry of the system's list.
#[derive(Clone, Debug, PartialEq)]
pub struct Raw {
    pub window: Window,
    /// 0 for apps' windows; menus, the menu bar and the Dock sit above it.
    pub layer: i64,
    pub alpha: f64,
}

/// The system's list, front to back, and whether it shows other apps' titles.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct List {
    pub entries: Vec<Raw>,
    pub titles: bool,
    /// Whether the system had more than [`MAX_ENTRIES`] entries, the back-most left out.
    pub truncated: bool,
}

/// Entries read at most.
pub const MAX_ENTRIES: usize = 4000;

/// The system's windows now.
#[cfg(target_os = "macos")]
pub fn system() -> Result<List, String> {
    mac::list()
}

#[cfg(not(target_os = "macos"))]
pub fn system() -> Result<List, String> {
    Err("listing windows works only on macOS for now".into())
}

#[cfg(target_os = "macos")]
mod mac {
    use objc2_core_foundation::{CFArray, CFBoolean, CFDictionary, CFNumber, CFString, CFType};
    use objc2_core_graphics::{CGPreflightScreenCaptureAccess, CGWindowListCopyWindowInfo, CGWindowListOption, kCGNullWindowID};

    use super::{List, MAX_ENTRIES, Raw, Window};

    pub fn list() -> Result<List, String> {
        let titles = CGPreflightScreenCaptureAccess();
        let options = CGWindowListOption::OptionAll | CGWindowListOption::ExcludeDesktopElements;
        let all = CGWindowListCopyWindowInfo(options, kCGNullWindowID).ok_or("macOS gave no list of windows")?;
        let all = objects(&all);
        let truncated = all.len() > MAX_ENTRIES;
        let entries = all
            .iter()
            .take(MAX_ENTRIES)
            .filter_map(|entry| entry.downcast::<CFDictionary>().ok())
            .map(|d| read(string_keyed(&d)))
            .collect();
        Ok(List { entries, titles, truncated })
    }

    /// One entry. Its keys' values are the keys' names: `kCGWindowOwnerName` is
    /// `"kCGWindowOwnerName"`, so no extern statics need reading.
    fn read(d: &CFDictionary<CFString, CFType>) -> Raw {
        let get = |key: &'static str| d.get(&CFString::from_static_str(key));
        let text = |key| get(key).and_then(|v| v.downcast::<CFString>().ok()).map(|s| s.to_string()).unwrap_or_default();
        let number = |key| get(key).and_then(|v| v.downcast::<CFNumber>().ok()).and_then(|n| n.as_f64());
        let bounds = get("kCGWindowBounds").and_then(|v| v.downcast::<CFDictionary>().ok());
        let side = |key: &'static str| {
            let bounds = string_keyed(bounds.as_deref()?);
            bounds.get(&CFString::from_static_str(key))?.downcast::<CFNumber>().ok()?.as_f64()
        };
        let on_screen = get("kCGWindowIsOnscreen").and_then(|v| v.downcast::<CFBoolean>().ok()).is_some_and(|b| b.as_bool());
        Raw {
            window: Window {
                id: number("kCGWindowNumber").unwrap_or_default() as u32,
                app: text("kCGWindowOwnerName"),
                pid: number("kCGWindowOwnerPID").unwrap_or_default() as i64,
                title: text("kCGWindowName"),
                x: side("X").unwrap_or_default(),
                y: side("Y").unwrap_or_default(),
                w: side("Width").unwrap_or_default(),
                h: side("Height").unwrap_or_default(),
                on_screen,
            },
            layer: number("kCGWindowLayer").map_or(-1, |l| l as i64),
            alpha: number("kCGWindowAlpha").unwrap_or(1.0),
        }
    }

    /// The list's entries as CoreFoundation objects, to downcast one by one.
    #[allow(unsafe_code)]
    fn objects(list: &CFArray) -> &CFArray<CFType> {
        // SAFETY: an array CoreFoundation made holds CoreFoundation objects (this one is
        // documented to hold dictionaries); each is used only after a checked downcast.
        unsafe { list.cast_unchecked::<CFType>() }
    }

    /// One of the list's dictionaries, read by string keys.
    #[allow(unsafe_code)]
    fn string_keyed(d: &CFDictionary) -> &CFDictionary<CFString, CFType> {
        // SAFETY: the window list's dictionaries (and their bounds) are keyed by strings and hold
        // CoreFoundation objects (CGWindow.h); values are used only after a checked downcast,
        // and a key of another type would only fail to compare equal.
        unsafe { d.cast_unchecked::<CFString, CFType>() }
    }
}
