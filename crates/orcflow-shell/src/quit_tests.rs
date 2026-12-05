//! Quitting from the keyboard and the palette: the `app.quit` command.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::Key;

use crate::testing::*;

#[test]
fn quit_command_is_in_the_palette_with_the_apps_name() {
    let mut rt = runtime();
    let quit = rt.state.kernel.commands.get(crate::quit::ID).expect("registered");
    assert!(!quit.hidden && quit.is_enabled(&rt.state));
    assert_eq!(quit.title_for(&rt.state), "Quit Quokka");
    press(&mut rt, Key::Command('k'), primary());
    type_text(&mut rt, "quit");
    assert!(has_text(&rt, "Quit Quokka"), "{:?}", texts(&rt));
}

#[test]
fn quit_command_is_bound_to_mod_q_and_quits() {
    let mut rt = runtime();
    assert_eq!(rt.state.kernel.commands.get(crate::quit::ID).and_then(|c| c.keybind), Some("mod+q"));
    assert_eq!(rt.shell_request, None);
    press(&mut rt, Key::Command('q'), primary());
    rt.frame(0.1);
    assert_eq!(rt.shell_request, Some(rune::Shell::Quit), "mod+q quits the app");
}

#[test]
fn quit_command_title_is_kept_once_per_text() {
    let rt = runtime();
    let quit = rt.state.kernel.commands.get(crate::quit::ID).unwrap();
    let (a, b) = (quit.title_for(&rt.state), quit.title_for(&rt.state));
    assert!(std::ptr::eq(a, b), "the same text isn't made again for every frame");
}
