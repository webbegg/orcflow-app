//! The settings screen, driven through the headless runtime.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use orcflow_settings::{ReduceMotion, Scheme};
use orcflow_ui::{palette::pal, themes};
use rune::{Key, Mods};

use crate::App;
use crate::test_support::*;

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
fn about_shows_the_version() {
    let mut rt = runtime();
    open_settings(&mut rt);
    click(&mut rt, "settings-nav-about");
    let version = env!("CARGO_PKG_VERSION");
    assert!(texts(&rt).iter().any(|t| t.contains(version)), "{version} in {:?}", texts(&rt));
}
