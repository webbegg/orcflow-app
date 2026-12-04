//! Headless UI tests: the shell's own, and apps' (the `testing` feature).

#![allow(clippy::unwrap_used, clippy::expect_used, dead_code)]

use orcflow_plugin::{Plugin, Tier};
use rune::{Color, Env, Key, KeyEvent, Mods, Runtime};

use crate::{App, AppDef, Config};

/// [`TEST_DEF`]'s window size.
pub const WINDOW_SIZE: (f32, f32) = (1280.0, 800.0);

/// The shell's own test app, Quokka.
pub static TEST_DEF: AppDef = BASE;

/// [`TEST_DEF`] as a `const`, for a test app that changes a field: `AppDef { features: …, ..BASE }`.
/// Orcflow's window sizes, one built-in plugin (`sample`), nothing else of its own.
pub const BASE: AppDef = AppDef {
    config: Config::new(
        r#"{"format": 1, "id": "quokka", "name": "Quokka", "windows": [{"label": "main", "layout": "shell", "title": "Quokka", "width": 1280, "height": 800, "minWidth": 1050, "minHeight": 640}]}"#,
    ),
    version: "9.8.7",
    scenes: &[],
    bundled: sample,
    features: &[],
    views: &[],
    settings_pages: &[],
    set_locale: None,
    tray_icon: None,
    tray_state: None,
};

fn sample() -> Vec<Plugin> {
    let files = [("plugin.json", r#"{"id":"sample","name":"Sample","version":"1.0.0"}"#), ("init.js", "module.exports = {};")];
    Plugin::from_files(Tier::Bundled, files).into_iter().collect()
}

/// `app` on the headless runtime, wired as [`crate::app()`] wires its def's, one frame in.
pub fn runtime_for(app: App, dark: bool) -> Runtime<App> {
    let window = app.def.window();
    let spec = rune::AppSpec {
        poll: Some(crate::tick::poll),
        on_key: Some(crate::shell::keys::on_key),
        ..rune::AppSpec::new(&window.title, window.size(), crate::unlaunched, crate::shell::view)
    };
    let mut rt = crate::with_hooks(spec).init(move || app).headless_runtime(window.size(), Env::new(dark, 1.0));
    rt.frame(0.0);
    rt
}

/// The settings window beside `app`'s main one ([`crate::windows`]) on the headless runtime,
/// wired as [`crate::run`] opens it, one frame in. Its state is a fresh one: the main window's
/// is another runtime's, so drive what both share through `rt.update`.
///
/// # Panics
///
/// When `app`'s config has no such window.
pub fn settings_runtime_for(app: App, dark: bool) -> Runtime<App> {
    let window = app.def.config.get().settings_window().expect("a settings window beside the main one");
    let spec = rune::AppSpec {
        poll: Some(crate::windows::poll_settings),
        on_key: Some(crate::shell::keys::on_key),
        ..rune::AppSpec::new(&window.title, window.size(), crate::unlaunched, crate::shell::settings_view)
    };
    let mut rt = crate::with_hooks(spec).init(move || app).headless_runtime(window.size(), Env::new(dark, 1.0));
    rt.frame(0.0);
    rt
}

/// [`runtime_for`], as the shell's tests call it.
pub fn runtime_with(app: App, dark: bool) -> Runtime<App> {
    runtime_for(app, dark)
}

pub fn runtime() -> Runtime<App> {
    runtime_with(App::default(), true)
}

/// The platform's primary modifier: Cmd on macOS, Ctrl elsewhere.
pub fn primary() -> Mods {
    Mods { cmd: true, ctrl: !cfg!(target_os = "macos"), logo: cfg!(target_os = "macos"), ..Mods::default() }
}

pub fn press(rt: &mut Runtime<App>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    rt.frame(0.0);
}

pub fn type_text(rt: &mut Runtime<App>, s: &str) {
    press(rt, Key::Text(s.into()), Mods::default());
}

pub fn click(rt: &mut Runtime<App>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element keyed {key:?}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

/// Element `key` is on screen, and not on its way out.
pub fn shown(rt: &Runtime<App>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

pub fn fill_of(rt: &Runtime<App>, key: &str) -> Color {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("no {key:?}")).fill
}

pub fn texts(rt: &Runtime<App>) -> Vec<String> {
    rt.elements().into_iter().filter_map(|e| e.text).collect()
}

/// Some text on screen contains `needle`.
pub fn has_text(rt: &Runtime<App>, needle: &str) -> bool {
    texts(rt).iter().any(|t| t.contains(needle))
}
