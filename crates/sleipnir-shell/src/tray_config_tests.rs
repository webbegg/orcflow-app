//! What `AppDef::check` refuses in a tray (no way to quit, an item with no words), and the ids
//! greyed items take so GNOME redraws them when they come back.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::TrayItem;

use crate::testing::*;
use crate::tray::{Action, action, display};
use crate::{App, AppDef, Config};

const ICON: &[u8] = include_bytes!("test-tray.png");

macro_rules! menu {
    ($menu:literal) => {
        Config::new(concat!(
            r#"{"format": 1, "id": "quokka", "name": "Quokka", "windows": [{"label": "main", "layout": "shell", "title": "Q", "width": 800, "height": 600}], "#,
            r#""tray": {"menu": "#,
            $menu,
            r#"}}"#
        ))
    };
}

/// A tray app whose window is closed can only quit from its tray: a menu must have the item.
#[test]
#[should_panic(expected = "sleipnir.json: the tray menu has no \"quit\" item")]
fn tray_config_needs_a_quit_item() {
    static NO_QUIT: AppDef = AppDef { config: menu!(r#"[{"title": "Open", "open": "main"}]"#), tray_icon: Some(ICON), ..BASE };
    NO_QUIT.check();
}

#[test]
fn tray_config_with_a_quit_item_is_fine() {
    static QUITS: AppDef = AppDef {
        config: menu!(r#"[{"title": "Open", "open": "main"}, {"separator": true}, {"title": "Quit", "quit": true}]"#),
        tray_icon: Some(ICON),
        ..BASE
    };
    QUITS.check();
}

/// An item with no words is a blank row nobody can tell apart.
#[test]
#[should_panic(expected = "sleipnir.json: tray menu item 1 has an empty title")]
fn tray_config_refuses_an_empty_title() {
    static BLANK: AppDef =
        AppDef { config: menu!(r#"[{"title": "Open", "open": "main"}, {"title": "", "quit": true}]"#), tray_icon: Some(ICON), ..BASE };
    BLANK.check();
}

#[test]
#[should_panic(expected = "sleipnir.json: tray menu item 0 has an empty title")]
fn tray_config_refuses_a_blank_title() {
    static SPACES: AppDef =
        AppDef { config: menu!(r#"[{"title": "  ", "open": "main"}, {"title": "Quit", "quit": true}]"#), tray_icon: Some(ICON), ..BASE };
    SPACES.check();
}

#[test]
#[should_panic(expected = "sleipnir.json: tray menu item 0 has an empty title")]
fn tray_config_refuses_an_empty_title_key() {
    static NO_KEY: AppDef = AppDef {
        config: menu!(r#"[{"titleKey": "", "open": "main"}, {"title": "Quit", "quit": true}]"#),
        tray_icon: Some(ICON),
        tray_text: Some(|_| Some("x".into())),
        ..BASE
    };
    NO_KEY.check();
}

/// A `titleKey` whose text is empty is a blank row too.
#[test]
#[should_panic(expected = "sleipnir.json: tray menu item titleKey \"k\" gives an empty title")]
fn tray_config_refuses_a_title_key_with_no_words() {
    static SILENT: AppDef = AppDef {
        config: menu!(r#"[{"titleKey": "k", "open": "main"}, {"title": "Quit", "quit": true}]"#),
        tray_icon: Some(ICON),
        tray_text: Some(|_| Some(" ".into())),
        ..BASE
    };
    SILENT.check();
}

/// Quokka's settings alone: open, toggle the sidebar (greyed: a `"settings"` window has no
/// sidebar), quit.
static GREYED: AppDef = AppDef {
    config: Config::new(
        r#"{"format": 1, "id": "quokka", "name": "Quokka", "windows": [{"label": "main", "layout": "settings", "title": "Q", "width": 900, "height": 600}],
            "tray": {"menu": [{"title": "Open", "open": "main"}, {"title": "Toggle sidebar", "command": "sidebar.toggle"}, {"title": "Quit", "quit": true}]}}"#,
    ),
    tray_icon: Some(ICON),
    ..BASE
};

/// GNOME's AppIndicator keeps an id's greyed state: an item greyed, then enabled under the same
/// id, stays greyed there. So a greyed command item has an id of its own.
#[test]
fn tray_off_ids_a_greyed_item_has_its_own_id() {
    let mut s = App::new(&GREYED);
    assert_eq!(display(&s).menu[1], TrayItem::action("tray-1-off", "Toggle sidebar").enabled(false));
    assert_eq!(display(&s).menu[0], TrayItem::action("tray-0", "Open"), "the others keep theirs");
    s.def = &TRAYED_WITH_SIDEBAR;
    assert_eq!(display(&s).menu[1], TrayItem::action("tray-1", "Toggle sidebar"), "enabled: its plain id");
}

/// The same menu with a sidebar, so "Toggle sidebar" is enabled.
static TRAYED_WITH_SIDEBAR: AppDef = AppDef {
    config: menu!(
        r#"[{"title": "Open", "open": "main"}, {"title": "Toggle sidebar", "command": "sidebar.toggle"}, {"title": "Quit", "quit": true}]"#
    ),
    tray_icon: Some(ICON),
    ..BASE
};

/// Either id does the item's action.
#[test]
fn tray_off_ids_map_to_the_same_action() {
    let c = GREYED.config.get();
    assert_eq!(action(c, "tray-1"), Some(Action::Command("sidebar.toggle")));
    assert_eq!(action(c, "tray-1-off"), Some(Action::Command("sidebar.toggle")));
    for unknown in ["tray-1-of", "tray-1-off-off", "tray--off", "tray-9-off"] {
        assert_eq!(action(c, unknown), None, "{unknown}");
    }
}
