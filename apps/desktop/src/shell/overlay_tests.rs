//! Command palette and toasts, driven through the headless runtime.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::{Env, Key, KeyEvent, Mods, Runtime};

use super::palette::{self, PALETTE};
use super::toast::{self, TOAST_SECS};
use super::*;

fn runtime() -> Runtime<App> {
    let mut rt = Runtime::new(App::default(), view, crate::WINDOW_SIZE, Env::new(true, 1.0));
    rt.on_key = Some(keys::on_key);
    rt.poll = Some(crate::tick::poll);
    rt.frame(0.0);
    rt
}

fn primary() -> Mods {
    Mods { cmd: true, ctrl: !cfg!(target_os = "macos"), logo: cfg!(target_os = "macos"), ..Mods::default() }
}

fn press(rt: &mut Runtime<App>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    rt.frame(0.0);
}

fn type_text(rt: &mut Runtime<App>, s: &str) {
    press(rt, Key::Text(s.into()), Mods::default());
}

fn open_palette(rt: &mut Runtime<App>) {
    press(rt, Key::Command('p'), Mods { shift: true, ..primary() });
}

fn shown(rt: &Runtime<App>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key))
}

fn rows(rt: &Runtime<App>) -> Vec<String> {
    let mut rows: Vec<_> = rt
        .elements()
        .into_iter()
        .filter_map(|e| Some((e.rect[1], e.key?.strip_prefix("palette-row-")?.to_owned())))
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter().map(|(_, id)| id).collect()
}

#[test]
fn mod_shift_p_opens_the_palette_listing_every_command_with_the_field_focused() {
    let mut rt = runtime();
    open_palette(&mut rt);
    assert!(rt.state.kernel.slots.get(&PALETTE).open);
    assert!(rt.state.kernel.overlays.contains(palette::ID));
    assert_eq!(rt.presented_focus_key(), Some("palette-input"));
    assert_eq!(rows(&rt), ["settings.open", "sidebar.toggle", "zoom.in", "zoom.out", "zoom.reset"]);
}

#[test]
fn typing_filters_the_commands_by_every_word() {
    let mut rt = runtime();
    open_palette(&mut rt);
    type_text(&mut rt, "zoom");
    assert_eq!(rows(&rt), ["zoom.in", "zoom.out", "zoom.reset"]);
    type_text(&mut rt, " out");
    assert_eq!(rows(&rt), ["zoom.out"]);
}

#[test]
fn arrows_move_the_selection_and_enter_runs_it_and_closes() {
    let mut rt = runtime();
    open_palette(&mut rt);
    type_text(&mut rt, "zoom");
    press(&mut rt, Key::Down, Mods::default());
    press(&mut rt, Key::Down, Mods::default());
    press(&mut rt, Key::Up, Mods::default());
    press(&mut rt, Key::Enter, Mods::default());
    assert_eq!(rt.state.zoom(), 0.9, "zoom.out ran");
    assert!(!rt.state.kernel.slots.get(&PALETTE).open);
    assert!(rt.state.kernel.overlays.is_empty());
}

#[test]
fn escape_closes_the_palette_and_reopening_starts_empty() {
    let mut rt = runtime();
    open_palette(&mut rt);
    type_text(&mut rt, "zo");
    press(&mut rt, Key::Escape, Mods::default());
    assert!(!rt.state.kernel.slots.get(&PALETTE).open);
    assert!(rt.state.kernel.overlays.is_empty());
    assert!(!shown(&rt, "palette"));
    open_palette(&mut rt);
    assert_eq!(rt.state.kernel.slots.get(&PALETTE).query.text, "");
}

#[test]
fn clicking_a_row_runs_its_command() {
    let mut rt = runtime();
    open_palette(&mut rt);
    let (x, y) = rt.find("palette-row-sidebar.toggle").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(!*rt.state.sidebar_open);
    assert!(!rt.state.kernel.slots.get(&PALETTE).open);
}

#[test]
fn a_toast_shows_then_expires() {
    let mut rt = runtime();
    toast::say(&mut rt.state, "Saved");
    rt.frame(0.0);
    assert!(shown(&rt, "toast-0"));
    for _ in 0..((TOAST_SECS + 1.0) * 10.0) as usize {
        rt.frame(0.1);
    }
    assert!(!shown(&rt, "toast-0"), "gone after {TOAST_SECS}s");
}
