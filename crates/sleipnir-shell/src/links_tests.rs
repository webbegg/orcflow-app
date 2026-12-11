//! Links to the app (`<scheme>://open/<window>`, `<scheme>://command/<id>`): what they do, and
//! the little any web page can make them do.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::ffi::OsStr;

use crate::links::{Setup, action, on_open_url, registers, scheme, setup};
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

/// A link on this build's scheme (`-dev` in a debug build, as `on_open_url` takes).
fn link(rest: &str) -> String {
    format!("{}://{rest}", scheme("quokka-links", cfg!(debug_assertions)).unwrap())
}

/// [`LINKED`]'s scheme in this build.
fn ours() -> String {
    scheme("quokka-links", cfg!(debug_assertions)).unwrap()
}

#[test]
fn app_link_scheme_is_the_data_folder_name_so_a_dev_build_has_its_own() {
    assert_eq!(scheme("sleipnir-menubar", false).as_deref(), Some("sleipnir-menubar"));
    assert_eq!(scheme("sleipnir-menubar", true).as_deref(), Some("sleipnir-menubar-dev"), "never the installed app's links");
    for bad in ["", "9lives", "two words", "under_score", "slash/y"] {
        assert_eq!(scheme(bad, false), None, "{bad:?} is no URL scheme: no links");
    }
}

#[test]
fn app_link_opens_a_window_by_label() {
    let c = LINKED.config.get();
    let s = |rest: &str| action(c, &ours(), &link(rest));
    assert_eq!(s("open/main"), Some(Action::Open("main")));
    assert_eq!(s("open/prefs"), Some(Action::Open("prefs")));
    assert_eq!(s("open/main/"), Some(Action::Open("main")), "a trailing slash a browser adds");
    assert_eq!(action(c, "quokka-links-dev", "QUOKKA-LINKS-DEV://open/main"), Some(Action::Open("main")), "a scheme has no case");
    assert_eq!(s("open/nope"), None, "no such window");
}

#[test]
fn app_link_runs_only_a_command_the_tray_menu_has() {
    let c = LINKED.config.get();
    let s = |rest: &str| action(c, &ours(), &link(rest));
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
        // The other build's: a dev build never takes the installed app's links, nor it a dev's.
        format!("{}://open/main", scheme("quokka-links", !cfg!(debug_assertions)).unwrap()),
        "other://open/main".into(),
        format!("{}:open/main", ours()),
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
        // Lookalikes: the verb, label and id must be exactly the config's.
        link("OPEN/main"),
        link("Command/sidebar.toggle"),
        link("open/MAIN"),
        link("\u{43e}pen/main"),
        link("open\\main"),
        link("open/../main"),
        link("open/main\0"),
        link("open/main\n"),
        link(" open/main"),
        link("user@open/main"),
        link("open:80/main"),
        link("/open/main"),
        link(&"open/".repeat(10_000)),
    ] {
        assert_eq!(action(c, &ours(), &url), None, "{url:?}");
    }
}

/// Quokka's settings alone, its tray's command greyed (a `"settings"` window has no sidebar).
static GREYED: AppDef = AppDef {
    config: Config::new(
        r#"{"format": 1, "id": "quokka-links", "name": "Quokka", "windows": [{"label": "main", "layout": "settings", "title": "Q", "width": 900, "height": 600}],
            "tray": {"menu": [{"title": "Toggle sidebar", "command": "sidebar.toggle"}, {"title": "Quit", "quit": true}]}}"#,
    ),
    tray_icon: Some(include_bytes!("test-tray.png")),
    ..BASE
};

/// Quokka without a tray: its window opens from a link, no command runs.
static TRAYLESS: AppDef = AppDef {
    config: Config::new(
        r#"{"format": 1, "id": "quokka-links", "name": "Quokka", "windows": [{"label": "main", "layout": "shell", "title": "Q", "width": 900, "height": 600}]}"#,
    ),
    ..BASE
};

#[test]
fn app_link_runs_no_disabled_command_and_none_without_a_tray() {
    let mut rt = runtime_for(App::new(&GREYED), true);
    let open = *rt.state.sidebar_open;
    rt.update(|s, tx| on_open_url(s, &link("command/sidebar.toggle"), tx));
    assert_eq!(*rt.state.sidebar_open, open, "greyed in the tray: not run from a link either");

    let c = TRAYLESS.config.get();
    assert_eq!(action(c, &ours(), &link("open/main")), Some(Action::Open("main")));
    assert_eq!(action(c, &ours(), &link("command/sidebar.toggle")), None, "no tray, no command");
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
}

#[test]
fn app_link_refused_changes_nothing() {
    let mut rt = runtime_for(App::new(&LINKED), true);
    let open = *rt.state.sidebar_open;
    for url in [link("command/app.quit"), link("command/settings.open"), link("open/nope"), "other://open/prefs".into(), "rm -rf /".into()] {
        rt.update(|s, tx| on_open_url(s, &url, tx));
    }
    assert!(!rt.state.main_open && rt.state.settings_window.is_none(), "no window opened");
    assert_eq!(*rt.state.sidebar_open, open, "no command ran");
}

/// What `run` sets up before the app starts: this build's scheme as the only one whose
/// arguments are links, and a registration only when asked and not headless.
#[test]
fn app_link_setup_names_the_scheme_and_registers_only_when_asked() {
    let one = OsStr::new("1");
    let dev = Setup { schemes: vec!["quokka-dev".into()], register: None };
    assert_eq!(setup("quokka", true, false, None), dev, "a debug build: its own scheme, not registered");
    assert_eq!(setup("quokka", false, false, None).schemes, ["quokka"], "a release build: the app's");
    assert_eq!(setup("quokka", true, false, Some(one)), Setup { register: Some("quokka-dev".into()), ..dev.clone() }, "asked");
    assert_eq!(setup("quokka", true, true, Some(one)), dev, "headless: never registered");
    assert_eq!(setup("two words", true, false, Some(one)), Setup { schemes: vec![], register: None }, "no scheme: no links at all");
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
