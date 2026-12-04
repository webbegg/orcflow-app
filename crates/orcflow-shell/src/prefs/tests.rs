//! Preferences inside the running app: changes save after the debounce, close flushes, and a
//! saved file shapes the next launch.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use orcflow_settings::{DEBOUNCE_SECS, Settings};
use rune::{Env, Key, KeyEvent, Mods, Runtime};

use crate::App;

fn temp_path() -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "orcflow-prefs-test-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    dir.join("settings.json")
}

/// The test app with its preferences in `path`.
fn open(path: &Path) -> App {
    App::open(&crate::testing::TEST_DEF, path)
}

fn runtime(app: App) -> Runtime<App> {
    let mut rt = Runtime::new(app, crate::shell::view, crate::WINDOW_SIZE, Env::new(true, 1.0));
    rt.on_key = Some(crate::shell::keys::on_key);
    rt.poll = Some(crate::tick::poll);
    rt.frame(0.0);
    rt
}

fn primary() -> Mods {
    Mods { cmd: true, ctrl: !cfg!(target_os = "macos"), logo: cfg!(target_os = "macos"), ..Mods::default() }
}

fn saved(path: &PathBuf) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn a_zoom_key_saves_the_new_level_after_the_debounce() {
    let path = temp_path();
    let mut rt = runtime(open(&path));
    rt.key(KeyEvent { key: Key::Command('='), mods: primary() });
    rt.frame(0.0);
    assert_eq!(rt.state.settings.zoom, 1.1);
    assert!(!path.exists(), "not before the debounce");
    rt.frame(DEBOUNCE_SECS + 0.05);
    assert_eq!(saved(&path)["zoom"], 1.1);
}

#[test]
fn closing_flushes_a_pending_save() {
    let path = temp_path();
    let mut rt = runtime(open(&path));
    rt.state.change_settings(|s| s.sidebar_on_launch = false);
    crate::prefs::on_close(&mut rt.state);
    assert_eq!(saved(&path)["sidebarOnLaunch"], false);
}

#[test]
fn the_saved_file_shapes_the_next_launch() {
    let path = temp_path();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let s = Settings { zoom: 1.5, sidebar_on_launch: false, ..Settings::default() };
    fs::write(&path, s.to_json().to_string()).unwrap();
    let rt = runtime(open(&path));
    assert_eq!(rt.state.settings.zoom, 1.5);
    assert!(!*rt.state.sidebar_open);
}

#[test]
fn load_issue_shows_a_toast_at_launch() {
    let path = temp_path();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, r#"{ "zoom": "big" }"#).unwrap();
    let rt = runtime(open(&path));
    assert!(crate::testing::has_text(&rt, "Some settings couldn't be read"), "{:?}", crate::testing::texts(&rt));

    let clean = temp_path();
    fs::create_dir_all(clean.parent().unwrap()).unwrap();
    fs::write(&clean, r#"{ "zoom": 1.5 }"#).unwrap();
    let rt = runtime(open(&clean));
    assert!(!crate::testing::has_text(&rt, "Some settings couldn't be read"));
}

#[test]
fn a_change_that_sets_the_same_value_schedules_nothing() {
    let path = temp_path();
    let mut app = open(&path);
    app.change_settings(|s| s.zoom = 1.0);
    assert_eq!(app.store.due(), None);
}
