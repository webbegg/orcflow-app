//! Settings › Plugins, turning plugins off and on, and the plugins built in.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use orcflow_plugin::{Life, Plugin, Tier};
use rune::{Key, Runtime};

use crate::App;
use crate::test_support::*;

fn hello(init: &str) -> Plugin {
    Plugin::from_files(
        Tier::Bundled,
        [("plugin.json", r#"{"id":"hello","name":"Hello","version":"1.2.3","description":"Says hello."}"#), ("init.js", init)],
    )
    .unwrap()
}

const GREET: &str = r#"
module.exports = { activate(ctx) {
    ctx.AddCommand({ id: "hello.greet", title: "Say hello", run() { ctx.Toast("Hello"); } });
} };
"#;

fn on_plugins(app: App) -> Runtime<App> {
    let mut rt = runtime_with(app, true);
    press(&mut rt, Key::Command(','), primary());
    click(&mut rt, "settings-nav-plugins");
    rt
}

fn has_text(rt: &Runtime<App>, needle: &str) -> bool {
    texts(rt).iter().any(|t| t.contains(needle))
}

fn in_palette(rt: &mut Runtime<App>, id: &str) -> bool {
    press(rt, Key::Command('k'), primary());
    let there = shown(rt, &format!("palette-row-{id}"));
    press(rt, Key::Escape, Default::default());
    there
}

#[test]
fn the_page_lists_each_plugin_with_its_version_and_state() {
    let rt = on_plugins(App::with_plugins(vec![hello(GREET)], None));
    assert!(shown(&rt, "setting-plugin-hello"));
    assert!(has_text(&rt, "Hello"));
    assert!(has_text(&rt, "1.2.3"));
    assert!(has_text(&rt, "Says hello."));
    assert!(has_text(&rt, "Running"));
}

#[test]
fn turning_a_plugin_off_stops_it_and_is_saved() {
    let mut rt = on_plugins(App::with_plugins(vec![hello(GREET)], None));
    click(&mut rt, "plugin-hello-switch");
    assert!(rt.state.settings.plugins_disabled.contains("hello"));
    assert_eq!(rt.state.plugins.get("hello").unwrap().life, Life::Disabled);
    assert!(has_text(&rt, "Off"));
    assert!(!in_palette(&mut rt, "hello.greet"));

    assert!(shown(&rt, "settings-plugins"), "the palette closed back onto the page");
    click(&mut rt, "plugin-hello-switch");
    assert!(rt.state.settings.plugins_disabled.is_empty());
    assert_eq!(rt.state.plugins.get("hello").unwrap().life, Life::Running);
    assert!(in_palette(&mut rt, "hello.greet"));
}

#[test]
fn a_plugin_turned_off_never_starts() {
    let mut app = App::with_plugins(vec![hello("throw new Error('should not run');")], None);
    app.change_settings(|s| {
        s.plugins_disabled.insert("hello".into());
    });
    let rt = runtime_with(app, true);
    let p = rt.state.plugins.get("hello").unwrap();
    assert_eq!(p.life, Life::Disabled);
    assert!(p.error.is_none(), "its code never ran");
}

#[test]
fn a_failed_plugin_shows_why_and_reload_tries_again() {
    let mut rt = on_plugins(App::with_plugins(vec![hello("throw new Error('boom');")], None));
    rt.frame(crate::plugins::RETRY_SECS + 0.1);
    rt.frame(0.0);
    assert!(has_text(&rt, "boom"));
    assert_eq!(rt.state.plugins.get("hello").unwrap().life, Life::Errored);
    click(&mut rt, "plugin-hello-reload");
    assert_eq!(rt.state.plugins.get("hello").unwrap().life, Life::Starting { attempt: 1 }, "it was tried again");
}

#[test]
fn folders_that_failed_to_load_are_listed() {
    let mut app = App::with_plugins(Vec::new(), None);
    app.plugins.errors.push(("/plugins/broken".into(), "no plugin.json".into()));
    let rt = on_plugins(app);
    assert!(has_text(&rt, "/plugins/broken"));
    assert!(has_text(&rt, "no plugin.json"));
}

fn installed(tier: Tier, init: &str) -> Plugin {
    Plugin::from_files(tier, [("plugin.json", r#"{"id":"hello","name":"Hello","version":"1.2.3"}"#), ("init.js", init)]).unwrap()
}

#[test]
fn an_installed_plugin_waits_for_approval_and_none_of_its_code_runs() {
    let mut rt = on_plugins(App::with_plugins(vec![installed(Tier::User, "throw new Error('it ran');")], None));
    rt.frame(crate::plugins::RETRY_SECS + 0.1);
    let p = rt.state.plugins.get("hello").unwrap();
    assert_eq!(p.life, Life::Stopped);
    assert!(p.error.is_none(), "its code never ran");
    assert!(has_text(&rt, "Needs approval"));
    assert!(shown(&rt, "plugin-hello-approve"));
    assert!(!shown(&rt, "plugin-hello-reload"));
}

#[test]
fn approving_runs_it_and_remembers_exactly_that_code() {
    let plugin = installed(Tier::User, GREET);
    let digest = plugin.digest.clone();
    let mut rt = on_plugins(App::with_plugins(vec![plugin], None));
    click(&mut rt, "plugin-hello-approve");
    assert_eq!(rt.state.settings.plugins_trusted.get("hello"), Some(&digest));
    assert_eq!(rt.state.plugins.get("hello").unwrap().life, Life::Running);
    assert!(!shown(&rt, "plugin-hello-approve"));
    assert!(in_palette(&mut rt, "hello.greet"));
}

#[test]
fn withdrawing_approval_stops_a_running_plugin() {
    let mut rt = on_plugins(App::with_plugins(vec![installed(Tier::User, GREET)], None));
    click(&mut rt, "plugin-hello-approve");
    assert_eq!(rt.state.plugins.get("hello").unwrap().life, Life::Running);
    rt.state.change_settings(|s| {
        s.plugins_trusted.clear();
    });
    rt.frame(0.0);
    assert_eq!(rt.state.plugins.get("hello").unwrap().life, Life::Stopped);
    assert!(rt.state.plugins.commands().is_empty());
    rt.frame(1.0); // let the row's layout settle before clicking in it
    click(&mut rt, "plugin-hello-approve");
    assert_eq!(rt.state.plugins.get("hello").unwrap().life, Life::Running, "approving again starts it");
}

#[test]
fn a_command_of_a_plugin_whose_approval_was_withdrawn_does_not_run() {
    let mut rt = on_plugins(App::with_plugins(vec![installed(Tier::User, GREET_KEYED)], None));
    click(&mut rt, "plugin-hello-approve");
    press(&mut rt, Key::Escape, Default::default());
    rt.state.change_settings(|s| {
        s.plugins_trusted.clear();
    });
    // Input is handled after the frame's plugin step, which stops it first. (Checked: with
    // approval kept, the same key shows the toast.)
    rt.key(rune::KeyEvent { key: Key::Command('h'), mods: rune::Mods { shift: true, ..primary() } });
    rt.frame(0.0);
    assert!(!has_text(&rt, "Hello"), "no toast from it");
}

const GREET_KEYED: &str = r#"
module.exports = { activate(ctx) {
    ctx.AddCommand({ id: "hello.greet", title: "Say hello", keybind: "mod+shift+h", run() { ctx.Toast("Hello"); } });
} };
"#;

#[test]
fn changed_code_needs_approval_again() {
    let mut app = App::with_plugins(vec![installed(Tier::User, GREET)], None);
    app.change_settings(|s| {
        s.plugins_trusted.insert("hello".into(), "an older version".into());
    });
    let rt = on_plugins(app);
    assert_eq!(rt.state.plugins.get("hello").unwrap().life, Life::Stopped);
    assert!(has_text(&rt, "Changed since you approved it"));
}

#[test]
fn built_in_and_development_plugins_need_no_approval() {
    let rt = runtime_with(App::with_plugins(vec![installed(Tier::Dev, GREET)], None), true);
    assert_eq!(rt.state.plugins.get("hello").unwrap().life, Life::Running);
}

#[test]
fn the_built_in_plugins_start_cleanly() {
    let bundled = crate::plugins::bundled();
    assert!(!bundled.is_empty());
    let ids: Vec<String> = bundled.iter().map(|p| p.manifest.id.clone()).collect();
    let rt = runtime_with(App::with_plugins(bundled, None), true);
    for id in ids {
        let p = rt.state.plugins.get(&id).unwrap();
        assert_eq!(p.life, Life::Running, "{id}: {:?}", p.error);
    }
}

#[test]
fn the_example_page_says_hello_from_its_header() {
    let mut rt = runtime_with(App::with_plugins(crate::plugins::bundled(), None), true);
    press(&mut rt, Key::Command(','), primary());
    click(&mut rt, "settings-nav-welcome.settings");
    click(&mut rt, "welcome-hello");
    assert!(has_text(&rt, "Hello from a plugin"));
}

#[test]
fn the_page_says_what_a_plugin_may_reach_before_it_is_approved() {
    let manifest = r#"{"id":"hello","name":"Hello","version":"1.2.3","permissions":["windows"]}"#;
    let plugin = Plugin::from_files(Tier::User, [("plugin.json", manifest), ("init.js", GREET)]).unwrap();
    let rt = on_plugins(App::with_plugins(vec![plugin], None));
    assert!(shown(&rt, "plugin-hello-permissions"));
    assert!(has_text(&rt, "every app’s open windows"), "{:?}", texts(&rt));
    let rt = on_plugins(App::with_plugins(vec![installed(Tier::User, GREET)], None));
    assert!(!shown(&rt, "plugin-hello-permissions"), "nothing to say for one that asks for nothing");
}

// --- the built-in Windows plugin ---

use crate::plugins::windows::{Lister, Snapshot, Window};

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
    let windows: Vec<Plugin> = crate::plugins::bundled().into_iter().filter(|p| p.manifest.id == "windows").collect();
    assert_eq!(windows.len(), 1, "Windows is built in");
    let mut app = App::with_plugins(windows, None);
    app.plugins.lister = Lister(lister);
    let mut rt = runtime_with(app, true);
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

#[test]
fn an_error_shows_as_one_short_line_without_control_or_direction_characters() {
    let long = format!("a\u{202e}b\u{2066}c\td\u{200f}e{}\nsecond line", "x".repeat(1000));
    let shown = crate::plugins::page::one_line(&long);
    assert!(shown.starts_with("abc d"), "{shown:?}");
    assert!(!shown.contains("second"));
    assert!(shown.chars().count() <= 301, "{}", shown.chars().count());
}
