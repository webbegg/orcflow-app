use super::*;
use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime, TextEdit, Tx, col};
use rune_kit::diff::{Annotation, LineRange, LineRef, Side};
use sleipnir_ui::elements::testing::{a11y, both, click, info, inside};
use sleipnir_ui::foundations::Theme;

fn new(line: u32) -> LineRef {
    LineRef::new(Side::New, line)
}

fn old(line: u32) -> LineRef {
    LineRef::new(Side::Old, line)
}

fn range(file: usize, start: LineRef, end: LineRef) -> LineRange {
    LineRange { file, start, end }
}

// --- the store ---

#[test]
fn editor_diff_comments_ids_are_unique_stable_and_in_add_order() {
    let mut c = Comments::new();
    assert!(c.is_empty());
    let a = c.add(LineRange::line(0, new(3)), "first");
    let b = c.add(LineRange::line(0, new(1)), "second");
    let d = c.add(LineRange::line(1, old(9)), "third");
    assert_eq!([a.as_deref(), b.as_deref(), d.as_deref()], [Some("c1"), Some("c2"), Some("c3")]);
    assert_eq!(c.len(), 3);
    let order: Vec<_> = c.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(order, ["c1", "c2", "c3"], "in the order they were added, not by line");
    assert_eq!(c.get("c2").map(|c| c.text.as_str()), Some("second"));
    assert_eq!(c.get("c2").map(|c| c.range), Some(LineRange::line(0, new(1))));
    assert_eq!(c.get("c9"), None);
}

#[test]
fn editor_diff_comments_a_removed_comments_id_is_not_reused() {
    let mut c = Comments::new();
    c.add(LineRange::line(0, new(1)), "a");
    c.add(LineRange::line(0, new(2)), "b");
    let gone = c.remove("c1");
    assert_eq!(gone.map(|c| c.text), Some("a".to_owned()));
    assert_eq!(c.remove("c1"), None, "already gone");
    assert_eq!(c.remove("nope"), None);
    assert_eq!(c.len(), 1);
    assert_eq!(c.add(LineRange::line(0, new(3)), "c").as_deref(), Some("c3"));
    let order: Vec<_> = c.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(order, ["c2", "c3"]);
}

#[test]
fn editor_diff_comments_blank_text_is_refused_and_saved_text_is_trimmed() {
    let mut c = Comments::new();
    for blank in ["", " ", "\n", " \t\n  "] {
        assert_eq!(c.add(LineRange::line(0, new(1)), blank), None, "{blank:?}");
    }
    assert!(c.is_empty(), "a refusal changes nothing");
    assert_eq!(c.add(LineRange::line(0, new(1)), "x").as_deref(), Some("c1"), "and does not spend an id");
    c.add(LineRange::line(0, new(1)), "  two\nlines \n");
    assert_eq!(c.get("c2").map(|c| c.text.as_str()), Some("two\nlines"));
}

#[test]
fn editor_diff_comments_a_draft_opens_replaces_and_closes() {
    let mut c = Comments::new();
    assert_eq!(c.draft(), None);
    c.open(LineRange::line(0, new(4)));
    assert_eq!(c.draft().map(|d| d.range), Some(LineRange::line(0, new(4))));
    c.open(range(1, old(2), old(5)));
    assert_eq!(c.draft().map(|d| d.range), Some(range(1, old(2), old(5))), "a second open replaces the first");
    assert!(c.is_empty(), "a draft is not a comment");
    c.close();
    assert_eq!(c.draft(), None);
    c.close();
    assert_eq!(c.draft(), None, "closing twice is fine");
}

#[test]
fn editor_diff_comments_annotations_anchor_each_comment_at_its_last_line_and_the_draft_last() {
    let mut c = Comments::new();
    c.add(range(0, new(3), new(7)), "down");
    c.add(range(0, new(9), new(4)), "dragged up");
    c.add(range(2, old(10), old(12)), "old side");
    c.add(range(2, old(12), old(10)), "old side, up");
    c.add(LineRange::line(1, new(6)), "one");
    c.add(range(3, old(8), new(2)), "across");
    c.open(range(0, new(20), new(21)));
    let at: Vec<_> = c.annotations().into_iter().map(|a| (a.file, a.at, a.id)).collect();
    assert_eq!(
        at,
        [
            (0, new(7), "c1".to_owned()),
            (0, new(9), "c2".to_owned()),
            (2, old(12), "c3".to_owned()),
            (2, old(12), "c4".to_owned()),
            (1, new(6), "c5".to_owned()),
            (3, new(2), "c6".to_owned()),
            (0, new(21), DRAFT_ID.to_owned()),
        ]
    );
    c.close();
    assert_eq!(c.annotations().len(), 6, "no draft, no annotation for it");
    assert_eq!(Comments::new().annotations(), Vec::<Annotation>::new());
}

#[test]
fn editor_diff_comments_the_draft_id_is_the_drafts_alone() {
    assert!(is_draft(DRAFT_ID));
    for id in ["c1", "c2", "c10", ""] {
        assert!(!is_draft(id), "{id:?}");
    }
    let mut c = Comments::new();
    for _ in 0..30 {
        let id = c.add(LineRange::line(0, new(1)), "x");
        assert!(id.is_some_and(|id| !is_draft(&id)));
    }
}

#[test]
fn editor_diff_comments_ordered_puts_a_dragged_up_range_in_reading_order() {
    let cases = [
        (range(0, new(3), new(7)), range(0, new(3), new(7))),
        (range(0, new(7), new(3)), range(0, new(3), new(7))),
        (range(0, old(7), old(3)), range(0, old(3), old(7))),
        (LineRange::line(0, new(5)), LineRange::line(0, new(5))),
        (range(0, old(8), new(2)), range(0, old(8), new(2))),
        (range(0, new(2), old(8)), range(0, new(2), old(8))),
    ];
    for (given, want) in cases {
        assert_eq!(ordered(given), want, "{given:?}");
        assert_eq!(anchor(given), want.end, "{given:?}");
    }
}

#[test]
fn editor_diff_comments_lines_label_names_one_line_or_a_range_on_either_side() {
    let cases = [
        (LineRange::line(0, new(12)), "line 12"),
        (range(0, new(12), new(15)), "lines 12 to 15"),
        (range(0, new(15), new(12)), "lines 12 to 15"),
        (range(0, new(12), new(12)), "line 12"),
        (LineRange::line(0, old(3)), "old line 3"),
        (range(0, old(3), old(9)), "old lines 3 to 9"),
        (range(0, old(9), old(3)), "old lines 3 to 9"),
        // Across the sides (unified), the line it is anchored under: numbers of two sides make
        // no range.
        (range(0, old(3), new(5)), "line 5"),
        (range(0, new(5), old(3)), "old line 3"),
        (range(0, new(1), new(1000)), "lines 1 to 1000"),
    ];
    for (given, want) in cases {
        assert_eq!(lines_label(given), want, "{given:?}");
    }
}

#[test]
fn editor_diff_comments_lines_caption_names_the_same_lines_on_their_own() {
    let cases = [
        (LineRange::line(0, new(12)), "Line 12"),
        (range(0, new(15), new(12)), "Lines 12 to 15"),
        (LineRange::line(0, old(3)), "Old line 3"),
        (range(0, old(3), old(9)), "Old lines 3 to 9"),
        (range(0, old(3), new(5)), "Line 5"),
    ];
    for (given, want) in cases {
        assert_eq!(lines_caption(given), want, "{given:?}");
    }
}

// --- the keys ---

fn key(key: Key, mods: Mods) -> KeyEvent {
    KeyEvent { key, mods }
}

fn primary() -> Mods {
    Mods { cmd: true, ..Mods::default() }
}

#[test]
fn editor_diff_comments_route_table() {
    let none = Mods::default();
    let shift = Mods { shift: true, ..none };
    let alt = Mods { alt: true, ..none };
    let both_cmd_shift = Mods { cmd: true, shift: true, ..none };
    let cases = [
        (Key::Enter, primary(), false, Route::Save),
        (Key::Enter, primary(), true, Route::Held),
        (Key::Enter, none, false, Route::Pass),
        (Key::Enter, shift, false, Route::Pass),
        (Key::Enter, alt, false, Route::Pass),
        (Key::Enter, both_cmd_shift, false, Route::Pass),
        (Key::Escape, none, false, Route::Cancel),
        (Key::Escape, none, true, Route::Held),
        (Key::Escape, shift, false, Route::Pass),
        (Key::Escape, primary(), false, Route::Pass),
        (Key::Tab, none, false, Route::Pass),
        (Key::Text("a".into()), primary(), false, Route::Pass),
    ];
    for (k, mods, repeat, want) in cases {
        assert_eq!(route(&key(k.clone(), mods), repeat), want, "{k:?} {mods:?} repeat {repeat}");
    }
}

// --- the widgets, in a window ---

/// The window's size, and the frames of 1/60 s the rest checks allow.
const WIN: (f32, f32) = (640.0, 480.0);
const FRAME: f64 = 1.0 / 60.0;
const SETTLE: usize = 120;

#[derive(Clone, Copy, PartialEq)]
enum Show {
    Card,
    Composer,
}

/// The window's state: the theme, what it shows and how, the comments, and what the callbacks did.
struct Demo {
    t: Theme<'static>,
    show: Show,
    rtl: bool,
    wired: bool,
    range: LineRange,
    comments: Comments,
    edit: TextEdit,
    log: Vec<String>,
}

fn demo(t: Theme<'static>, show: Show, text: &str) -> Demo {
    let range = range(0, new(12), new(15));
    let mut comments = Comments::new();
    comments.add(range, "Why not return early here?\nThe branch below never runs.");
    Demo { t, show, rtl: false, wired: true, range, comments, edit: TextEdit::new(text), log: Vec::new() }
}

fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
    let widget = match s.show {
        Show::Card => {
            let Some(comment) = s.comments.get("c1") else { return col() };
            let mut card = CommentCard::new("c", comment);
            if s.wired {
                card = card.on_delete(|s: &mut Demo, id: &str, _: &mut Tx| s.log.push(format!("delete {id}")));
            }
            card.build_in(s.t, s.rtl)
        }
        Show::Composer => {
            let mut composer = CommentComposer::new("c", s.range, &s.edit);
            if s.wired {
                composer = composer
                    .on_edit(|s: &mut Demo| &mut s.edit)
                    .on_save(|s: &mut Demo, _: &mut Tx| s.log.push("save".to_owned()))
                    .on_cancel(|s: &mut Demo, _: &mut Tx| s.log.push("cancel".to_owned()));
            }
            composer.build_in(s.t, s.rtl)
        }
    };
    col().key("window").w_full().h_full().child(widget)
}

fn mount_with(state: Demo) -> Runtime<Demo> {
    let t = state.t;
    let mut rt = Runtime::new(state, view, WIN, Env::new(t.dark(), 2.0));
    rt.frame(0.0);
    rt.frame(0.0);
    rt
}

fn mount(t: Theme<'static>, show: Show, text: &str) -> Runtime<Demo> {
    mount_with(demo(t, show, text))
}

fn has<S>(rt: &Runtime<S>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

fn key_with(rt: &mut Runtime<Demo>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    rt.frame(0.0);
}

fn held(rt: &mut Runtime<Demo>, key: Key, mods: Mods) {
    rt.repeat_key(KeyEvent { key, mods });
    rt.frame(0.0);
}

fn field_focused(rt: &Runtime<Demo>) -> bool {
    inside(rt, "c-field", "input").focused
}

#[test]
fn editor_diff_comments_card_is_one_named_group_of_its_lines_its_text_and_a_delete_button() {
    for t in both() {
        let rt = mount(t, Show::Card, "");
        let card = info(&rt, "c");
        assert_eq!((card.role, card.label.as_deref()), ("group", Some("Comment on lines 12 to 15")));
        assert!(a11y(&rt, "c").is_some());
        assert_eq!(info(&rt, "c-lines").text.as_deref(), Some("Lines 12 to 15"), "a caption, capitalised");
        assert_eq!(info(&rt, "c-text").text.as_deref(), Some("Why not return early here?\nThe branch below never runs."));
        let delete = info(&rt, "c-delete");
        assert_eq!((delete.role, delete.label.as_deref(), delete.focusable), ("button", Some("Delete comment"), true));
        assert!(a11y(&rt, "c-delete").is_some());
        for key in ["c-top", "c-bottom"] {
            assert!(has(&rt, key), "{key}");
        }
        let named = rt.elements().iter().filter(|e| e.label.as_deref() == Some("Delete comment")).count();
        assert_eq!(named, 1, "the delete button is named once");
    }
}

#[test]
fn editor_diff_comments_card_says_which_side_it_is_on() {
    let mut s = demo(both()[0], Show::Card, "");
    s.comments = Comments::new();
    s.comments.add(LineRange::line(0, old(7)), "gone");
    let rt = mount_with(s);
    assert_eq!(info(&rt, "c-lines").text.as_deref(), Some("Old line 7"));
    assert_eq!(info(&rt, "c").label.as_deref(), Some("Comment on old line 7"));
}

#[test]
fn editor_diff_comments_card_delete_fires_once_with_the_comments_id() {
    for t in both() {
        let mut rt = mount(t, Show::Card, "");
        click(&mut rt, "c-delete");
        assert_eq!(rt.state.log, ["delete c1"]);
        key_with(&mut rt, Key::Enter, Mods::default());
        let after_enter = rt.state.log.len();
        assert!(after_enter <= 2, "Enter on the focused button presses it at most once: {:?}", rt.state.log);
    }
}

#[test]
fn editor_diff_comments_card_without_a_handler_has_a_button_that_does_nothing() {
    let mut rt = mount_with(Demo { wired: false, ..demo(both()[0], Show::Card, "") });
    click(&mut rt, "c-delete");
    assert!(rt.state.log.is_empty());
}

#[test]
fn editor_diff_comments_card_and_composer_sit_on_the_comment_wash_full_width_between_hairlines() {
    for t in both() {
        let look = crate::look::CodeLook::new(t);
        for show in [Show::Card, Show::Composer] {
            let rt = mount(t, show, "x");
            let band = info(&rt, "c");
            assert_eq!(band.fill, look.comment, "the comment wash");
            assert_eq!(band.rect[2], WIN.0, "full width");
            let (top, bottom) = (info(&rt, "c-top"), info(&rt, "c-bottom"));
            assert_eq!((top.rect[3], bottom.rect[3]), (t.hair, t.hair), "a hairline each side");
            assert_eq!(top.fill, t.border());
            assert!(top.rect[1] < bottom.rect[1]);
            assert!(bottom.rect[1] + bottom.rect[3] <= band.rect[1] + band.rect[3] + 0.01);
        }
    }
}

#[test]
fn editor_diff_comments_card_text_wraps_inside_its_band() {
    let long = "word ".repeat(200);
    let mut s = demo(both()[0], Show::Card, "");
    s.comments = Comments::new();
    s.comments.add(LineRange::line(0, new(1)), &long);
    let rt = mount_with(s);
    let (band, text) = (info(&rt, "c").rect, info(&rt, "c-text").rect);
    assert!(text[0] + text[2] <= band[0] + band[2] + 0.01, "{text:?} in {band:?}");
    assert!(text[3] > 3.0 * 16.0, "many lines tall: {text:?}");
}

#[test]
fn editor_diff_comments_composer_is_a_named_group_of_a_field_and_two_buttons() {
    for t in both() {
        let rt = mount(t, Show::Composer, "");
        let band = info(&rt, "c");
        assert_eq!((band.role, band.label.as_deref()), ("group", Some("New comment on lines 12 to 15")));
        assert!(a11y(&rt, "c").is_some());
        let field = inside(&rt, "c-field", "input");
        assert_eq!(field.label.as_deref(), Some("Write a comment"), "the field is named, not left to a placeholder, and not as its button is");
        for (key, name) in [("c-cancel", "Cancel"), ("c-save", "Comment")] {
            let b = info(&rt, key);
            assert_eq!((b.role, b.label.as_deref()), ("button", Some(name)), "{key}");
            assert!(a11y(&rt, key).is_some(), "{key} is in the accessibility tree");
        }
        assert!(has(&rt, "c-actions"));
    }
}

#[test]
fn editor_diff_comments_composer_field_takes_focus_as_it_mounts_when_wired() {
    for t in both() {
        assert!(field_focused(&mount(t, Show::Composer, "")), "the field holds focus");
        let still = mount_with(Demo { wired: false, ..demo(t, Show::Composer, "") });
        assert!(!field_focused(&still), "a still of it takes none");
    }
}

#[test]
fn editor_diff_comments_composer_focus_asks_for_the_field_again() {
    let mut rt = mount(both()[0], Show::Composer, "x");
    key_with(&mut rt, Key::Tab, Mods::default());
    assert!(!field_focused(&rt), "Tab left the field");
    rt.update(|_, tx| CommentComposer::focus(tx, "c"));
    rt.frame(0.0);
    assert!(field_focused(&rt));
}

#[test]
fn editor_diff_comments_composer_save_is_off_while_the_text_is_blank() {
    for t in both() {
        for blank in ["", "   ", "\n\t "] {
            let mut rt = mount(t, Show::Composer, blank);
            assert!(!info(&rt, "c-save").focusable, "{blank:?}: Comment is not a Tab stop");
            click(&mut rt, "c-save");
            key_with(&mut rt, Key::Enter, primary());
            assert!(rt.state.log.is_empty(), "{blank:?}: {:?}", rt.state.log);
        }
        let rt = mount(t, Show::Composer, "looks good");
        assert!(info(&rt, "c-save").focusable);
    }
}

#[test]
fn editor_diff_comments_composer_typing_turns_save_on() {
    let mut rt = mount(both()[0], Show::Composer, "");
    assert!(!info(&rt, "c-save").focusable);
    key_with(&mut rt, Key::Text("o".into()), Mods::default());
    key_with(&mut rt, Key::Text("k".into()), Mods::default());
    assert_eq!(rt.state.edit.text, "ok");
    assert!(info(&rt, "c-save").focusable, "Comment is on once something is typed");
    click(&mut rt, "c-save");
    assert_eq!(rt.state.log, ["save"]);
}

#[test]
fn editor_diff_comments_composer_buttons_press_their_callbacks_once() {
    for t in both() {
        let mut rt = mount(t, Show::Composer, "fine");
        click(&mut rt, "c-cancel");
        assert_eq!(rt.state.log, ["cancel"]);
        click(&mut rt, "c-save");
        assert_eq!(rt.state.log, ["cancel", "save"]);
    }
}

#[test]
fn editor_diff_comments_composer_primary_enter_saves_once_and_a_held_one_does_not_repeat() {
    for t in both() {
        let mut rt = mount(t, Show::Composer, "fine");
        key_with(&mut rt, Key::Enter, primary());
        assert_eq!(rt.state.log, ["save"]);
        for _ in 0..3 {
            held(&mut rt, Key::Enter, primary());
        }
        assert_eq!(rt.state.log, ["save"], "the repeats are taken and save nothing again");
        assert_eq!(rt.state.edit.text, "fine", "the chord writes no line break");
    }
}

#[test]
fn editor_diff_comments_composer_plain_enter_and_shift_enter_break_the_line() {
    let mut rt = mount(both()[0], Show::Composer, "a");
    key_with(&mut rt, Key::Enter, Mods::default());
    key_with(&mut rt, Key::Text("b".into()), Mods::default());
    key_with(&mut rt, Key::Enter, Mods { shift: true, ..Mods::default() });
    key_with(&mut rt, Key::Text("c".into()), Mods::default());
    assert!(rt.state.log.is_empty(), "Enter saves nothing: {:?}", rt.state.log);
    assert_eq!(rt.state.edit.text, "a\nb\nc", "a line break each");
}

#[test]
fn editor_diff_comments_composer_escape_cancels_once_even_held() {
    for t in both() {
        let mut rt = mount(t, Show::Composer, "x");
        key_with(&mut rt, Key::Escape, Mods::default());
        assert_eq!(rt.state.log, ["cancel"]);
        for _ in 0..4 {
            held(&mut rt, Key::Escape, Mods::default());
        }
        assert_eq!(rt.state.log, ["cancel"], "the repeats are taken and do nothing");
        let mut late = mount(t, Show::Composer, "x");
        held(&mut late, Key::Escape, Mods::default());
        assert!(late.state.log.is_empty(), "a repeat is not a press of its own: {:?}", late.state.log);
    }
}

#[test]
fn editor_diff_comments_composer_keys_work_from_a_button_too() {
    let mut rt = mount(both()[0], Show::Composer, "x");
    key_with(&mut rt, Key::Tab, Mods::default());
    assert!(info(&rt, "c-cancel").focused, "Tab went to Cancel");
    key_with(&mut rt, Key::Escape, Mods::default());
    assert_eq!(rt.state.log, ["cancel"]);
    rt.state.log.clear();
    key_with(&mut rt, Key::Enter, primary());
    assert_eq!(rt.state.log, ["save"]);
    rt.state.log.clear();
    key_with(&mut rt, Key::Enter, Mods::default());
    assert_eq!(rt.state.log, ["cancel"], "plain Enter on a button is that button's press");
}

#[test]
fn editor_diff_comments_composer_other_chords_are_the_fields() {
    let mut rt = mount(both()[0], Show::Composer, "x");
    key_with(&mut rt, Key::Escape, primary());
    key_with(&mut rt, Key::Escape, Mods { shift: true, ..Mods::default() });
    assert!(rt.state.log.is_empty(), "{:?}", rt.state.log);
}

#[test]
fn editor_diff_comments_composer_an_input_methods_enter_and_escape_never_reach_it() {
    let mut rt = mount(both()[0], Show::Composer, "");
    rt.ime(rune::Ime::Preedit("か".into(), Some((0, 3)), Vec::new()));
    rt.frame(0.0);
    assert!(rt.state.edit.is_composing(), "the field is composing");
    key_with(&mut rt, Key::Enter, Mods::default());
    key_with(&mut rt, Key::Escape, Mods::default());
    assert!(rt.state.log.is_empty(), "{:?}", rt.state.log);
}

#[test]
fn editor_diff_comments_composer_a_right_to_left_locale_puts_comment_at_the_end_on_the_left() {
    for t in both() {
        let ltr = mount_with(Demo { rtl: false, ..demo(t, Show::Composer, "x") });
        let rtl = mount_with(Demo { rtl: true, ..demo(t, Show::Composer, "x") });
        let x = |rt: &Runtime<Demo>, k: &str| info(rt, k).rect[0];
        assert!(x(&ltr, "c-cancel") < x(&ltr, "c-save"), "left to right: Comment last, at the right");
        assert!(x(&rtl, "c-cancel") > x(&rtl, "c-save"), "right to left: Comment last, at the left");
        let (a, b) = (info(&ltr, "c"), info(&rtl, "c"));
        assert_eq!(a.rect[2], b.rect[2], "the same band, mirrored");
        let (save_l, save_r) = (info(&ltr, "c-save").rect, info(&rtl, "c-save").rect);
        assert!(WIN.0 - (save_l[0] + save_l[2]) < 40.0, "{save_l:?} sits at the right edge");
        assert!(save_r[0] < 40.0, "{save_r:?} sits at the left edge");
    }
}

#[test]
fn editor_diff_comments_card_in_a_right_to_left_locale_puts_delete_at_the_end_on_the_left() {
    let ltr = mount_with(Demo { rtl: false, ..demo(both()[0], Show::Card, "") });
    let rtl = mount_with(Demo { rtl: true, ..demo(both()[0], Show::Card, "") });
    assert!(info(&ltr, "c-delete").rect[0] > info(&ltr, "c-lines").rect[0]);
    assert!(info(&rtl, "c-delete").rect[0] < info(&rtl, "c-lines").rect[0]);
}

#[test]
fn editor_diff_comments_they_build_for_the_locale_they_are_in() {
    assert!(!crate::find::rtl());
    let rt = mount_with(demo(both()[0], Show::Composer, "x"));
    assert!(info(&rt, "c-cancel").rect[0] < info(&rt, "c-save").rect[0]);
}

#[test]
fn editor_diff_comments_under_reduce_motion_both_come_to_rest_at_once() {
    for show in [Show::Card, Show::Composer] {
        for wired in [false, true] {
            let mut rt = mount_with(Demo { wired, ..demo(both()[1], show, "text") });
            rt.set_system_reduced_motion(true);
            let moving = (0..SETTLE).map(|_| rt.frame(FRAME)).filter(|&drew| drew).count();
            assert!(moving < 30, "wired {wired}: {moving} of {SETTLE} frames moved");
            assert_eq!(info(&rt, "c").opacity, 1.0);
        }
    }
}
