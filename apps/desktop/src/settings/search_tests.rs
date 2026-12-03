//! Settings search: the rail's field, its results, and the row a result reveals.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::{Key, Mods};

use super::search::{self, Entry, rank};
use super::{Page, state};
use crate::App;
use crate::test_support::*;

fn open_settings(rt: &mut rune::Runtime<App>) {
    press(rt, Key::Command(','), primary());
}

fn search_for(rt: &mut rune::Runtime<App>, query: &str) {
    open_settings(rt);
    click(rt, "settings-search-input");
    type_text(rt, query);
}

fn entry(title: &str, keywords: &'static str, description: &str, top: bool) -> Entry {
    Entry {
        id: title.to_owned(),
        title: title.to_owned(),
        description: description.to_owned(),
        keywords,
        where_: String::new(),
        page: Page::General,
        row: None,
        top,
    }
}

fn titles(list: &[Entry]) -> Vec<&str> {
    list.iter().map(|e| e.title.as_str()).collect()
}

#[test]
fn rank_puts_pages_first_then_the_closest_titles() {
    let items = vec![
        entry("Reduce motion", "animation accessibility", "Fewer and shorter animations.", false),
        entry("Code font", "monospace typeface", "", false),
        entry("Font", "", "", false),
        entry("Fonts page", "", "", true),
        entry("Zoom", "scale size text", "", false),
    ];
    assert_eq!(titles(&rank("font", items.clone())), ["Fonts page", "Font", "Code font"]);
    assert_eq!(titles(&rank("typeface", items.clone())), ["Code font"], "keywords are searched");
    assert_eq!(titles(&rank("shorter", items.clone())), ["Reduce motion"], "descriptions are searched");
    assert_eq!(titles(&rank("  ANIMATION   accessibility ", items.clone())), ["Reduce motion"], "case and spaces don't matter");
    assert!(rank("", items.clone()).is_empty());
    assert!(rank("nothing-like-it", items).is_empty());
}

#[test]
fn rank_prefers_every_word_in_the_title() {
    let items = vec![entry("Code", "font", "", false), entry("Code font", "", "", false)];
    assert_eq!(titles(&rank("code font", items)), ["Code font", "Code"]);
}

#[test]
fn typing_replaces_the_pages_with_results() {
    let mut rt = runtime();
    search_for(&mut rt, "zoom");
    assert!(!shown(&rt, "settings-tabs"));
    assert!(shown(&rt, "settings-results"));
    assert!(texts(&rt).iter().any(|t| t == "Zoom"));
}

#[test]
fn the_titlebar_switch_is_found_by_window_words() {
    let mut rt = runtime();
    search_for(&mut rt, "window frame");
    assert!(texts(&rt).iter().any(|t| t == "Use system title bar"));
}

#[test]
fn no_match_says_so() {
    let mut rt = runtime();
    search_for(&mut rt, "qqxyzzy");
    assert!(shown(&rt, "settings-search-empty"));
}

#[test]
fn enter_opens_the_first_result_and_lights_its_row_for_a_moment() {
    let mut rt = runtime();
    search_for(&mut rt, "reduce motion");
    press(&mut rt, Key::Enter, Mods::default());
    assert_eq!(state(&rt.state).page, Page::Appearance);
    assert_eq!(search::reveal_of(&rt.state, "setting-reduce-motion"), Some(true));
    assert!(shown(&rt, "search-reveal"));
    assert!(shown(&rt, "settings-results"), "the results stay beside the page");
    rt.frame(0.2);
    rt.frame(0.0);
    assert_eq!(search::reveal_of(&rt.state, "setting-reduce-motion"), Some(false), "then it fades");
    rt.frame(2.0);
    rt.frame(0.0);
    assert_eq!(search::reveal_of(&rt.state, "setting-reduce-motion"), None);
    assert!(!shown(&rt, "search-reveal"));
}

#[test]
fn arrows_move_the_highlight_and_a_click_opens_a_result() {
    let mut rt = runtime();
    search_for(&mut rt, "font");
    let list = search::shown(&rt.state).0;
    assert!(list.len() >= 2);
    press(&mut rt, Key::Down, Mods::default());
    press(&mut rt, Key::Enter, Mods::default());
    assert_eq!(state(&rt.state).find.reveal_row(), list[1].row.as_deref());
    press(&mut rt, Key::Up, Mods::default());
    press(&mut rt, Key::Up, Mods::default());
    press(&mut rt, Key::Enter, Mods::default());
    assert_eq!(state(&rt.state).find.reveal_row(), list[list.len() - 1].row.as_deref(), "Up wraps to the last");
    click(&mut rt, "settings-result-0");
    assert_eq!(state(&rt.state).find.reveal_row(), list[0].row.as_deref());
}

#[test]
fn escape_clears_the_search_before_it_leaves_settings() {
    let mut rt = runtime();
    search_for(&mut rt, "zoom");
    press(&mut rt, Key::Escape, Mods::default());
    assert!(super::is_open(&rt.state));
    assert!(shown(&rt, "settings-tabs"));
    assert_eq!(state(&rt.state).find.query.text, "");
    press(&mut rt, Key::Escape, Mods::default());
    press(&mut rt, Key::Escape, Mods::default());
    assert!(!super::is_open(&rt.state));
}

#[test]
fn mod_f_focuses_the_search_only_in_settings() {
    let mut rt = runtime();
    press(&mut rt, Key::Command('f'), primary());
    assert!(!super::is_open(&rt.state), "outside settings it does nothing");
    assert!(!crate::commands::get(&rt.state, "settings.search").unwrap().enabled, "and leaves mod+f to others");
    open_settings(&mut rt);
    press(&mut rt, Key::Command('f'), primary());
    type_text(&mut rt, "theme");
    assert!(shown(&rt, "settings-results"));
}

#[test]
fn a_new_visit_starts_with_an_empty_search() {
    let mut rt = runtime();
    search_for(&mut rt, "zoom");
    press(&mut rt, Key::Enter, Mods::default());
    open_settings(&mut rt);
    open_settings(&mut rt);
    assert!(shown(&rt, "settings-tabs"));
    assert_eq!(search::reveal_of(&rt.state, "setting-zoom"), None);
}

#[test]
fn shortcuts_and_plugin_pages_are_found() {
    let mut rt = runtime();
    search_for(&mut rt, "command palette");
    press(&mut rt, Key::Enter, Mods::default());
    assert_eq!(state(&rt.state).page, Page::Shortcuts);
    assert_eq!(state(&rt.state).find.reveal_row(), Some("shortcut-palette.open"));
    assert!(shown(&rt, "search-reveal"));

    let mut rt = runtime_with(App::with_plugins(crate::plugins::bundled(), None), true);
    search_for(&mut rt, "welcome");
    let list = search::shown(&rt.state).0;
    assert!(list.iter().any(|e| e.top && e.page == Page::Plugin("welcome.settings")), "its page");
    assert!(list.iter().any(|e| e.row.as_deref() == Some("setting-plugin-welcome")), "its row on Plugins");
    let row = list.iter().position(|e| e.row.as_deref() == Some("setting-plugin-welcome")).unwrap();
    click(&mut rt, &format!("settings-result-{row}"));
    assert_eq!(state(&rt.state).page, Page::Plugins);
    assert!(shown(&rt, "search-reveal"));
    click(&mut rt, "settings-result-0");
    assert_eq!(state(&rt.state).page, Page::Plugin("welcome.settings"));
    assert!(state(&rt.state).find.reveal_row().is_none(), "a page reveals no row");
}
