//! The `"settings"` layout: the settings screen alone fills the window, open from the first frame
//! and never closed back to an empty panel, without the sidebar's surfaces.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use rune::{Cx, El, Key, Mods, Runtime, text};
use sleipnir_settings::Settings;
use sleipnir_ui::palette::Pal;

use super::widgets::{page, section, setting};
use super::{ID, Page, is_open, search, state};
use crate::def::{SearchRow, SettingsPage, View};
use crate::testing::*;
use crate::{App, AppDef, Config};

fn burrow(_: &App, p: &Pal, _: &mut Vec<El>) -> El {
    let depth = setting(p, "depth", "Depth", "How deep to dig.", text("3 m").key("depth-value"));
    page(p, "settings-burrow", "Burrow", "Where Quokka sleeps.", vec![section(p, "burrow-main", None, vec![depth])])
}

fn den(_: &App, _: &Pal, _: &mut Cx<App>, _: &mut Vec<El>) -> El {
    text("den").key("den")
}

/// The test app whose one window is its settings, with a settings page of its own (and a view,
/// which can't take the window from it).
static ALONE: AppDef = AppDef {
    views: &[View { id: "den", title: || "Den", render: den, group: None }],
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

/// Settings is open, once on the kernel's overlay stack, and drawn.
fn still_open(rt: &mut Runtime<App>, after: &str) {
    assert!(is_open(&rt.state), "open after {after}");
    let entries = rt.state.kernel.overlays.entries().iter().filter(|e| e.id == ID).count();
    assert_eq!(entries, 1, "on the overlay stack, once, after {after}");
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
    press(&mut rt, Key::Command('a'), Mods { ctrl: true, ..Mods::default() });
    assert!(shown(&rt, "key-sequence"), "the leader is held");
    type_text(&mut rt, ",");
    assert!(!shown(&rt, "key-sequence"), "leader , ran");
    still_open(&mut rt, "leader ,");
    click(&mut rt, "settings-search-input");
    type_text(&mut rt, "zoom");
    assert!(search::shown(&rt.state).0.iter().any(|e| e.row.as_deref() == Some("setting-zoom")), "search still works");
}

#[test]
fn escape_clears_a_search_and_then_leaves_it_open() {
    let mut rt = alone();
    click(&mut rt, "settings-search-input");
    type_text(&mut rt, "zoom");
    assert!(search::active(&rt.state));
    press(&mut rt, Key::Escape, Mods::default());
    assert!(!search::active(&rt.state), "the first Escape clears the search");
    still_open(&mut rt, "Escape in the search field");
    press(&mut rt, Key::Escape, Mods::default());
    still_open(&mut rt, "a second Escape");
}

#[test]
fn the_palettes_settings_command_and_a_view_leave_it_open() {
    let mut rt = alone();
    press(&mut rt, Key::Command('k'), primary());
    type_text(&mut rt, "settings");
    assert!(shown(&rt, "palette-row-settings.open"), "{:?}", texts(&rt));
    click(&mut rt, "palette-row-settings.open");
    assert!(!shown(&rt, "palette"), "the palette ran it and closed");
    still_open(&mut rt, "the palette's settings.open");
    crate::views::open(&mut rt.state, "den");
    rt.frame(0.1);
    still_open(&mut rt, "views::open");
    assert!(!shown(&rt, "den"));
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
    assert!(*rt.state.sidebar_open, "the sidebar state starts open");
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
    let dir = std::env::temp_dir().join(format!("sleipnir-settings-layout-test-{}", std::process::id()));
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
