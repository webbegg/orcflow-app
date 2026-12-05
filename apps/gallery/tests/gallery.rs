//! Gallery on the shell, headless: its pages mount, name their controls and come to rest, and
//! each sidebar view opens its page.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use orcflow_gallery::{DEF, VIEWS};
use orcflow_shell::App;
use orcflow_shell::testing::*;
use orcflow_shell::views;

#[test]
fn gallery_def_checks_out() {
    DEF.check();
    assert_eq!((DEF.id(), DEF.name()), ("orcflow-gallery", "Gallery"));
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

#[test]
fn gallery_foundations_show_every_role_tone_level_and_token() {
    let mut rt = runtime_for(App::new(&DEF), true);
    for tone in ["Neutral", "Accent", "Success", "Warning", "Danger", "Info"] {
        assert!(has_text(&rt, tone), "{tone}");
    }
    rt.update(|s, _| views::open(s, "type"));
    rt.frame(0.0);
    for role in orcflow_ui::foundations::TextRole::ALL {
        assert!(shown(&rt, &format!("type-{}", role.name().to_lowercase())), "{}", role.name());
    }
    rt.update(|s, _| views::open(s, "elevation"));
    rt.frame(0.0);
    for level in orcflow_ui::foundations::Elevation::ALL {
        assert!(has_text(&rt, level.name()), "{}", level.name());
    }
    rt.update(|s, _| views::open(s, "motion"));
    rt.frame(0.0);
    for (name, _, _) in orcflow_ui::foundations::motion::TOKENS {
        assert!(has_text(&rt, name), "{name}");
    }
}
