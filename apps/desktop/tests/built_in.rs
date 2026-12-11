//! Sleipnir's own window and built-in plugins (`welcome`, `windows`) on the shell.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::{Key, Runtime};
use sleipnir_desktop::{DEF, bundled};
use sleipnir_plugin::{Life, Plugin};
use sleipnir_shell::config::Layout;
use sleipnir_shell::plugins::Plugins;
use sleipnir_shell::plugins::windows::{Lister, Snapshot, Window};
use sleipnir_shell::settings::{Page, search, state};
use sleipnir_shell::testing::*;
use sleipnir_shell::{App, spec};

/// Sleipnir with `plugins` (and nothing from disk).
fn sleipnir_with(plugins: Vec<Plugin>) -> App {
    App { plugins: Plugins::new(&DEF, plugins, None), ..App::new(&DEF) }
}

/// Its start and every scene mount, name their controls and come to rest ([`check_scenes`]).
#[test]
fn check_scenes_desktop() {
    check_scenes(&DEF, &[]);
}

/// Sleipnir keeps its name, version and data folder (`…/sleipnir/`, `…/sleipnir-dev/` in debug builds).
#[test]
fn sleipnir_is_sleipnir() {
    assert_eq!((DEF.id(), DEF.name(), DEF.version), ("sleipnir", "Sleipnir", env!("CARGO_PKG_VERSION")));
}

/// Its `sleipnir.json`: one shell window, 1280×800, no smaller than 1050×640.
#[test]
fn its_config_mounts_one_shell_window() {
    let w = DEF.window();
    assert_eq!((w.label.as_str(), w.layout, w.title.as_str(), w.create), ("main", Layout::Shell, "Sleipnir", true));
    assert_eq!((w.size(), w.min_size()), ((1280.0, 800.0), (1050.0, 640.0)));
    assert!(DEF.config.get().tray.is_none());
}

/// A config or def the shell can't mount fails here, before it ships.
#[test]
fn its_def_checks_out() {
    DEF.check();
}

/// The window won't shrink narrower than settings' side list beside a comfortable page, and no
/// shorter than a 768 pt screen holds.
#[test]
fn the_window_keeps_room_for_settings_and_fits_a_small_screen() {
    assert_eq!(spec(&DEF).min_size, Some((1050.0, 640.0)));
}

#[test]
fn sleipnir_launches_with_its_built_in_plugins() {
    let plugins = sleipnir_shell::plugins::load(&DEF, None, None);
    let ids: Vec<&str> = plugins.iter().map(|p| p.id()).collect();
    assert_eq!(ids, ["welcome", "windows"]);
}

#[test]
fn the_built_in_plugins_start_cleanly() {
    let bundled = bundled();
    assert!(!bundled.is_empty());
    let ids: Vec<String> = bundled.iter().map(|p| p.manifest.id.clone()).collect();
    let rt = runtime_for(sleipnir_with(bundled), true);
    for id in ids {
        let p = rt.state.plugins.get(&id).unwrap();
        assert_eq!(p.life, Life::Running, "{id}: {:?}", p.error);
    }
}

// --- the example plugin, `welcome` ---

#[test]
fn the_example_page_says_hello_from_its_header() {
    let mut rt = runtime_for(sleipnir_with(bundled()), true);
    press(&mut rt, Key::Command(','), primary());
    click(&mut rt, "settings-nav-welcome.settings");
    click(&mut rt, "welcome-hello");
    assert!(has_text(&rt, "Hello from a plugin"));
}

#[test]
fn the_built_in_example_has_a_working_page() {
    let mut rt = runtime_for(sleipnir_with(bundled()), true);
    press(&mut rt, Key::Command(','), primary());
    click(&mut rt, "settings-nav-welcome.settings");
    assert!(has_text(&rt, "Counted to 0"));
    click(&mut rt, "welcome-announce");
    assert_eq!(rt.state.plugins.get("welcome").unwrap().store_value("announce"), Some(serde_json::json!(false)));
    click(&mut rt, "welcome-name-Sleipnir");
    assert_eq!(rt.state.plugins.get("welcome").unwrap().store_value("name"), Some(serde_json::json!("Sleipnir")));
    click(&mut rt, "welcome-signoff");
    type_text(&mut rt, "Bye");
    assert_eq!(rt.state.plugins.get("welcome").unwrap().store_value("signoff"), Some(serde_json::json!("Bye")));
    click(&mut rt, "welcome-step-trigger");
    click(&mut rt, "option1");
    assert_eq!(rt.state.plugins.get("welcome").unwrap().store_value("step"), Some(serde_json::json!("5")));
}

#[test]
fn a_plugin_page_is_found_by_settings_search() {
    let mut rt = runtime_for(sleipnir_with(bundled()), true);
    press(&mut rt, Key::Command(','), primary());
    click(&mut rt, "settings-search-input");
    type_text(&mut rt, "welcome");
    let list = search::shown(&rt.state).0;
    assert!(list.iter().any(|e| e.top && e.page == Page::Plugin("welcome.settings")), "its page");
    assert!(list.iter().any(|e| e.row.as_deref() == Some("setting-plugin-welcome")), "its row on Plugins");
    let row = list.iter().position(|e| e.row.as_deref() == Some("setting-plugin-welcome")).unwrap();
    click(&mut rt, &format!("settings-result-{row}"));
    assert_eq!(state(&rt.state).page, Page::Plugins);
    assert!(shown(&rt, "search-reveal"));
    click(&mut rt, "settings-result-0");
    assert_eq!(state(&rt.state).page, Page::Plugin("welcome.settings"));
    assert!(state(&rt.state).find.reveal_row().is_none(), "a page reveals no row");
}

// --- the Windows plugin ---

fn window(id: u32, app: &str, title: &str, on_screen: bool) -> Window {
    Window { id, app: app.into(), pid: 1, title: title.into(), x: 10.0, y: 20.0, w: 800.0, h: 600.0, on_screen }
}

thread_local! {
    static LISTED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Rex's two windows and Chrome's one; a Finder window too from the second listing on.
fn desk() -> Result<Snapshot, String> {
    let n = LISTED.with(|l| l.replace(l.get() + 1));
    let mut windows = vec![window(1, "Rex", "zsh", true), window(2, "Chrome", "Docs", true), window(3, "Rex", "", false)];
    if n > 0 {
        windows.push(window(4, "Finder", "Downloads", false));
    }
    Ok(Snapshot { windows, titles: true, truncated: false })
}

fn hidden_titles() -> Result<Snapshot, String> {
    Ok(Snapshot { windows: vec![window(1, "Rex", "", true)], titles: false, truncated: false })
}

/// A list cut at its cap.
fn capped() -> Result<Snapshot, String> {
    Ok(Snapshot { windows: vec![window(1, "Rex", "zsh", true), window(2, "Rex", "vim", true)], titles: true, truncated: true })
}

fn no_list() -> Result<Snapshot, String> {
    Err("listing windows works only on macOS for now".into())
}

fn on_windows_page(lister: fn() -> Result<Snapshot, String>) -> Runtime<App> {
    LISTED.with(|l| l.set(0));
    let windows: Vec<Plugin> = bundled().into_iter().filter(|p| p.manifest.id == "windows").collect();
    assert_eq!(windows.len(), 1, "Windows is built in");
    let mut app = sleipnir_with(windows);
    app.plugins.lister = Lister(lister);
    let mut rt = runtime_for(app, true);
    press(&mut rt, Key::Command(','), primary());
    click(&mut rt, "settings-nav-windows.list");
    rt
}

#[test]
fn the_windows_page_lists_every_window_grouped_by_app() {
    let rt = on_windows_page(desk);
    for words in ["3 windows in 2 apps", "Rex · 2", "zsh", "Untitled window", "Chrome · 1", "Docs", "800 × 600", "Not showing"] {
        assert!(has_text(&rt, words), "{words:?} in {:?}", texts(&rt));
    }
}

#[test]
fn refresh_lists_the_windows_again() {
    let mut rt = on_windows_page(desk);
    assert!(!has_text(&rt, "Downloads"));
    click(&mut rt, "windows-refresh");
    assert!(has_text(&rt, "Downloads"), "{:?}", texts(&rt));
    assert!(has_text(&rt, "4 windows in 3 apps"));
}

#[test]
fn the_windows_page_says_when_macos_hides_titles() {
    let rt = on_windows_page(hidden_titles);
    assert!(has_text(&rt, "Screen & System Audio Recording"), "{:?}", texts(&rt));
}

#[test]
fn the_windows_page_says_why_there_is_no_list() {
    let rt = on_windows_page(no_list);
    assert!(has_text(&rt, "only on macOS"), "{:?}", texts(&rt));
    assert_eq!(rt.state.plugins.get("windows").unwrap().life, Life::Running);
}

#[test]
fn the_windows_command_counts_them() {
    let mut rt = on_windows_page(desk);
    press(&mut rt, Key::Escape, Default::default());
    press(&mut rt, Key::Command('k'), primary());
    click(&mut rt, "palette-row-windows.count");
    assert!(has_text(&rt, "windows in"), "{:?}", texts(&rt));
}

#[test]
fn a_cut_list_never_reads_as_complete() {
    let mut rt = on_windows_page(capped);
    for words in ["2+ windows in 1 app", "Only the front-most 2 are listed"] {
        assert!(has_text(&rt, words), "{words:?} in {:?}", texts(&rt));
    }
    press(&mut rt, Key::Escape, Default::default());
    press(&mut rt, Key::Command('k'), primary());
    click(&mut rt, "palette-row-windows.count");
    assert!(has_text(&rt, "lists each one"), "the toast shows: {:?}", texts(&rt));
    assert!(!has_text(&rt, "2 windows"), "the toast counts a floor: {:?}", texts(&rt));
}
