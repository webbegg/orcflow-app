//! The app shell on Rune: window, sidebar, main panel, command palette, keys, toasts, the
//! settings screen, and the plugin host. An app is an [`AppDef`] handed to [`run`]; Orcflow's
//! own is `apps/desktop`.
//!
//! # Creating an app
//!
//! Start from `apps/starter`, the smallest complete app, by copying it to `apps/<name>` (the
//! workspace takes every folder in `apps/`, so the copy must build), then rename its package
//! and binary in `Cargo.toml`, its [`AppDef`] in `src/lib.rs`, and its `orcflow.json`: a new
//! `id` above all, since two apps with one id share their settings and plugin folders.
//! `main.rs` stays one line: `orcflow_shell::run(&my_app::DEF)`.
//!
//! What an app mounts is in its `orcflow.json`, next to its `Cargo.toml` and built in with
//! `Config::new(include_str!("../orcflow.json"))` ([`config`]): `id` names its settings folder
//! (`<config>/<id>/settings.json`), plugin folders, log lines and threads; `name` is what the
//! sidebar, About and the shell's messages call it; `windows` holds its one window (layout,
//! title, sizes). What it brings stays in its [`AppDef`]:
//!
//! - **Version** (`version`), shown in About.
//! - **Features** (`features`): [`orcflow_kernel::Feature`]s registered after the shell's.
//!   Keep the app's state in kernel slots they register
//!   ([`orcflow_kernel::Slot`], read with `s.kernel.slots.get(&SLOT)`), and add commands; a
//!   command's `keybind` is its shortcut and its title may come from the app's own strings
//!   ([`orcflow_kernel::CommandTitle::Fn`]).
//! - **Views** (`views`, [`View`]): the main panel's content, listed in the sidebar, the first
//!   open at launch; [`views::open`] switches, from a command or anywhere else.
//! - **Settings pages** (`settings_pages`, [`SettingsPage`]): drawn with
//!   [`settings::widgets`]; each declared [`SearchRow`] is found by settings search and the
//!   palette and revealed on the page.
//! - **Strings**: a `locales/` folder built by `build.rs` into a catalog with checked keys (as
//!   `apps/starter` and `orcflow-i18n` do), and `set_locale` so it follows the Language
//!   setting.
//! - **Built-in plugins** (`bundled`) and **`--snap` scenes** (`scenes`).
//!
//! Two views, two Settings pages or two features with one id stop the app at launch.
//!
//! Test an app headless through `orcflow_shell::testing` (the `testing` feature, as a
//! dev-dependency):
//! `testing::runtime_for(App::new(&DEF), dark)` builds the window as [`run`] does, and
//! `press`, `click`, `type_text`, `shown`, `has_text` drive and read it. `apps/starter/tests`
//! shows each.

#![forbid(unsafe_code)]

pub mod app;
pub mod commands;
pub mod config;
#[cfg(test)]
mod config_tests;
pub mod def;
#[cfg(test)]
mod def_tests;
pub mod launch;
#[cfg(test)]
mod launch_tests;
pub mod tray;
#[cfg(test)]
mod tray_tests;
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
pub use config::Config;
pub use def::{AppDef, Scene, SearchRow, SettingsPage, View};
// The shell's tests size their runtimes as the test app's window.
#[cfg(test)]
use testing::WINDOW_SIZE;
use rune::AppSpec;

/// The window `def` describes, with the shell's hooks. Its `init` panics: the first state
/// comes from [`app()`], so start the app through it (or [`run`]), not from this spec alone.
pub fn spec(def: &'static AppDef) -> AppSpec<App> {
    let window = def.window();
    AppSpec {
        min_size: Some(window.min_size()),
        scenes: def.scenes,
        setup: Some(tick::setup),
        poll: Some(tick::poll),
        on_key: Some(shell::keys::on_key),
        ..AppSpec::new(&window.title, window.size(), unlaunched, shell::view)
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

/// Runs the app `def` describes until it quits: its window and menu-bar icon as its
/// `orcflow.json` says ([`launch::plan`], [`tray::start`]).
///
/// # Panics
///
/// When `def` can't be mounted ([`AppDef::check`]).
pub fn run(def: &'static AppDef) {
    def.check();
    let plan = launch::plan(def.config.get(), rune::is_headless());
    // The frame is chosen when the window opens, so the preference is read before `init`.
    let settings = orcflow_settings::default_path(def.id()).map(|p| orcflow_settings::Store::open(&p).1).unwrap_or_default();
    let app = app(def);
    // The app draws its own titlebar: no native bar over the theme (GNOME's grey one included).
    let app = match shell::chrome::launch_titlebar(&settings) {
        Some(bar) => app.titlebar(bar).chrome(shell::chrome::LAUNCH_CHROME),
        None => app,
    };
    let tray = plan.tray.then(|| tray::start(def, app.handle())).and_then(|started| {
        started.map_err(|e| eprintln!("{}: the menu-bar icon couldn't start ({e}); running as a window app", def.id())).ok()
    });
    // Never left unreachable: without its icon the app is a plain window app.
    let plan = if plan.tray && tray.is_none() { plan.without_tray() } else { plan };
    let mut app = app.on_close(|s, _| prefs::on_close(s)).on_quit(|s, _| prefs::on_close(s));
    if !plan.open {
        app = app.windowless();
    }
    if plan.keep_running {
        app = app.keep_running();
    }
    if plan.accessory {
        // An accessory app gets no menu bar of its own: this one gives its window ⌘W and ⌘M.
        app = app.accessory().standard_menus();
    }
    app.run();
    drop(tray);
}
