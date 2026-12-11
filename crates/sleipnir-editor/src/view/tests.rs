use std::ops::Range;

use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime};
use sleipnir_ui::elements::testing::{a11y, both, click, info};

use super::*;
use crate::doc::LineRange;

/// What the window holds: the theme and the doc, the matches the view lights, and whether the
/// doc is wired to the state.
struct Demo {
    t: Theme<'static>,
    doc: CodeDoc,
    found: Vec<Range<usize>>,
    active: Option<usize>,
    wired: bool,
}

const WIN: (f32, f32) = (480.0, 360.0);
const FRAME: f64 = 1.0 / 60.0;
/// The most frames a window may take to come to rest.
const REST: usize = 600;
/// Six lines: a tab, a string, a final empty one.
const SRC: &str = "fn main() {\n    let x = 1;\n\tlet y = \"two\";\n    println!(\"{x}\");\n}\n";

fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
    let v = CodeView::new("v", &s.doc).matches(s.found.clone(), s.active);
    let v = if s.wired { v.on_doc(|s: &mut Demo| &mut s.doc) } else { v };
    // Something to Tab to once the list is left.
    let after = rune::el().key("after").size(10.0, 10.0).focusable(true);
    col().key("window").w_full().h_full().child(v.build(s.t)).child(after)
}

fn mount_doc(t: Theme<'static>, doc: CodeDoc) -> Runtime<Demo> {
    let state = Demo { t, doc, found: Vec::new(), active: None, wired: true };
    let mut rt = Runtime::new(state, view, WIN, Env::new(t.dark(), 2.0));
    rt.frame(0.0);
    rt
}

fn mount(t: Theme<'static>) -> Runtime<Demo> {
    mount_doc(t, CodeDoc::with_text("main.rs", SRC))
}

#[test]
fn editor_view_keeps_a_finds_matches_without_a_copy() {
    let doc = CodeDoc::with_text("main.rs", SRC);
    let shared: std::rc::Rc<[Range<usize>]> = vec![0..2, 16..17].into();
    let view = CodeView::new("v", &doc).matches(shared.clone(), Some(1));
    assert!(std::rc::Rc::ptr_eq(&view.matches.ranges, &shared), "in order and apart: kept as given");
    let untidy: std::rc::Rc<[Range<usize>]> = vec![16..17, 0..2].into();
    let view = CodeView::new("v", &doc).matches(untidy.clone(), Some(0));
    assert!(!std::rc::Rc::ptr_eq(&view.matches.ranges, &untidy), "out of order: put in order, a list of its own");
    assert_eq!(view.matches.in_line((16, 26)), [(0..1, true)], "the active one still the one given");
}

/// A doc of `n` lines `line 1` to `line n`.
fn numbered(n: usize) -> CodeDoc {
    CodeDoc::with_text("notes.txt", &(1..=n).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n"))
}

fn has(rt: &Runtime<Demo>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

/// How many rows are built.
fn rows_built(rt: &Runtime<Demo>) -> usize {
    rt.elements().iter().filter(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.starts_with("v-line-"))).count()
}

fn focused_row(rt: &Runtime<Demo>) -> Option<String> {
    rt.elements().into_iter().filter(|e| e.focused).filter_map(|e| e.key).find(|k| k.starts_with("v-line-"))
}

fn press_with(rt: &mut Runtime<Demo>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    for _ in 0..REST {
        if !rt.frame(FRAME) {
            return;
        }
    }
}

fn press(rt: &mut Runtime<Demo>, key: Key) {
    press_with(rt, key, Mods::default());
}

fn shift() -> Mods {
    Mods { shift: true, ..Mods::default() }
}

fn primary() -> Mods {
    Mods { cmd: true, ..Mods::default() }
}

fn centre(rt: &Runtime<Demo>, key: &str) -> (f32, f32) {
    let r = info(rt, key).rect;
    (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0)
}

fn settle(rt: &mut Runtime<Demo>) -> usize {
    (0..REST).position(|_| !rt.frame(FRAME)).expect("it comes to rest")
}

fn name(rt: &Runtime<Demo>, key: &str) -> Option<String> {
    a11y(rt, key).and_then(|n| n.get("name").and_then(|v| v.as_str()).map(str::to_owned))
}

fn role(rt: &Runtime<Demo>, key: &str) -> Option<String> {
    a11y(rt, key).and_then(|n| n.get("role").and_then(|v| v.as_str()).map(str::to_owned))
}

#[test]
fn editor_view_the_list_is_named_for_the_file_and_every_row_is_a_named_item() {
    for t in both() {
        let rt = mount(t);
        assert_eq!(role(&rt, "v-rows").as_deref(), Some("list"));
        assert_eq!(name(&rt, "v-rows").as_deref(), Some("Contents of main.rs"));
        for (n, said) in [(1, "Line 1: fn main() {"), (2, "Line 2: let x = 1;"), (3, "Line 3: let y = \"two\";"), (5, "Line 5: }"), (6, "Line 6: ")] {
            let key = format!("v-line-{n}");
            assert_eq!(role(&rt, &key).as_deref(), Some("list-item"), "{key}");
            assert_eq!(name(&rt, &key).as_deref(), Some(said), "{key}");
        }
        assert!(!has(&rt, "v-line-7"), "no row past the last line");
    }
}

#[test]
fn editor_view_a_long_line_is_named_with_a_capped_code() {
    let long = format!("{}end", "x".repeat(300));
    let rt = mount_doc(both()[0], CodeDoc::with_text("a.txt", &long));
    let said = name(&rt, "v-line-1").unwrap_or_default();
    assert!(said.starts_with("Line 1: xxx") && said.ends_with('…') && !said.contains("end"), "{said}");
    assert!(said.chars().count() < 150, "{}", said.chars().count());
}

#[test]
fn editor_view_numbers_sit_right_aligned_in_the_gutter_and_the_selected_ones_light() {
    for t in both() {
        let mut rt = mount_doc(t, numbered(12));
        let look = CodeLook::new(t);
        assert_eq!(info(&rt, "v-number-1").text.as_deref(), Some("1"));
        assert_eq!(info(&rt, "v-number-9").text.as_deref(), Some("9"));
        let right = |rt: &Runtime<Demo>, n: u32| {
            let r = info(rt, &format!("v-number-{n}")).rect;
            r[0] + r[2]
        };
        assert!((right(&rt, 1) - right(&rt, 9)).abs() < 0.01, "numbers end where the gutter's padding starts");
        let gutter = info(&rt, "v-gutter-1");
        assert!((gutter.rect[2] - gutter_w(&look, 3)).abs() < 0.01, "room for three digits: {}", gutter.rect[2]);
        assert!(right(&rt, 1) <= gutter.rect[0] + gutter.rect[2] - look.adv + 0.01, "a column after the number");
        assert_eq!(info(&rt, "v-number-3").text_color, Some(look.number), "faint");

        click(&mut rt, "v-gutter-3");
        assert_eq!(info(&rt, "v-number-3").text_color, Some(look.selected_number), "a selected row's number lights");
        assert_eq!(info(&rt, "v-number-4").text_color, Some(look.number));
    }
}

#[test]
fn editor_view_a_huge_line_is_drawn_cut_with_an_ellipsis_and_coloured_only_as_drawn() {
    use crate::doc::text::DRAW_MAX;
    let huge = format!("let s = \"{}\";\nfn after() {{}}", "a".repeat(DRAW_MAX * 64));
    let rt = mount_doc(both()[0], CodeDoc::with_text("big.rs", &huge));
    let drawn = info(&rt, "v-code-1").text.unwrap_or_default();
    assert!(drawn.len() <= DRAW_MAX + '…'.len_utf8() && drawn.ends_with('…'), "{} bytes", drawn.len());
    assert_eq!(info(&rt, "v-code-2").text.as_deref(), Some("fn after() {}"), "the next line is whole");
    let doc = CodeDoc::with_text("big.rs", &huge);
    let band = doc.band(0).expect("a band");
    assert!(band.line(1).iter().all(|(r, _)| r.end <= DRAW_MAX), "colour stops where drawing does");
    assert!(!band.line(2).is_empty(), "the line after a huge one is still coloured");
    let name = info(&rt, "v-line-1").label.unwrap_or_default();
    assert!(name.len() < 1_024, "the row's name is capped, not the whole line: {} bytes", name.len());
    let mut whole = CodeDoc::with_text("big.rs", &huge);
    whole.set_selection(Some(LineRange::line(1)));
    assert_eq!(whole.selected_text().map(|s| s.len()), huge.lines().next().map(str::len), "copy is the whole line");
    assert!(whole.columns() <= DRAW_MAX + 2, "the view is as wide as what is drawn");
}

#[test]
fn editor_view_code_is_drawn_with_tabs_expanded_in_the_code_face() {
    for t in both() {
        let rt = mount(t);
        let look = CodeLook::new(t);
        assert_eq!(info(&rt, "v-code-1").text.as_deref(), Some("fn main() {"));
        assert_eq!(info(&rt, "v-code-3").text.as_deref(), Some("    let y = \"two\";"), "a tab is four columns");
        let face = info(&rt, "v-code-1").text_style.expect("a text style");
        assert_eq!(face.size, look.mono.size, "the code face");
    }
}

#[test]
fn editor_view_matches_wash_their_text_and_the_active_one_is_stronger() {
    for t in both() {
        let look = CodeLook::new(t);
        let doc = CodeDoc::with_text("main.rs", SRC);
        let text = doc.text().to_owned();
        let lets: Vec<Range<usize>> = text.match_indices("let").map(|(i, s)| i..i + s.len()).collect();
        assert_eq!(lets.len(), 2);
        let matches = Matches::new(lets, Some(1));
        let rows = Rows {
            key: "v".into(),
            look_version: rows::look_version(&look),
            look: look.clone(),
            matches: matches.clone(),
            doc: doc.clone(),
            gutter: None,
            line: None,
        };
        let washed = |n: u32| {
            let found = matches.in_line(doc.line_range(n).expect("a line"));
            rows.code(n, &found).1.into_iter().filter_map(|s| s.bg).collect::<Vec<_>>()
        };
        assert!(washed(1).is_empty(), "no match on line one");
        assert_eq!(washed(2), [look.found], "the first let, quiet");
        assert_eq!(washed(3), [look.found_active], "the active one, stronger");
        assert!(washed(4).is_empty() && washed(5).is_empty());
        let (shown, spans) = rows.code(3, &matches.in_line(doc.line_range(3).expect("a line")));
        let lit = spans.iter().find(|s| s.bg.is_some()).expect("a wash");
        assert_eq!(&shown[lit.start as usize..lit.end as usize], "let", "after the tab expanded, the wash is still on its word");
    }
}

#[test]
fn editor_view_given_matches_the_view_builds_and_stays_at_rest() {
    let mut rt = mount(both()[1]);
    let text = rt.state.doc.text().to_owned();
    rt.update(|s, _| {
        s.found = text.match_indices('x').map(|(i, _)| i..i + 1).collect();
        s.active = Some(0);
    });
    settle(&mut rt);
    rt.update(|s, _| s.active = Some(1));
    settle(&mut rt);
    assert!(has(&rt, "v-line-2") && has(&rt, "v-line-4"), "the rows with matches are there");
}

#[test]
fn editor_view_a_press_on_a_number_selects_its_row_and_fills_it() {
    for t in both() {
        let mut rt = mount_doc(t, numbered(12));
        let look = CodeLook::new(t);
        assert_eq!(info(&rt, "v-line-3").fill, look.ground, "at rest a row is on the ground");
        click(&mut rt, "v-gutter-3");
        assert_eq!(rt.state.doc.selection(), Some(LineRange::line(3)));
        assert_eq!(info(&rt, "v-line-3").fill, look.selected);
        assert_eq!(info(&rt, "v-line-4").fill, look.ground);
        assert_eq!(info(&rt, "v-gutter-3").fill, look.selected, "the number cell too");
        click(&mut rt, "v-gutter-3");
        assert_eq!(rt.state.doc.selection(), None, "pressing the one selected line clears it");
        assert_eq!(info(&rt, "v-line-3").fill, look.ground);
    }
}

#[test]
fn editor_view_dragging_over_the_numbers_selects_the_rows_it_crosses_and_escape_puts_back() {
    let mut rt = mount_doc(both()[0], numbered(20));
    let (x, y) = centre(&rt, "v-gutter-2");
    let (_, y5) = centre(&rt, "v-gutter-5");
    rt.pointer_down(x, y);
    rt.pointer_move(x, y5);
    rt.frame(0.0);
    assert_eq!(rt.state.doc.selection(), Some(LineRange { start: 2, end: 5 }), "while held");
    rt.pointer_up(x, y5);
    rt.frame(0.0);
    assert_eq!(rt.state.doc.selection(), Some(LineRange { start: 2, end: 5 }), "kept on release");
    let look = CodeLook::new(both()[0]);
    for n in 2..=5 {
        assert_eq!(info(&rt, &format!("v-line-{n}")).fill, look.selected, "row {n}");
    }
    assert_eq!(info(&rt, "v-line-6").fill, look.ground);

    let (x, y8) = centre(&rt, "v-gutter-8");
    let (_, y10) = centre(&rt, "v-gutter-10");
    rt.pointer_down(x, y8);
    rt.pointer_move(x, y10);
    rt.frame(0.0);
    assert_eq!(rt.state.doc.selection(), Some(LineRange { start: 8, end: 10 }));
    press(&mut rt, Key::Escape);
    rt.pointer_up(x, y10);
    rt.frame(0.0);
    assert_eq!(rt.state.doc.selection(), Some(LineRange { start: 2, end: 5 }), "cancelled: what was selected is back");
}

#[test]
fn editor_view_a_click_on_code_selects_no_line_and_the_text_stays_selectable() {
    let mut rt = mount_doc(both()[0], numbered(12));
    click(&mut rt, "v-code-4");
    assert_eq!(rt.state.doc.selection(), None);
    assert_eq!(info(&rt, "v-line-4").fill, CodeLook::new(both()[0]).ground);
}

#[test]
fn editor_view_keep_cursor_in_moves_it_only_off_screen_to_the_first_line_in_sight() {
    use crate::view::wire::keep_cursor_in;
    let mut doc = numbered(1_000);
    doc.set_selection(Some(LineRange::line(3)));
    assert!(!keep_cursor_in(&mut doc, 0..2), "line 1 is in band 0, in sight");
    assert!(!keep_cursor_in(&mut doc, 3..3), "nothing in sight: left alone");
    assert!(keep_cursor_in(&mut doc, 3..5));
    assert_eq!(doc.cursor(), 4 * BAND_LINES as u32 + 1, "two bands in sight: the second's first line, inside the view");
    assert_eq!(doc.selection(), Some(LineRange::line(3)), "the selection stays");
    assert!(!keep_cursor_in(&mut doc, 4..5), "now in sight");
    assert!(keep_cursor_in(&mut doc, 6..7));
    assert_eq!(doc.cursor(), 6 * BAND_LINES as u32 + 1, "one band in sight: its first line");
}

#[test]
fn editor_view_scrolled_into_the_middle_of_a_band_tab_reaches_a_line_in_sight_without_scrolling() {
    for mods in [Mods::default(), shift()] {
        // Only band 10 in sight, half-way down it: the cursor moved to its first line, which is
        // far above the view.
        let mut rt = mount_doc(both()[0], numbered(5_000));
        let band = LINE_H * BAND_LINES as f32;
        rt.update(|_, tx| tx.scroll_to_y(scroll_key("v"), 10.0 * band + band / 2.0));
        settle(&mut rt);
        let view = info(&rt, &scroll_key("v")).rect;
        let in_sight = |rt: &Runtime<Demo>, key: &str| {
            let r = info(rt, key).rect;
            r[1] >= view[1] - 0.5 && r[1] + r[3] <= view[1] + view[3] + 0.5
        };
        let mark = "v-line-1350";
        assert!(in_sight(&rt, mark), "the test scrolled where it meant to");
        let before = info(&rt, mark).rect[1];
        if mods.shift {
            // Back into the list from the control after it.
            rt.update(|_, tx| tx.focus("after", true));
            settle(&mut rt);
        }
        press_with(&mut rt, Key::Tab, mods);
        let row = focused_row(&rt).unwrap_or_default();
        assert!(row.starts_with("v-line-") && in_sight(&rt, &row), "{mods:?}: Tab reaches a line in sight, not {row:?}");
        assert_eq!(info(&rt, mark).rect[1], before, "{mods:?}: and the view stays where the reader left it");
        let n: u32 = row.strip_prefix("v-line-").and_then(|n| n.parse().ok()).unwrap_or(0);
        assert_eq!(rt.state.doc.cursor(), n, "{mods:?}: the line Tab reached is the cursor's");
    }
}

#[test]
fn editor_view_scrolled_away_from_its_cursor_row_the_view_is_still_reached_by_tab() {
    let mut rt = mount_doc(both()[0], numbered(5_000));
    assert_eq!(rt.state.doc.cursor(), 1);
    for _ in 0..40 {
        rt.wheel_xy(WIN.0 / 2.0, WIN.1 / 4.0, 0.0, -2_000.0);
        rt.frame(0.0);
    }
    settle(&mut rt);
    assert!(!has(&rt, "v-line-1"), "the cursor's row is scrolled away and not built");
    press(&mut rt, Key::Tab);
    let row = focused_row(&rt);
    assert!(row.is_some(), "Tab reaches a line of the view, not past it");
    let n: u32 = row.as_deref().and_then(|k| k.strip_prefix("v-line-")).and_then(|n| n.parse().ok()).unwrap_or(0);
    assert_eq!(rt.state.doc.cursor(), n, "the line Tab reached is the cursor's");
}

#[test]
fn editor_view_one_row_is_the_tab_stop_and_the_line_keys_move_the_cursor_row() {
    for t in both() {
        let mut rt = mount_doc(t, numbered(100));
        press(&mut rt, Key::Tab);
        assert_eq!(focused_row(&rt).as_deref(), Some("v-line-1"), "Tab lands on the cursor's row");
        press(&mut rt, Key::Down);
        assert_eq!(focused_row(&rt).as_deref(), Some("v-line-2"));
        assert_eq!(rt.state.doc.cursor(), 2);
        press(&mut rt, Key::PageDown);
        assert_eq!(focused_row(&rt).as_deref(), Some("v-line-22"), "a page is twenty lines, and the row is built to take the focus");
        press(&mut rt, Key::Up);
        assert_eq!(focused_row(&rt).as_deref(), Some("v-line-21"));
        press(&mut rt, Key::End);
        assert_eq!(focused_row(&rt).as_deref(), Some("v-line-100"));
        assert!(has(&rt, "v-line-100"), "End brings the last row into view");
        press(&mut rt, Key::Home);
        assert_eq!(focused_row(&rt).as_deref(), Some("v-line-1"));
        assert!(info(&rt, "v-line-1").rect[1] >= 0.0, "and Home the first");
        press(&mut rt, Key::Down);
        press(&mut rt, Key::PageDown);
        press(&mut rt, Key::Tab);
        assert_eq!(focused_row(&rt), None, "one stop: the next Tab leaves the list");
        assert!(info(&rt, "after").focused);
        press_with(&mut rt, Key::Tab, shift());
        assert_eq!(focused_row(&rt).as_deref(), Some("v-line-22"), "and Shift+Tab comes back to the cursor's row, not the first");
    }
}

#[test]
fn editor_view_shift_with_a_move_extends_the_selected_rows_and_escape_clears_them() {
    let mut rt = mount_doc(both()[0], numbered(30));
    click(&mut rt, "v-gutter-4");
    assert_eq!(focused_row(&rt).as_deref(), Some("v-line-4"), "a press on a number gives its row the focus");
    press_with(&mut rt, Key::Down, shift());
    press_with(&mut rt, Key::Down, shift());
    assert_eq!(rt.state.doc.selection(), Some(LineRange { start: 4, end: 6 }));
    assert_eq!(info(&rt, "v-line-6").fill, CodeLook::new(both()[0]).selected);
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.doc.selection(), None);
    assert_eq!(info(&rt, "v-line-6").fill, CodeLook::new(both()[0]).ground);
}

#[test]
fn editor_view_the_primary_modifier_with_c_copies_the_selected_lines() {
    let mut rt = mount_doc(both()[0], numbered(30));
    let board = rune::clipboard::memory();
    rt.use_clipboard(&board);
    click(&mut rt, "v-gutter-2");
    press_with(&mut rt, Key::Down, shift());
    press_with(&mut rt, Key::Command('c'), primary());
    assert_eq!(board.text().unwrap_or_default().as_str(), "line 2\nline 3");
}

#[test]
fn editor_view_scroll_to_line_jumps_there_and_selects_when_asked() {
    let mut rt = mount_doc(both()[0], numbered(5_000));
    assert!(!has(&rt, "v-line-3000"));
    rt.update(|s, tx| s.doc.scroll_to_line("v", 3_000, true, tx));
    settle(&mut rt);
    assert!(has(&rt, "v-line-3000"), "the line is built");
    assert!(!has(&rt, "v-line-1"), "and the top is not");
    let top = info(&rt, "v-line-3000").rect[1];
    assert!(top > 0.0 && top < WIN.1 / 2.0, "near the top of the view: {top}");
    assert_eq!(rt.state.doc.selection(), Some(LineRange::line(3_000)));
    assert_eq!(rt.state.doc.cursor(), 3_000);
}

#[test]
fn editor_view_a_file_of_100000_lines_builds_only_the_bands_on_screen() {
    let big = CodeDoc::with_text("big.rs", &(1..=100_000).map(|n| format!("let v{n} = {n};")).collect::<Vec<_>>().join("\n"));
    let mut rt = mount_doc(both()[1], big);
    let built = rows_built(&rt);
    assert!(built > 0 && built <= 3 * BAND_LINES, "{built} rows built for 100,000 lines");
    assert!(has(&rt, "v-band-0") && !has(&rt, "v-band-400") && !has(&rt, "v-band-781"), "only the first bands");
    assert_eq!(info(&rt, "v-number-1").text.as_deref(), Some("1"));
    let room = gutter_w(&CodeLook::new(both()[1]), 6);
    assert!((info(&rt, "v-gutter-1").rect[2] - room).abs() < 0.01, "six digits of room, from the line count");
    rt.update(|s, tx| s.doc.scroll_to_line("v", 60_000, false, tx));
    settle(&mut rt);
    let built = rows_built(&rt);
    assert!(built > 0 && built <= 3 * BAND_LINES, "{built} rows built after the jump");
    assert!(has(&rt, "v-line-60000") && !has(&rt, "v-line-1"));
}

#[test]
fn editor_view_unwrapped_scrolls_both_ways_with_the_gutter_held_and_wrapped_scrolls_down_only() {
    let long = (1..=40).map(|n| format!("{n} {}", "word ".repeat(60))).collect::<Vec<_>>().join("\n");
    let mut rt = mount_doc(both()[0], CodeDoc::with_text("a.txt", &long));
    assert_eq!(info(&rt, "v-scroll").scroll_axes, [true, true]);
    let row = info(&rt, "v-line-1").rect;
    assert!(row[2] > WIN.0 * 2.0, "a line runs on past the window: {}", row[2]);
    assert!((row[3] - LINE_H).abs() < 0.01, "one row high");
    assert_eq!(info(&rt, "v-gutter-1").stuck, 0.0);
    // Over the view, not over the middle of a line that runs far past it.
    let (_, y) = centre(&rt, "v-code-2");
    rt.wheel_xy(WIN.0 / 2.0, y, -200.0, 0.0);
    settle(&mut rt);
    assert!(info(&rt, "v-code-2").scrolled[0] > 0.0, "the wheel scrolled it: {:?}", info(&rt, "v-code-2").scrolled);
    let gutter = info(&rt, "v-gutter-2");
    assert!(gutter.stuck > 0.0, "scrolled sideways, the number cell holds to the leading edge: {}", gutter.stuck);

    rt.update(|s, _| s.doc.set_wrap(true));
    settle(&mut rt);
    assert_eq!(info(&rt, "v-scroll").scroll_axes, [false, true]);
    let wrapped = info(&rt, "v-line-1").rect;
    assert!(wrapped[2] <= WIN.0 && wrapped[3] > LINE_H * 2.0, "wrapped, the row is as wide as the view and taller: {wrapped:?}");
    assert_eq!(info(&rt, "v-gutter-1").stuck, 0.0);
}

#[test]
fn editor_view_a_wrapped_drag_follows_the_rows_laid_out_heights() {
    let long = (1..=20).map(|n| format!("{n} {}", "word ".repeat(40))).collect::<Vec<_>>().join("\n");
    let mut rt = mount_doc(both()[0], CodeDoc::with_text("a.txt", &long));
    rt.update(|s, _| s.doc.set_wrap(true));
    settle(&mut rt);
    let (x, y) = centre(&rt, "v-gutter-1");
    let (_, y3) = centre(&rt, "v-gutter-3");
    assert!(y3 - y > LINE_H * 3.0, "rows are taller than a line");
    rt.pointer_down(x, y);
    rt.pointer_move(x, y3);
    rt.pointer_up(x, y3);
    rt.frame(0.0);
    assert_eq!(rt.state.doc.selection(), Some(LineRange { start: 1, end: 3 }), "the pointer over row 3 is line 3");
}

#[test]
fn editor_view_each_state_without_text_is_one_centred_quiet_line() {
    let mut docs = [CodeDoc::new("main.rs"), CodeDoc::new("main.rs"), CodeDoc::new("main.rs"), CodeDoc::new("main.rs")];
    docs[1].set_binary("2.4 MB");
    docs[2].set_missing();
    docs[3].set_failed("Could not read main.rs", "Permission denied");
    let said = ["Loading…", "A binary file (2.4 MB) is not shown", "main.rs was not found", "Could not read main.rs: Permission denied"];
    for t in both() {
        for (doc, said) in docs.iter().zip(said) {
            let rt = mount_doc(t, doc.clone());
            assert_eq!(info(&rt, "v-message").text.as_deref(), Some(said));
            let (x, y) = centre(&rt, "v-message");
            let (vx, vy) = centre(&rt, "v");
            assert!((x - vx).abs() < 1.0 && (y - vy).abs() < 1.0, "centred in the view: {x}, {y} against {vx}, {vy}");
            assert_eq!(info(&rt, "v-message").text_color, Some(CodeLook::new(t).muted), "quiet");
            assert!(!has(&rt, "v-rows") && !has(&rt, "v-line-1"), "no list, no rows");
        }
    }
}

#[test]
fn editor_view_without_a_doc_accessor_it_draws_all_its_rows_and_takes_no_input() {
    let mut rt = mount_doc(both()[0], numbered(12));
    rt.update(|s, _| s.wired = false);
    settle(&mut rt);
    assert!(has(&rt, "v-line-12"), "a short file is whole");
    click(&mut rt, "v-gutter-3");
    assert_eq!(rt.state.doc.selection(), None, "nothing is wired to change the app's doc");
}

#[test]
fn editor_view_comes_to_rest_under_reduce_motion_with_a_selection() {
    for t in both() {
        let mut rt = mount_doc(t, numbered(200));
        rt.set_system_reduced_motion(true);
        click(&mut rt, "v-gutter-3");
        press_with(&mut rt, Key::PageDown, shift());
        let frames = settle(&mut rt);
        assert!(frames <= 3, "at rest at once: {frames} frames");
        assert_eq!(rt.state.doc.selection(), Some(LineRange { start: 3, end: 23 }));
    }
}

#[test]
fn editor_view_a_new_text_draws_its_rows_afresh() {
    let mut rt = mount_doc(both()[0], numbered(5));
    assert_eq!(info(&rt, "v-code-2").text.as_deref(), Some("line 2"));
    rt.update(|s, _| s.doc.set_text("one\ntwo\nthree"));
    settle(&mut rt);
    assert_eq!(info(&rt, "v-code-2").text.as_deref(), Some("two"));
    assert!(!has(&rt, "v-line-4"));
}
