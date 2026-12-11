//! Starter on the shell, headless: its name, its view, its command, and its settings window
//! with its page.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::{Key, Runtime};
use sleipnir_shell::App;
use sleipnir_shell::config::Layout;
use sleipnir_shell::settings::{Page, search, state};
use sleipnir_shell::testing::*;
use sleipnir_starter::{DEF, STATE};

fn starter() -> Runtime<App> {
    runtime_for(App::new(&DEF), true)
}

/// Its settings window, on a state of its own.
fn settings_window() -> Runtime<App> {
    settings_runtime_for(App::new(&DEF), true)
}

/// Its `sleipnir.json`: who it is, a shell window, 1100×720, no smaller than 1050×640, and its
/// settings window beside it, opened by `mod+,`.
#[test]
fn its_config_mounts_a_shell_window_and_a_settings_window() {
    assert_eq!((DEF.id(), DEF.name()), ("sleipnir-starter", "Starter"));
    let w = DEF.window();
    assert_eq!((w.label.as_str(), w.layout, w.title.as_str(), w.create), ("main", Layout::Shell, "Starter", true));
    assert_eq!((w.size(), w.min_size()), ((1100.0, 720.0), (1050.0, 640.0)));
    let s = DEF.config.get().settings_window().expect("a settings window");
    assert_eq!((s.label.as_str(), s.title.as_str(), s.create), ("settings", "Starter Settings", false));
    assert!(DEF.config.get().tray.is_none());
}

/// Its start and every scene mount, name their controls and come to rest ([`check_scenes`]).
#[test]
fn check_scenes_starter() {
    check_scenes(&DEF, &[]);
}

/// A config or def the shell can't mount fails here, before it ships.
#[test]
fn its_def_checks_out() {
    DEF.check();
}

#[test]
fn it_is_called_starter_in_the_sidebar_and_about() {
    let rt = starter();
    assert!(has_text(&rt, "Starter"), "{:?}", texts(&rt));
    let mut rt = settings_window();
    click(&mut rt, "settings-nav-about");
    assert!(has_text(&rt, DEF.version));
    assert!(!has_text(&rt, "Sleipnir"), "{:?}", texts(&rt));
}

#[test]
fn its_home_view_is_open_at_launch() {
    let rt = starter();
    assert!(shown(&rt, "starter-home") && shown(&rt, "sidebar-view-home"));
    assert!(has_text(&rt, "Hello from Starter."), "{:?}", texts(&rt));
}

/// `mod+1` is its "Go home" in the main window, and the first settings page in its settings
/// window.
#[test]
fn settings_page_keys_leave_its_mod_1_to_the_main_window() {
    let mut rt = settings_window();
    *rt.state.view = None;
    *rt.state.front = Layout::Settings;
    click(&mut rt, "settings-nav-appearance");
    press(&mut rt, Key::Command('1'), primary());
    assert_eq!(state(&rt.state).page, Page::General);
    assert_eq!(*rt.state.view, None, "not home");
    *rt.state.front = Layout::Shell;
    press(&mut rt, Key::Command('1'), primary());
    assert_eq!(*rt.state.view, Some("home"));
}

#[test]
fn its_command_is_in_the_palette_titled_from_its_own_strings() {
    let mut rt = starter();
    press(&mut rt, Key::Command('k'), primary());
    type_text(&mut rt, "home");
    assert!(shown(&rt, "palette-row-starter.home"));
    assert!(has_text(&rt, "Go home"), "{:?}", texts(&rt));
}

#[test]
fn mod_comma_opens_its_settings_window_and_leaves_the_home_view() {
    let mut rt = starter();
    press(&mut rt, Key::Command(','), primary());
    assert_eq!(rt.state.settings_window.as_ref().map(rune::WindowHandle::key), Some("settings"));
    assert!(!shown(&rt, "settings") && shown(&rt, "starter-home"), "{:?}", texts(&rt));
    press(&mut rt, Key::Text("1".into()), primary());
    assert!(shown(&rt, "starter-home"), "its shortcut still goes home");
}

/// Its catalog has only English: a language it lacks keeps its English, and the hook says
/// nothing changed, while a language it has is taken.
#[test]
fn its_strings_follow_the_language_setting_and_keep_english_for_one_they_lack() {
    assert!(DEF.set_locale.is_some(), "the shell hands it the language");
    let mut rt = starter();
    rt.update(|s, _| s.change_settings(|p| p.language = Some("qq".into())));
    rt.frame(0.0);
    assert_eq!(sleipnir_starter::I18N.info().id(), "en");
    assert!(!sleipnir_starter::set_locale("qq"), "already English");
    assert!(has_text(&rt, "Hello from Starter."), "{:?}", texts(&rt));
}

#[test]
fn search_finds_its_setting_and_the_switch_changes_the_view() {
    let mut rt = settings_window();
    click(&mut rt, "settings-search-input");
    type_text(&mut rt, "shout");
    let list = search::shown(&rt.state).0;
    let i = list.iter().position(|e| e.row.as_deref() == Some("setting-starter-loud")).expect("its row");
    click(&mut rt, &format!("settings-result-{i}"));
    assert_eq!(state(&rt.state).page, Page::App("starter"));
    assert!(shown(&rt, "setting-starter-loud"), "{:?}", texts(&rt));
    click(&mut rt, "setting-starter-loud-switch");
    assert!(rt.state.kernel.slots.get(&STATE).loud);
    // The main window draws the state the settings window changed.
    let state = std::mem::replace(&mut rt.state, App::new(&DEF));
    let main = runtime_for(state, true);
    assert!(has_text(&main, "HELLO FROM STARTER!"), "{:?}", texts(&main));
}
