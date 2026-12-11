use super::*;
use crate::composer::Composer;
use crate::suggest::{Nav, Trigger, apply_edit, filter, route, step};
use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime, TextEdit, col, el};
use sleipnir_ui::elements::testing::{a11y, both, click, info, inside};
use sleipnir_ui::icons;

/// A window with a composer at its foot and, while a trigger is at its caret, the list over it.
struct Demo {
    t: Theme<'static>,
    edit: TextEdit,
    items: Vec<Item>,
    active: Option<usize>,
    closed: bool,
    searching: bool,
    open: bool,
    log: Vec<String>,
}

fn commands() -> Vec<Item> {
    vec![
        Item::new("clear", "clear").detail("Clear the conversation").keys(["Ctrl", "L"]),
        Item::new("compact", "compact").detail("Summarise to free room").icon(&icons::CODE),
        Item::new("review", "review").detail("Review the changes"),
        Item::new("model", "model").detail("Switch model").keys(["Ctrl", "M"]),
    ]
}

fn files() -> Vec<Item> {
    ["main.rs", "lib.rs", "mod.rs", "README.md"].into_iter().map(|f| Item::new(f, f).detail("src").icon(&icons::FILE_DOCUMENT)).collect()
}

fn demo(t: Theme<'static>, text: &str, items: Vec<Item>) -> Demo {
    Demo { t, edit: TextEdit::new(text), items, active: Some(0), closed: false, searching: false, open: true, log: Vec::new() }
}

fn keys(s: &mut Demo, ev: &KeyEvent, _: &mut Tx) -> bool {
    let Some(open) = Trigger::of(&s.edit).filter(|_| !s.closed) else { return false };
    let kept: Vec<Item> = filter(&s.items, &open.query).into_iter().cloned().collect();
    match route(ev, s.edit.is_composing()) {
        Some(Nav::Move(d)) => {
            s.active = step(s.active, kept.len(), d);
            true
        }
        Some(Nav::Pick) if !kept.is_empty() => {
            apply_edit(&mut s.edit, &open, &kept[s.active.unwrap_or(0).min(kept.len() - 1)]);
            true
        }
        Some(Nav::Close) => {
            s.closed = true;
            true
        }
        _ => false,
    }
}

fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
    let mut layer = Vec::new();
    let composer = Composer::new("c", &s.edit)
        .on_edit(|s: &mut Demo| &mut s.edit)
        .on_submit(|s: &mut Demo, _: &mut Tx| s.log.push(format!("submit {}", s.edit.text)))
        .on_key(keys)
        .build(s.t);
    if let Some(open) = Trigger::of(&s.edit).filter(|_| !s.closed) {
        let kept = filter(&s.items, &open.query);
        Suggestions::new("s", "c")
            .kind(open.kind)
            .items(kept)
            .active(s.active)
            .searching(s.searching)
            .open(s.open)
            .on_pick(|s: &mut Demo, id: &str, _: &mut Tx| s.log.push(format!("pick {id}")))
            .on_active(|s: &mut Demo, i| s.active = Some(i))
            .on_close(|s: &mut Demo| s.closed = true)
            .build(s.t, &mut layer);
    }
    el().key("window").w_full().h_full().child(col().w_full().h_full().child(el().grow(1.0)).child(composer)).children(layer)
}

const WIN: (f32, f32) = (520.0, 480.0);

fn mount_with(state: Demo) -> Runtime<Demo> {
    let t = state.t;
    let mut rt = Runtime::new(state, view, WIN, Env::new(t.dark(), 2.0));
    for _ in 0..90 {
        rt.frame(1.0 / 60.0);
    }
    rt
}

fn mount(t: Theme<'static>, text: &str, items: Vec<Item>) -> Runtime<Demo> {
    mount_with(demo(t, text, items))
}

fn settle(rt: &mut Runtime<Demo>) {
    for _ in 0..90 {
        rt.frame(1.0 / 60.0);
    }
}

fn press(rt: &mut Runtime<Demo>, key: Key) {
    rt.key(KeyEvent { key, mods: Mods::default() });
    settle(rt);
}

fn type_text(rt: &mut Runtime<Demo>, text: &str) {
    for ch in text.chars() {
        press(rt, Key::Text(ch.to_string()));
    }
}

fn has(rt: &Runtime<Demo>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

/// The field focused by a press in it (the list's scrim is outside its rows, over the window:
/// the field is clicked while no list is open).
fn focus(rt: &mut Runtime<Demo>) {
    click(rt, "c-text");
    settle(rt);
    assert!(inside(rt, "c-text", "input").focused, "the field holds focus");
}

/// Frames of 1/60 s until nothing moves, at most 600; how many it took.
fn frames_to_rest(rt: &mut Runtime<Demo>) -> usize {
    (0..600).position(|_| !rt.frame(1.0 / 60.0)).unwrap_or(600)
}

#[test]
fn chat_suggest_view_sizes_are_whole_rows_and_a_peek_in_a_row_the_kit_draws() {
    assert_eq!(SUGGEST_MAX_H, 8.0 * 28.0 + 14.0);
    assert_eq!(SUGGEST_GAP, 8.0);
    let k = both()[0].k;
    let row = k.metrics.popup_row.map_or(28.0, |m| m.height);
    assert_eq!(row, SUGGEST_ROW_H, "the kit's popup row is the height the cap is counted in");
}

#[test]
fn chat_suggest_view_row_label_gives_a_command_its_slash_and_a_mention_none() {
    assert_eq!(row_label(Kind::Command, "clear"), "/clear");
    assert_eq!(row_label(Kind::Mention, "main.rs"), "main.rs");
    assert_eq!(row_label(Kind::Command, ""), "/");
}

#[test]
fn chat_suggest_view_list_width_is_the_boxs_or_the_default_when_it_is_not_measured() {
    assert_eq!(list_width(Some(496.0)), 496.0);
    for bad in [None, Some(0.0), Some(-3.0), Some(f32::NAN), Some(f32::INFINITY)] {
        assert_eq!(list_width(bad), SUGGEST_W, "{bad:?}");
    }
}

#[test]
fn chat_suggest_view_commands_are_named_by_their_heading_and_each_row_by_its_label() {
    for t in both() {
        let rt = mount(t, "/", commands());
        let list = rt.elements().into_iter().find(|e| e.role == "listbox").unwrap_or_else(|| panic!("a listbox"));
        assert_eq!(list.label.as_deref(), Some("Commands"));
        for (id, label) in [("clear", "/clear"), ("compact", "/compact"), ("review", "/review"), ("model", "/model")] {
            let row = info(&rt, &format!("s-option-{id}"));
            assert_eq!((row.role, row.label.as_deref()), ("option", Some(label)), "{id}");
        }
    }
}

#[test]
fn chat_suggest_view_mentions_are_headed_mentions_and_their_labels_have_no_sign() {
    let rt = mount(both()[1], "see @m", files());
    let list = rt.elements().into_iter().find(|e| e.role == "listbox").unwrap_or_else(|| panic!("a listbox"));
    assert_eq!(list.label.as_deref(), Some("Mentions"));
    assert_eq!(info(&rt, "s-option-main.rs").label.as_deref(), Some("main.rs"));
    assert!(has(&rt, "s-option-mod.rs") && has(&rt, "s-option-README.md"), "'m' is inside README.md's label");
    assert!(!has(&rt, "s-option-lib.rs"), "and not in lib.rs");
}

#[test]
fn chat_suggest_view_a_row_is_an_icon_the_label_a_muted_detail_and_the_keys() {
    for t in both() {
        let rt = mount(t, "/", commands());
        let clear = a11y(&rt, "s-option-clear").unwrap_or_default();
        assert_eq!(clear.get("description").and_then(|d| d.as_str()), Some("Clear the conversation"), "{clear}");
        let (row, keys) = (info(&rt, "s-option-clear"), inside(&rt, "s-option-clear", "keys"));
        assert!(keys.rect[0] > row.rect[0] + row.rect[2] / 2.0, "the keys end the row");
        assert_eq!(keys.label.as_deref(), Some("Ctrl L"), "read as one chord");
        let compact = inside(&rt, "s-option-compact", "icon");
        assert!(compact.rect[0] < info(&rt, "s-option-compact").rect[0] + 16.0, "the icon starts it");
        assert_eq!(rt.elements().iter().filter(|e| e.key.as_deref() == Some("keys")).count(), 2, "only the rows that have keys draw them");
    }
}

#[test]
fn chat_suggest_view_sits_8_pt_above_the_composer_box_and_is_as_wide_as_it() {
    for t in both() {
        let rt = mount(t, "/", commands());
        let (list, boxed) = (info(&rt, "s-content"), info(&rt, "c-box"));
        assert!((list.rect[2] - boxed.rect[2]).abs() <= 1.0, "list {} wide, box {}", list.rect[2], boxed.rect[2]);
        assert!((list.rect[0] - boxed.rect[0]).abs() <= 1.0, "it starts where the box does");
        let gap = boxed.rect[1] - (list.rect[1] + list.rect[3]);
        assert!((gap - SUGGEST_GAP).abs() <= 1.0, "{gap} between them");
        assert!(boxed.rect[2] != SUGGEST_W, "the window is not the default width, so the box's was read");
    }
}

#[test]
fn chat_suggest_view_height_is_the_rows_up_to_whole_rows_and_a_peek() {
    let rt = mount(both()[0], "/", commands());
    assert_eq!(info(&rt, "viewport").rect[3], 4.0 * SUGGEST_ROW_H, "four rows are four rows");
    let many: Vec<Item> = (0..30).map(|i| Item::new(format!("c{i}"), format!("cmd{i}"))).collect();
    let rt = mount(both()[0], "/", many);
    assert_eq!(info(&rt, "viewport").rect[3], SUGGEST_MAX_H, "thirty rows stop at eight and a peek");
}

#[test]
fn chat_suggest_view_says_no_matches_when_nothing_is_left() {
    let rt = mount(both()[0], "/zzz", commands());
    assert!(!rt.elements().iter().any(|e| e.role == "option"), "no rows");
    assert!(has(&rt, "empty"));
    assert_eq!(info(&rt, "empty").rect[3], SUGGEST_ROW_H);
    assert!(rt.accessibility_json().to_string().contains("No matches"));
}

#[test]
fn chat_suggest_view_while_searching_a_dimmed_last_row_says_so_and_cannot_be_picked() {
    let mut rt = mount_with(Demo { searching: true, ..demo(both()[0], "see @m", files()) });
    let searching = info(&rt, "s-option-\u{1}searching");
    assert_eq!(searching.label.as_deref(), Some("Searching"));
    let last = info(&rt, "s-option-README.md");
    assert!(searching.rect[1] > last.rect[1], "after the last real row");
    click(&mut rt, "s-option-\u{1}searching");
    assert!(rt.state.log.iter().all(|l| !l.contains("searching")), "{:?}", rt.state.log);
    // No rows yet and searching: the one line, not the empty one.
    let rt = mount_with(Demo { searching: true, ..demo(both()[0], "see @zzz", files()) });
    assert!(has(&rt, "s-option-\u{1}searching"));
    assert!(info(&rt, "empty").rect[3] == 0.0, "the empty line is shut");
}

#[test]
fn chat_suggest_view_a_press_picks_a_row_hover_highlights_and_a_press_outside_closes() {
    let mut rt = mount(both()[0], "/", commands());
    click(&mut rt, "s-option-review");
    assert_eq!(rt.state.log, ["pick review"]);
    let r = info(&rt, "s-option-model").rect;
    rt.pointer_move(r[0] + 4.0, r[1] + r[3] / 2.0);
    settle(&mut rt);
    assert_eq!(rt.state.active, Some(3), "the model row is the fourth");
    rt.pointer_down(4.0, 4.0);
    rt.pointer_up(4.0, 4.0);
    settle(&mut rt);
    assert!(rt.state.closed, "a press away from the list closed it");
    assert!(!has(&rt, "s-content"));
}

#[test]
fn chat_suggest_view_a_press_on_the_lists_own_edge_neither_closes_nor_picks_and_it_names_no_button() {
    let mut rt = mount(both()[0], "/", commands());
    let r = info(&rt, "s-content").rect;
    let (x, y) = (r[0] + 2.0, r[1] + 2.0);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert!(!rt.state.closed && rt.state.log.is_empty(), "{:?}", rt.state.log);
    assert_eq!(info(&rt, "s-content").role, "none", "the surface is no unnamed control");
    assert!(!rt.elements().iter().any(|e| e.role == "button" && e.label.is_none()), "every control is named");
}

#[test]
fn chat_suggest_view_closed_draws_nothing() {
    let rt = mount_with(Demo { open: false, ..demo(both()[0], "/", commands()) });
    assert!(!has(&rt, "s-content") && !has(&rt, "s-scrim"));
}

#[test]
fn chat_suggest_view_the_highlight_is_the_apps_and_moves_with_it() {
    let mut rt = mount(both()[0], "/", commands());
    let fill = |rt: &Runtime<Demo>, id: &str| info(rt, &format!("s-option-{id}")).fill;
    let lit = fill(&rt, "clear");
    assert_ne!(lit, fill(&rt, "review"), "the first row is lit");
    rt.update(|s, _| s.active = Some(2));
    settle(&mut rt);
    assert_eq!(fill(&rt, "review"), lit, "the third is now");
    assert_ne!(fill(&rt, "clear"), lit);
}

#[test]
fn chat_suggest_view_typing_a_slash_opens_the_list_and_arrows_enter_and_escape_steer_it() {
    for t in both() {
        let mut rt = mount(t, "", commands());
        focus(&mut rt);
        assert!(!has(&rt, "s-content"), "nothing typed, no list");
        type_text(&mut rt, "/");
        assert!(has(&rt, "s-content"), "a slash at the start opens commands");
        press(&mut rt, Key::Down);
        assert_eq!(rt.state.active, Some(1));
        press(&mut rt, Key::Up);
        press(&mut rt, Key::Up);
        assert_eq!(rt.state.active, Some(3), "up from the first loops to the last");
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.edit.text, "/model ", "Enter picks the highlighted row into the text");
        assert!(rt.state.log.is_empty(), "and does not send: {:?}", rt.state.log);
        assert!(!has(&rt, "s-content"), "a space after the name closes the list");
    }
}

#[test]
fn chat_suggest_view_tab_picks_too_and_the_query_narrows_the_rows() {
    let mut rt = mount(both()[0], "", commands());
    focus(&mut rt);
    type_text(&mut rt, "/re");
    assert!(has(&rt, "s-option-review") && !has(&rt, "s-option-clear"));
    rt.update(|s, _| s.active = Some(0));
    press(&mut rt, Key::Tab);
    assert_eq!(rt.state.edit.text, "/review ");
}

#[test]
fn chat_suggest_view_escape_closes_the_list_and_keeps_the_text_and_enter_then_sends() {
    let mut rt = mount(both()[0], "", commands());
    focus(&mut rt);
    type_text(&mut rt, "/c");
    press(&mut rt, Key::Escape);
    assert!(rt.state.closed && !has(&rt, "s-content"));
    assert_eq!(rt.state.edit.text, "/c");
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.log, ["submit /c"], "with no list open Enter is the composer's");
}

#[test]
fn chat_suggest_view_enter_with_nothing_to_pick_is_not_taken() {
    let mut rt = mount(both()[0], "", commands());
    focus(&mut rt);
    type_text(&mut rt, "/zzz");
    assert!(has(&rt, "empty"));
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.log, ["submit /zzz"]);
}

#[test]
fn chat_suggest_view_a_mention_in_the_middle_of_a_line_picks_in_place() {
    let mut rt = mount(both()[0], "", files());
    focus(&mut rt);
    type_text(&mut rt, "look at @ma");
    assert!(has(&rt, "s-option-main.rs"));
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.edit.text, "look at @main.rs ");
}

#[test]
fn chat_suggest_view_an_input_methods_keys_are_not_the_lists() {
    let mut rt = mount(both()[0], "", commands());
    focus(&mut rt);
    type_text(&mut rt, "/");
    rt.ime(rune::Ime::Preedit("か".into(), Some((0, 3)), Vec::new()));
    settle(&mut rt);
    assert!(rt.state.edit.is_composing());
    press(&mut rt, Key::Down);
    assert_eq!(rt.state.active, Some(0), "Down chose among the input method's candidates");
    assert_eq!(rt.state.edit.text, "/", "and nothing was picked");
}

#[test]
fn chat_suggest_view_rests_at_once_under_reduce_motion() {
    let mut calm = mount(both()[0], "/", commands());
    calm.set_system_reduced_motion(true);
    calm.update(|s, _| s.active = Some(1));
    let calm_frames = frames_to_rest(&mut calm);
    assert!(calm_frames < 600, "it comes to rest");
    let mut lively = mount(both()[0], "/", commands());
    lively.update(|s, _| s.active = Some(1));
    assert!(calm_frames <= frames_to_rest(&mut lively), "reduced motion is no slower to rest: {calm_frames}");
    assert!(has(&calm, "s-content"));
}

#[test]
fn chat_suggest_view_a_huge_label_and_detail_reach_the_shaper_capped() {
    let huge = "a".repeat(1 << 16);
    let rt = mount(both()[0], "@a", vec![Item::new("big", huge.clone()).detail(format!("{huge}\n{huge}"))]);
    let longest = rt.elements().iter().filter_map(|e| e.text.as_ref().or(e.label.as_ref()).map(String::len)).max().unwrap_or(0);
    assert!(longest <= crate::card::plain::LINE_MAX * 4 + 4, "every text and name is cut to a line: {longest} bytes");
    assert!(has(&rt, "s-option-big"), "the row is still there");
}
