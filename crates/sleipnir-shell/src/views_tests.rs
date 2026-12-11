//! An app's main views: in the panel, in the sidebar, and under settings.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::{Cx, El, Key, Mods, Runtime, text};
use sleipnir_ui::palette::Pal;

use crate::def::{View, ViewGroup};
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
    views: &[View { id: "home", title: || "Home", render: home, group: None }, View { id: "notes", title: || "Notes", render: notes, group: None }],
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
    let lit = sleipnir_ui::palette::pal(true).layer3;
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
        views: &[
            View { id: "home", title: || "Home", render: home, group: None },
            View { id: "home", title: || "Again", render: notes, group: None },
        ],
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

static WORK: ViewGroup = ViewGroup { id: "work", title: || "Work" };

/// A view under no heading, then two under "Work".
static GROUPED: AppDef = AppDef {
    views: &[
        View { id: "home", title: || "Home", render: home, group: None },
        View { id: "notes", title: || "Notes", render: notes, group: Some(&WORK) },
        View { id: "drafts", title: || "Drafts", render: notes, group: Some(&WORK) },
    ],
    ..BASE
};

#[test]
fn a_groups_views_sit_under_its_heading_which_folds_them() {
    let mut rt = runtime_for(App::new(&GROUPED), true);
    assert!(shown(&rt, "sidebar-view-home") && shown(&rt, "sidebar-group-work-toggle") && has_text(&rt, "Work"));
    assert!(shown(&rt, "sidebar-view-notes") && shown(&rt, "sidebar-view-drafts"), "open at launch");
    let y = |rt: &Runtime<App>, k: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(k)).unwrap().rect[1];
    assert!(y(&rt, "sidebar-view-home") < y(&rt, "sidebar-group-work-toggle"), "the ungrouped view comes first");
    assert!(y(&rt, "sidebar-group-work-toggle") < y(&rt, "sidebar-view-notes"));
    click(&mut rt, "sidebar-group-work-toggle");
    assert!(!shown(&rt, "sidebar-view-notes") && !shown(&rt, "sidebar-view-drafts"), "folded");
    assert!(shown(&rt, "sidebar-view-home"), "the other views stay");
    click(&mut rt, "sidebar-group-work-toggle");
    assert!(shown(&rt, "sidebar-view-notes"), "unfolded");
}

#[test]
fn opening_a_view_in_a_folded_group_unfolds_it() {
    let mut rt = runtime_for(App::new(&GROUPED), true);
    click(&mut rt, "sidebar-group-work-toggle");
    rt.update(|s, _| views::open(s, "drafts"));
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    assert!(shown(&rt, "sidebar-view-drafts") && shown(&rt, "notes-view"), "{:?}", texts(&rt));
    assert_eq!(fill_of(&rt, "sidebar-view-drafts"), sleipnir_ui::palette::pal(true).layer3, "and its row is the selected one");
}

#[test]
#[should_panic(expected = "view group \"work\" is split")]
fn a_groups_views_come_one_after_another() {
    static SPLIT: AppDef = AppDef {
        views: &[
            View { id: "notes", title: || "Notes", render: notes, group: Some(&WORK) },
            View { id: "home", title: || "Home", render: home, group: None },
            View { id: "drafts", title: || "Drafts", render: notes, group: Some(&WORK) },
        ],
        ..BASE
    };
    let _ = App::new(&SPLIT);
}

#[test]
#[should_panic(expected = "two view groups are named \"work\"")]
fn two_view_groups_cannot_share_an_id() {
    static AGAIN: ViewGroup = ViewGroup { id: "work", title: || "Other work" };
    static TWINS: AppDef =
        AppDef { views: &[View::new("notes", || "Notes", notes).group(&WORK), View::new("drafts", || "Drafts", notes).group(&AGAIN)], ..BASE };
    let _ = App::new(&TWINS);
}

#[test]
#[should_panic(expected = "view group \"blank\" has no title")]
fn a_view_group_needs_a_title() {
    static BLANK: ViewGroup = ViewGroup { id: "blank", title: || " " };
    static UNNAMED: AppDef = AppDef { views: &[View::new("notes", || "Notes", notes).group(&BLANK)], ..BASE };
    let _ = App::new(&UNNAMED);
}

#[test]
fn an_app_without_views_keeps_an_empty_panel() {
    let rt = runtime();
    assert_eq!(*rt.state.view, None);
    assert!(!rt.elements().iter().any(|e| e.key.as_deref().is_some_and(|k| k.starts_with("sidebar-view-"))));
}
