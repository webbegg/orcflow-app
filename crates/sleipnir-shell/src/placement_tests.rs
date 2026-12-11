//! Where each window was: kept in `placement.json`, and where it opens again.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::PathBuf;

use rune::WindowPlacement;

use crate::config::Config;
use crate::placement::{DEBOUNCE_SECS, FILE, Placements, Saved};
use crate::testing::{BASE, runtime_for};
use crate::{App, AppDef};

/// Quokka with its settings in a window labelled `prefs`.
static TWO: AppDef = AppDef {
    config: Config::new(
        r#"{"format": 1, "id": "quokka-placed", "name": "Quokka", "windows": [
            {"label": "main", "layout": "shell", "title": "Quokka", "width": 1280, "height": 800},
            {"label": "prefs", "layout": "settings", "title": "Quokka Settings", "width": 900, "height": 640, "create": false}]}"#,
    ),
    ..BASE
};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sleipnir-placement-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

/// A window on a Retina display, 800×500 points at (50, 40).
fn at() -> WindowPlacement {
    WindowPlacement { position: (100, 80), content_position: (100, 136), content_size: (1600, 1000), scale: 2.0, ..WindowPlacement::default() }
}

#[test]
fn placement_a_window_reopens_where_it_was_saved() {
    let dir = temp_dir("round-trip");
    let mut p = Placements::load(Some(dir.clone()));
    assert_eq!(p.get("main"), None, "a first launch has none");
    p.note("main", at());
    p.note("prefs", WindowPlacement { position: (-900, 20), content_size: (1800, 1280), ..at() });
    p.flush().unwrap();
    let back = Placements::load(Some(dir.clone()));
    let main = back.get("main").unwrap().placement();
    assert_eq!((main.position, main.content_size, main.scale), ((100, 80), (1600, 1000), 2.0));
    assert_eq!(back.get("prefs").unwrap().placement().position, (-900, 20), "a display left of the main one");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn placement_is_written_once_the_window_stops_moving() {
    let dir = temp_dir("debounce");
    let mut p = Placements::load(Some(dir.clone()));
    assert!(p.note("main", at()));
    p.poll(0.0).unwrap();
    assert!(!p.note("main", at()), "the same place again isn't a move");
    p.poll(0.1).unwrap();
    assert_eq!(p.due(), Some(DEBOUNCE_SECS), "and doesn't put it off");
    p.poll(0.3).unwrap();
    assert!(!dir.join(FILE).exists(), "not on each turn of a drag");
    p.note("main", WindowPlacement { position: (300, 80), ..at() });
    p.poll(0.3).unwrap();
    p.poll(0.3 + DEBOUNCE_SECS - 0.01).unwrap();
    assert!(!dir.join(FILE).exists(), "a move puts it off");
    p.poll(0.3 + DEBOUNCE_SECS).unwrap();
    assert_eq!(Placements::load(Some(dir.clone())).get("main").unwrap().placement().position, (300, 80));
    assert_eq!(p.due(), None, "written: nothing more to do");
    fs::remove_dir_all(&dir).unwrap();
}

/// The app's clock only moves when a window draws: a move after a long idle spell is noted at
/// the last frame's time, and still waits for the window to stay put.
#[test]
fn placement_after_an_idle_spell_still_waits_for_the_window_to_stay_put() {
    let dir = temp_dir("idle");
    let mut p = Placements::load(Some(dir.clone()));
    p.note("main", at());
    p.poll(100.0).unwrap();
    assert!(!dir.join(FILE).exists(), "not on the first poll after the move");
    p.poll(100.0 + DEBOUNCE_SECS).unwrap();
    assert!(dir.join(FILE).exists());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn placement_a_maximized_full_screen_or_minimized_window_keeps_its_normal_frame() {
    let mut p = Placements::load(None);
    p.note("main", at());
    let zoomed = WindowPlacement { position: (0, 50), content_size: (3024, 1800), maximized: true, ..at() };
    p.note("main", zoomed);
    let saved = p.get("main").unwrap().placement();
    assert_eq!((saved.position, saved.content_size, saved.maximized), ((100, 80), (1600, 1000), true), "macOS and Linux: no restore frame");
    p.note("main", WindowPlacement { full_screen: true, maximized: false, position: (0, 0), ..zoomed });
    assert_eq!(p.get("main").unwrap().placement().position, (100, 80));
    p.note("main", WindowPlacement { minimized: true, position: (-32000, -32000), ..at() });
    let saved = p.get("main").unwrap().placement();
    assert_eq!((saved.position, saved.minimized, saved.full_screen), ((100, 80), false, false), "it opens visible");
    let windows = WindowPlacement { maximized: true, restore: Some(((200, 100), (1500, 900))), ..zoomed };
    p.note("main", windows);
    assert_eq!(p.get("main").unwrap().placement().restore, Some(((200, 100), (1500, 900))), "Windows keeps its own");
}

#[test]
fn placement_the_settings_window_opens_at_its_normal_frame() {
    let options = Saved::from(at()).options();
    assert_eq!((options.position, options.physical_size), (Some((100, 80)), Some((1600, 1000))));
    let maximized = WindowPlacement { maximized: true, restore: Some(((200, 100), (1500, 900))), ..at() };
    let options = Saved::from(maximized).options();
    assert_eq!((options.position, options.physical_size), (Some((200, 100)), Some((1500, 900))), "not maximized: its frame before");
}

fn display(position: (i32, i32), size: (u32, u32)) -> rune::Display {
    rune::Display { id: None, name: None, position, size, scale: 2.0, primary: position == (0, 0) }
}

/// A frame on a display that is gone (unplugged, or the laptop shut) opens at its size where the
/// system puts a new window, not out of reach.
#[test]
fn placement_the_settings_window_keeps_off_a_display_that_is_gone() {
    let laptop = display((0, 0), (3024, 1964));
    let left = display((-3840, 0), (3840, 2160));
    let on_left = Saved::from(WindowPlacement { position: (-1800, 200), ..at() });
    assert_eq!(on_left.options_on(&[laptop.clone(), left]).position, Some((-1800, 200)), "still there");
    let gone = on_left.options_on(std::slice::from_ref(&laptop));
    assert_eq!((gone.position, gone.physical_size), (None, Some((1600, 1000))));
    let title_bar_above = Saved::from(WindowPlacement { position: (100, -60), ..at() });
    assert_eq!(title_bar_above.options_on(std::slice::from_ref(&laptop)).position, None, "its title bar out of reach");
    let edge = Saved::from(WindowPlacement { position: (2900, 400), ..at() });
    assert_eq!(edge.options_on(std::slice::from_ref(&laptop)).position, Some((2900, 400)), "enough of it shows to drag");
    assert_eq!(on_left.options_on(&[]).position, Some((-1800, 200)), "no displays known yet: as saved");
}

#[test]
fn placement_a_file_that_doesnt_read_is_no_placement() {
    let dir = temp_dir("unreadable");
    fs::create_dir_all(&dir).unwrap();
    for body in ["not json", "[]", r#"{"main": {"position": "here"}}"#, r#"{"main": {"position": [1, 2], "contentSize": [0, 0], "scale": 1.0}}"#] {
        fs::write(dir.join(FILE), body).unwrap();
        assert_eq!(Placements::load(Some(dir.clone())).get("main"), None, "{body}");
    }
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn placement_a_headless_run_or_a_test_reads_and_writes_none() {
    let dir = temp_dir("headless");
    let mut p = Placements::load(Some(dir.clone()));
    p.note("main", at());
    p.flush().unwrap();
    let mut headless = App::launch_from(&TWO, Some(dir.clone()), true, None);
    assert_eq!(headless.placements.get("main"), None, "a headless run reads none");
    headless.placements.note("main", WindowPlacement { position: (5, 5), ..at() });
    crate::prefs::on_close(&mut headless);
    assert_eq!(Placements::load(Some(dir.clone())).get("main").unwrap().placement().position, (100, 80), "nor writes");
    let mut test = App::new(&TWO);
    test.placements.note("main", at());
    assert!(test.placements.flush().is_ok(), "in memory");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn placement_the_app_writes_it_after_the_debounce_and_on_close() {
    let dir = temp_dir("app");
    let mut rt = runtime_for(App::launch_from(&TWO, Some(dir.clone()), false, None), true);
    rt.state.placements.note("main", at());
    rt.frame(0.1);
    assert!(!dir.join(FILE).exists(), "not yet");
    rt.frame(0.1 + DEBOUNCE_SECS);
    assert_eq!(Placements::load(Some(dir.clone())).get("main").unwrap().placement().position, (100, 80));
    rt.state.placements.note("prefs", at());
    crate::prefs::on_close(&mut rt.state);
    assert!(Placements::load(Some(dir.clone())).get("prefs").is_some(), "closing writes what's pending");
    let again = App::launch_from(&TWO, Some(dir.clone()), false, None);
    assert!(again.placements.get("prefs").is_some(), "the next launch reads it");
    fs::remove_dir_all(&dir).unwrap();
}
