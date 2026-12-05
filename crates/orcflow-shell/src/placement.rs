//! Where each window was, so it opens there again: its frame, and whether it was maximized or
//! full screen.
//!
//! The main window hears its placement through Rune's hook ([`on_placement`]) and opens with it
//! (`App::window_placement`). The settings window beside it, a shared window without that hook,
//! is sampled when the user closes it and when the app quits ([`sample_settings`]), and opens
//! at its frame ([`Saved::options`]). A maximized, full-screen or minimized window keeps the
//! frame it had before, so it never comes back covering the screen or hidden.
//!
//! Kept per window label in the app's data folder beside `settings.json`, as `placement.json`:
//! launch state the app writes, not a preference the user sets. A hook only notes the place;
//! the file is written once the window has stayed put for [`DEBOUNCE_SECS`], and on close and
//! quit. A headless run or a test reads and writes none ([`Placements::load`] without a folder).

use std::collections::BTreeMap;
use std::path::PathBuf;

use orcflow_kernel::{Feature, KernelBuilder};
use rune::{Tx, WindowOptions, WindowPlacement};
use serde::{Deserialize, Serialize};

use crate::App;
use crate::tick::stage;

pub const FILE: &str = "placement.json";

/// How long a window stays put before its place is written.
pub const DEBOUNCE_SECS: f64 = 0.5;

/// One window's place, in physical desktop pixels, as `placement.json` keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    position: (i32, i32),
    content_size: (u32, u32),
    scale: f64,
    #[serde(default)]
    maximized: bool,
    #[serde(default)]
    full_screen: bool,
    /// Windows' own record of the frame a maximized window returns to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    restore: Option<((i32, i32), (u32, u32))>,
}

impl From<WindowPlacement> for Saved {
    fn from(p: WindowPlacement) -> Self {
        Self {
            position: p.position,
            content_size: p.content_size,
            scale: p.scale,
            maximized: p.maximized,
            full_screen: p.full_screen,
            restore: p.restore,
        }
    }
}

impl Saved {
    /// `p` after `prev`: a maximized, full-screen or minimized window whose system keeps no
    /// frame to return to (macOS, Linux) keeps `prev`'s frame. It never opens minimized.
    fn after(prev: Option<Self>, p: WindowPlacement) -> Self {
        let mut next = Self::from(p);
        if (p.maximized || p.full_screen || p.minimized)
            && p.restore.is_none()
            && let Some(prev) = prev
        {
            (next.position, next.content_size, next.scale) = (prev.position, prev.content_size, prev.scale);
        }
        next
    }

    /// A frame a window can open at: some size, on a display with a scale.
    fn valid(&self) -> bool {
        let sized = |(w, h): (u32, u32)| w > 0 && h > 0;
        sized(self.content_size) && self.restore.is_none_or(|(_, size)| sized(size)) && self.scale > 0.0 && self.scale.is_finite()
    }

    /// For `App::window_placement`: the main window opens there, maximized or full screen again.
    pub fn placement(self) -> WindowPlacement {
        WindowPlacement {
            position: self.position,
            content_size: self.content_size,
            scale: self.scale,
            maximized: self.maximized,
            full_screen: self.full_screen,
            restore: self.restore,
            ..WindowPlacement::default()
        }
    }

    /// For `SharedWindowSpec::options`: the settings window opens at its normal frame (not
    /// maximized or full screen, which a shared window can't be told).
    pub fn options(self) -> WindowOptions {
        let (position, size) = self.restore.unwrap_or((self.position, self.content_size));
        WindowOptions { position: Some(position), physical_size: Some(size), ..WindowOptions::default() }
    }
}

/// Every window's place, and when to write them.
#[derive(Debug, Default)]
pub struct Placements {
    /// The app's data folder; none in a headless run or a test, which keep them in memory.
    dir: Option<PathBuf>,
    windows: BTreeMap<String, Saved>,
    /// When the file is due, after a change.
    due: Option<f64>,
}

impl Placements {
    /// What `dir`'s `placement.json` keeps; none on a first launch, without `dir`, or when the
    /// file doesn't read (each window then opens where its config says).
    pub fn load(dir: Option<PathBuf>) -> Self {
        let windows = dir.as_ref().and_then(|dir| read(&dir.join(FILE))).unwrap_or_default();
        Self { dir, windows, due: None }
    }

    /// Where the window labelled `label` was.
    pub fn get(&self, label: &str) -> Option<Saved> {
        self.windows.get(label).copied()
    }

    /// The window labelled `label` is at `p` at time `now`: the file is due [`DEBOUNCE_SECS`]
    /// later, unless that is where it was.
    pub fn note(&mut self, label: &str, p: WindowPlacement, now: f64) {
        let next = Saved::after(self.get(label), p);
        if !next.valid() || self.get(label) == Some(next) {
            return;
        }
        self.windows.insert(label.to_owned(), next);
        self.due = Some(now + DEBOUNCE_SECS);
    }

    /// When the file is due; none with nothing to write.
    pub fn due(&self) -> Option<f64> {
        self.due
    }

    /// Writes the file once it is due at `now`.
    pub fn poll(&mut self, now: f64) -> std::io::Result<()> {
        if self.due.is_some_and(|due| now >= due) { self.flush() } else { Ok(()) }
    }

    /// Writes the file now, when anything changed. Without a folder it writes nothing. A failed
    /// write only costs the next launch its place, so it isn't retried.
    pub fn flush(&mut self) -> std::io::Result<()> {
        if self.due.take().is_none() {
            return Ok(());
        }
        let Some(dir) = &self.dir else { return Ok(()) };
        let body = serde_json::to_vec_pretty(&self.windows).map_err(std::io::Error::other)?;
        std::fs::create_dir_all(dir).and_then(|()| orcflow_settings::durable::write(&dir.join(FILE), &body))
    }
}

fn read(path: &std::path::Path) -> Option<BTreeMap<String, Saved>> {
    let bytes = std::fs::read(path).ok()?;
    let mut windows: BTreeMap<String, Saved> = serde_json::from_slice(&bytes).ok()?;
    windows.retain(|_, saved| saved.valid());
    Some(windows)
}

/// `App::on_placement`, the main window's: notes where it is, and wakes when the file is due.
/// Returns false: nothing the view draws changed.
pub fn on_placement(s: &mut App, p: WindowPlacement, tx: &mut Tx) -> bool {
    let label = s.def.window().label.as_str();
    s.placements.note(label, p, s.clock);
    if let Some(due) = s.placements.due() {
        crate::tick::wake_in(tx, s.clock, due);
    }
    false
}

/// Notes where the settings window is, while it is open (on the UI thread).
pub fn sample_settings(s: &mut App) {
    let Some(window) = s.def.config.get().settings_window() else { return };
    if let Some(p) = s.settings_window.as_ref().and_then(rune::WindowHandle::placement) {
        s.placements.note(window.label.as_str(), p, s.clock);
    }
}

/// Writes each window's place: after the debounce, and on close and quit.
pub struct Placement;

impl Feature<App> for Placement {
    fn id(&self) -> &'static str {
        "placement"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.schedule(stage::PERSIST, "placement.save", save);
        b.add_close("placement.flush", flush);
    }
}

/// Persist-stage system: writes the file once it is due, and wakes for it.
fn save(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    if let Err(e) = s.placements.poll(now) {
        crate::log::warn(format_args!("{}: window places not kept: {e}", s.def.id()));
    }
    if let Some(due) = s.placements.due() {
        crate::tick::wake_in(tx, now, due);
    }
    false
}

/// Close hook (a window closed, or the app quits): the settings window's place if it is open,
/// then the file.
pub fn flush(s: &mut App) {
    sample_settings(s);
    if let Err(e) = s.placements.flush() {
        crate::log::warn(format_args!("{}: window places not kept: {e}", s.def.id()));
    }
}
