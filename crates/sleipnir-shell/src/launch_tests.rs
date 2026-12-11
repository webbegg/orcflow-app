//! What starts at launch, for each shape of `sleipnir.json`, outside and inside a headless run.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::config::parse;
use crate::launch::{Fallback, Launch, plan};

const WINDOW: &str = r#"{"label": "main", "layout": "settings", "title": "Q", "width": 400, "height": 300"#;
const TRAY: &str = r#""tray": {"menu": [{"title": "Settings…", "open": "main"}, {"title": "Quit", "quit": true}]}"#;

fn config(create: bool, tray: bool) -> crate::config::AppConfig {
    let create = if create { "" } else { r#", "create": false"# };
    let tray = if tray { format!(", {TRAY}") } else { String::new() };
    parse(&format!(r#"{{"format": 1, "id": "q", "name": "Q", "windows": [{WINDOW}{create}}}]{tray}}}"#)).unwrap()
}

const HEADLESS: Launch =
    Launch { open: true, settings: false, keep_running: false, accessory: false, tray: false, single_instance: false, prewarm_gpu: false };

/// What a windowed launch (not headless) whose window opens at launch adds to a plan.
const RUNNING: Launch =
    Launch { open: true, settings: false, keep_running: false, accessory: false, tray: false, single_instance: true, prewarm_gpu: true };

/// A shell window and a settings window beside it, each opening at launch or not.
fn two(main: bool, settings: bool, tray: bool) -> crate::config::AppConfig {
    let tray = if tray { r#", "tray": {"menu": [{"title": "Quit", "quit": true}]}"# } else { "" };
    parse(&format!(
        r#"{{"format": 1, "id": "q", "name": "Q", "windows": [
            {{"label": "main", "layout": "shell", "title": "Q", "width": 800, "height": 600, "create": {main}}},
            {{"label": "prefs", "layout": "settings", "title": "P", "width": 400, "height": 300, "create": {settings}}}]{tray}}}"#
    ))
    .unwrap()
}

#[test]
fn a_settings_window_opens_at_launch_only_when_it_says_so_and_in_a_headless_run() {
    assert_eq!(
        plan(&two(true, false, false), false),
        Launch { open: true, settings: false, keep_running: false, accessory: false, tray: false, ..RUNNING }
    );
    assert_eq!(
        plan(&two(true, true, false), false),
        Launch { open: true, settings: true, keep_running: false, accessory: false, tray: false, ..RUNNING }
    );
    let headless = Launch { settings: true, ..HEADLESS };
    assert_eq!(plan(&two(true, false, false), true), headless, "--window prefs can draw it");
}

#[test]
fn a_tray_app_keeps_its_dock_icon_while_either_window_opens_at_launch() {
    assert!(plan(&two(false, false, true), false).accessory, "nothing opens: no Dock icon");
    let settings_first = plan(&two(false, true, true), false);
    assert_eq!((settings_first.open, settings_first.settings, settings_first.accessory), (false, true, false));
    assert!(plan(&two(false, true, true), false).without_tray().settings, "losing the tray keeps the settings window");
}

#[test]
fn a_window_only_app_opens_it_and_quits_when_it_closes() {
    let c = config(true, false);
    assert_eq!(plan(&c, false), Launch { open: true, settings: false, keep_running: false, accessory: false, tray: false, ..RUNNING });
    assert_eq!(plan(&c, true), HEADLESS);
}

#[test]
fn a_window_and_tray_app_opens_it_and_keeps_running_with_its_dock_icon() {
    let c = config(true, true);
    assert_eq!(plan(&c, false), Launch { open: true, settings: false, keep_running: true, accessory: false, tray: true, ..RUNNING });
    assert_eq!(plan(&c, true), HEADLESS, "a headless run draws the window and starts no tray");
}

#[test]
fn a_tray_only_app_opens_nothing_and_has_no_dock_icon() {
    let c = config(false, true);
    assert_eq!(
        plan(&c, false),
        Launch { open: false, settings: false, keep_running: true, accessory: true, tray: true, single_instance: true, prewarm_gpu: false }
    );
    assert_eq!(plan(&c, true), HEADLESS, "a headless run opens the window so --snap can draw it");
}

#[test]
fn a_tray_that_fails_once_running_brings_back_the_window_and_the_dock_icon() {
    let tray_only = plan(&config(false, true), false);
    assert_eq!(tray_only.fallback(), Fallback { open: true, dock_icon: true });
    let window_and_tray = plan(&config(true, true), false);
    assert_eq!(window_and_tray.fallback(), Fallback { open: false, dock_icon: false }, "its window is open, its Dock icon there");
}

#[test]
fn without_its_tray_an_app_is_a_plain_window_app() {
    for create in [true, false] {
        let fallen = plan(&config(create, true), false).without_tray();
        assert_eq!(Launch { single_instance: false, prewarm_gpu: false, ..fallen }, HEADLESS, "create: {create}");
        assert!(fallen.single_instance, "still one process");
    }
}

/// The three shapes: a window only, a window and a tray, a tray only.
fn shapes() -> [(&'static str, crate::config::AppConfig); 3] {
    [("window", config(true, false)), ("window and tray", config(true, true)), ("tray", config(false, true))]
}

#[test]
fn launch_single_instance_outside_a_headless_run_whatever_the_shape() {
    for (shape, c) in shapes() {
        assert!(plan(&c, false).single_instance, "{shape}");
        assert!(!plan(&c, true).single_instance, "{shape}: a headless run beside the app still runs");
    }
}

/// A login launch (`--hidden`) of an app with a tray opens no window and no Dock icon; it waits
/// in its tray. Without a tray it opens as ever, so the app is never out of reach, and a
/// headless run draws its window regardless.
#[test]
fn launch_hidden_opens_no_window_only_in_an_app_with_a_tray() {
    let quiet = Launch { open: false, settings: false, keep_running: true, accessory: true, tray: true, single_instance: true, prewarm_gpu: false };
    for (main, settings, tray) in [false, true].into_iter().flat_map(|a| [false, true].into_iter().flat_map(move |b| [(a, b, false), (a, b, true)])) {
        if !main && !tray {
            continue; // a config error: nothing could open the main window
        }
        let c = two(main, settings, tray);
        let shown = plan(&c, false);
        let want = if tray { quiet } else { shown };
        assert_eq!(shown.hidden(), want, "main {main}, settings {settings}, tray {tray}");
        assert_eq!(plan(&c, true).hidden(), plan(&c, true), "headless, main {main}, settings {settings}, tray {tray}");
    }
    let hidden = plan(&config(true, true), false).hidden();
    assert_eq!(hidden.fallback(), Fallback { open: true, dock_icon: true }, "a tray that fails still opens the window");
}

#[test]
fn launch_hidden_is_read_from_the_arguments() {
    let args = |a: &[&str]| crate::launch::hidden_arg(a.iter().map(|s| (*s).to_owned()));
    assert!(args(&["--hidden"]));
    assert!(args(&["--plugin-dir", "x", "--hidden"]));
    assert!(!args(&[]));
    assert!(!args(&["--hidden=1", "hidden", "--plugin-dir"]));
}

#[test]
fn launch_prewarm_the_gpu_when_a_window_opens_at_launch() {
    let [window, window_and_tray, tray] = shapes().map(|(_, c)| c);
    assert!(plan(&window, false).prewarm_gpu);
    assert!(plan(&window_and_tray, false).prewarm_gpu);
    assert!(!plan(&tray, false).prewarm_gpu, "no window opens: the GPU waits until one does");
    assert!(plan(&two(false, true, true), false).prewarm_gpu, "the settings window is a window too");
    for (shape, c) in shapes() {
        assert!(!plan(&c, true).prewarm_gpu, "{shape}: headless draws offscreen");
    }
}
