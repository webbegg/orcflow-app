#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::{Env, Key, KeyEvent, Mods, Runtime};

use super::*;

fn runtime() -> Runtime<App> {
    let mut rt = Runtime::new(App::default(), view, crate::WINDOW_SIZE, Env::new(true, 1.0));
    rt.on_key = Some(keys::on_key);
    rt.frame(0.0);
    rt
}

fn width(rt: &Runtime<App>, key: &str) -> Option<f32> {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.rect[2])
}

fn settle(rt: &mut Runtime<App>) {
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
}

#[test]
fn the_window_shows_a_sidebar_beside_a_main_panel_that_fills_the_rest() {
    let rt = runtime();
    assert_eq!(width(&rt, "sidebar"), Some(SIDEBAR_W));
    let main = width(&rt, "main").expect("main panel");
    assert!(main > crate::WINDOW_SIZE.0 - SIDEBAR_W - 32.0, "main fills the rest: {main}");
}

#[test]
fn the_toggle_button_hides_and_shows_the_sidebar() {
    let mut rt = runtime();
    let (x, y) = rt.find("sidebar-toggle").expect("toggle button");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert!(!*rt.state.sidebar_open);
    assert!(width(&rt, "sidebar").unwrap_or(0.0) < 1.0, "sidebar collapsed");

    let (x, y) = rt.find("sidebar-toggle").expect("toggle button stays reachable");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert!(*rt.state.sidebar_open);
}

#[test]
fn mod_b_toggles_the_sidebar() {
    let mut rt = runtime();
    let mods = Mods { cmd: true, ctrl: !cfg!(target_os = "macos"), logo: cfg!(target_os = "macos"), ..Mods::default() };
    rt.key(KeyEvent { key: Key::Command('b'), mods });
    rt.frame(0.0);
    assert!(!*rt.state.sidebar_open);
}
