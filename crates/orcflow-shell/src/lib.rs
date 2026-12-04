//! The app shell on Rune: window, sidebar, main panel, command palette, keys, toasts, the
//! settings screen, and the plugin host. An app is an [`AppDef`] handed to [`run`]; Orcflow's
//! own is `apps/desktop`.

#![forbid(unsafe_code)]

pub mod app;
pub mod commands;
pub mod def;
#[cfg(test)]
mod def_tests;
pub mod kernel;
pub mod keymap;
#[cfg(test)]
mod locale_tests;
pub mod plugins;
pub mod prefs;
pub mod settings;
pub mod shell;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod tick;
pub mod views;
#[cfg(test)]
mod views_tests;

pub use app::App;
pub use def::{AppDef, Scene, SearchRow, SettingsPage, View};
// The shell's tests size their runtimes as the test app's window.
#[cfg(test)]
use testing::WINDOW_SIZE;
use rune::AppSpec;

/// The window `def` describes, with the shell's hooks. Its `init` panics: the first state
/// comes from [`app()`], so start the app through it (or [`run`]), not from this spec alone.
pub fn spec(def: &'static AppDef) -> AppSpec<App> {
    AppSpec {
        min_size: Some(def.min_size),
        scenes: def.scenes,
        setup: Some(tick::setup),
        poll: Some(tick::poll),
        on_key: Some(shell::keys::on_key),
        ..AppSpec::new(def.title, def.window_size, unlaunched, shell::view)
    }
}

/// `AppSpec::init` is a plain `fn`, which can't know the app; [`app()`] and the test runtime
/// replace it with one that does (scenes still apply on top).
fn unlaunched() -> App {
    unreachable!("orcflow_shell::app sets the first state")
}

/// The app `def` describes, launched from the user's preferences.
pub fn app(def: &'static AppDef) -> rune::App<App> {
    with_hooks(spec(def)).init(move || App::launch(def))
}

/// `spec`, with the hooks `AppSpec` has no field for.
fn with_hooks(spec: AppSpec<App>) -> rune::App<App> {
    rune::App::new(spec).on_key_capture(shell::keys::on_key_capture)
}

/// Runs the app `def` describes until it quits.
pub fn run(def: &'static AppDef) {
    // The frame is chosen when the window opens, so the preference is read before `init`.
    let settings = orcflow_settings::default_path(def.id).map(|p| orcflow_settings::Store::open(&p).1).unwrap_or_default();
    let app = app(def);
    // The app draws its own titlebar: no native bar over the theme (GNOME's grey one included).
    let app = match shell::chrome::launch_titlebar(&settings) {
        Some(bar) => app.titlebar(bar).chrome(shell::chrome::LAUNCH_CHROME),
        None => app,
    };
    app.on_close(|s, _| prefs::on_close(s)).on_quit(|s, _| prefs::on_close(s)).run();
}
