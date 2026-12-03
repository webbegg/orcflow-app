//! What an app built on the shell says about itself, once: [`AppDef`].

use orcflow_plugin::Plugin;

use crate::App;

/// A named starting state for `--snap out.png --scene NAME`.
pub type Scene = (&'static str, fn(&mut App));

/// An app built on the shell: its window and what it brings. Apps declare one as a
/// `pub static` and hand it to [`run`](crate::run).
pub struct AppDef {
    /// The window's title.
    pub title: &'static str,
    /// The window's size at launch, and the smallest it may shrink to, in points.
    pub window_size: (f32, f32),
    pub min_size: (f32, f32),
    /// Starting states for `--snap` (`--scene NAME`).
    pub scenes: &'static [Scene],
    /// The plugins built into the app, below the ones the user installs.
    pub bundled: fn() -> Vec<Plugin>,
}
