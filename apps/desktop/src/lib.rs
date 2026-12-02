//! Orcflow desktop: the app shell (window, sidebar, main panel) on Rune.

#![forbid(unsafe_code)]

pub mod shell;

use rune::{AppSpec, Tracked};

/// The whole window's state. Every view-visible field is `Tracked` so memoized regions
/// re-render only when what they read changes.
pub struct App {
    pub sidebar_open: Tracked<bool>,
    pub sidebar_w: Tracked<f32>,
}

impl Default for App {
    fn default() -> Self {
        Self { sidebar_open: true.into(), sidebar_w: shell::SIDEBAR_W.into() }
    }
}

pub const TITLE: &str = "Orcflow";
pub const WINDOW_SIZE: (f32, f32) = (1280.0, 800.0);

pub fn spec() -> AppSpec<App> {
    AppSpec { on_key: Some(shell::keys::on_key), ..AppSpec::new(TITLE, WINDOW_SIZE, App::default, shell::view) }
}

pub fn run() {
    rune::run(spec());
}
