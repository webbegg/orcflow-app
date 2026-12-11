//! Settings pages an app adds (`AppDef::settings_pages`): in the rail, in search, in the palette.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rune::{El, Key, Runtime, text};
use sleipnir_ui::palette::Pal;

use super::search;
use super::widgets::{page, section, setting};
use super::{Page, state};
use crate::def::{SearchRow, SettingsPage};
use crate::testing::*;
use crate::{App, AppDef};

fn burrow(_: &App, p: &Pal, _: &mut Vec<El>) -> El {
    let depth = setting(p, "depth", "Depth", "How deep to dig.", text("3 m").key("depth-value"));
    page(p, "settings-burrow", "Burrow", "Where Quokka sleeps.", vec![section(p, "burrow-main", None, vec![depth])])
}

/// The test app with a settings page of its own.
static PAGED: AppDef = AppDef {
    settings_pages: &[SettingsPage {
        id: "burrow",
        title: || "Burrow",
        rows: &[SearchRow { key: "depth", title: || "Depth", description: || "How deep to dig.", keywords: "tunnel underground" }],
        render: burrow,
    }],
    ..BASE
};

fn paged() -> Runtime<App> {
    let mut rt = runtime_for(App::new(&PAGED), true);
    press(&mut rt, Key::Command(','), primary());
    rt
}

fn rail(rt: &Runtime<App>) -> Vec<String> {
    // The tabs, not their parts (a row's label is keyed `<row>-label`).
    rt.elements().into_iter().filter(|e| e.role == "tab").filter_map(|e| e.key?.strip_prefix("settings-nav-").map(str::to_owned)).collect()
}

#[test]
fn an_apps_page_sits_in_the_rail_after_the_shells_and_before_about() {
    let mut rt = paged();
    assert_eq!(rail(&rt), ["general", "appearance", "notifications", "shortcuts", "plugins", "burrow", "about"]);
    click(&mut rt, "settings-nav-burrow");
    assert_eq!(state(&rt.state).page, Page::App("burrow"));
    assert!(shown(&rt, "settings-burrow") && shown(&rt, "setting-depth"), "{:?}", texts(&rt));
}

#[test]
fn search_finds_an_apps_row_by_its_keywords_and_shows_it() {
    let mut rt = paged();
    click(&mut rt, "settings-search-input");
    type_text(&mut rt, "tunnel");
    let list = search::shown(&rt.state).0;
    let i = list.iter().position(|e| e.row.as_deref() == Some("setting-depth")).expect("the row");
    assert_eq!((list[i].page, list[i].where_.as_str(), list[i].title.as_str()), (Page::App("burrow"), "Burrow", "Depth"));
    click(&mut rt, &format!("settings-result-{i}"));
    assert_eq!(state(&rt.state).page, Page::App("burrow"));
    assert_eq!(state(&rt.state).find.reveal_row(), Some("setting-depth"));
    assert!(shown(&rt, "setting-depth"), "the row is drawn, not only revealed: {:?}", texts(&rt));
}

#[test]
fn search_finds_an_apps_page_by_its_title_and_a_row_by_its_description() {
    let mut rt = paged();
    click(&mut rt, "settings-search-input");
    type_text(&mut rt, "burrow");
    let list = search::shown(&rt.state).0;
    assert!(list.iter().any(|e| e.top && e.page == Page::App("burrow")), "the page");
    press(&mut rt, Key::Escape, Default::default());
    click(&mut rt, "settings-search-input");
    type_text(&mut rt, "dig");
    let list = search::shown(&rt.state).0;
    assert!(list.iter().any(|e| e.row.as_deref() == Some("setting-depth")), "the row, by its description");
}

#[test]
#[should_panic(expected = "settings page id \"general\" is taken")]
fn an_apps_page_cannot_take_a_shell_pages_id() {
    static CLASH: AppDef = AppDef { settings_pages: &[SettingsPage { id: "general", title: || "Mine", rows: &[], render: burrow }], ..BASE };
    let _ = App::new(&CLASH);
}

#[test]
#[should_panic(expected = "settings page id \"burrow\" is taken")]
fn two_of_an_apps_pages_cannot_share_an_id() {
    const BURROW: SettingsPage = SettingsPage { id: "burrow", title: || "Burrow", rows: &[], render: burrow };
    static TWINS: AppDef = AppDef { settings_pages: &[BURROW, BURROW], ..BASE };
    let _ = App::new(&TWINS);
}

#[test]
fn the_palette_lists_an_apps_row_and_opens_its_page() {
    let mut rt = runtime_for(App::new(&PAGED), true);
    press(&mut rt, Key::Command('k'), primary());
    type_text(&mut rt, "tunnel");
    assert!(shown(&rt, "palette-row-setting:burrow:depth"), "{:?}", texts(&rt));
    click(&mut rt, "palette-row-setting:burrow:depth");
    assert_eq!(state(&rt.state).page, Page::App("burrow"));
    assert!(shown(&rt, "setting-depth"));
}
