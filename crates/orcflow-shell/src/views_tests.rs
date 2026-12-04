//! An app's main views: in the panel, in the sidebar, and under settings.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use orcflow_ui::palette::Pal;
use rune::{Cx, El, Key, Mods, Runtime, text};

use crate::def::View;
use crate::testing::*;
use crate::{App, AppDef, views};

fn home(_: &App, p: &Pal, _: &mut Cx<App>, _: &mut Vec<El>) -> El {
    text("Home view").key("home-view").color(p.text)
}

fn notes(_: &App, p: &Pal, _: &mut Cx<App>, _: &mut Vec<El>) -> El {
    text("Notes view").key("notes-view").color(p.text)
}

/// The test app with two views.
static VIEWED: AppDef = AppDef {
    views: &[View { id: "home", title: || "Home", render: home }, View { id: "notes", title: || "Notes", render: notes }],
    ..BASE
};

fn viewed() -> Runtime<App> {
    runtime_for(App::new(&VIEWED), true)
}

#[test]
fn the_first_view_is_open_at_launch() {
    let rt = viewed();
    assert!(shown(&rt, "home-view"), "{:?}", texts(&rt));
    assert!(!shown(&rt, "notes-view"));
}

#[test]
fn settings_open_over_the_view_and_closing_them_shows_it_again() {
    let mut rt = viewed();
    press(&mut rt, Key::Command(','), primary());
    assert!(shown(&rt, "settings"));
    assert!(!shown(&rt, "home-view"));
    press(&mut rt, Key::Escape, Mods::default());
    assert!(!shown(&rt, "settings"));
    assert!(shown(&rt, "home-view"));
}

#[test]
fn the_sidebar_lists_the_views_and_a_row_opens_its_view() {
    let mut rt = viewed();
    assert!(shown(&rt, "sidebar-view-home") && shown(&rt, "sidebar-view-notes"));
    assert!(has_text(&rt, "Home") && has_text(&rt, "Notes"));
    press(&mut rt, Key::Command(','), primary());
    click(&mut rt, "sidebar-view-notes");
    assert!(!shown(&rt, "settings"), "opening a view closes settings");
    assert!(shown(&rt, "notes-view") && !shown(&rt, "home-view"), "{:?}", texts(&rt));
    assert_eq!(*rt.state.view, Some("notes"));
}

#[test]
fn the_open_views_row_is_selected_and_none_is_while_settings_are_open() {
    let mut rt = viewed();
    let lit = orcflow_ui::palette::pal(true).layer3;
    assert_eq!(fill_of(&rt, "sidebar-view-home"), lit);
    assert_ne!(fill_of(&rt, "sidebar-view-notes"), lit);
    click(&mut rt, "sidebar-view-notes");
    assert_eq!(fill_of(&rt, "sidebar-view-notes"), lit);
    assert_ne!(fill_of(&rt, "sidebar-view-home"), lit);
    press(&mut rt, Key::Command(','), primary());
    assert_ne!(fill_of(&rt, "sidebar-view-notes"), lit, "settings fill the panel, not the view");
}

#[test]
#[should_panic(expected = "view id \"home\" is taken")]
fn two_views_cannot_share_an_id() {
    static TWINS: AppDef = AppDef {
        views: &[View { id: "home", title: || "Home", render: home }, View { id: "home", title: || "Again", render: notes }],
        ..BASE
    };
    let _ = App::new(&TWINS);
}

#[test]
fn opening_a_view_by_id() {
    let mut rt = viewed();
    rt.update(|s, _| views::open(s, "notes"));
    rt.frame(0.0);
    assert!(shown(&rt, "notes-view"));
    rt.update(|s, _| views::open(s, "no-such-view"));
    rt.frame(0.0);
    assert!(shown(&rt, "notes-view"), "an unknown id changes nothing");
    assert_eq!(*rt.state.view, Some("notes"));
}

#[test]
fn an_app_without_views_keeps_an_empty_panel() {
    let rt = runtime();
    assert_eq!(*rt.state.view, None);
    assert!(!rt.elements().iter().any(|e| e.key.as_deref().is_some_and(|k| k.starts_with("sidebar-view-"))));
}
