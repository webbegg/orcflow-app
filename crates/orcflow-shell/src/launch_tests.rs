//! What starts at launch, for each shape of `orcflow.json`, outside and inside a headless run.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::config::parse;
use crate::launch::{Launch, plan};

const WINDOW: &str = r#"{"label": "main", "layout": "settings", "title": "Q", "width": 400, "height": 300"#;
const TRAY: &str = r#""tray": {"menu": [{"title": "Settings…", "open": "main"}, {"title": "Quit", "quit": true}]}"#;

fn config(create: bool, tray: bool) -> crate::config::AppConfig {
    let create = if create { "" } else { r#", "create": false"# };
    let tray = if tray { format!(", {TRAY}") } else { String::new() };
    parse(&format!(r#"{{"format": 1, "id": "q", "name": "Q", "windows": [{WINDOW}{create}}}]{tray}}}"#)).unwrap()
}

const HEADLESS: Launch = Launch { open: true, keep_running: false, accessory: false, tray: false };

#[test]
fn a_window_only_app_opens_it_and_quits_when_it_closes() {
    let c = config(true, false);
    assert_eq!(plan(&c, false), Launch { open: true, keep_running: false, accessory: false, tray: false });
    assert_eq!(plan(&c, true), HEADLESS);
}

#[test]
fn a_window_and_tray_app_opens_it_and_keeps_running_with_its_dock_icon() {
    let c = config(true, true);
    assert_eq!(plan(&c, false), Launch { open: true, keep_running: true, accessory: false, tray: true });
    assert_eq!(plan(&c, true), HEADLESS, "a headless run draws the window and starts no tray");
}

#[test]
fn a_tray_only_app_opens_nothing_and_has_no_dock_icon() {
    let c = config(false, true);
    assert_eq!(plan(&c, false), Launch { open: false, keep_running: true, accessory: true, tray: true });
    assert_eq!(plan(&c, true), HEADLESS, "a headless run opens the window so --snap can draw it");
}

#[test]
fn a_tray_that_fails_to_start_leaves_a_plain_window_app() {
    for create in [true, false] {
        let planned = plan(&config(create, true), false);
        assert_eq!(planned.tray_started(true), planned, "started: the plan stands (create: {create})");
        assert_eq!(planned.tray_started(false), HEADLESS, "failed: a window app (create: {create})");
    }
    let window_only = plan(&config(true, false), false);
    assert_eq!(window_only.tray_started(false), window_only, "no tray was asked for");
}

#[test]
fn without_its_tray_an_app_is_a_plain_window_app() {
    for create in [true, false] {
        assert_eq!(plan(&config(create, true), false).without_tray(), HEADLESS, "create: {create}");
    }
}
