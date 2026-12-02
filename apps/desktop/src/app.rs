//! The window's state: what the shell shows, plus the kernel's registries.

use orcflow_kernel::Kernel;
use rune::Tracked;

use crate::shell::sidebar::{Resize, SIDEBAR_W};

/// Zoom levels the zoom keys step through (Chromium's, from 50% to 200%).
pub const ZOOM_LEVELS: [f32; 11] = [0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0];

/// The level after `zoom` in `dir`'s direction, from wherever it is; `dir` 0 resets to 100%.
pub fn step_zoom(zoom: f32, dir: i32) -> f32 {
    let last = ZOOM_LEVELS[ZOOM_LEVELS.len() - 1];
    match dir.signum() {
        0 => 1.0,
        1 => ZOOM_LEVELS.into_iter().find(|l| *l > zoom + 0.01).unwrap_or(last),
        _ => ZOOM_LEVELS.into_iter().rev().find(|l| *l < zoom - 0.01).unwrap_or(ZOOM_LEVELS[0]),
    }
}

/// The whole window's state. View-visible fields are `Tracked` so memoized regions re-render
/// only when what they read changes.
pub struct App {
    pub kernel: Kernel<App>,
    pub zoom: Tracked<f32>,
    pub sidebar_open: Tracked<bool>,
    pub sidebar_w: Tracked<f32>,
    /// The sidebar edge's drag gesture; not drawn, so not tracked.
    pub sidebar_drag: Resize,
    /// Seconds since start, as the last poll saw them.
    pub clock: f64,
}

impl Default for App {
    fn default() -> Self {
        Self {
            kernel: crate::kernel::build(),
            zoom: 1.0.into(),
            sidebar_open: true.into(),
            sidebar_w: SIDEBAR_W.into(),
            sidebar_drag: Resize::Idle,
            clock: 0.0,
        }
    }
}

impl App {
    pub fn toggle_sidebar(&mut self) {
        *self.sidebar_open = !*self.sidebar_open;
    }

    /// Steps the zoom one level in `dir` (0 resets).
    pub fn zoom_step(&mut self, dir: i32) {
        let next = step_zoom(*self.zoom, dir);
        if next != *self.zoom {
            *self.zoom = next;
        }
    }
}
