//! What the app's state adds to its tray: a status line atop the menu and an icon of its own.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::{TrayIcon, TrayItem};

use crate::testing::*;
use crate::tray::{Changes, Shown, TrayState, action, changes, display, drawn, icon};
use crate::tray_icon::{Panel, RECOLOURS, pixels};
use crate::{App, AppDef, Config};

/// A second icon, as a state swaps in: Menubar's paused one.
static OTHER_ICON: &[u8] = include_bytes!("../../../apps/menubar/icons/tray-paused.png");

static TRAYED: AppDef = AppDef {
    config: Config::new(
        r#"{"format": 1, "id": "quokka", "name": "Quokka", "windows": [{"label": "main", "layout": "shell", "title": "Q", "width": 1280, "height": 800}],
            "tray": {"tooltip": "Quokka", "menu": [{"title": "Open", "open": "main"}, {"title": "Quit", "quit": true}]}}"#,
    ),
    tray_icon: Some(include_bytes!("test-tray.png")),
    ..BASE
};

/// Quokka while its sidebar is shut: says so atop its menu, with an icon of its own.
fn shut(s: &App) -> TrayState {
    let shut = !*s.sidebar_open;
    TrayState { status: shut.then(|| "Sidebar shut".into()), icon: shut.then_some(OTHER_ICON), ..TrayState::default() }
}

static STATED: AppDef = AppDef { tray_state: Some(shut), ..TRAYED };

#[test]
fn tray_status_shows_greyed_atop_the_menu_then_a_line() {
    let mut s = App::new(&STATED);
    assert_eq!(display(&s).menu, [TrayItem::action("tray-0", "Open"), TrayItem::action("tray-1", "Quit")], "no status, the config's menu");
    s.toggle_sidebar();
    assert_eq!(
        display(&s).menu,
        [
            TrayItem::action("tray-status", "Sidebar shut").enabled(false),
            TrayItem::Separator,
            TrayItem::action("tray-0", "Open"),
            TrayItem::action("tray-1", "Quit"),
        ],
        "the items keep their ids"
    );
    assert_eq!(action(STATED.config.get(), "tray-status"), None, "the status line does nothing");
}

#[test]
fn tray_status_a_state_icon_is_sent_once_when_it_changes() {
    let mut s = App::new(&STATED);
    let was = display(&s);
    assert_eq!(was.icon, None, "the app's own icon");
    s.toggle_sidebar();
    let now = display(&s);
    assert_eq!(now.icon, Some(OTHER_ICON));
    assert!(changes(&was, &now).icon, "the state's icon is sent");
    assert!(!changes(&now, &display(&s)).icon, "and not again while it stays");
    s.toggle_sidebar();
    let back = display(&s);
    assert_eq!(changes(&now, &back), Changes { menu: Some(back.menu.clone()), icon: true, ..Changes::default() }, "back to the app's icon");
}

#[test]
fn tray_status_the_icon_drawn_is_the_states_else_the_apps() {
    let decoded = |png| {
        let (w, h, px) = pixels(&TRAYED, png, Panel::Dark, RECOLOURS).unwrap();
        TrayIcon::rgba(w, h, px).template(true)
    };
    assert_eq!(icon(&TRAYED, Some(OTHER_ICON), Panel::Dark), Some(decoded(OTHER_ICON)));
    assert_eq!(icon(&TRAYED, None, Panel::Dark), Some(decoded(TRAYED.tray_icon.unwrap())));
    assert_eq!(icon(&TRAYED, Some(b"\x89PNG not really"), Panel::Dark), None, "one that doesn't decode isn't sent");
}

#[test]
fn tray_status_a_state_icon_that_doesnt_decode_shows_the_apps() {
    let bad = Shown { icon: Some(b"\x89PNG not really"), panel: Panel::Light, ..Shown::default() };
    assert_eq!(drawn(&TRAYED, &bad), icon(&TRAYED, None, Panel::Light), "at start and on each change alike, coloured for the panel");
    let good = Shown { icon: Some(OTHER_ICON), ..bad };
    assert_eq!(drawn(&TRAYED, &good), icon(&TRAYED, Some(OTHER_ICON), Panel::Light));
}
