//! What `ctx.ListWindows()` keeps of the system's window list.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::windows::{MAX_TEXT, MAX_WINDOWS, Raw, Window, snapshot};

fn raw(app: &str, title: &str, w: f64, h: f64, on_screen: bool) -> Raw {
    Raw {
        window: Window { id: 1, app: app.into(), pid: 7, title: title.into(), x: 0.0, y: 0.0, w, h, on_screen },
        layer: 0,
        alpha: 1.0,
    }
}

fn titles(raws: Vec<Raw>) -> Vec<String> {
    snapshot(raws, true).windows.into_iter().map(|w| format!("{}: {}", w.app, w.title)).collect()
}

#[test]
fn every_titled_window_is_kept_on_screen_or_not() {
    // Off screen: minimized, hidden, or on another desktop. Still the app's window.
    let got = titles(vec![raw("Chrome", "Docs", 1920.0, 1055.0, true), raw("Rex", "Rex Settings", 740.0, 572.0, false)]);
    assert_eq!(got, ["Chrome: Docs", "Rex: Rex Settings"]);
}

#[test]
fn an_untitled_window_is_kept_only_while_it_shows() {
    // Without Screen Recording access every other app's title is empty; the windows on screen
    // are still listed.
    let got = titles(vec![raw("Herdr", "", 1920.0, 1055.0, true), raw("Activity Monitor", "", 500.0, 500.0, false)]);
    assert_eq!(got, ["Herdr: "]);
}

#[test]
fn a_title_of_only_hidden_characters_is_no_title() {
    // It would reach the plugin empty, so it must not make a hidden placeholder count as a window.
    let got = titles(vec![raw("Ghost", "\u{200e}\u{202e}\n", 54.0, 54.0, false)]);
    assert!(got.is_empty(), "{got:?}");
}

#[test]
fn strips_and_placeholders_apps_keep_are_not_windows() {
    let mut menu = raw("Finder", "Item-0", 1920.0, 24.0, true);
    menu.layer = 25;
    let mut invisible = raw("Ghost", "Ghost", 800.0, 600.0, true);
    invisible.alpha = 0.0;
    let got = titles(vec![
        menu,
        invisible,
        raw("Finder", "", 1920.0, 24.0, true),
        raw("CursorUIViewService", "", 54.0, 54.0, true),
        raw("AuthenticationServicesHelper", "Sign in", 0.0, 0.0, false),
    ]);
    assert!(got.is_empty(), "{got:?}");
}

#[test]
fn names_and_titles_read_as_one_line_and_are_cut() {
    let mut w = raw("\u{200e}WhatsApp", "a\nb\u{202e}c", 800.0, 600.0, true);
    w.window.title.push_str(&"x".repeat(MAX_TEXT + 10));
    let got = snapshot(vec![w], true).windows.remove(0);
    assert_eq!(got.app, "WhatsApp");
    assert!(got.title.starts_with("a bc"), "{:?}", got.title);
    assert_eq!(got.title.chars().count(), MAX_TEXT + 1, "cut, with an ellipsis");
}

#[test]
fn the_list_is_capped() {
    let many: Vec<Raw> = (0..MAX_WINDOWS + 5).map(|i| raw("App", &format!("w{i}"), 800.0, 600.0, true)).collect();
    let s = snapshot(many, true);
    assert_eq!(s.windows.len(), MAX_WINDOWS);
    assert!(s.truncated, "the plugin is told the list is cut");
    assert_eq!(s.to_json()["truncated"], true);

    let few: Vec<Raw> = (0..MAX_WINDOWS).map(|i| raw("App", &format!("w{i}"), 800.0, 600.0, true)).collect();
    assert!(!snapshot(few, true).truncated, "exactly the cap is the whole list");
}

#[test]
fn a_window_reads_as_the_plugin_sees_it() {
    let s = snapshot(vec![raw("Rex", "zsh", 800.4, 600.6, false)], false);
    let json = s.to_json();
    assert_eq!(json["titles"], false);
    let w = &json["windows"][0];
    assert_eq!((w["app"].as_str(), w["title"].as_str(), w["pid"].as_i64()), (Some("Rex"), Some("zsh"), Some(7)));
    assert_eq!((w["w"].as_f64(), w["h"].as_f64(), w["onScreen"].as_bool()), (Some(800.0), Some(601.0), Some(false)));
}

/// The system's own list, as this machine has it: `cargo test -p orcflow-desktop real_windows -- --ignored --nocapture`.
#[test]
#[ignore = "reads this machine's windows"]
fn real_windows() {
    let s = super::windows::list().unwrap();
    println!("titles: {}", s.titles);
    for w in &s.windows {
        println!("{:<28} {:<50} {}x{} {}", w.app, w.title, w.w, w.h, if w.on_screen { "on screen" } else { "" });
    }
    assert!(!s.windows.is_empty());
}
