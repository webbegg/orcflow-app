//! The settings screen, driven through the headless runtime.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::{Key, Mods};
use sleipnir_settings::{ReduceMotion, Scheme};
use sleipnir_ui::{palette::pal, themes};

use crate::App;
use crate::testing::*;

fn open_settings(rt: &mut rune::Runtime<App>) {
    press(rt, Key::Command(','), primary());
}

#[test]
fn mod_comma_opens_settings_on_general_and_escape_returns_to_the_app() {
    let mut rt = runtime();
    open_settings(&mut rt);
    assert!(shown(&rt, "settings"));
    assert!(shown(&rt, "settings-general"));
    for page in ["general", "appearance", "about"] {
        assert!(shown(&rt, &format!("settings-nav-{page}")), "rail lists {page}");
    }
    press(&mut rt, Key::Escape, Mods::default());
    assert!(!shown(&rt, "settings"));
    assert!(rt.state.kernel.overlays.is_empty());
}

/// The screen is the library's MasterDetail: the 240 pt rail as its list, the page beside it as
/// its detail, which reads as a region named by the page, with no rule between them.
#[test]
fn the_settings_screen_is_the_librarys_master_detail() {
    let mut rt = runtime();
    open_settings(&mut rt);
    let find = |key: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("{key}"));
    let (list, rail, detail) = (find("settings-list"), find("settings-rail"), find("settings-detail"));
    assert_eq!((list.rect[2], rail.rect), (240.0, list.rect));
    assert_eq!(detail.rect[0], list.rect[0] + list.rect[2], "the page starts where the rail ends");
    assert_eq!((detail.role, detail.label.as_deref()), ("region", Some("General")));
    assert!(!shown(&rt, "settings-rule"));
}

/// The rail's page tabs are the library's SidebarNav: one tablist inside it, rows as it draws them.
#[test]
fn the_settings_rail_is_the_librarys_sidebar_nav() {
    let mut rt = runtime();
    open_settings(&mut rt);
    let els = rt.elements();
    let find = |key: &str| els.iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("{key}"));
    let (nav, tabs, general) = (find("settings-nav"), find("settings-tabs"), find("settings-nav-general"));
    assert_eq!(tabs.role, "tablist");
    assert!(tabs.path.starts_with(&nav.path), "the tablist is the nav's: {} in {}", tabs.path, nav.path);
    assert_eq!((general.role, general.label.as_deref(), general.rect[3]), ("tab", Some("General"), 28.0));
}

#[test]
fn mod_comma_also_closes_settings() {
    let mut rt = runtime();
    open_settings(&mut rt);
    open_settings(&mut rt);
    assert!(!shown(&rt, "settings"));
    assert!(rt.state.kernel.overlays.is_empty());
}

#[test]
fn the_rail_switches_pages() {
    let mut rt = runtime();
    open_settings(&mut rt);
    click(&mut rt, "settings-nav-appearance");
    assert!(shown(&rt, "settings-appearance"));
    assert!(!shown(&rt, "settings-general"));
}

#[test]
fn the_launch_switch_flips_the_preference() {
    let mut rt = runtime();
    open_settings(&mut rt);
    click(&mut rt, "setting-sidebar-on-launch-switch");
    assert!(!rt.state.settings.sidebar_on_launch);
    click(&mut rt, "setting-sidebar-on-launch-switch");
    assert!(rt.state.settings.sidebar_on_launch);
}

#[test]
fn the_system_titlebar_switch_flips_the_preference_for_the_next_launch() {
    let mut rt = runtime();
    open_settings(&mut rt);
    click(&mut rt, "settings-nav-appearance");
    click(&mut rt, "setting-system-titlebar-switch");
    assert!(rt.state.settings.system_titlebar);
    assert_eq!(crate::shell::chrome::launch_titlebar(&rt.state.settings), None, "the next window keeps the OS frame");
    click(&mut rt, "setting-system-titlebar-switch");
    assert!(!rt.state.settings.system_titlebar);
    assert!(crate::shell::chrome::launch_titlebar(&rt.state.settings).is_some(), "and the app's own again");
}

#[test]
fn a_dark_scheme_paints_dark_on_a_light_system() {
    let mut rt = runtime_with(App::default(), false);
    let light = fill_of(&rt, "panel");
    open_settings(&mut rt);
    click(&mut rt, "settings-nav-appearance");
    click(&mut rt, "scheme-dark");
    assert_eq!(rt.state.settings.scheme, Scheme::Dark);
    assert_ne!(fill_of(&rt, "panel"), light);
    assert_eq!(fill_of(&rt, "panel"), pal(true).bg_base);
}

#[test]
fn picking_a_theme_repaints_with_it() {
    let mut rt = runtime();
    open_settings(&mut rt);
    click(&mut rt, "settings-nav-appearance");
    let before = fill_of(&rt, "panel");
    click(&mut rt, "settings-theme-trigger");
    // Pick a theme whose panel colour differs from the default's.
    let all = themes::all();
    let (i, id) = all
        .iter()
        .enumerate()
        .skip(1)
        .find_map(|(i, t)| {
            themes::set_active(&t.id);
            (pal(true).bg_base != before).then(|| (i, t.id.clone()))
        })
        .unwrap();
    themes::set_active(themes::DEFAULT);
    click(&mut rt, &format!("option{i}"));
    assert_eq!(rt.state.settings.theme.as_deref(), Some(id.as_str()));
    themes::set_active(&id);
    assert_eq!(fill_of(&rt, "panel"), pal(true).bg_base);
}

#[test]
fn the_zoom_select_sets_the_zoom() {
    let mut rt = runtime();
    open_settings(&mut rt);
    click(&mut rt, "settings-nav-appearance");
    click(&mut rt, "settings-zoom-trigger");
    // Among the rows the list shows without scrolling.
    let i = crate::app::ZOOM_LEVELS.iter().position(|z| *z == 0.8).unwrap();
    click(&mut rt, &format!("option{i}"));
    assert_eq!(rt.state.zoom(), 0.8);
}

#[test]
fn typing_a_font_name_sets_the_interface_font() {
    let mut rt = runtime();
    open_settings(&mut rt);
    click(&mut rt, "settings-nav-appearance");
    click(&mut rt, "settings-ui-font");
    type_text(&mut rt, "Iosevka");
    assert_eq!(rt.state.settings.ui_font, "Iosevka");
}

#[test]
fn reduce_motion_can_be_forced_on() {
    let mut rt = runtime();
    open_settings(&mut rt);
    click(&mut rt, "settings-nav-appearance");
    click(&mut rt, "reduce-motion-on");
    assert_eq!(rt.state.settings.reduce_motion, ReduceMotion::On);
}

#[test]
fn about_shows_the_apps_name_and_version() {
    let mut rt = runtime();
    open_settings(&mut rt);
    click(&mut rt, "settings-nav-about");
    for words in [TEST_DEF.name(), TEST_DEF.version] {
        assert!(has_text(&rt, words), "{words} in {:?}", texts(&rt));
    }
}

/// The shell names the app it runs, wherever it names one: never "Sleipnir" for another app.
#[test]
fn the_shell_says_the_apps_own_name() {
    let mut rt = runtime();
    assert!(has_text(&rt, TEST_DEF.name()), "the sidebar: {:?}", texts(&rt));
    open_settings(&mut rt);
    let expect = [
        ("general", None),
        ("appearance", Some("How Quokka looks")),
        ("appearance", Some("instead of Quokka's")),
        ("plugins", Some("to Quokka")),
        ("about", None),
    ];
    for (page, words) in expect {
        click(&mut rt, &format!("settings-nav-{page}"));
        if let Some(words) = words {
            assert!(has_text(&rt, words), "{words:?} on {page}: {:?}", texts(&rt));
        }
        assert!(!has_text(&rt, "Sleipnir"), "{page}: {:?}", texts(&rt));
    }
}

fn on_notifications(rt: &mut rune::Runtime<App>) {
    open_settings(rt);
    click(rt, "settings-nav-notifications");
}

#[test]
fn notifications_sets_where_toasts_sit_and_how_long_they_stay() {
    let mut rt = runtime();
    on_notifications(&mut rt);
    assert!(shown(&rt, "settings-notifications"));
    click(&mut rt, "settings-toast-spot-trigger");
    let at = sleipnir_settings::Corner::ALL.iter().position(|c| *c == sleipnir_settings::Corner::TopRight).unwrap();
    click(&mut rt, &format!("option{at}"));
    assert_eq!(rt.state.settings.toast_spot, sleipnir_settings::Corner::TopRight);
    click(&mut rt, "toast-secs-8");
    assert_eq!(rt.state.settings.toast_secs, 8);
    click(&mut rt, "toast-secs-0");
    assert_eq!(rt.state.settings.toast_secs, 0);
}

#[test]
fn notifications_lists_past_toasts_and_clears_them() {
    let mut rt = runtime();
    on_notifications(&mut rt);
    assert!(shown(&rt, "notifications-empty"), "nothing yet");
    assert!(!shown(&rt, "notifications-clear"));
    crate::shell::toast::notify(&mut rt.state, "Plugin loaded", "hello 1.0.0");
    rt.frame(0.0);
    assert!(shown(&rt, "notification-0"));
    assert!(texts(&rt).iter().any(|t| t == "hello 1.0.0"));
    assert!(!shown(&rt, "notification-0-icon"), "a plain toast has no icon");
    let warn = crate::shell::toast::Notice::new("Shortcut taken").kind(crate::shell::toast::Kind::Warning);
    crate::shell::toast::show(&mut rt.state, warn);
    rt.frame(0.0);
    assert!(shown(&rt, "notification-1-icon"), "its kind's icon, as on the toast");
    click(&mut rt, "notifications-clear");
    assert!(!shown(&rt, "notification-0"));
    assert!(shown(&rt, "notifications-empty"));
}

#[test]
fn notifications_history_icons_are_the_toast_cards() {
    use crate::shell::toast::{Kind, Notice};
    let mut rt = runtime();
    on_notifications(&mut rt);
    for (id, kind) in [Kind::Info, Kind::Success, Kind::Warning, Kind::Error].into_iter().enumerate() {
        // Each while its card is up: only the newest three are.
        crate::shell::toast::show(&mut rt.state, Notice::new("Hello").kind(kind));
        rt.frame(0.0);
        let els = rt.elements();
        let ink_in = |parent: &str| {
            let p = els.iter().find(|e| e.key.as_deref() == Some(parent)).unwrap_or_else(|| panic!("no {parent}"));
            els.iter().find(|e| e.path.starts_with(&p.path) && e.path != p.path && e.text_color.is_some()).and_then(|e| e.text_color)
        };
        let card = ink_in(&format!("toast-{id}-icon"));
        assert!(card.is_some(), "{kind:?}: the card leads with an icon");
        assert_eq!(ink_in(&format!("notification-{id}-icon")), card, "{kind:?}: the history draws the card's ink");
    }
}

#[test]
fn the_sample_button_shows_a_toast_where_they_go() {
    let mut rt = runtime();
    on_notifications(&mut rt);
    click(&mut rt, "notifications-sample");
    assert!(shown(&rt, "toast-0"));
}

/// The app's name and version at the rail's foot, below its pages: a click (or Return) opens
/// About.
#[test]
fn rail_version_names_the_app_and_opens_about() {
    let mut rt = runtime();
    open_settings(&mut rt);
    assert!(shown(&rt, "settings-version"));
    assert!(has_text(&rt, "Quokka 9.8.7"), "{:?}", texts(&rt));
    let rect = |rt: &rune::Runtime<App>, key: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.rect).unwrap();
    let (tabs, version) = (rect(&rt, "settings-tabs"), rect(&rt, "settings-version"));
    assert!(version[1] > tabs[1] + tabs[3], "below the pages");
    assert!(version[1] + version[3] > crate::WINDOW_SIZE.1 - 48.0, "at the foot: {version:?}");
    click(&mut rt, "settings-version");
    assert_eq!(super::state(&rt.state).page, super::Page::About);
}

/// A screen reader names the row by what it does, not only by the words it shows.
#[test]
fn rail_version_is_named_for_what_it_opens() {
    let mut rt = runtime();
    open_settings(&mut rt);
    let row = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("settings-version")).unwrap();
    assert_eq!(row.label.as_deref(), Some("About Quokka, version 9.8.7"));
}

#[test]
fn rail_version_gives_way_to_search_results() {
    let mut rt = runtime();
    open_settings(&mut rt);
    click(&mut rt, "settings-search-input");
    type_text(&mut rt, "zoom");
    assert!(!shown(&rt, "settings-version"));
}

#[test]
fn search_finds_the_notification_settings() {
    let rows: Vec<_> = super::search::index(&App::default()).into_iter().map(|e| e.id).collect();
    for id in ["page:notifications", "notifications:toast-spot", "notifications:toast-secs"] {
        assert!(rows.iter().any(|r| r == id), "{id} in {rows:?}");
    }
}

#[test]
fn a_page_taller_than_the_window_scrolls_inside_the_panel() {
    let mut rt = runtime();
    rt.state.change_settings(|s| s.zoom = 1.5);
    open_settings(&mut rt);
    click(&mut rt, "settings-nav-shortcuts");
    rt.frame(0.0);
    let rect = |key: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.rect).unwrap();
    let window_h = crate::WINDOW_SIZE.1;
    let page = rect("settings-shortcuts");
    assert!(page[3] > window_h, "the page is taller than the window: {page:?}");
    for key in ["panel", "settings", "settings-scroll"] {
        let r = rect(key);
        assert!(r[1] + r[3] <= window_h + 0.5, "{key} ends inside the window: {r:?}");
    }
}
