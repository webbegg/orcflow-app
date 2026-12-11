//! Gallery on the shell, headless: its pages mount, name their controls and come to rest, and
//! each sidebar view opens its page.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use sleipnir_gallery::{DEF, VIEWS};
use sleipnir_shell::App;
use sleipnir_shell::testing::*;
use sleipnir_shell::views;

#[test]
fn gallery_def_checks_out() {
    DEF.check();
    assert_eq!((DEF.id(), DEF.name()), ("sleipnir-gallery", "Gallery"));
}

/// Its start and every scene mount, name their controls and come to rest ([`check_scenes`]).
#[test]
fn check_scenes_gallery() {
    check_scenes(&DEF, &[]);
}

#[test]
fn gallery_opens_on_colours_and_every_view_draws_its_page() {
    let mut rt = runtime_for(App::new(&DEF), true);
    assert!(shown(&rt, "colors"), "{:?}", texts(&rt));
    for v in VIEWS {
        rt.update(|s, _| views::open(s, v.id));
        rt.frame(0.0);
        assert!(shown(&rt, v.id) && shown(&rt, &format!("sidebar-view-{}", v.id)), "{}: {:?}", v.id, texts(&rt));
        assert!(has_text(&rt, (v.title)()), "{} shows its title", v.id);
    }
}

/// More pages than the window is tall: the sidebar's list scrolls, so the last page is reachable.
#[test]
fn gallery_sidebar_scrolls_to_its_last_page() {
    let mut rt = runtime_for(App::new(&DEF), true);
    let last = format!("sidebar-view-{}", VIEWS.last().unwrap().id);
    let rect = |rt: &rune::Runtime<App>| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(last.as_str())).unwrap().rect;
    let window = DEF.window().size().1;
    let before = rect(&rt);
    assert!(before[1] + before[3] > window, "the list runs past the window: {before:?} in {window}");
    let side = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("sidebar")).unwrap().rect;
    for _ in 0..20 {
        rt.wheel(side[0] + side[2] / 2.0, window / 2.0, -120.0);
        rt.frame(1.0 / 60.0);
    }
    for _ in 0..120 {
        rt.frame(1.0 / 60.0);
    }
    let after = rect(&rt);
    assert!(after[1] + after[3] <= window, "scrolled into sight: {after:?} in {window}");
}

/// With the open view's row revealed at the end of the list, the wheel still scrolls back up to
/// the first row: the reveal follows a change of view, not every frame.
#[test]
fn gallery_sidebar_scrolls_away_from_the_open_views_row() {
    let mut rt = runtime_for(App::new(&DEF), true);
    let last = VIEWS.last().unwrap().id;
    rt.update(|s, _| views::open(s, last));
    for _ in 0..120 {
        rt.frame(1.0 / 60.0);
    }
    let first = format!("sidebar-view-{}", VIEWS[0].id);
    let rect = |rt: &rune::Runtime<App>| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(first.as_str())).map(|e| e.rect);
    let side = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("sidebar")).unwrap().rect;
    assert!(rect(&rt).is_none_or(|r| r[1] < side[1]), "the first row is scrolled out: {:?}", rect(&rt));
    for _ in 0..20 {
        rt.wheel(side[0] + side[2] / 2.0, side[1] + side[3] / 2.0, 120.0);
        rt.frame(1.0 / 60.0);
    }
    for _ in 0..120 {
        rt.frame(1.0 / 60.0);
    }
    let r = rect(&rt).expect("the first row is built");
    assert!(r[1] >= side[1], "scrolled back into sight: {r:?} in {side:?}");
}

/// Folding and unfolding the group that holds the open view leaves its heading in sight: the
/// rebuilt list reveals its selected row, which sits under the heading the press was on.
#[test]
fn gallery_sidebar_unfolding_the_open_views_group_keeps_its_heading_in_sight() {
    let mut rt = runtime_for(App::new(&DEF), true);
    rt.update(|s, _| views::open(s, "cards"));
    for _ in 0..120 {
        rt.frame(1.0 / 60.0);
    }
    let toggle = "sidebar-group-forms-toggle";
    let side = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("sidebar")).unwrap().rect;
    let inside = |rt: &rune::Runtime<App>, key: &str| {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .is_some_and(|e| e.rect[1] >= side[1] && e.rect[1] + e.rect[3] <= side[1] + side[3])
    };
    assert!(inside(&rt, toggle) && inside(&rt, "sidebar-view-cards"));
    for open in [false, true] {
        click(&mut rt, toggle);
        for _ in 0..120 {
            rt.frame(1.0 / 60.0);
        }
        let built = rt.elements().into_iter().any(|e| e.key.as_deref() == Some("sidebar-view-cards") && !e.exiting);
        assert_eq!(built, open, "Forms folded, then open again");
        assert!(inside(&rt, toggle), "the heading pressed stays in sight");
    }
    assert!(inside(&rt, "sidebar-view-cards"), "unfolded, the open view's row shows");
}

/// A view opened from outside the sidebar (the palette, a scene) has its row scrolled into sight.
#[test]
fn gallery_sidebar_reveals_a_view_opened_from_outside() {
    let mut rt = runtime_for(App::new(&DEF), true);
    let last = VIEWS.last().unwrap().id;
    rt.update(|s, tx| {
        tx.instant();
        views::open(s, last);
    });
    for _ in 0..120 {
        rt.frame(1.0 / 60.0);
    }
    let key = format!("sidebar-view-{last}");
    let row = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key.as_str())).unwrap().rect;
    let window = DEF.window().size().1;
    assert!(row[1] >= 0.0 && row[1] + row[3] <= window, "the opened view's row is in sight: {row:?} in {window}");
}

/// Every page draws the same elements each time it is drawn. A control keyed from a state made
/// fresh each frame (a kit date or time field without its own `.key(..)`) is replaced on every
/// rebuild, so it loses its hover, the cursor flickers, and the page never comes to rest.
#[test]
fn gallery_every_page_draws_the_same_elements_when_drawn_again() {
    let paths = |rt: &rune::Runtime<App>| rt.elements().into_iter().filter(|e| !e.exiting).map(|e| e.path).collect::<std::collections::BTreeSet<_>>();
    let mut rt = runtime_for(App::new(&DEF), true);
    for v in VIEWS {
        rt.update(|s, _| views::open(s, v.id));
        rt.frame(0.0);
        let before = paths(&rt);
        rt.update(|_, tx| tx.instant());
        rt.frame(0.0);
        let after = paths(&rt);
        let gone: Vec<_> = before.difference(&after).take(3).collect();
        assert!(gone.is_empty(), "{}: drawn again without {gone:?}", v.id);
    }
}

#[test]
fn gallery_foundations_show_every_role_tone_level_and_token() {
    let mut rt = runtime_for(App::new(&DEF), true);
    for tone in ["Neutral", "Accent", "Success", "Warning", "Danger", "Info"] {
        assert!(has_text(&rt, tone), "{tone}");
    }
    rt.update(|s, _| views::open(s, "type"));
    rt.frame(0.0);
    for role in sleipnir_ui::foundations::TextRole::ALL {
        assert!(shown(&rt, &format!("type-{}", role.name().to_lowercase())), "{}", role.name());
    }
    rt.update(|s, _| views::open(s, "elevation"));
    rt.frame(0.0);
    for level in sleipnir_ui::foundations::Elevation::ALL {
        assert!(has_text(&rt, level.name()), "{}", level.name());
    }
    rt.update(|s, _| views::open(s, "motion"));
    rt.frame(0.0);
    for (name, _, _) in sleipnir_ui::foundations::motion::TOKENS {
        assert!(has_text(&rt, name), "{name}");
    }
}
