use super::*;
use rune::{Cx, Env, Ime, Mods, Runtime};
use sleipnir_ui::elements::testing::{a11y, both, info, inside};
use sleipnir_ui::icons;

/// The window the tests mount in: wide enough that the page reaches its 640 pt.
const WIN: (f32, f32) = (960.0, 500.0);

/// The app: the open page, the query, the lit result, and what the callbacks did.
struct Demo {
    t: Theme<'static>,
    page: String,
    query: TextEdit,
    lit: Option<String>,
    log: Vec<String>,
    entries: usize,
}

fn demo(t: Theme<'static>, query: &str) -> Demo {
    Demo { t, page: "general".to_owned(), query: TextEdit::new(query), lit: None, log: Vec::new(), entries: 0 }
}

fn pages() -> Vec<PageItem> {
    vec![
        PageItem::new("general", "General").icon(&icons::CUBE),
        PageItem::new("appearance", "Appearance"),
        PageItem::new("notifications", "Notifications"),
        PageItem::new("about", "About"),
    ]
}

fn entries(n: usize) -> Vec<SettingsEntry> {
    let mut all = vec![
        SettingsEntry::page("appearance", "Appearance"),
        SettingsEntry::setting("launch", "Launch at login", "General").keywords(["startup"]),
        SettingsEntry::setting("theme", "Theme", "Appearance").keywords(["dark", "light"]),
        SettingsEntry::page("about", "About"),
        SettingsEntry::setting("sounds", "Sounds", "Notifications"),
        SettingsEntry::setting("accent", "Accent colour", ""),
    ];
    all.extend((0..n).map(|i| SettingsEntry::setting(format!("extra{i}"), format!("Extra {i}"), "General")));
    all
}

fn page(s: &Demo) -> SettingsPage {
    SettingsPage::new("s", "Settings")
        .pages(pages())
        .current(s.page.clone())
        .section(el().key("sec-a").w_full().h(40.0))
        .section(el().key("sec-b").w_full().h(40.0))
        .foot(row().key("foot-version").w_full().h(24.0))
        .entries(entries(s.entries))
        .query(&s.query)
        .highlight(s.lit.as_deref())
        .on_page(|s: &mut Demo, id: &str, _: &mut Tx| {
            s.page = id.to_owned();
            s.log.push(format!("page {id}"));
        })
        .on_edit(|s: &mut Demo| &mut s.query)
        .on_query(|s: &mut Demo, _: &mut Tx| {
            s.lit = None;
            s.log.push("query".to_owned());
        })
        .on_move(|s: &mut Demo, id: &str, _: &mut Tx| {
            s.lit = Some(id.to_owned());
            s.log.push(format!("move {id}"));
        })
        .on_open(|s: &mut Demo, id: &str, _: &mut Tx| s.log.push(format!("open {id}")))
        .on_clear(|s: &mut Demo, _: &mut Tx| {
            s.query = TextEdit::new("");
            s.log.push("clear".to_owned());
        })
}

fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
    let block = page(s).build(s.t);
    el().key("window").w_full().h_full().child(block)
}

fn mount_with(state: Demo) -> Runtime<Demo> {
    let t = state.t;
    let mut rt = Runtime::new(state, view, WIN, Env::new(t.dark(), 2.0));
    rt.frame(0.0);
    rt
}

fn mount_query(t: Theme<'static>, query: &str) -> Runtime<Demo> {
    mount_with(demo(t, query))
}

fn press(rt: &mut Runtime<Demo>, key: Key) {
    press_with(rt, key, Mods::default());
}

fn press_with(rt: &mut Runtime<Demo>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    rt.frame(0.0);
}

fn focus_field(rt: &mut Runtime<Demo>) {
    press(rt, Key::Tab);
    assert!(inside(rt, "s-search", "input").focused, "the field holds focus");
}

fn has(rt: &Runtime<Demo>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

fn count(rt: &Runtime<Demo>, key: &str) -> usize {
    rt.elements().iter().filter(|e| e.key.as_deref() == Some(key) && !e.exiting).count()
}

fn click_on(rt: &mut Runtime<Demo>, key: &str) {
    sleipnir_ui::elements::testing::click(rt, key);
}

#[test]
fn blocks_settings_page_step_moves_one_and_stops_at_the_ends() {
    let cases = [
        (0, 0, Dir::Down, 0),
        (0, 0, Dir::Up, 0),
        (1, 0, Dir::Down, 0),
        (3, 0, Dir::Up, 0),
        (3, 0, Dir::Down, 1),
        (3, 1, Dir::Down, 2),
        (3, 2, Dir::Down, 2),
        (3, 2, Dir::Up, 1),
        (3, 1, Dir::Up, 0),
        (3, 9, Dir::Down, 2),
        (3, 9, Dir::Up, 1),
    ];
    for (len, at, dir, want) in cases {
        assert_eq!(step(len, at, dir), want, "{len} results, light on {at}, {dir:?}");
    }
}

#[test]
fn blocks_settings_page_shown_lists_pages_first_each_in_rank_order() {
    let all = entries(0);
    let ids: Vec<_> = shown(&all, "a").iter().map(|e| e.id.as_str()).collect();
    // Pages: Appearance, About (both start with "a"); settings: Accent colour, then "Launch at login"
    // (a word is not a prefix there: an "a" in the title) and the keyword-only ones after.
    assert_eq!(ids[..2], ["appearance", "about"]);
    assert!(ids.iter().position(|i| *i == "accent") < ids.iter().position(|i| *i == "launch"));
    assert_eq!(lit_at(&shown(&all, "a"), Some("accent")), 2);
    assert_eq!(lit_at(&shown(&all, "a"), Some("nope")), 0, "a light on nothing is the first");
    assert_eq!(lit_at(&shown(&all, "a"), None), 0);
}

#[test]
fn blocks_settings_page_the_rail_and_the_page_sit_side_by_side_on_one_surface() {
    for t in both() {
        let rt = mount_query(t, "");
        let (root, rail, detail) = (info(&rt, "s"), info(&rt, "s-rail"), info(&rt, "s-detail"));
        assert_eq!((root.role, root.label.as_deref()), ("region", Some("Settings")));
        assert_eq!((rail.rect[0], rail.rect[2]), (0.0, RAIL_W));
        assert_eq!(detail.rect[0], RAIL_W, "the page starts where the rail ends");
        assert!(!has(&rt, "s-rule"), "no rule between them");
        assert_eq!(rail.rect[3], WIN.1, "the rail is as tall as the window");
        let body = info(&rt, "s-body");
        assert_eq!(body.rect[2], CONTENT_MAX, "the page is held to 640");
        let spare = WIN.0 - RAIL_W - CONTENT_MAX;
        assert_eq!(body.rect[0], RAIL_W + spare / 2.0, "centred in the room beside the rail");
    }
}

#[test]
fn blocks_settings_page_a_narrow_window_gives_the_page_what_is_left() {
    fn narrow(s: &Demo, _: &mut Cx<Demo>) -> El {
        el().key("window").w_full().h_full().child(page(s).build(s.t))
    }
    let t = both()[0];
    let mut rt = Runtime::new(demo(t, ""), narrow, (500.0, 400.0), Env::new(false, 2.0));
    rt.frame(0.0);
    assert_eq!(info(&rt, "s-body").rect[2], 500.0 - RAIL_W);
}

#[test]
fn blocks_settings_page_the_title_is_muted_and_the_region_names_come_from_the_caller() {
    for t in both() {
        let rt = mount_query(t, "");
        let title = info(&rt, "s-title");
        assert_eq!((title.text.as_deref(), title.text_color), (Some("Settings"), Some(t.p.muted)));
        assert!(a11y(&rt, "s-title").is_none(), "the region carries the name");
        assert!(title.rect[1] >= RAIL_PT - 0.5, "{:?}", title.rect);
    }
}

#[test]
fn blocks_settings_page_pages_are_tabs_with_the_open_one_selected() {
    for t in both() {
        let mut rt = mount_query(t, "");
        let list = info(&rt, "s-pages");
        assert_eq!((list.role, list.label.as_deref()), ("tablist", Some("Settings")));
        let ids = ["general", "appearance", "notifications", "about"];
        let ys: Vec<f32> = ids.iter().map(|id| info(&rt, &format!("s-page-{id}")).rect[1]).collect();
        assert!(ys.windows(2).all(|w| w[0] < w[1]), "in order: {ys:?}");
        for id in ids {
            let tab = info(&rt, &format!("s-page-{id}"));
            assert_eq!((tab.role, tab.item_selected), ("tab", id == "general"), "{id}");
        }
        assert!(has(&rt, "s-page-general-icon") && !has(&rt, "s-page-about-icon"), "an icon where given");
        rt.update(|s, _| s.page = "about".to_owned());
        rt.frame(0.0);
        assert!(info(&rt, "s-page-about").item_selected && !info(&rt, "s-page-general").item_selected);
    }
}

#[test]
fn blocks_settings_page_pressing_a_page_asks_for_it_by_id() {
    let mut rt = mount_query(both()[0], "");
    click_on(&mut rt, "s-page-notifications");
    assert_eq!(rt.state.log, ["page notifications"]);
    assert!(info(&rt, "s-page-notifications").item_selected);
}

#[test]
fn blocks_settings_page_the_open_page_is_a_region_named_by_its_title_over_the_apps_sections() {
    for t in both() {
        let mut rt = mount_query(t, "");
        let detail = a11y(&rt, "s-detail").unwrap_or_default();
        assert_eq!((detail["role"].as_str(), detail["name"].as_str()), (Some("region"), Some("General")), "{detail}");
        let heading = a11y(&rt, "s-body-title").unwrap_or_default();
        assert_eq!((heading["role"].as_str(), heading["level"].as_u64(), heading["name"].as_str()), (Some("heading"), Some(1), Some("General")));
        let (title, a, b) = (info(&rt, "s-body-header"), info(&rt, "sec-a"), info(&rt, "sec-b"));
        assert!(title.rect[1] + title.rect[3] <= a.rect[1] && a.rect[1] + a.rect[3] <= b.rect[1], "header, then the sections in order");
        rt.update(|s, _| s.page = "appearance".to_owned());
        rt.frame(0.0);
        let detail = a11y(&rt, "s-detail").unwrap_or_default();
        assert_eq!(detail["name"].as_str(), Some("Appearance"));
    }
}

#[test]
fn blocks_settings_page_a_page_not_in_the_rail_has_no_heading_and_the_region_takes_the_title() {
    let mut s = demo(both()[0], "");
    s.page = "gone".to_owned();
    let rt = mount_with(s);
    assert!(!has(&rt, "s-body-header"));
    assert_eq!(info(&rt, "s-detail").label.as_deref(), Some("Settings"));
    assert!(has(&rt, "sec-a"), "the sections still show");
    assert!(!rt.elements().iter().any(|e| e.role == "tab" && e.item_selected), "no page is open");
}

#[test]
fn blocks_settings_page_foot_rows_are_pinned_to_the_rails_bottom() {
    for t in both() {
        let rt = mount_query(t, "");
        let (rail, foot, nav) = (info(&rt, "s-rail"), info(&rt, "s-foot"), info(&rt, "s-nav-scroll"));
        assert_eq!(foot.rect[1] + foot.rect[3], rail.rect[1] + rail.rect[3] - RAIL_PB, "{:?}", foot.rect);
        assert!(nav.rect[1] + nav.rect[3] <= foot.rect[1], "the pages end above it");
        assert!(has(&rt, "foot-version"));
        // Also while searching: the foot stays.
        let rt = mount_query(t, "dark");
        assert!(has(&rt, "s-foot"));
    }
}

#[test]
fn blocks_settings_page_the_field_is_named_by_the_search_string() {
    let rt = mount_query(both()[0], "");
    let input = inside(&rt, "s-search", "input");
    assert_eq!(input.label.as_deref(), Some("Search settings"));
    assert!(!has(&rt, "clear"), "no clear cross without text");
}

#[test]
fn blocks_settings_page_text_in_the_query_swaps_the_pages_for_ranked_results_in_groups() {
    for t in both() {
        let rt = mount_query(t, "a");
        assert!(!has(&rt, "s-nav") && !has(&rt, "s-pages") && !has(&rt, "s-nav-scroll"), "the pages give way");
        let list = info(&rt, "s-results");
        assert_eq!((list.role, list.label.as_deref()), ("listbox", Some("Search settings")));
        for (group, name) in [("s-group-pages", "Pages"), ("s-group-settings", "Settings")] {
            let node = a11y(&rt, group).unwrap_or_default();
            assert_eq!((node["role"].as_str(), node["name"].as_str()), (Some("group"), Some(name)), "{node}");
            assert_eq!(inside(&rt, group, &format!("{group}-heading")).text.as_deref(), Some(name));
            assert!(a11y(&rt, &format!("{group}-heading")).is_none(), "the group carries the name");
        }
        let y = |k: &str| info(&rt, k).rect[1];
        assert!(y("s-group-pages") < y("s-group-settings"), "Pages above Settings");
        assert!(y("s-result-appearance") < y("s-result-about"), "rank order within a group");
        assert!(y("s-result-about") < y("s-result-accent") && y("s-result-accent") < y("s-result-launch"));
        let first = info(&rt, "s-group-pages");
        assert_eq!(inside(&rt, "s-group-pages", "s-result-appearance").key.as_deref(), Some("s-result-appearance"));
        assert!(first.rect[1] <= y("s-result-appearance"));
    }
}

#[test]
fn blocks_settings_page_a_group_with_no_result_is_left_out() {
    let rt = mount_query(both()[0], "dark");
    assert!(has(&rt, "s-group-settings") && !has(&rt, "s-group-pages"), "only a keyword hit: a setting");
    let rt = mount_query(both()[0], "about");
    assert!(has(&rt, "s-group-pages") && !has(&rt, "s-group-settings"), "only a page");
}

#[test]
fn blocks_settings_page_a_result_is_an_option_named_by_its_title_described_by_where_it_is() {
    for t in both() {
        let rt = mount_query(t, "dark");
        let row = info(&rt, "s-result-theme");
        assert_eq!((row.role, row.label.as_deref(), row.rect[3]), ("option", Some("Theme"), RESULT_H));
        let node = a11y(&rt, "s-result-theme").unwrap_or_default();
        assert_eq!(
            (node["name"].as_str(), node["description"].as_str(), node["position"].as_u64()),
            (Some("Theme"), Some("Appearance"), Some(1)),
            "{node}"
        );
        for part in ["title", "location"] {
            assert!(a11y(&rt, &format!("s-result-theme-{part}")).is_none(), "{part} is out of the tree");
        }
        assert_eq!(inside(&rt, "s-result-theme", "s-result-theme-title").text.as_deref(), Some("Theme"));
        let place = inside(&rt, "s-result-theme", "s-result-theme-location");
        assert_eq!((place.text.as_deref(), place.text_color), (Some("Appearance"), Some(t.p.muted)));
        assert!(place.rect[0] > inside(&rt, "s-result-theme", "s-result-theme-title").rect[0], "after the title");
    }
}

#[test]
fn blocks_settings_page_a_result_without_a_location_has_no_description_or_place() {
    let rt = mount_query(both()[0], "accent");
    let node = a11y(&rt, "s-result-accent").unwrap_or_default();
    assert!(node.get("description").is_none(), "{node}");
    assert!(!has(&rt, "s-result-accent-location"));
}

#[test]
fn blocks_settings_page_one_result_is_lit_the_first_unless_the_app_says_otherwise() {
    for t in both() {
        let mut rt = mount_query(t, "a");
        let lit = |rt: &Runtime<Demo>, id: &str| info(rt, &format!("s-result-{id}")).item_selected;
        assert!(lit(&rt, "appearance") && !lit(&rt, "about") && !lit(&rt, "accent"));
        assert_eq!(info(&rt, "s-result-appearance").fill, t.p.layer3);
        assert_eq!(info(&rt, "s-result-about").fill, Color::TRANSPARENT);
        rt.update(|s, _| s.lit = Some("accent".to_owned()));
        rt.frame(0.0);
        assert!(lit(&rt, "accent") && !lit(&rt, "appearance"));
        rt.update(|s, _| s.lit = Some("not-a-result".to_owned()));
        rt.frame(0.0);
        assert!(lit(&rt, "appearance"), "a light on nothing falls to the first");
    }
}

#[test]
fn blocks_settings_page_no_hit_says_so_in_one_line() {
    for t in both() {
        let rt = mount_query(t, "zzz");
        let line = info(&rt, "s-empty");
        assert_eq!(line.role, "status");
        assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("No settings match") && e.text_color == Some(t.p.muted)));
        assert!(!has(&rt, "s-results") && !has(&rt, "s-nav"));
    }
}

#[test]
fn blocks_settings_page_a_blank_query_is_no_query() {
    for query in ["   ", " \t"] {
        let rt = mount_query(both()[0], query);
        assert!(has(&rt, "s-nav") && !has(&rt, "s-results") && !has(&rt, "s-empty"), "{query:?}");
    }
}

#[test]
fn blocks_settings_page_down_and_up_ask_for_the_next_result_and_stop_at_the_ends() {
    let mut rt = mount_query(both()[0], "a");
    focus_field(&mut rt);
    press(&mut rt, Key::Up);
    assert!(rt.state.log.is_empty(), "the first is lit: nowhere to go");
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Down);
    assert_eq!(rt.state.log, ["move about", "move accent"]);
    for _ in 0..8 {
        press(&mut rt, Key::Down);
    }
    assert_eq!(rt.state.lit.as_deref(), Some("theme"), "the last stays lit: {:?}", rt.state.log);
    let n = rt.state.log.len();
    press(&mut rt, Key::Down);
    assert_eq!(rt.state.log.len(), n, "not asked to stay");
    press(&mut rt, Key::Up);
    assert_eq!(rt.state.log.last().map(String::as_str), Some("move launch"));
    assert!(inside(&rt, "s-search", "input").focused, "focus stays in the field while the light moves");
}

#[test]
fn blocks_settings_page_enter_opens_the_lit_result_or_the_first() {
    let mut rt = mount_query(both()[1], "a");
    focus_field(&mut rt);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.log, ["open appearance"], "the first when none is lit");
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.log.last().map(String::as_str), Some("open accent"));
}

#[test]
fn blocks_settings_page_escape_clears_a_query_and_the_pages_come_back() {
    let mut rt = mount_query(both()[0], "dark");
    focus_field(&mut rt);
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.log, ["clear"]);
    assert!(has(&rt, "s-nav") && !has(&rt, "s-results"));
}

#[test]
fn blocks_settings_page_the_keys_are_the_fields_while_there_is_no_query() {
    let mut rt = mount_query(both()[0], "");
    focus_field(&mut rt);
    for key in [Key::Escape, Key::Down, Key::Up, Key::Enter] {
        press(&mut rt, key);
    }
    assert!(rt.state.log.is_empty(), "{:?}", rt.state.log);
}

#[test]
fn blocks_settings_page_escape_clears_a_query_of_only_spaces_and_the_rest_is_the_fields() {
    let mut rt = mount_query(both()[0], "  ");
    focus_field(&mut rt);
    for key in [Key::Down, Key::Up, Key::Enter] {
        press(&mut rt, key);
    }
    assert!(rt.state.log.is_empty(), "blank is no query: {:?}", rt.state.log);
    assert!(has(&rt, "s-nav") && !has(&rt, "s-results") && !has(&rt, "s-empty"), "still the pages");
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.log, ["clear"], "the field holds text, so Escape empties it");
    assert!(rt.state.query.text.is_empty());
}

#[test]
fn blocks_settings_page_the_keys_leave_the_cross_its_own_enter() {
    let mut rt = mount_query(both()[0], "dark");
    focus_field(&mut rt);
    press(&mut rt, Key::Tab);
    assert!(inside(&rt, "s-search", "clear").focused, "Tab reaches the cross");
    press(&mut rt, Key::Down);
    assert!(rt.state.log.is_empty(), "the light does not move from the cross: {:?}", rt.state.log);
    press(&mut rt, Key::Enter);
    assert!(rt.state.log.is_empty(), "Enter on the cross opens nothing: {:?}", rt.state.log);
    press(&mut rt, Key::Text(" ".into()));
    assert_eq!(rt.state.log, ["clear"], "Space presses the cross, as a button's");
}

#[test]
fn blocks_settings_page_no_key_is_the_lights_while_an_input_method_composes() {
    let mut rt = mount_query(both()[0], "a");
    focus_field(&mut rt);
    rt.ime(Ime::Preedit("か".into(), Some((0, 3)), Vec::new()));
    rt.frame(0.0);
    assert!(rt.state.query.is_composing(), "the field is composing");
    for key in [Key::Down, Key::Up, Key::Enter, Key::Escape] {
        press(&mut rt, key);
    }
    assert!(rt.state.log.iter().all(|l| l == "query"), "{:?}", rt.state.log);
}

#[test]
fn blocks_settings_page_escape_with_a_modifier_is_not_a_clear() {
    let mut rt = mount_query(both()[0], "dark");
    focus_field(&mut rt);
    for mods in [
        Mods { shift: true, ..Mods::default() },
        Mods { alt: true, ..Mods::default() },
        Mods { ctrl: true, ..Mods::default() },
        Mods { cmd: true, ..Mods::default() },
        Mods { logo: true, ..Mods::default() },
    ] {
        press_with(&mut rt, Key::Escape, mods);
    }
    assert!(rt.state.log.is_empty(), "{:?}", rt.state.log);
    assert_eq!(rt.state.query.text, "dark");
}

#[test]
fn blocks_settings_page_no_results_leave_the_arrows_and_enter_to_the_field_but_escape_clears() {
    let mut rt = mount_query(both()[0], "zzz");
    focus_field(&mut rt);
    for key in [Key::Down, Key::Up, Key::Enter] {
        press(&mut rt, key);
    }
    assert!(rt.state.log.is_empty());
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.log, ["clear"]);
}

#[test]
fn blocks_settings_page_a_chord_is_not_the_lights() {
    let mut rt = mount_query(both()[0], "a");
    focus_field(&mut rt);
    for mods in [Mods { shift: true, ..Mods::default() }, Mods { alt: true, ..Mods::default() }, Mods { ctrl: true, ..Mods::default() }] {
        press_with(&mut rt, Key::Down, mods);
    }
    assert!(rt.state.log.is_empty(), "{:?}", rt.state.log);
}

#[test]
fn blocks_settings_page_typing_runs_on_query_and_keeps_focus() {
    let mut rt = mount_query(both()[0], "");
    focus_field(&mut rt);
    rt.update(|s, _| s.lit = Some("x".to_owned()));
    press(&mut rt, Key::Text("t".into()));
    assert_eq!(rt.state.query.text, "t");
    assert_eq!((rt.state.log.as_slice(), rt.state.lit.as_deref()), (["query".to_owned()].as_slice(), None));
    assert!(has(&rt, "s-results"), "text opens the results");
    assert!(inside(&rt, "s-search", "input").focused);
}

#[test]
fn blocks_settings_page_the_cross_clears_and_a_press_on_a_result_opens_it_by_id() {
    let mut rt = mount_query(both()[0], "dark");
    click_on(&mut rt, "clear");
    assert_eq!(rt.state.log, ["clear"]);
    let mut rt = mount_query(both()[0], "a");
    click_on(&mut rt, "s-result-launch");
    assert_eq!(rt.state.log, ["move launch", "open launch"], "the pointer lit it on its way in");
}

#[test]
fn blocks_settings_page_a_pointer_over_an_unlit_result_asks_to_light_it() {
    let mut rt = mount_query(both()[0], "a");
    let r = info(&rt, "s-result-accent").rect;
    rt.pointer_move(r[0] + 8.0, r[1] + r[3] / 2.0);
    rt.frame(0.0);
    assert_eq!(rt.state.log, ["move accent"]);
    assert!(info(&rt, "s-result-accent").item_selected);
    let r = info(&rt, "s-result-accent").rect;
    rt.pointer_move(r[0] + 9.0, r[1] + r[3] / 2.0);
    rt.frame(0.0);
    assert_eq!(rt.state.log, ["move accent"], "the lit one is not asked again");
}

#[test]
fn blocks_settings_page_a_pointer_at_rest_does_not_take_the_light_from_the_keys() {
    for t in both() {
        let mut s = demo(t, "extra");
        s.entries = 40;
        let mut rt = mount_with(s);
        focus_field(&mut rt);
        let r = info(&rt, "s-result-extra3").rect;
        rt.pointer_move(r[0] + 8.0, r[1] + r[3] / 2.0);
        rt.frame(0.0);
        assert_eq!(rt.state.lit.as_deref(), Some("extra3"), "the pointer lit the row it moved onto");
        rt.state.log.clear();
        for _ in 0..25 {
            press(&mut rt, Key::Down);
        }
        for _ in 0..60 {
            rt.frame(0.016);
        }
        assert!(info(&rt, "s-result-extra3").rect[1] != r[1], "the list scrolled under the pointer");
        let want: Vec<String> = (4..29).map(|i| format!("move extra{i}")).collect();
        assert_eq!(rt.state.log, want, "only the keys moved the light, though rows slid under the pointer");
        assert_eq!(rt.state.lit.as_deref(), Some("extra28"));
    }
}

#[test]
fn blocks_settings_page_the_light_is_revealed_in_a_long_list() {
    for t in both() {
        let mut s = demo(t, "extra");
        s.entries = 40;
        let mut rt = mount_with(s);
        focus_field(&mut rt);
        for _ in 0..25 {
            press(&mut rt, Key::Down);
        }
        for _ in 0..30 {
            rt.frame(0.016);
        }
        assert_eq!(rt.state.lit.as_deref(), Some("extra25"));
        let (view, row) = (info(&rt, "s-results-scroll").rect, info(&rt, "s-result-extra25"));
        assert!(row.item_selected);
        assert!(row.rect[1] >= view[1] - 0.5 && row.rect[1] + row.rect[3] <= view[1] + view[3] + 0.5, "in sight: {:?} in {:?}", row.rect, view);
        assert!(inside(&rt, "s-search", "input").focused);
    }
}

#[test]
fn blocks_settings_page_a_repeated_id_keeps_the_first_page_and_entry() {
    fn dup(s: &Demo, _: &mut Cx<Demo>) -> El {
        let block = SettingsPage::new("s", "Settings")
            .pages([PageItem::new("a", "First"), PageItem::new("a", "Second"), PageItem::new("b", "Other")])
            .current("a")
            .entries([
                SettingsEntry::setting("x", "Dark one", "L"),
                SettingsEntry::setting("x", "Dark two", "L"),
                SettingsEntry::setting("y", "Dark three", "L"),
            ])
            .query(&s.query)
            .build(s.t);
        el().key("window").w_full().h_full().child(block)
    }
    let t = both()[0];
    let mut rt = Runtime::new(demo(t, ""), dup, WIN, Env::new(false, 2.0));
    rt.frame(0.0);
    assert_eq!(count(&rt, "s-page-a"), 1);
    assert_eq!(info(&rt, "s-page-a").label.as_deref(), Some("First"));
    assert_eq!(info(&rt, "s-detail").label.as_deref(), Some("First"));
    rt.update(|s, _| s.query = TextEdit::new("dark"));
    rt.frame(0.0);
    assert_eq!(count(&rt, "s-result-x"), 1);
    assert_eq!(info(&rt, "s-result-x").label.as_deref(), Some("Dark one"));
    assert_eq!(count(&rt, "s-result-y"), 1);
}

#[test]
fn blocks_settings_page_no_app_id_takes_one_of_the_blocks_own_keys() {
    fn tricky(s: &Demo, _: &mut Cx<Demo>) -> El {
        let ids = [
            "rail",
            "title",
            "search",
            "nav",
            "pages",
            "foot",
            "results",
            "results-scroll",
            "body",
            "empty",
            "detail",
            "list",
            "group-pages",
            "group-settings",
        ];
        let block = SettingsPage::new("s", "Settings")
            .pages(ids.iter().map(|i| PageItem::new(*i, *i)))
            .current("rail")
            .entries(ids.iter().map(|i| SettingsEntry::setting(*i, format!("Dark {i}"), "Where")))
            .query(&s.query)
            .build(s.t);
        el().key("window").w_full().h_full().child(block)
    }
    let t = both()[0];
    for query in ["", "dark"] {
        let mut rt = Runtime::new(demo(t, query), tricky, WIN, Env::new(false, 2.0));
        rt.frame(0.0);
        let mut keys: Vec<String> =
            rt.elements().iter().filter(|e| !e.exiting).filter_map(|e| e.key.clone()).filter(|k| k.starts_with("s-")).collect();
        let total = keys.len();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), total, "every key once ({query:?})");
        if query.is_empty() {
            assert_eq!(count(&rt, "s-rail"), 1);
            assert!(has(&rt, "s-page-rail") && has(&rt, "s-page-detail") && has(&rt, "s-pages") && has(&rt, "s-body"));
        } else {
            assert!(has(&rt, "s-result-results") && has(&rt, "s-result-empty") && has(&rt, "s-results-scroll"));
            assert_eq!(count(&rt, "s-results"), 1);
        }
    }
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "two state types")]
fn blocks_settings_page_callbacks_over_two_state_types_are_refused_in_debug() {
    struct Other;
    let _ = SettingsPage::new("s", "Settings").on_page(|_: &mut Demo, _: &str, _: &mut Tx| {}).on_clear(|_: &mut Other, _: &mut Tx| {});
}

#[test]
fn blocks_settings_page_sizes_are_tokens() {
    assert_eq!((RAIL_W, CONTENT_MAX, RESULT_H), (240.0, 640.0, SPACE.xxl));
    assert_eq!((RAIL_PX, RAIL_PT, RAIL_PB, RAIL_GAP), (SPACE.md, SPACE.xxxl, SPACE.md, SPACE.md));
    assert_eq!(RESULT_RADIUS, RADIUS.md);
}
