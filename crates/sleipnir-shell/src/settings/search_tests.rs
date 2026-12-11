//! Settings search: the rail's field, its results, and the row a result reveals.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::{Key, Mods};

use super::search::{self, Entry, rank};
use super::{Page, state};
use crate::App;
use crate::testing::*;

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
    assert!(has_text(&rt, "No settings match “qqxyzzy”."), "it names what was searched: {:?}", texts(&rt));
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
    // The row's control has the keys now: a text field lets go of them on Escape, and the next
    // Escape hands them back to the results.
    assert_eq!(focused(&rt).as_deref(), Some("settings-code-font"));
    press(&mut rt, Key::Escape, Mods::default());
    assert_eq!(focused(&rt), None);
    press(&mut rt, Key::Escape, Mods::default());
    assert_eq!(focused(&rt).as_deref(), Some("settings-search-input"));
    press(&mut rt, Key::Up, Mods::default());
    press(&mut rt, Key::Up, Mods::default());
    press(&mut rt, Key::Enter, Mods::default());
    assert_eq!(state(&rt.state).find.reveal_row(), list[list.len() - 1].row.as_deref(), "Up wraps to the last");
    click(&mut rt, "settings-result-0");
    assert_eq!(state(&rt.state).find.reveal_row(), list[0].row.as_deref());
}

fn focused(rt: &rune::Runtime<App>) -> Option<String> {
    rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key)
}

#[test]
fn search_pick_focuses_the_rows_control() {
    let mut rt = runtime();
    search_for(&mut rt, "use system title bar");
    press(&mut rt, Key::Enter, Mods::default());
    assert_eq!(search::reveal_of(&rt.state, "setting-system-titlebar"), Some(true), "lit as before");
    assert_eq!(focused(&rt).as_deref(), Some("setting-system-titlebar-switch"));
    assert!(rt.elements().into_iter().any(|e| e.focused && e.focus_visible), "with its ring");
    press(&mut rt, Key::Text(" ".into()), Mods::default());
    assert!(rt.state.settings.system_titlebar, "Space flips it at once");
}

#[test]
fn search_pick_focuses_the_shortcuts_keys() {
    let mut rt = runtime();
    search_for(&mut rt, "command palette");
    click(&mut rt, "settings-result-0");
    assert_eq!(focused(&rt).as_deref(), Some("shortcut-palette.open-keys"));
}

#[test]
fn search_pick_focuses_nothing_new_for_a_page() {
    let mut rt = runtime();
    search_for(&mut rt, "appearance");
    assert!(search::shown(&rt.state).0[0].row.is_none(), "the page comes first");
    press(&mut rt, Key::Enter, Mods::default());
    assert_eq!(state(&rt.state).page, Page::Appearance);
    assert_eq!(focused(&rt).as_deref(), Some("settings-search-input"), "the field keeps the keys");
}

#[test]
fn search_pick_focuses_and_escape_goes_back_to_the_results_then_clears_then_leaves() {
    let mut rt = runtime();
    search_for(&mut rt, "use system title bar");
    press(&mut rt, Key::Enter, Mods::default());
    press(&mut rt, Key::Escape, Mods::default());
    assert_eq!(focused(&rt).as_deref(), Some("settings-search-input"));
    assert_eq!(state(&rt.state).find.query.text, "use system title bar", "the search stays");
    press(&mut rt, Key::Escape, Mods::default());
    assert_eq!(state(&rt.state).find.query.text, "");
    assert!(super::is_open(&rt.state));
    press(&mut rt, Key::Escape, Mods::default());
    press(&mut rt, Key::Escape, Mods::default());
    assert!(!super::is_open(&rt.state));
}

/// A select's open list takes the first Escape; the next goes back to the results.
#[test]
fn search_pick_focuses_a_select_whose_list_closes_first() {
    let mut rt = runtime();
    search_for(&mut rt, "zoom");
    let at = search::shown(&rt.state).0.iter().position(|e| e.row.as_deref() == Some("setting-zoom")).expect("the zoom row");
    click(&mut rt, &format!("settings-result-{at}"));
    let trigger = focused(&rt).expect("the select's trigger");
    assert_eq!(trigger, "settings-zoom-trigger");
    click(&mut rt, &trigger);
    assert_eq!(state(&rt.state).select, Some("settings-zoom"), "its list opens");
    press(&mut rt, Key::Escape, Mods::default());
    assert_eq!(state(&rt.state).select, None, "the list closes");
    assert_eq!(focused(&rt), Some(trigger), "and the select keeps the keys");
    press(&mut rt, Key::Escape, Mods::default());
    assert_eq!(focused(&rt).as_deref(), Some("settings-search-input"));
}

/// Escape over the palette is the palette's, even with a search held.
#[test]
fn search_pick_focuses_leaves_escape_to_the_palette_over_it() {
    let mut rt = runtime();
    search_for(&mut rt, "use system title bar");
    press(&mut rt, Key::Enter, Mods::default());
    press(&mut rt, Key::Command('k'), primary());
    press(&mut rt, Key::Escape, Mods::default());
    assert!(!rt.state.kernel.overlays.contains(crate::shell::palette::ID), "the palette closes");
    assert_eq!(state(&rt.state).find.query.text, "use system title bar");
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
fn a_result_names_the_app_it_runs() {
    let mut rt = runtime();
    search_for(&mut rt, "native decorations");
    let list = search::shown(&rt.state).0;
    let row = list.iter().find(|e| e.row.as_deref() == Some("setting-system-titlebar")).expect("the titlebar row");
    assert!(row.description.contains("instead of Quokka's"), "{:?}", row.description);
}

#[test]
fn shortcuts_are_found() {
    let mut rt = runtime();
    search_for(&mut rt, "command palette");
    press(&mut rt, Key::Enter, Mods::default());
    assert_eq!(state(&rt.state).page, Page::Shortcuts);
    assert_eq!(state(&rt.state).find.reveal_row(), Some("shortcut-palette.open"));
    assert!(shown(&rt, "search-reveal"));
    // A plugin's page: Sleipnir's `a_plugin_page_is_found_by_settings_search` (apps/desktop/tests).
}

#[test]
fn a_plugin_s_section_is_found_on_its_host_page() {
    let init = r#"const ui = require("@rune/ui");
    module.exports = { activate(ctx) {
        ctx.AddSettingsPage({ id: "extra", title: "Greeting style", description: "How loudly to say hello.",
            page: "appearance", render() { return ui.settingsList({ title: "Greeting style" }, []); } });
    } };"#;
    let hello = sleipnir_plugin::Plugin::from_files(
        sleipnir_plugin::Tier::Bundled,
        [("plugin.json", r#"{"id":"hello","name":"Hello","version":"1.0.0"}"#), ("init.js", init)],
    )
    .unwrap();
    let mut rt = runtime_with(App::with_plugins(vec![hello], None), true);
    search_for(&mut rt, "loudly");
    let list = search::shown(&rt.state).0;
    let found = list.iter().find(|e| e.title == "Greeting style").expect("found by its description");
    assert_eq!(found.page, Page::Appearance);
    assert!(!found.top, "a section, not a page");
    assert_eq!(found.where_, "Appearance");
    assert!(!list.iter().any(|e| e.page == Page::Plugin("hello.extra")), "no page of its own");
    press(&mut rt, Key::Enter, Mods::default());
    assert_eq!(state(&rt.state).page, Page::Appearance);
    assert_eq!(state(&rt.state).find.reveal_row(), Some("plugin-section-hello.extra"));
    assert!(shown(&rt, "search-reveal"), "the section is lit");
}
