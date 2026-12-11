//! Menubar on the shell, headless: its config, its settings window and its tray command.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::{Key, Mods, Runtime};
use sleipnir_menubar::{DEF, STATE};
use sleipnir_shell::App;
use sleipnir_shell::config::Layout;
use sleipnir_shell::launch::{Launch, plan};
use sleipnir_shell::settings::{Page, is_open, state};
use sleipnir_shell::shell::toast;
use sleipnir_shell::testing::*;
use sleipnir_shell::tray::{Action, action, apply, display};

fn menubar() -> Runtime<App> {
    runtime_for(App::new(&DEF), true)
}

fn paused(rt: &Runtime<App>) -> bool {
    rt.state.kernel.slots.get(&STATE).paused
}

/// Its start and every scene mount, name their controls and come to rest ([`check_scenes`]).
#[test]
fn check_scenes_menubar() {
    check_scenes(&DEF, &[]);
}

/// A config or def the shell can't mount fails here, before it ships.
#[test]
fn its_def_checks_out() {
    DEF.check();
}

/// Its `sleipnir.json`: a settings window that doesn't open at launch, and a tray to open it.
#[test]
fn it_starts_in_the_menu_bar_with_no_window() {
    assert_eq!((DEF.id(), DEF.name()), ("sleipnir-menubar", "Menubar"));
    let w = DEF.window();
    assert_eq!((w.label.as_str(), w.layout, w.create), ("settings", Layout::Settings, false));
    assert_eq!(
        plan(DEF.config.get(), false),
        Launch { open: false, settings: false, keep_running: true, accessory: true, tray: true, single_instance: true, prewarm_gpu: false }
    );
    let c = DEF.config.get();
    assert_eq!(action(c, "tray-0"), Some(Action::Open("settings")));
    assert_eq!(action(c, "tray-1"), Some(Action::Command("menubar.pause")));
    assert_eq!(action(c, "tray-2"), None, "a separator");
    assert_eq!(action(c, "tray-3"), Some(Action::Quit));
}

#[test]
fn its_window_is_its_settings_with_its_page_in_the_rail() {
    let mut rt = menubar();
    assert!(is_open(&rt.state) && shown(&rt, "settings-general"), "{:?}", texts(&rt));
    assert!(!shown(&rt, "sidebar"));
    click(&mut rt, "settings-nav-menubar");
    assert_eq!(state(&rt.state).page, Page::App("menubar"));
    assert!(shown(&rt, "setting-menubar-paused"), "{:?}", texts(&rt));
}

#[test]
fn its_tray_command_flips_the_switch() {
    let mut rt = menubar();
    click(&mut rt, "settings-nav-menubar");
    assert!(!paused(&rt));
    let Some(Action::Command(id)) = action(DEF.config.get(), "tray-1") else { panic!("a command item") };
    assert_eq!(display(&rt.state).menu[1], rune::TrayItem::check("tray-1", "Paused", false));
    rt.update(move |s, tx| assert!(apply(s, tx, id), "it ran"));
    assert!(paused(&rt), "the tray command paused it");
    let now = display(&rt.state);
    let item = |id: &str| {
        now.menu.iter().find(|i| matches!(i, rune::TrayItem::Check { id: x, .. } | rune::TrayItem::Action { id: x, .. } if x == id)).cloned()
    };
    assert_eq!(item("tray-1"), Some(rune::TrayItem::check("tray-1", "Paused", true)), "its item says so");
    assert_eq!(now.tooltip, "Menubar (paused)");
    click(&mut rt, "setting-menubar-paused-switch");
    assert!(!paused(&rt), "and the switch resumes it");
}

/// Paused or resumed from its tray (or the palette, or a link) while its window is closed, it
/// says so in the system's notifications; from the switch, which shows it, it says nothing.
#[test]
fn pausing_from_its_tray_says_so_in_a_notification() {
    let mut rt = menubar();
    rt.update(|s, _| {
        s.system_notices = true;
        s.main_open = false;
    });
    toast::take_posted();
    rt.update(|s, tx| assert!(apply(s, tx, "menubar.pause")));
    rt.update(|s, tx| assert!(apply(s, tx, "menubar.pause")));
    let history = toast::history(&rt.state);
    let said: Vec<_> = history.iter().map(|p| p.title.as_str()).collect();
    assert_eq!(said, ["Menubar is running again", "Menubar is paused"]);
    let posted = |p: &toast::Past| toast::system_notification(DEF.id(), toast::run_token(), p.id, &toast::Notice::new(p.title.clone()), None);
    assert_eq!(toast::take_posted(), [posted(&history[1]), posted(&history[0])], "both reached the system");

    rt.update(|s, _| s.main_open = true);
    click(&mut rt, "settings-nav-menubar");
    click(&mut rt, "setting-menubar-paused-switch");
    assert!(paused(&rt), "the switch paused it");
    assert_eq!(toast::history(&rt.state).len(), 2, "without a toast: the switch shows it");

    // From the palette with the window open: a toast in the window, not the system's.
    rt.update(|s, tx| assert!(sleipnir_shell::commands::run(s, "menubar.pause", tx)));
    assert_eq!(toast::history(&rt.state)[0].title, "Menubar is running again");
    assert!(toast::take_posted().is_empty(), "a window is open");
}

/// Its tray's words are its own catalog's (`locales/app/en.json`), so they follow the Language
/// setting: each menu item names a `titleKey` its `tray_text` knows.
#[test]
fn its_tray_reads_its_own_catalog() {
    use sleipnir_shell::config::{MenuItem, Title};
    let menu = &DEF.config.get().tray.as_ref().unwrap().menu;
    for item in menu {
        let key = match item {
            MenuItem::Open { title, .. } | MenuItem::Command { title, .. } | MenuItem::Quit { title } => title,
            MenuItem::Separator => continue,
        };
        assert!(matches!(key, Title::Key(_)), "{item:?}");
    }
    assert_eq!(sleipnir_menubar::tray_text("tray.quit").as_deref(), Some("Quit Menubar"));
    assert_eq!(sleipnir_menubar::tray_text("tray.nope"), None);
    assert_eq!(display(&App::new(&DEF)).menu[0], rune::TrayItem::action("tray-0", "Settings…"));
}

/// Paused, its icon shows two bars instead of a dot, and its menu says so on its first line.
#[test]
fn paused_it_says_so_atop_its_menu_and_in_its_icon() {
    let mut rt = menubar();
    let running = display(&rt.state);
    assert_eq!(running.icon, None, "running: the app's icon");
    assert_eq!(running.menu[0], rune::TrayItem::action("tray-0", "Settings…"), "and no status line");
    rt.update(|s, _| sleipnir_menubar::pause(s));
    let now = display(&rt.state);
    assert_eq!(now.icon, Some(sleipnir_menubar::PAUSED_ICON));
    assert_eq!(now.menu[..2], [rune::TrayItem::action("tray-status", "Menubar is paused").enabled(false), rune::TrayItem::Separator]);
    assert!(rune::image::png_rgba_bytes(sleipnir_menubar::PAUSED_ICON).is_some_and(|(w, h, _)| (w, h) == (36, 36)), "a PNG as big as tray.png");
}

#[test]
fn escape_leaves_its_window_on_its_settings() {
    let mut rt = menubar();
    press(&mut rt, Key::Escape, Mods::default());
    assert!(is_open(&rt.state) && shown(&rt, "settings"));
}
