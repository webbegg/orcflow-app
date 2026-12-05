//! The Dock icon of an app that launched without one: shown while one of its windows is open.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::dock::{Dock, wanted};
use crate::launch::plan;
use crate::testing::*;
use crate::tray::failed;
use crate::windows::{on_close_main, on_close_settings, on_focus_main, on_reopen, open_main, open_settings};
use crate::{App, AppDef, Config};

/// Quokka in the menu bar: no window at launch, its settings in a window of their own.
static HIDDEN: AppDef = AppDef {
    config: Config::new(
        r#"{"format": 1, "id": "quokka-hidden", "name": "Quokka", "windows": [
            {"label": "main", "layout": "shell", "title": "Quokka", "width": 1280, "height": 800, "create": false},
            {"label": "prefs", "layout": "settings", "title": "Quokka Settings", "width": 900, "height": 640, "create": false}],
            "tray": {"tooltip": "Quokka", "menu": [{"title": "Open", "open": "main"}, {"title": "Quit", "quit": true}]}}"#,
    ),
    tray_icon: Some(include_bytes!("test-tray.png")),
    ..BASE
};

/// `HIDDEN` as `run` starts it: no window open, no Dock icon.
fn launched() -> App {
    let mut app = App::new(&HIDDEN);
    app.dock = Dock::launched(plan(HIDDEN.config.get(), false).accessory);
    app
}

#[test]
fn dock_icon_wanted_while_a_window_of_an_accessory_app_is_open() {
    assert!(!wanted(true, 0), "no window: menu bar only");
    assert!(wanted(true, 1) && wanted(true, 2), "a window open: in the Dock and ⌘Tab");
    assert!(wanted(false, 0) && wanted(false, 1), "an app with a Dock icon keeps it");
}

#[test]
fn dock_icon_is_set_only_when_the_wanted_state_changes() {
    let mut dock = Dock::launched(true);
    assert!(!dock.shown);
    assert_eq!(dock.step(0), None, "launched without one");
    assert_eq!(dock.step(1), Some(true));
    assert_eq!(dock.step(2), None, "already shown");
    assert_eq!(dock.step(1), None);
    assert_eq!(dock.step(0), Some(false), "the last window closed");
    assert_eq!(dock.step(0), None);
    let mut regular = Dock::launched(false);
    assert!(regular.shown);
    assert_eq!((regular.step(0), regular.step(1)), (None, None), "never touched");
}

#[test]
fn dock_icon_shows_while_the_main_window_is_open() {
    let mut rt = runtime_for(launched(), true);
    assert!(!rt.state.main_open && !rt.state.dock.shown, "launched to the menu bar");
    rt.update(|s, _| open_main(s, None));
    assert!(rt.state.main_open && rt.state.dock.shown, "opened from the tray");
    rt.update(on_close_main);
    assert!(!rt.state.main_open && !rt.state.dock.shown, "closed: menu bar only again");
}

#[test]
fn dock_icon_shows_for_a_main_window_rune_opened_itself() {
    let mut rt = runtime_for(launched(), true);
    rt.update(|s, tx| on_focus_main(s, true, tx));
    assert!(rt.state.main_open && rt.state.dock.shown, "focused, so open: a link, a handover, Rune's default");
    rt.update(|s, tx| on_focus_main(s, false, tx));
    assert!(rt.state.main_open && rt.state.dock.shown, "losing the focus doesn't close it");
}

#[test]
fn dock_icon_shows_while_the_settings_window_is_open() {
    let mut rt = runtime_for(launched(), true);
    rt.update(open_settings);
    assert!(rt.state.settings_window.is_some() && rt.state.dock.shown);
    rt.update(on_close_settings);
    assert!(!rt.state.dock.shown, "its only window closed");
    rt.update(open_settings);
    rt.update(|s, _| open_main(s, None));
    rt.update(on_close_settings);
    assert!(rt.state.dock.shown, "the main window is still open");
    rt.update(on_close_main);
    assert!(!rt.state.dock.shown, "the last window closed");
}

/// What `on_reopen` returns on `rt`'s state, with `visible` windows showing or not.
fn reopen(rt: &mut rune::Runtime<App>, visible: bool) -> bool {
    let mut handled = false;
    rt.update(|s, tx| handled = on_reopen(s, visible, tx));
    handled
}

#[test]
fn reopen_opens_the_window_a_tray_click_opens_when_none_shows() {
    let mut rt = runtime_for(launched(), true);
    assert!(reopen(&mut rt, false), "handled: Rune's default does nothing in an app without a Dock icon");
    assert!(rt.state.main_open && rt.state.dock.shown, "the main window, in the Dock");
}

#[test]
fn reopen_leaves_a_window_that_shows_to_rune() {
    let mut rt = runtime_for(launched(), true);
    assert!(!reopen(&mut rt, true));
    assert!(!rt.state.main_open && !rt.state.dock.shown, "nothing opened");
}

#[test]
fn reopen_of_an_app_without_a_tray_is_runes() {
    let mut rt = runtime();
    assert!(!reopen(&mut rt, false), "Rune's default restores a minimized or hidden window");
    let mut app = launched();
    failed(&mut app, plan(HIDDEN.config.get(), false), "no tray here");
    let mut rt = runtime_for(app, true);
    assert!(!reopen(&mut rt, false), "a tray that failed left a plain window app");
}

#[test]
fn dock_icon_stays_once_the_tray_failed() {
    let mut app = launched();
    let fallback = failed(&mut app, plan(HIDDEN.config.get(), false), "no tray here");
    assert!(fallback.dock_icon, "the fallback brings the Dock icon back itself");
    assert!(app.main_open && app.dock.shown, "and the main window, as a plain window app");
    let mut rt = runtime_for(app, true);
    rt.update(on_close_main);
    assert!(rt.state.dock.shown, "a plain window app keeps its Dock icon");
}
