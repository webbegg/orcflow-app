//! Quitting from the keyboard and the palette: the `app.quit` command.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::Key;

use crate::quit::rail_row;
use crate::testing::*;
use crate::{App, AppDef, Config};

/// Quokka with a tray.
static TRAYED: AppDef = AppDef {
    config: Config::new(
        r#"{"format": 1, "id": "quokka", "name": "Quokka", "windows": [{"label": "main", "layout": "shell", "title": "Q", "width": 1280, "height": 800}],
            "tray": {"tooltip": "Quokka", "menu": [{"title": "Open", "open": "main"}, {"title": "Quit", "quit": true}]}}"#,
    ),
    tray_icon: Some(include_bytes!("test-tray.png")),
    ..BASE
};

/// `TRAYED` with its settings open over the panel.
fn settings_open() -> rune::Runtime<App> {
    let mut rt = runtime_for(App::new(&TRAYED), true);
    press(&mut rt, Key::Command(','), primary());
    assert!(shown(&rt, "settings-rail"));
    rt
}

#[test]
fn linux_quit_row_only_for_an_app_with_a_tray_on_linux() {
    assert!(rail_row(&TRAYED, true), "a GNOME without a tray host shows no icon: the window must quit");
    assert!(!rail_row(&TRAYED, false), "macOS has its menu bar and Dock, Windows its taskbar");
    assert!(!rail_row(&TEST_DEF, true), "an app without a tray quits as its window closes");
}

#[cfg(target_os = "linux")]
#[test]
fn linux_quit_row_quits_the_app() {
    let mut rt = settings_open();
    assert!(has_text(&rt, "Quit Quokka"), "{:?}", texts(&rt));
    click(&mut rt, "settings-quit");
    rt.frame(0.2);
    assert_eq!(rt.shell_request, Some(rune::Shell::Quit));
}

#[cfg(not(target_os = "linux"))]
#[test]
fn linux_quit_row_is_drawn_on_linux_only() {
    let rt = settings_open();
    assert!(!shown(&rt, "settings-quit"));
}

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
