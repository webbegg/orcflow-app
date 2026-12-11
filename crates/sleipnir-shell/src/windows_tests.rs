//! An app whose settings have a window of their own beside the main one: each window's
//! runtime here holds the one state both windows share.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::{Cx, El, Key, Mods, Runtime, text};
use sleipnir_ui::palette::Pal;

use crate::config::Layout;
use crate::def::View;
use crate::settings::{self, is_open};
use crate::testing::*;
use crate::tick::aligned;
use crate::windows::{on_focus_main, on_focus_settings, over_panel};
use crate::{App, AppDef, Config};

fn den(_: &App, _: &Pal, _: &mut Cx<App>, _: &mut Vec<El>) -> El {
    text("den").key("den")
}

/// Quokka with a den view, and its settings in a window labelled `prefs`.
static TWO: AppDef = AppDef {
    views: &[View { id: "den", title: || "Den", render: den, group: None }],
    config: Config::new(
        r#"{"format": 1, "id": "quokka-two", "name": "Quokka", "windows": [
            {"label": "main", "layout": "shell", "title": "Quokka", "width": 1280, "height": 800},
            {"label": "prefs", "layout": "settings", "title": "Quokka Settings", "width": 900, "height": 640, "create": false}]}"#,
    ),
    ..BASE
};

/// Quokka with a settings window whose title is far wider than the window.
static LONG: AppDef = AppDef {
    views: &[View { id: "den", title: || "Den", render: den, group: None }],
    config: Config::new(
        r#"{"format": 1, "id": "quokka-long", "name": "Quokka", "windows": [
            {"label": "main", "layout": "shell", "title": "Quokka", "width": 1280, "height": 800},
            {"label": "prefs", "layout": "settings", "width": 900, "height": 640, "create": false,
             "title": "Quokka Settings for the den, the burrow, the long grass by the creek, the rocks above the bay, and every other place a quokka might rather be"}]}"#,
    ),
    ..BASE
};

fn main_window() -> Runtime<App> {
    runtime_for(App::new(&TWO), true)
}

fn settings_window() -> Runtime<App> {
    settings_runtime_for(App::new(&TWO), true)
}

#[test]
fn the_main_window_keeps_its_panel_and_mod_comma_opens_the_settings_window() {
    let mut rt = main_window();
    assert!(shown(&rt, "den") && shown(&rt, "sidebar"), "{:?}", texts(&rt));
    assert!(!shown(&rt, "settings"), "settings aren't over the panel");
    assert!(rt.state.settings_window.is_none(), "not open at launch: \"create\": false");
    press(&mut rt, Key::Command(','), primary());
    let handle = rt.state.settings_window.as_ref().expect("mod+, opened the settings window");
    assert_eq!(handle.key(), "prefs");
    assert!(shown(&rt, "den") && !shown(&rt, "settings"), "the panel still shows its view: {:?}", texts(&rt));
    assert!(!over_panel(&rt.state), "so the sidebar keeps its view lit");
}

#[test]
fn the_settings_window_shows_the_screen_alone_and_stays_open() {
    let mut rt = settings_window();
    assert!(is_open(&rt.state));
    assert!(shown(&rt, "settings") && shown(&rt, "settings-general"), "{:?}", texts(&rt));
    for key in ["sidebar", "panel", "den"] {
        assert!(!shown(&rt, key), "no {key}");
    }
    press(&mut rt, Key::Escape, Mods::default());
    press(&mut rt, Key::Command(','), primary());
    assert!(is_open(&rt.state) && shown(&rt, "settings-general"), "still open");
}

#[test]
fn the_main_window_keeps_its_sidebar_surfaces() {
    let rt = main_window();
    assert!(rt.state.kernel.commands.get("sidebar.toggle").unwrap().is_enabled(&rt.state), "the main window has a sidebar");
    let rt = settings_window();
    assert!(shown(&rt, "setting-sidebar-on-launch"), "General keeps the row: {:?}", texts(&rt));
}

#[test]
fn the_palette_and_toasts_show_in_the_window_last_focused() {
    let mut rt = settings_window();
    assert_eq!(*rt.state.front, Layout::Shell, "the main window is in front at launch");
    press(&mut rt, Key::Command('k'), primary());
    assert!(!shown(&rt, "palette"), "opened, but drawn in the main window");
    rt.update(|s, tx| on_focus_settings(s, true, tx));
    rt.frame(0.1);
    assert!(shown(&rt, "palette"), "the settings window came to the front: {:?}", texts(&rt));
    rt.update(|s, tx| on_focus_settings(s, false, tx));
    rt.update(|s, tx| on_focus_main(s, true, tx));
    rt.frame(0.2);
    assert!(!shown(&rt, "palette"));
}

#[test]
fn closing_the_settings_window_brings_the_main_one_to_the_front() {
    let mut rt = main_window();
    press(&mut rt, Key::Command(','), primary());
    rt.update(|s, tx| on_focus_settings(s, true, tx));
    rt.update(crate::windows::on_close_settings);
    assert!(rt.state.settings_window.is_none(), "mod+, opens a new one");
    assert_eq!(*rt.state.front, Layout::Shell);
    assert!(is_open(&rt.state), "the screen's state stays for when it opens again");
}

#[test]
fn a_palette_setting_opens_the_settings_window_on_its_row() {
    let mut rt = main_window();
    press(&mut rt, Key::Command('k'), primary());
    type_text(&mut rt, "zoom");
    click(&mut rt, "palette-row-setting:appearance:zoom");
    assert!(rt.state.settings_window.is_some(), "the settings window opened");
    assert_eq!(settings::state(&rt.state).page, settings::Page::Appearance, "on its page");
    assert!(settings::state(&rt.state).find.highlighted.is_some(), "its row lit");
    assert!(!shown(&rt, "settings"), "not over the panel");
}

/// The settings window's state, moved into a main window's runtime.
fn into_main(rt: &mut Runtime<App>) -> Runtime<App> {
    let state = std::mem::replace(&mut rt.state, App::new(&TWO));
    runtime_for(state, true)
}

#[test]
fn mod_f_searches_settings_only_in_their_window() {
    let mut rt = main_window();
    assert!(!rt.state.kernel.commands.get("settings.search").unwrap().is_enabled(&rt.state), "not in the main window");
    press(&mut rt, Key::Command('f'), primary());
    assert!(!settings::state(&rt.state).find.query.focused, "mod+f left to the main window's own");
    let mut rt = settings_window();
    rt.update(|s, tx| on_focus_settings(s, true, tx));
    assert!(rt.state.kernel.commands.get("settings.search").unwrap().is_enabled(&rt.state), "in the settings window");
}

#[test]
fn a_shortcut_recording_stops_when_the_settings_window_loses_the_focus_or_closes() {
    for leave in [on_focus_settings as fn(&mut App, bool, &mut rune::Tx), |s, _, tx| crate::windows::on_close_settings(s, tx)] {
        let mut rt = settings_window();
        rt.update(|s, tx| on_focus_settings(s, true, tx));
        click(&mut rt, "settings-nav-shortcuts");
        click(&mut rt, "shortcut-sidebar.toggle-keys");
        assert!(settings::state(&rt.state).capture.recording().is_some(), "recording");
        rt.update(move |s, tx| leave(s, false, tx));
        rt.update(|s, tx| on_focus_main(s, true, tx));
        let mut main = into_main(&mut rt);
        assert!(settings::state(&main.state).capture.recording().is_none(), "stopped");
        press(&mut main, Key::Command('b'), primary());
        assert!(!*main.state.sidebar_open, "mod+b in the main window toggles the sidebar");
        assert!(main.state.settings.keybinds.is_empty(), "and records nothing");
    }
}

#[test]
fn the_settings_window_ticks_the_kernel_on_the_main_windows_clock_and_wakes_on_its_own() {
    let mut rt = settings_window();
    rt.update(|s, _| s.clock = 100.0);
    rt.frame(1.0);
    assert!(rt.state.clock >= 100.0, "its frame ticked on the main window's clock: {}", rt.state.clock);
    // A toast's deadline on the app's clock wakes this window that long on by its own clock.
    rt.update(|s, _| {
        crate::shell::toast::show(s, crate::shell::toast::Notice::new("hi"));
    });
    rt.frame(1.5);
    let wake = rt.wake_deadline().expect("it wakes for the toast");
    assert!(wake > 1.5 && wake < 30.0, "on its own clock, not the app's ~100: {wake}");
    assert_eq!(crate::tick::wait(1.0, f64::INFINITY), None, "a deadline that never comes never wakes");
}

#[test]
fn the_settings_windows_clock_follows_the_main_ones() {
    // Its own clock starts later than the main window's: it lines up with the last tick.
    let (t, offset) = aligned(10.0, f64::NEG_INFINITY, 0.5);
    assert_eq!((t, offset), (10.0, 9.5));
    assert_eq!(aligned(10.0, offset, 1.5).0, 11.0, "then moves as its own does");
    let (t, offset) = aligned(20.0, offset, 2.0);
    assert_eq!((t, offset), (20.0, 18.0), "never behind a tick the main window made since");
}

fn element(rt: &Runtime<App>, key: &str) -> Option<rune::ElementInfo> {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key))
}

/// macOS (here, the traffic lights' leading inset): the lights' line names the window, centred.
#[test]
fn the_settings_windows_titlebar_shows_its_title_beside_the_traffic_lights() {
    let mut rt = settings_window();
    let mut lights = rune::ChromeInsets::default();
    lights.leading = 70.0;
    rt.set_chrome_insets(lights);
    rt.frame(0.0);
    let title = element(&rt, "settings-window-title").expect("the window's title");
    assert_eq!(title.text.as_deref(), Some("Quokka Settings"));
    let header = element(&rt, "settings-header").expect("the lights' line").rect;
    let mid = |r: [f32; 4]| (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    let ((tx, ty), (hx, hy)) = (mid(title.rect), mid(header));
    assert!((tx - hx).abs() < 1.0 && (ty - hy).abs() < 1.0, "centred in it: {:?} in {header:?}", title.rect);
}

/// macOS: a title too long for the lights' line is cut short, as clear of the lights as ever.
#[test]
fn a_long_settings_title_stays_clear_of_the_traffic_lights() {
    let mut rt = settings_runtime_for(App::new(&LONG), true);
    let mut lights = rune::ChromeInsets::default();
    lights.leading = 70.0;
    rt.set_chrome_insets(lights);
    rt.frame(0.0);
    let title = element(&rt, "settings-window-title").expect("the window's title").rect;
    let header = element(&rt, "settings-header").expect("the lights' line").rect;
    let clear = 70.0 + 8.0;
    assert!(title[0] >= header[0] + clear - 0.5, "clear of the lights: {title:?} in {header:?}");
    assert!(title[0] + title[2] <= header[0] + header[2] - clear + 0.5, "and as clear of the other side: {title:?} in {header:?}");
}

/// The caption row (Windows; Linux under Rune's frame) with Windows' three caption buttons: a
/// title too long for it is cut short of them.
#[test]
fn a_long_settings_title_stays_clear_of_the_caption_buttons() {
    let caption_w = 138.0;
    let (rt, _row) = caption_row_settings_window(&LONG, caption_w);
    let title = element(&rt, "settings-window-title").expect("the window's title").rect;
    let bar = element(&rt, "titlebar").expect("the caption row").rect;
    assert!(title[0] >= bar[0], "in the row: {title:?} in {bar:?}");
    assert!(title[0] + title[2] <= bar[0] + bar[2] - caption_w + 0.5, "short of the caption buttons: {title:?} in {bar:?}");
}

/// A settings window laid out as Windows and Linux under Rune's frame lay it out, whatever the
/// platform running the test: a caption row, its buttons `caption_w` wide at its end.
fn caption_row_settings_window(def: &'static AppDef, caption_w: f32) -> (Runtime<App>, crate::shell::chrome::CaptionRow) {
    let row = crate::shell::chrome::with_caption_row();
    let mut rt = settings_runtime_for(App::new(def), true);
    let mut frame = rune::ChromeInsets::default();
    (frame.trailing, frame.height) = (caption_w, crate::shell::chrome::TITLEBAR_H);
    rt.set_chrome_insets(frame);
    rt.frame(0.0);
    (rt, row)
}

/// Rune's own frame on Linux: the caption row names the window, at its start.
#[test]
fn the_settings_windows_titlebar_shows_its_title_in_the_caption_row() {
    let (rt, _row) = caption_row_settings_window(&TWO, 41.0);
    let title = element(&rt, "settings-window-title").expect("the window's title");
    assert_eq!(title.text.as_deref(), Some("Quokka Settings"));
    let bar = element(&rt, "titlebar").expect("the caption row").rect;
    assert!(title.rect[1] >= bar[1] && title.rect[1] + title.rect[3] <= bar[1] + bar[3], "in the row: {:?}", title.rect);
    assert!(title.rect[0] < bar[0] + bar[2] / 2.0, "at its start");
}

#[test]
fn a_single_window_app_has_none_of_this() {
    let mut rt = runtime();
    press(&mut rt, Key::Command(','), primary());
    assert!(over_panel(&rt.state) && shown(&rt, "settings"), "settings over the panel, as before");
    assert!(rt.state.settings_window.is_none());
}
