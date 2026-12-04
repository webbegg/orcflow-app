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

/// Every file under `dir` with its bytes.
fn snapshot(dir: &Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
    let mut out = std::collections::BTreeMap::new();
    let mut todo = vec![dir.to_owned()];
    while let Some(d) = todo.pop() {
        for entry in fs::read_dir(&d).unwrap() {
            let p = entry.unwrap().path();
            if p.is_dir() {
                todo.push(p);
            } else {
                out.insert(p.clone(), fs::read(&p).unwrap());
            }
        }
    }
    out
}

/// A data dir holding settings with `"zoom": 1.5` and an installed plugin `mine`, and a
/// `--plugin-dir` folder holding a plugin `dev`.
fn data_and_dev_dirs() -> (PathBuf, PathBuf) {
    let root = temp_path().parent().unwrap().to_owned();
    let data = root.join("data");
    let mine = data.join("plugins/mine");
    fs::create_dir_all(&mine).unwrap();
    fs::write(data.join("settings.json"), r#"{ "zoom": 1.5, "systemTitlebar": true }"#).unwrap();
    fs::write(mine.join("plugin.json"), r#"{"id":"mine","name":"Mine","version":"1"}"#).unwrap();
    fs::write(mine.join("init.js"), "module.exports = {};").unwrap();
    let dev = root.join("dev");
    let plugin = dev.join("dev");
    fs::create_dir_all(&plugin).unwrap();
    fs::write(plugin.join("plugin.json"), r#"{"id":"dev","name":"Dev","version":"1"}"#).unwrap();
    fs::write(plugin.join("init.js"), "module.exports = {};").unwrap();
    (data, dev)
}

fn plugin_ids(app: &App) -> Vec<String> {
    app.plugins.iter().map(|p| p.id().to_owned()).collect()
}

#[test]
fn headless_launch_settings_are_the_defaults() {
    let (data, _) = data_and_dev_dirs();
    assert!(!crate::app::launch_settings(Some(&data), true).system_titlebar, "headless: defaults");
    assert!(crate::app::launch_settings(Some(&data), false).system_titlebar, "the user's");
    assert!(!crate::app::launch_settings(None, false).system_titlebar, "no data dir: defaults");
}

#[test]
fn headless_launch_touches_no_user_data() {
    let (data, dev) = data_and_dev_dirs();
    let before = snapshot(data.parent().unwrap());

    let app = App::launch_from(&crate::testing::TEST_DEF, Some(data.clone()), true, Some(dev.clone()));
    assert_eq!(app.zoom(), 1.0, "default zoom");
    let ids = plugin_ids(&app);
    assert!(!ids.contains(&"mine".to_owned()), "no installed plugin: {ids:?}");
    assert!(ids.contains(&"dev".to_owned()), "the --plugin-dir plugin: {ids:?}");

    let mut rt = runtime(app);
    rt.state.zoom_step(1);
    for i in 1..=30 {
        rt.frame(f64::from(i) * 0.05);
    }
    crate::prefs::on_close(&mut rt.state);
    assert_eq!(snapshot(data.parent().unwrap()), before, "no file changed or added");
}

#[test]
fn headless_launch_off_reads_the_users_data() {
    let (data, dev) = data_and_dev_dirs();
    let app = App::launch_from(&crate::testing::TEST_DEF, Some(data), false, Some(dev));
    assert_eq!(app.zoom(), 1.5);
    let ids = plugin_ids(&app);
    assert!(ids.contains(&"mine".to_owned()) && ids.contains(&"dev".to_owned()), "{ids:?}");
}

#[test]
fn a_change_that_sets_the_same_value_schedules_nothing() {
    let path = temp_path();
    let mut app = open(&path);
    app.change_settings(|s| s.zoom = 1.0);
    assert_eq!(app.store.due(), None);
}
