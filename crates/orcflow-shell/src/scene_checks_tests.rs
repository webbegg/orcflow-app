//! `testing::check_scenes` on test defs: a clean app passes, a scene with an unnamed control
//! fails naming it.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use orcflow_ui::palette::Pal;
use rune::{Cx, El, Tx, row, text};

use crate::def::View;
use crate::testing::*;
use crate::{App, AppDef, Scene, views};

fn home(_: &App, p: &Pal, _: &mut Cx<App>, _: &mut Vec<El>) -> El {
    text("Home view").key("home-view").color(p.text)
}

/// A button with nothing that names it.
fn bare(_: &App, _: &Pal, _: &mut Cx<App>, _: &mut Vec<El>) -> El {
    row().key("bare-button").role("button").focusable(true).w(40.0).h(20.0).on_press_tx(|_: &mut App, _: &mut Tx| {})
}

const HOME: Scene = ("home", |s| views::open(s, "home"));
const VIEWS: &[View] = &[View { id: "home", title: || "Home", render: home }, View { id: "bare", title: || "Bare", render: bare }];

static SCENED: AppDef = AppDef { views: VIEWS, scenes: &[HOME], ..BASE };

static UNNAMED: AppDef = AppDef { views: VIEWS, scenes: &[HOME, ("bare", |s| views::open(s, "bare"))], ..BASE };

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

#[test]
fn check_scenes_scene_runtime_applies_the_scene_after_the_plugins_run() {
    let rt = scene_runtime(&UNNAMED, Some("bare"), true);
    assert!(shown(&rt, "bare-button"));
    assert!(rt.state.plugins.iter().all(|p| p.life == orcflow_plugin::Life::Running), "the bundled sample runs");
}

#[test]
#[should_panic(expected = "no scene \"nope\"; scenes: home, bare")]
fn check_scenes_scene_runtime_panics_on_an_unknown_scene() {
    let _ = scene_runtime(&UNNAMED, Some("nope"), true);
}
