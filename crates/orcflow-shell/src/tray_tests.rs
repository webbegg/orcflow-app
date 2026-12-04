//! The tray's menu and what its clicks do, from `orcflow.json`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::{TrayEvent, TrayIcon, TrayItem};

use crate::testing::*;
use crate::launch::{Fallback, plan};
use crate::tray::{Action, action, apply, failed, icon, items, on_event, quits_on_close, start};
use crate::{App, AppDef, Config};

/// The test app with a tray: open the window, toggle the sidebar, a line, quit.
static TRAYED: AppDef = AppDef {
    config: Config::new(
        r#"{"format": 1, "id": "quokka", "name": "Quokka", "windows": [{"label": "main", "layout": "shell", "title": "Q", "width": 1280, "height": 800}],
            "tray": {"title": "Q", "tooltip": "Quokka", "menu": [
                {"title": "Open Quokka", "open": "main"},
                {"title": "Toggle sidebar", "command": "sidebar.toggle"},
                {"separator": true},
                {"title": "Quit Quokka", "quit": true}]}}"#,
    ),
    tray_icon: Some(include_bytes!("test-tray.png")),
    ..BASE
};

/// The tray starts once the app runs (macOS has no menu bar for it before); when it fails
/// then, the app falls back to a window app whose window closing quits it.
#[test]
fn a_tray_that_failed_once_running_makes_closing_quit() {
    let mut s = App::new(&TRAYED);
    assert!(!quits_on_close(&s), "a tray app keeps running when its window closes");
    let planned = plan(TRAYED.config.get(), false);
    assert_eq!(failed(&mut s, planned, "no status bar"), Fallback { open: false, dock_icon: false });
    assert!(quits_on_close(&s), "without its tray, closing quits");
}

#[test]
fn the_menu_is_the_configs_in_order() {
    assert_eq!(
        items(TRAYED.config.get()),
        [
            TrayItem::action("tray-0", "Open Quokka"),
            TrayItem::action("tray-1", "Toggle sidebar"),
            TrayItem::Separator,
            TrayItem::action("tray-3", "Quit Quokka"),
        ]
    );
}

#[test]
fn each_item_maps_to_its_action() {
    let c = TRAYED.config.get();
    assert_eq!(action(c, "tray-0"), Some(Action::Open("main")));
    assert_eq!(action(c, "tray-1"), Some(Action::Command("sidebar.toggle")));
    assert_eq!(action(c, "tray-2"), None, "a separator does nothing");
    assert_eq!(action(c, "tray-3"), Some(Action::Quit));
    for unknown in ["tray-4", "tray-x", "open", ""] {
        assert_eq!(action(c, unknown), None, "{unknown:?}");
    }
}

#[test]
fn clicking_the_icon_opens_the_window_and_a_pick_runs_its_item() {
    let c = TRAYED.config.get();
    assert_eq!(on_event(c, &TrayEvent::Activate { token: None }), Some(Action::Open("main")));
    assert_eq!(on_event(c, &TrayEvent::Menu("tray-3".into())), Some(Action::Quit));
    assert_eq!(on_event(c, &TrayEvent::Menu("nope".into())), None);
}

#[test]
fn a_command_item_runs_on_the_apps_state() {
    let mut rt = runtime_for(App::new(&TRAYED), true);
    assert!(*rt.state.sidebar_open);
    let Some(Action::Command(id)) = action(TRAYED.config.get(), "tray-1") else { panic!("a command item") };
    rt.update(move |s, tx| assert!(apply(s, tx, id), "it ran"));
    assert!(!*rt.state.sidebar_open, "the command toggled the sidebar");
}

#[test]
fn a_tray_doesnt_start_without_one_or_with_an_icon_that_doesnt_decode() {
    static BAD_ICON: AppDef = AppDef { tray_icon: Some(b"\x89PNG not really"), ..TRAYED };
    let err = |def: &'static AppDef| start(def, crate::app(def).handle()).err().expect("no tray");
    assert!(err(&BASE).contains("no \"tray\""));
    assert!(err(&BAD_ICON).contains("isn't a PNG"));
}

#[test]
fn a_command_that_doesnt_run_says_so() {
    let mut rt = runtime_for(App::new(&TRAYED), true);
    rt.update(|s, tx| assert!(!apply(s, tx, "no.such.command")));
}

#[test]
fn the_icon_is_the_apps_png_a_template_by_default() {
    let (w, h, pixels) = rune::image::png_rgba_bytes(TRAYED.tray_icon.unwrap()).unwrap();
    assert_eq!((w, h), (16, 16));
    assert_eq!(icon(&TRAYED), Some(TrayIcon::rgba(w, h, pixels).template(true)));
    assert!(icon(&BASE).is_none(), "no tray, no icon");
}
