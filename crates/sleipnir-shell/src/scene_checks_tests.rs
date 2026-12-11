//! `testing::check_scenes` on test defs: a clean app passes, a scene with an unnamed control or
//! two siblings keyed alike fails naming it.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::{Cx, El, Tx, row, text};
use sleipnir_kernel::{Feature, KernelBuilder};
use sleipnir_plugin::{Plugin, Tier};
use sleipnir_ui::palette::Pal;

use crate::def::View;
use crate::settings::{self, Page};
use crate::testing::*;
use crate::tick::stage;
use crate::{App, AppDef, Config, Scene, SettingsPage, views};

fn home(_: &App, p: &Pal, _: &mut Cx<App>, _: &mut Vec<El>) -> El {
    text("Home view").key("home-view").color(p.text)
}

/// A button with nothing that names it.
fn bare(_: &App, _: &Pal, _: &mut Cx<App>, _: &mut Vec<El>) -> El {
    row().key("bare-button").role("button").focusable(true).w(40.0).h(20.0).on_press(|_: &mut App, _: &mut Tx| {})
}

/// Two siblings with one key: Rune repairs the second (`twin#dup1`), so it loses its state.
fn twins(_: &App, p: &Pal, _: &mut Cx<App>, _: &mut Vec<El>) -> El {
    twins_row(p)
}

fn twins_row(p: &Pal) -> El {
    row().key("twins-row").child(text("One").key("twin").color(p.text)).child(text("Two").key("twin").color(p.text))
}

const HOME: Scene = ("home", |s| views::open(s, "home"));
const VIEWS: &[View] =
    &[View { id: "home", title: || "Home", render: home, group: None }, View { id: "bare", title: || "Bare", render: bare, group: None }];

static SCENED: AppDef = AppDef { views: VIEWS, scenes: &[HOME], ..BASE };

static UNNAMED: AppDef = AppDef { views: VIEWS, scenes: &[HOME, ("bare", |s| views::open(s, "bare"))], ..BASE };

/// The panic message of `f`.
fn panic_of(f: impl FnOnce()) -> String {
    let err = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).expect_err("it fails");
    err.downcast_ref::<String>().cloned().or_else(|| err.downcast_ref::<&str>().map(|s| (*s).to_owned())).unwrap_or_default()
}

/// Wakes the app on every frame: a `wake_after` loop.
struct Waker;

impl Feature<App> for Waker {
    fn id(&self) -> &'static str {
        "waker"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.schedule(stage::REACT, "waker.wake", |_: &mut App, _: f64, tx: &mut Tx| {
            tx.wake_after(std::time::Duration::ZERO);
            false
        });
    }
}

static WAKING: AppDef = AppDef { features: &[&Waker], scenes: &[HOME], ..BASE };

#[test]
fn check_scenes_fails_a_scene_that_never_rests() {
    let msg = panic_of(|| check_scenes(&WAKING, &[]));
    assert!(msg.contains("start: still asking for frames") && msg.contains("home: still asking for frames"), "{msg}");
}

#[test]
fn check_scenes_may_keep_running_lets_a_listed_scene_go_on() {
    let msg = panic_of(|| check_scenes(&WAKING, &[("home", "wakes on purpose")]));
    assert!(msg.contains("start: still asking") && !msg.contains("home:"), "{msg}");
    check_scenes(&WAKING, &[("start", "wakes on purpose"), ("home", "wakes on purpose")]);
}

#[test]
fn check_scenes_may_keep_running_needs_a_scene_and_a_reason() {
    let msg = panic_of(|| check_scenes(&SCENED, &[("gone", "was a scene"), ("home", " ")]));
    assert!(msg.contains("\"gone\", which isn't a scene"), "{msg}");
    assert!(msg.contains("gives \"home\" no reason"), "{msg}");
}

static PANICKY: AppDef = AppDef { scenes: &[HOME, ("boom", |_| panic!("boom"))], ..SCENED };

#[test]
fn check_scenes_reports_a_scene_that_panics_and_checks_the_rest() {
    let msg = panic_of(|| check_scenes(&PANICKY, &[]));
    assert!(msg.contains("boom: panicked: boom"), "{msg}");
    assert!(!msg.contains("home:") && !msg.contains("start:"), "{msg}");
}

fn bare_page(_: &App, _: &Pal, _: &mut Vec<El>) -> El {
    row().key("bare-switch").role("switch").focusable(true).w(40.0).h(20.0)
}

/// A settings window beside the main one, with a page holding an unnamed switch.
static BESIDE: AppDef = AppDef {
    config: Config::new(
        r#"{"format": 1, "id": "beside", "name": "Beside", "windows": [
            {"label": "main", "layout": "shell", "title": "Beside", "width": 1100, "height": 720, "minWidth": 1050, "minHeight": 640},
            {"label": "settings", "layout": "settings", "title": "Beside Settings", "width": 860, "height": 600, "minWidth": 720, "minHeight": 480}]}"#,
    ),
    settings_pages: &[SettingsPage { id: "bare", title: || "Bare", rows: &[], render: bare_page }],
    scenes: &[("bare-page", |s| settings::show_page(s, Page::App("bare")))],
    ..BASE
};

#[test]
fn check_scenes_checks_the_settings_window_beside_the_main_one() {
    let msg = panic_of(|| check_scenes(&BESIDE, &[]));
    assert!(msg.contains("bare-page (settings window): switch bare-switch"), "{msg}");
    assert!(!msg.contains("start"), "the start shows General: {msg}");
}

fn broken() -> Vec<Plugin> {
    let files = [("plugin.json", r#"{"id":"broken","name":"Broken","version":"1.0.0"}"#), ("init.js", "throw new Error('no');")];
    Plugin::from_files(Tier::Bundled, files).into_iter().collect()
}

static BROKEN: AppDef = AppDef { bundled: broken, ..BASE };

#[test]
fn check_scenes_scene_runtime_panics_on_a_plugin_that_fails_to_start() {
    let msg = panic_of(|| drop(scene_runtime(&BROKEN, None, true)));
    assert!(msg.contains("plugins failed to start: broken"), "{msg}");
}

#[test]
fn check_scenes_passes_an_app_whose_controls_are_named() {
    check_scenes(&SCENED, &[]);
}

#[test]
fn check_scenes_fails_naming_a_scene_with_an_unnamed_button() {
    let err = std::panic::catch_unwind(|| check_scenes(&UNNAMED, &[])).expect_err("an unnamed button fails");
    let msg = err.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(msg.contains("bare: button bare-button"), "{msg}");
    assert!(!msg.contains("home:"), "only the failing scene: {msg}");
}

const TWIN_VIEWS: &[View] =
    &[View { id: "home", title: || "Home", render: home, group: None }, View { id: "twins", title: || "Twins", render: twins, group: None }];
static TWINNED: AppDef = AppDef { views: TWIN_VIEWS, scenes: &[HOME, ("twins", |s| views::open(s, "twins"))], ..BASE };

#[test]
fn check_scenes_fails_naming_a_scene_with_duplicate_sibling_keys() {
    let msg = panic_of(|| check_scenes(&TWINNED, &[]));
    assert!(msg.contains("twins: duplicate key \"twin\""), "{msg}");
    assert!(msg.contains("twins-row"), "names the parent: {msg}");
    assert!(!msg.contains("home:"), "only the failing scene: {msg}");
}

/// The twins open first, so a scene that opens home has them only before it is applied.
static TWINNED_FIRST: AppDef = AppDef {
    views: &[View { id: "twins", title: || "Twins", render: twins, group: None }, View { id: "home", title: || "Home", render: home, group: None }],
    scenes: &[HOME],
    ..BASE
};

#[test]
fn check_scenes_fails_a_scene_with_duplicate_keys_only_before_it_is_applied() {
    let msg = panic_of(|| check_scenes(&TWINNED_FIRST, &[]));
    assert!(msg.contains("start: duplicate key \"twin\""), "{msg}");
    assert!(msg.contains("home: duplicate key \"twin\""), "from the mount, before the scene: {msg}");
}

/// Opens the twins on the first frame after Reduce motion is turned on: only while
/// `check_scenes` waits for the scene to rest.
struct TwinsLater;

impl Feature<App> for TwinsLater {
    fn id(&self) -> &'static str {
        "twins-later"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.schedule(stage::REACT, "twins-later.open", |s: &mut App, _: f64, _: &mut Tx| {
            let late = s.settings.reduce_motion == sleipnir_settings::ReduceMotion::On && *s.view != Some("twins");
            if late {
                views::open(s, "twins");
            }
            late
        });
    }
}

static TWINNED_LATER: AppDef = AppDef { views: TWIN_VIEWS, features: &[&TwinsLater], scenes: &[HOME], ..BASE };

#[test]
fn check_scenes_fails_a_scene_with_duplicate_keys_only_in_a_later_frame() {
    let rt = scene_runtime(&TWINNED_LATER, Some("home"), true);
    assert!(shown(&rt, "home-view") && !shown(&rt, "twins-row"), "the scene mounts without the twins");
    let msg = panic_of(|| check_scenes(&TWINNED_LATER, &[]));
    assert!(msg.contains("start: duplicate key \"twin\"") && msg.contains("home: duplicate key \"twin\""), "{msg}");
}

fn twins_page(_: &App, p: &Pal, _: &mut Vec<El>) -> El {
    twins_row(p)
}

/// [`BESIDE`] with a settings page holding the twins.
static TWINNED_BESIDE: AppDef = AppDef {
    settings_pages: &[SettingsPage { id: "twins", title: || "Twins", rows: &[], render: twins_page }],
    scenes: &[("twins-page", |s| settings::show_page(s, Page::App("twins")))],
    ..BESIDE
};

#[test]
fn check_scenes_names_duplicate_keys_in_the_settings_window() {
    let msg = panic_of(|| check_scenes(&TWINNED_BESIDE, &[]));
    assert!(msg.contains("twins-page (settings window): duplicate key \"twin\""), "{msg}");
    assert!(!msg.contains("start"), "the start shows General: {msg}");
}

#[test]
fn check_scenes_scene_runtime_applies_the_scene_after_the_plugins_run() {
    let rt = scene_runtime(&UNNAMED, Some("bare"), true);
    assert!(shown(&rt, "bare-button"));
    assert!(rt.state.plugins.iter().all(|p| p.life == sleipnir_plugin::Life::Running), "the bundled sample runs");
}

#[test]
#[should_panic(expected = "no scene \"nope\"; scenes: home, bare")]
fn check_scenes_scene_runtime_panics_on_an_unknown_scene() {
    let _ = scene_runtime(&UNNAMED, Some("nope"), true);
}
