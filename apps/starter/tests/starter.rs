//! Starter on the shell, headless: its name, its view, its command and its settings page.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use orcflow_shell::App;
use orcflow_shell::config::Layout;
use orcflow_shell::settings::{Page, search, state};
use orcflow_shell::testing::*;
use orcflow_starter::{DEF, STATE};
use rune::{Key, Mods, Runtime};

fn starter() -> Runtime<App> {
    runtime_for(App::new(&DEF), true)
}

/// Its `orcflow.json`: who it is and one shell window, 1100×720, no smaller than 1050×640.
#[test]
fn its_config_mounts_one_shell_window() {
    assert_eq!((DEF.id(), DEF.name()), ("orcflow-starter", "Starter"));
    let w = DEF.window();
    assert_eq!((w.label.as_str(), w.layout, w.title.as_str(), w.create), ("main", Layout::Shell, "Starter", true));
    assert_eq!((w.size(), w.min_size()), ((1100.0, 720.0), (1050.0, 640.0)));
    assert!(DEF.config.get().tray.is_none());
}

/// A config or def the shell can't mount fails here, before it ships.
#[test]
fn its_def_checks_out() {
    DEF.check();
}

#[test]
fn it_is_called_starter_in_the_sidebar_and_about() {
    let mut rt = starter();
    assert!(has_text(&rt, "Starter"), "{:?}", texts(&rt));
    press(&mut rt, Key::Command(','), primary());
    click(&mut rt, "settings-nav-about");
    assert!(has_text(&rt, DEF.version));
    assert!(!has_text(&rt, "Orcflow"), "{:?}", texts(&rt));
}

#[test]
fn its_home_view_is_open_at_launch() {
    let rt = starter();
    assert!(shown(&rt, "starter-home") && shown(&rt, "sidebar-view-home"));
    assert!(has_text(&rt, "Hello from Starter."), "{:?}", texts(&rt));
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
fn its_shortcut_leaves_settings_for_the_home_view() {
    let mut rt = starter();
    press(&mut rt, Key::Command(','), primary());
    assert!(shown(&rt, "settings") && !shown(&rt, "starter-home"));
    press(&mut rt, Key::Text("1".into()), primary());
    assert!(!shown(&rt, "settings"), "settings closed");
    assert!(shown(&rt, "starter-home"));
}

/// Its catalog has only English: a language it lacks keeps its English, and the hook says
/// nothing changed, while a language it has is taken.
#[test]
fn its_strings_follow_the_language_setting_and_keep_english_for_one_they_lack() {
    assert!(DEF.set_locale.is_some(), "the shell hands it the language");
    let mut rt = starter();
    rt.update(|s, _| s.change_settings(|p| p.language = Some("qq".into())));
    rt.frame(0.0);
    assert_eq!(orcflow_starter::I18N.info().id(), "en");
    assert!(!orcflow_starter::set_locale("qq"), "already English");
    assert!(has_text(&rt, "Hello from Starter."), "{:?}", texts(&rt));
}

#[test]
fn search_finds_its_setting_and_the_switch_changes_the_view() {
    let mut rt = starter();
    press(&mut rt, Key::Command(','), primary());
    click(&mut rt, "settings-search-input");
    type_text(&mut rt, "shout");
    let list = search::shown(&rt.state).0;
    let i = list.iter().position(|e| e.row.as_deref() == Some("setting-starter-loud")).expect("its row");
    click(&mut rt, &format!("settings-result-{i}"));
    assert_eq!(state(&rt.state).page, Page::App("starter"));
    assert!(shown(&rt, "setting-starter-loud"), "{:?}", texts(&rt));
    click(&mut rt, "setting-starter-loud-switch");
    assert!(rt.state.kernel.slots.get(&STATE).loud);
    press(&mut rt, Key::Escape, Mods::default());
    press(&mut rt, Key::Escape, Mods::default());
    assert!(has_text(&rt, "HELLO FROM STARTER!"), "{:?}", texts(&rt));
}
