//! The per-frame tick: the kernel scheduler's four phases (Ingest, Derive, React, Persist),
//! ordered by the stages declared here and each system's `after` edges.

use rune::{Tx, Waker};

use crate::App;

/// Declared execution stages, in execution order.
pub mod stage {
    use sleipnir_kernel::{Phase, Stage};

    /// Pull in worker results, file watches and timers.
    pub const INGEST: Stage = Stage::new(Phase::Ingest, "ingest");
    /// Recompute derived views and indices.
    pub const DERIVE: Stage = Stage::new(Phase::Derive, "derive");
    /// Follow-up actions: toasts, focus, animations.
    pub const REACT: Stage = Stage::new(Phase::React, "react");
    /// Flush dirty state to disk.
    pub const PERSIST: Stage = Stage::new(Phase::Persist, "persist");

    pub const ALL: &[Stage] = &[INGEST, DERIVE, REACT, PERSIST];
}

/// `AppSpec::setup`: once, with the waker other threads use to request a frame.
pub fn setup(s: &mut App, waker: Waker) {
    let scheduler = s.kernel.scheduler.clone();
    scheduler.run_setup(s, waker);
}

/// `App::on_visibility`: the main window went off screen (`shown` false: minimised, hidden or
/// covered whole) or came back; runs the kernel's visibility hooks.
pub fn on_visibility(s: &mut App, shown: bool, tx: &mut Tx) {
    let scheduler = s.kernel.scheduler.clone();
    scheduler.run_visibility(s, shown, tx);
}

/// A window the kernel ticks from: the main one, or the settings window beside it
/// ([`crate::windows`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    Main,
    Settings,
}

/// The app's one clock across its windows. Each window's frame time counts from its own start,
/// so each gets an offset onto the app's clock ([`aligned`]). A deadline on it is waited for
/// with [`wake_in`], never `Tx::wake_at`, which reads the window's own clock.
#[derive(Clone, Copy, Debug)]
pub struct Clocks {
    pub main: f64,
    pub settings: f64,
}

impl Default for Clocks {
    fn default() -> Self {
        Self { main: f64::NEG_INFINITY, settings: f64::NEG_INFINITY }
    }
}

/// A window's frame time `now` on the app's clock, and its offset to keep: the offset
/// (`f64::NEG_INFINITY` before its first frame) only grows, so the app's clock never falls back
/// behind `clock`, the last tick's time, whichever window made it.
pub fn aligned(clock: f64, offset: f64, now: f64) -> (f64, f64) {
    let offset = offset.max(clock - now);
    (now + offset, offset)
}

/// Asks this window to wake at `due` on the app's clock, `now` being this frame's time on it:
/// a deadline already past wakes the next frame, an infinite or NaN one never.
pub fn wake_in(tx: &mut Tx, now: f64, due: f64) {
    if let Some(left) = wait(now, due) {
        tx.wake_after(left);
    }
}

/// How long from `now` until `due`; none for a deadline no clock reaches.
pub fn wait(now: f64, due: f64) -> Option<std::time::Duration> {
    due.is_finite().then(|| std::time::Duration::try_from_secs_f64((due - now).max(0.0)).unwrap_or(std::time::Duration::MAX))
}

/// `AppSpec::poll`, the main window's: every frame, before input routes. Returns whether state
/// changed.
pub fn poll(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    tick(s, Window::Main, now, tx)
}

/// Runs the kernel's systems at window `w`'s frame time `now`, on the app's clock.
pub fn tick(s: &mut App, w: Window, now: f64, tx: &mut Tx) -> bool {
    let offset = match w {
        Window::Main => &mut s.clocks.main,
        Window::Settings => &mut s.clocks.settings,
    };
    let (t, kept) = aligned(s.clock, *offset, now);
    *offset = kept;
    s.clock = t;
    // The scheduler is shared (`Arc`), so cloning it is cheap and frees `s` for the systems.
    let scheduler = s.kernel.scheduler.clone();
    scheduler.run_all(s, t, tx)
}
