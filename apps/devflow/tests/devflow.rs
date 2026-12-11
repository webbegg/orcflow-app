//! Devflow on the shell, headless: its name, its view, its command, and its settings window
//! with its page.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::{Key, Runtime};
use sleipnir_devflow::{DEF, STATE};
use sleipnir_shell::App;
use sleipnir_shell::config::Layout;
use sleipnir_shell::settings::{Page, search, state};
use sleipnir_shell::testing::*;

fn devflow() -> Runtime<App> {
    runtime_for(App::new(&DEF), true)
}

/// Its settings window, on a state of its own.
fn settings_window() -> Runtime<App> {
    settings_runtime_for(App::new(&DEF), true)
}

/// Its `sleipnir.json`: who it is, a shell window, 1100×720, no smaller than 1050×640, and its
/// settings window beside it, opened by `mod+,`.
#[test]
fn devflow_config_mounts_a_shell_window_and_a_settings_window() {
    assert_eq!((DEF.id(), DEF.name()), ("devflow", "Devflow"));
    let w = DEF.window();
    assert_eq!((w.label.as_str(), w.layout, w.title.as_str(), w.create), ("main", Layout::Shell, "Devflow", true));
    assert_eq!((w.size(), w.min_size()), ((1100.0, 720.0), (1050.0, 640.0)));
    let s = DEF.config.get().settings_window().expect("a settings window");
    assert_eq!((s.label.as_str(), s.title.as_str(), s.create), ("settings", "Devflow Settings", false));
    assert!(DEF.config.get().tray.is_none());
}

/// Its start and every scene mount, name their controls and come to rest ([`check_scenes`]).
#[test]
fn devflow_scenes_check_out() {
    check_scenes(&DEF, &[]);
}

/// A config or def the shell can't mount fails here, before it ships.
#[test]
fn devflow_def_checks_out() {
    DEF.check();
}

#[test]
fn devflow_is_called_devflow_in_the_sidebar_and_about() {
    let rt = devflow();
    assert!(has_text(&rt, "Devflow"), "{:?}", texts(&rt));
    let mut rt = settings_window();
    click(&mut rt, "settings-nav-about");
    assert!(has_text(&rt, DEF.version));
    assert!(!has_text(&rt, "Sleipnir"), "{:?}", texts(&rt));
}

/// A test run is never live, so the home shows the fixture's connected server, with no flows.
#[test]
fn devflow_home_view_is_open_at_launch() {
    let rt = devflow();
    assert!(shown(&rt, "devflow-home") && shown(&rt, "sidebar-view-home"));
    assert!(has_text(&rt, "opencode 2.4.3") && has_text(&rt, "Connected on 127.0.0.1:4096"), "{:?}", texts(&rt));
    assert!(has_text(&rt, "No flows yet"), "{:?}", texts(&rt));
    assert!(!shown(&rt, "devflow-starting") && !shown(&rt, "devflow-banner"));
}

/// `mod+1` is its "Go home" in the main window, and the first settings page in its settings
/// window.
#[test]
fn devflow_settings_page_keys_leave_mod_1_to_the_main_window() {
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
fn devflow_command_is_in_the_palette_titled_from_its_own_strings() {
    let mut rt = devflow();
    press(&mut rt, Key::Command('k'), primary());
    type_text(&mut rt, "home");
    assert!(shown(&rt, "palette-row-devflow.home"));
    assert!(has_text(&rt, "Go home"), "{:?}", texts(&rt));
}

#[test]
fn devflow_mod_comma_opens_its_settings_window_and_leaves_the_home_view() {
    let mut rt = devflow();
    press(&mut rt, Key::Command(','), primary());
    assert_eq!(rt.state.settings_window.as_ref().map(rune::WindowHandle::key), Some("settings"));
    assert!(!shown(&rt, "settings") && shown(&rt, "devflow-home"), "{:?}", texts(&rt));
    press(&mut rt, Key::Text("1".into()), primary());
    assert!(shown(&rt, "devflow-home"), "its shortcut still goes home");
}

/// Its catalog has only English: a language it lacks keeps its English, and the hook says
/// nothing changed, while a language it has is taken.
#[test]
fn devflow_strings_follow_the_language_setting_and_keep_english_for_one_they_lack() {
    assert!(DEF.set_locale.is_some(), "the shell hands it the language");
    let mut rt = devflow();
    rt.update(|s, _| s.change_settings(|p| p.language = Some("qq".into())));
    rt.frame(0.0);
    assert_eq!(sleipnir_devflow::I18N.info().id(), "en");
    assert!(!sleipnir_devflow::set_locale("qq"), "already English");
    assert!(has_text(&rt, "No flows yet"), "{:?}", texts(&rt));
}

/// Search finds a Devflow setting by its name, reveals its row, and the field changes it.
#[test]
fn devflow_search_finds_its_setting() {
    let mut rt = settings_window();
    click(&mut rt, "settings-search-input");
    type_text(&mut rt, "opencodePath");
    let list = search::shown(&rt.state).0;
    let i = list.iter().position(|e| e.row.as_deref() == Some("setting-devflow-opencode-path")).expect("its row");
    click(&mut rt, &format!("settings-result-{i}"));
    assert_eq!(state(&rt.state).page, Page::App("devflow"));
    assert!(shown(&rt, "setting-devflow-opencode-path"), "{:?}", texts(&rt));
    click(&mut rt, "settings-devflow-opencode-path");
    press(&mut rt, Key::Command('a'), primary());
    type_text(&mut rt, "/opt/oc/opencode");
    rt.frame(0.0);
    assert_eq!(rt.state.kernel.slots.get(&STATE).settings.opencode_path, "/opt/oc/opencode");
}
