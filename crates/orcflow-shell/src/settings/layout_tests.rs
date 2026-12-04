//! The `"settings"` layout: the settings screen alone fills the window, open from the first frame
//! and never closed back to an empty panel, without the sidebar's surfaces.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use orcflow_settings::Settings;
use orcflow_ui::palette::Pal;
use rune::{El, Key, Mods, Runtime, text};

use super::widgets::{page, section, setting};
use super::{ID, Page, is_open, search, state};
use crate::def::{SearchRow, SettingsPage};
use crate::testing::*;
use crate::{App, AppDef, Config};

fn burrow(_: &App, p: &Pal, _: &mut Vec<El>) -> El {
    let depth = setting(p, "depth", "Depth", "How deep to dig.", text("3 m").key("depth-value"));
    page(p, "settings-burrow", "Burrow", "Where Quokka sleeps.", vec![section(p, "burrow-main", None, vec![depth])])
}

/// The test app whose one window is its settings, with a settings page of its own.
static ALONE: AppDef = AppDef {
    config: Config::new(
        r#"{"format": 1, "id": "quokka-settings", "name": "Quokka", "windows": [{"label": "main", "layout": "settings", "title": "Quokka", "width": 1280, "height": 800}]}"#,
    ),
    settings_pages: &[SettingsPage {
        id: "burrow",
        title: || "Burrow",
        rows: &[SearchRow { key: "depth", title: || "Depth", description: || "How deep to dig.", keywords: "tunnel underground" }],
        render: burrow,
    }],
    ..BASE
};

fn alone() -> Runtime<App> {
    runtime_for(App::new(&ALONE), true)
}

/// Settings is open, on the kernel's overlay stack, and its search still finds a row.
fn still_open(rt: &mut Runtime<App>, after: &str) {
    assert!(is_open(&rt.state), "open after {after}");
    assert!(rt.state.kernel.overlays.contains(ID), "on the overlay stack after {after}");
    assert!(shown(rt, "settings") && shown(rt, "settings-general"), "drawn after {after}: {:?}", texts(rt));
}

#[test]
fn at_launch_the_settings_screen_fills_the_window() {
    let rt = alone();
    assert!(is_open(&rt.state));
    assert!(shown(&rt, "settings") && shown(&rt, "settings-general"), "{:?}", texts(&rt));
    assert!(shown(&rt, "settings-nav-general") && shown(&rt, "settings-nav-about"));
    for key in ["sidebar", "panel", "sidebar-toggle"] {
        assert!(!shown(&rt, key), "no {key}");
    }
}

#[test]
fn escape_and_mod_comma_leave_it_open() {
    let mut rt = alone();
    press(&mut rt, Key::Escape, Mods::default());
    still_open(&mut rt, "Escape");
    press(&mut rt, Key::Command(','), primary());
    still_open(&mut rt, "mod+,");
    click(&mut rt, "settings-search-input");
    type_text(&mut rt, "zoom");
    assert!(search::shown(&rt.state).0.iter().any(|e| e.row.as_deref() == Some("setting-zoom")), "search still works");
}

#[test]
fn an_apps_page_opens_from_the_rail() {
    let mut rt = alone();
    click(&mut rt, "settings-nav-burrow");
    assert_eq!(state(&rt.state).page, Page::App("burrow"));
    assert!(shown(&rt, "settings-burrow") && shown(&rt, "setting-depth"), "{:?}", texts(&rt));
}

#[test]
fn the_sidebar_surfaces_are_left_out() {
    let mut rt = alone();
    assert!(!shown(&rt, "setting-sidebar-on-launch"), "no sidebar-on-launch row on General");
    click(&mut rt, "settings-search-input");
    type_text(&mut rt, "sidebar");
    assert!(!search::shown(&rt.state).0.iter().any(|e| e.row.as_deref() == Some("setting-sidebar-on-launch")), "search leaves it out");

    let toggle = rt.state.kernel.commands.get("sidebar.toggle").unwrap();
    assert!(!toggle.is_enabled(&rt.state), "sidebar.toggle is disabled");
    press(&mut rt, Key::Escape, Mods::default());
    press(&mut rt, Key::Command('b'), primary());
    assert!(*rt.state.sidebar_open, "mod+b does nothing");
}

#[test]
fn the_palette_leaves_out_the_sidebar_toggle() {
    let mut shell = runtime();
    press(&mut shell, Key::Command('k'), primary());
    type_text(&mut shell, "sidebar");
    assert!(shown(&shell, "palette-row-sidebar.toggle"), "the shell layout lists it: {:?}", texts(&shell));

    let mut rt = alone();
    press(&mut rt, Key::Command('k'), primary());
    type_text(&mut rt, "sidebar");
    assert!(!shown(&rt, "palette-row-sidebar.toggle"), "{:?}", texts(&rt));
}

#[test]
fn a_stored_font_is_kept_at_launch() {
    let dir = std::env::temp_dir().join(format!("orcflow-settings-layout-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("settings.json");
    let stored = Settings { ui_font: "Iosevka".into(), ..Settings::default() };
    fs::write(&path, stored.to_json().to_string()).unwrap();

    let mut rt = runtime_for(App::open(&ALONE, &path), true);
    for t in 1..5 {
        rt.frame(f64::from(t) * 0.1);
    }
    assert_eq!(state(&rt.state).ui_font.text, "Iosevka", "the field shows the stored font");
    assert_eq!(rt.state.settings.ui_font, "Iosevka", "and keeps it");
    let _ = fs::remove_dir_all(&dir);
}
