//! Links to the app (`<scheme>://open/<window>`, `<scheme>://command/<id>`): what they do, and
//! the little any web page can make them do.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::ffi::OsStr;

use crate::links::{action, on_open_url, registers, scheme};
use crate::testing::*;
use crate::tray::Action;
use crate::{App, AppDef, Config};

/// Quokka in the menu bar: a main window, its settings beside it, a tray that toggles the sidebar.
static LINKED: AppDef = AppDef {
    config: Config::new(
        r#"{"format": 1, "id": "quokka-links", "name": "Quokka", "windows": [
            {"label": "main", "layout": "shell", "title": "Quokka", "width": 1280, "height": 800, "create": false},
            {"label": "prefs", "layout": "settings", "title": "Quokka Settings", "width": 900, "height": 640, "create": false}],
            "tray": {"menu": [{"title": "Open", "open": "main"}, {"title": "Toggle sidebar", "command": "sidebar.toggle"}, {"title": "Quit", "quit": true}]}}"#,
    ),
    tray_icon: Some(include_bytes!("test-tray.png")),
    ..BASE
};

/// The scheme of the test build (a debug one).
fn link(rest: &str) -> String {
    format!("{}://{rest}", scheme("quokka-links", true).unwrap())
}

#[test]
fn app_link_scheme_is_the_data_folder_name_so_a_dev_build_has_its_own() {
    assert_eq!(scheme("orcflow-menubar", false).as_deref(), Some("orcflow-menubar"));
    assert_eq!(scheme("orcflow-menubar", true).as_deref(), Some("orcflow-menubar-dev"), "never the installed app's links");
    for bad in ["", "9lives", "two words", "under_score", "slash/y"] {
        assert_eq!(scheme(bad, false), None, "{bad:?} is no URL scheme: no links");
    }
}

#[test]
fn app_link_opens_a_window_by_label() {
    let c = LINKED.config.get();
    let s = |rest: &str| action(c, "quokka-links-dev", &link(rest));
    assert_eq!(s("open/main"), Some(Action::Open("main")));
    assert_eq!(s("open/prefs"), Some(Action::Open("prefs")));
    assert_eq!(s("open/main/"), Some(Action::Open("main")), "a trailing slash a browser adds");
    assert_eq!(action(c, "quokka-links-dev", "QUOKKA-LINKS-DEV://open/main"), Some(Action::Open("main")), "a scheme has no case");
    assert_eq!(s("open/nope"), None, "no such window");
}

#[test]
fn app_link_runs_only_a_command_the_tray_menu_has() {
    let c = LINKED.config.get();
    let s = |rest: &str| action(c, "quokka-links-dev", &link(rest));
    assert_eq!(s("command/sidebar.toggle"), Some(Action::Command("sidebar.toggle")));
    // Any web page can open a link: a command the tray doesn't offer never runs from one.
    for refused in ["command/app.quit", "command/settings.open", "command/palette.open", "command/plugin.do"] {
        assert_eq!(s(refused), None, "{refused}");
    }
}

#[test]
fn app_link_refuses_anything_else() {
    let c = LINKED.config.get();
    for url in [
        "quokka-links://open/main".to_owned(), // the installed app's, not this build's
        "other://open/main".into(),
        "quokka-links-dev:open/main".into(),
        "https://open/main".into(),
        link("quit"),
        link("open"),
        link("open/"),
        link("open/main/extra"),
        link("open/main?x=1"),
        link("open/main#x"),
        link("open/%6Dain"),
        link("open//main"),
        link("command/"),
        link("command/sidebar.toggle/x"),
        link(""),
        String::new(),
    ] {
        assert_eq!(action(c, "quokka-links-dev", &url), None, "{url:?}");
    }
}

#[test]
fn app_link_opens_the_window_and_runs_the_command() {
    let mut rt = runtime_for(App::new(&LINKED), true);
    assert!(!rt.state.main_open);
    rt.update(|s, tx| on_open_url(s, &link("open/main"), tx));
    assert!(rt.state.main_open, "opened, as the tray's Open does");
    rt.update(|s, tx| on_open_url(s, &link("open/prefs"), tx));
    assert!(rt.state.settings_window.is_some(), "the settings window opened");
    let open = *rt.state.sidebar_open;
    rt.update(|s, tx| on_open_url(s, &link("command/sidebar.toggle"), tx));
    assert_eq!(*rt.state.sidebar_open, !open, "the tray's command ran");
    rt.update(|s, tx| on_open_url(s, &link("command/app.quit"), tx));
    rt.update(|s, tx| on_open_url(s, "rm -rf /", tx));
    assert_eq!(*rt.state.sidebar_open, !open, "a refused link changes nothing");
}

#[test]
fn app_link_registers_with_the_system_only_when_asked_and_never_headless() {
    assert!(registers(Some(OsStr::new("1")), false));
    assert!(!registers(Some(OsStr::new("1")), true), "headless: never");
    assert!(!registers(None, false), "not asked");
    for no in ["", "0", "true", "yes"] {
        assert!(!registers(Some(OsStr::new(no)), false), "{no:?}");
    }
}
