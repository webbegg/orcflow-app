use super::*;
use crate::card::CONSOLE_MAX_H;
use crate::card::log::CAPS;
use crate::card::plain::LINE_MAX;
use crate::tool::testing::{away, has, over, press, settle, tab};
use crate::tool::{BODY_INSET, ERROR_H};
use rune::{Cx, Env, Key, Runtime, col};
use sleipnir_ui::elements::testing::{a11y, both, click, info, inside};
use sleipnir_ui::foundations::{Theme, Tone};

const RAW: &str = "Error: ENOENT: no such file or directory\n  at open (fs.js:1)\n  at read (main.js:9)";
const CLEAN: &str = "ENOENT: no such file or directory\n  at open (fs.js:1)\n  at read (main.js:9)";

/// What a test window holds: whether the card is open and Copy shows its check, how it is
/// built, and what its callbacks did.
struct Demo {
    t: Theme<'static>,
    open: bool,
    copied: bool,
    rtl: bool,
    calls_back: bool,
    toggles: bool,
    shape: fn(ToolError) -> ToolError,
    log: Vec<&'static str>,
}

fn plain(card: ToolError) -> ToolError {
    card
}

fn view(s: &Demo, cx: &mut Cx<Demo>) -> El {
    let card = ToolError::new("te", "Read").subject("src/main.rs").error(RAW).open(s.open).copied(s.copied).reduced_motion(cx.is_reduced_motion());
    let card = if s.toggles {
        card.on_toggle(|s: &mut Demo, open, _: &mut Tx| {
            s.open = open;
            s.log.push(if open { "open" } else { "shut" });
        })
    } else {
        card
    };
    let card = (s.shape)(card);
    let card = if s.calls_back {
        card.on_copy(|s: &mut Demo, _: &mut Tx| {
            s.copied = true;
            s.log.push("copy");
        })
    } else {
        card
    };
    col().items_start().child(card.build_in(s.t, s.rtl))
}

fn mount_with(t: Theme<'static>, open: bool, shape: fn(ToolError) -> ToolError) -> Runtime<Demo> {
    let state = Demo { t, open, copied: false, rtl: false, calls_back: true, toggles: true, shape, log: Vec::new() };
    let mut rt = Runtime::new(state, view, (480.0, 360.0), Env::new(t.dark(), 2.0));
    rt.frame(0.0);
    rt
}

fn mount(t: Theme<'static>, open: bool) -> Runtime<Demo> {
    mount_with(t, open, plain)
}

fn set(rt: &mut Runtime<Demo>, f: impl FnOnce(&mut Demo)) {
    rt.update(|s, _| f(s));
    rt.frame(0.0);
}

#[test]
fn chat_tool_clean_error_drops_the_error_prefix_and_the_edges() {
    assert_eq!(clean_error("Error: boom"), "boom");
    assert_eq!(clean_error("  Error:   boom  \n"), "boom");
    assert_eq!(clean_error("boom"), "boom");
    assert_eq!(clean_error("Errors: boom"), "Errors: boom", "only the word Error and its colon");
    assert_eq!(clean_error("Error: a\n  at b"), "a\n  at b", "the lines inside stay as they are");
    assert_eq!(clean_error(RAW), CLEAN);
    assert_eq!(clean_error(""), "");
}

#[test]
fn chat_tool_gist_is_the_first_line_with_words() {
    assert_eq!(gist("ENOENT: no such file\n  at open"), "ENOENT: no such file");
    assert_eq!(gist("\n\n  first  \nsecond"), "first");
    assert_eq!(gist("one line"), "one line");
    assert_eq!(gist(""), "");
    assert_eq!(gist(" \n \t"), "");
}

#[test]
fn chat_tool_error_trigger_is_a_24_pt_button_named_failed_with_the_tool_and_subject() {
    for t in both() {
        let rt = mount(t, false);
        let trigger = info(&rt, "te-trigger");
        assert_eq!((trigger.role, trigger.label.as_deref(), trigger.expanded), ("button", Some("Failed: Read src/main.rs"), Some(false)));
        assert!(trigger.focusable);
        assert_eq!(trigger.rect[3], ERROR_H);
        let node = a11y(&rt, "te-trigger").unwrap_or_default();
        assert_eq!(node.get("name").and_then(|n| n.as_str()), Some("Failed: Read src/main.rs"));
        assert_eq!(node.get("description").and_then(|n| n.as_str()), Some("ENOENT: no such file or directory"), "the gist, once");
        for hidden in ["te-name", "te-subject", "te-gist", "te-mark"] {
            assert!(a11y(&rt, hidden).is_none(), "{hidden} is said once, by the button");
        }
        assert!(a11y(&rt, "te").is_none_or(|n| n.get("name").is_none()), "the card names nothing");
    }
}

#[test]
fn chat_tool_error_shut_shows_the_mark_the_name_the_subject_and_the_gist_in_danger_ink() {
    for t in both() {
        let rt = mount(t, false);
        let danger = t.tone(Tone::Danger);
        assert!(has(&rt, "te-mark"));
        assert_eq!(info(&rt, "te-name").text.as_deref(), Some("Read"));
        assert_eq!(info(&rt, "te-name").text_color, Some(t.muted()));
        assert_eq!((info(&rt, "te-subject").text.as_deref(), info(&rt, "te-subject").text_color), (Some("src/main.rs"), Some(t.text())));
        let gist = info(&rt, "te-gist");
        assert_eq!((gist.text.as_deref(), gist.text_color), (Some("ENOENT: no such file or directory"), Some(danger.fg)));
        let xs: Vec<f32> = ["te-mark", "te-name", "te-subject", "te-gist", "te-arrow"].iter().map(|k| info(&rt, k).rect[0]).collect();
        assert!(xs.windows(2).all(|w| w[0] < w[1]), "mark, name, subject, gist, arrow: {xs:?}");
        assert_eq!(info(&rt, "te-arrow").opacity, 1.0, "a failed call's arrow is always there");
        for gone in ["te-error", "te-copy", "te-body"] {
            assert!(!has(&rt, gone), "{gone} waits for the card to open");
        }
    }
}

#[test]
fn chat_tool_error_without_words_says_failed() {
    let rt = mount_with(both()[0], false, |c| c.error("  \n"));
    assert_eq!(info(&rt, "te-gist").text.as_deref(), Some("Failed"));
}

#[test]
fn chat_tool_error_open_shows_the_whole_error_in_danger_ink_and_drops_the_gist() {
    for t in both() {
        let rt = mount(t, true);
        let (trigger, error) = (info(&rt, "te-trigger"), info(&rt, "te-error"));
        assert_eq!(trigger.expanded, Some(true));
        assert_eq!((error.text.as_deref(), error.text_color), (Some(CLEAN), Some(t.tone(Tone::Danger).fg)));
        assert!((error.rect[0] - trigger.rect[0] - BODY_INSET).abs() < 0.01, "inset 12: {:?} in {:?}", error.rect, trigger.rect);
        assert!(error.rect[1] >= trigger.rect[1] + trigger.rect[3], "under the trigger");
        assert!(!has(&rt, "te-gist"), "its first line is the error's own now");
        assert!(has(&rt, "te-copy") && has(&rt, "te-body"));
    }
}

#[test]
fn chat_tool_error_a_press_asks_the_app_to_open_and_shut_it() {
    let mut rt = mount(both()[0], false);
    click(&mut rt, "te-trigger");
    assert_eq!(rt.state.log, ["open"]);
    assert!(has(&rt, "te-error"));
    click(&mut rt, "te-trigger");
    assert_eq!(rt.state.log, ["open", "shut"]);
    assert!(!has(&rt, "te-error"), "shut, the error is gone");
}

#[test]
fn chat_tool_error_with_nothing_to_open_is_a_still_row() {
    let mut rt = mount(both()[0], true);
    set(&mut rt, |s| s.toggles = false);
    let row = info(&rt, "te-trigger");
    assert_eq!((row.role, row.expanded, row.focusable), ("group", None, false));
    assert_eq!(row.label.as_deref(), Some("Failed: Read src/main.rs"));
    for gone in ["te-arrow", "te-body", "te-error", "te-copy"] {
        assert!(!has(&rt, gone), "{gone}");
    }
    assert!(has(&rt, "te-gist"), "the gist still says what failed");
}

#[test]
fn chat_tool_error_enter_and_space_on_the_trigger_toggle() {
    let mut rt = mount(both()[0], false);
    tab(&mut rt);
    assert!(info(&rt, "te-trigger").focused);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.log, ["open"]);
    press(&mut rt, Key::Text(" ".into()));
    assert_eq!(rt.state.log, ["open", "shut"]);
}

#[test]
fn chat_tool_error_copy_is_a_tick_that_copies_the_whole_error_and_reads_copied() {
    for t in both() {
        let mut rt = mount(t, true);
        let board = rune::clipboard::memory();
        rt.use_clipboard(&board);
        let copy = info(&rt, "te-copy");
        assert_eq!((copy.role, copy.label.as_deref()), ("button", Some("Copy error")));
        assert!(copy.focusable);
        click(&mut rt, "te-copy");
        assert_eq!(board.text().as_deref().map(String::as_str), Some(CLEAN), "the error as the card shows it");
        assert_eq!(rt.state.log, ["copy"]);
        settle(&mut rt);
        let done = info(&rt, "te-copy");
        assert_eq!((done.label.as_deref(), done.help.as_deref()), (Some("Copied"), Some("Copied")));
        assert!(has(&rt, "tick"), "the check shows");
    }
}

#[test]
fn chat_tool_error_copy_works_without_a_callback() {
    let mut rt = mount(both()[0], true);
    set(&mut rt, |s| s.calls_back = false);
    let board = rune::clipboard::memory();
    rt.use_clipboard(&board);
    click(&mut rt, "te-copy");
    assert_eq!(board.text().as_deref().map(String::as_str), Some(CLEAN));
    assert!(rt.state.log.is_empty());
}

#[test]
fn chat_tool_error_copy_shows_on_hover_or_focus() {
    for t in both() {
        let mut rt = mount(t, true);
        settle(&mut rt);
        assert_eq!(info(&rt, "te-copy").opacity, 0.0, "hidden at rest");
        over(&mut rt, "te-error");
        assert_eq!(info(&rt, "te-copy").opacity, 1.0, "shown under the pointer");
        away(&mut rt);
        assert_eq!(info(&rt, "te-copy").opacity, 0.0);
        tab(&mut rt);
        tab(&mut rt);
        settle(&mut rt);
        assert!(info(&rt, "te-copy").focused, "Tab reaches Copy after the trigger");
        assert_eq!(info(&rt, "te-copy").opacity, 1.0, "shown to keyboard focus");
    }
}

#[test]
fn chat_tool_error_a_repeat_count_shows_the_badge() {
    let rt = mount_with(both()[0], false, |c| c.repeat(4));
    assert_eq!(info(&rt, "te-repeat").label.as_deref(), Some("Repeated 4 times"));
    assert!(info(&rt, "te-gist").rect[0] < info(&rt, "te-repeat").rect[0] && info(&rt, "te-repeat").rect[0] < info(&rt, "te-arrow").rect[0]);
    let rt = mount_with(both()[0], false, |c| c.repeat(1));
    assert!(!has(&rt, "te-repeat"));
}

#[test]
fn chat_tool_error_a_long_error_fades_in_the_trigger_and_wraps_in_the_body() {
    let long: fn(ToolError) -> ToolError = |c| c.error("Error: ".to_owned() + &"x".repeat(400));
    let rt = mount_with(both()[0], false, long);
    let gist = info(&rt, "te-gist");
    assert!(gist.truncate && gist.text_cut);
    assert_eq!(info(&rt, "te-trigger").rect[3], ERROR_H);
    let arrow = info(&rt, "te-arrow").rect;
    assert!(arrow[0] + arrow[2] <= 480.0 + 0.01, "the arrow stays in the window");
    let rt = mount_with(both()[0], true, long);
    let error = info(&rt, "te-error");
    assert!(error.rect[0] + error.rect[2] <= 480.0 + 0.01, "the open error wraps inside the window");
    assert!(error.rect[3] > 20.0, "onto more lines");
}

/// `Error:` and a log of 400 000 lines: over 3 MB.
fn big() -> String {
    format!("Error: {}", (1..=400_000).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n"))
}

#[test]
fn chat_tool_error_an_open_error_sits_in_a_scroll_capped_like_the_console() {
    for t in both() {
        let rt = mount(t, true);
        assert!(has(&rt, "te-scroll"), "the body scrolls");
        assert!(info(&rt, "te-scroll").rect[3] <= CONSOLE_MAX_H);
        assert!(!has(&rt, "te-cut"), "a short error is shown whole, with nothing said of cuts");
        assert_eq!(info(&rt, "te-error").text.as_deref(), Some(CLEAN));
    }
}

#[test]
fn chat_tool_error_an_open_huge_error_shows_its_tail_says_what_it_cut_and_copy_has_all_of_it() {
    let t = both()[0];
    let mut rt = mount_with(t, true, |c| c.error(big()));
    let all = clean_error(&big()).to_owned();
    assert!(all.len() > 3_000_000);
    let shown = info(&rt, "te-error").text.unwrap_or_default();
    assert!(shown.len() <= CAPS.bytes + CAPS.bytes / CAPS.line + 1, "only the tail reaches the shaper: {}", shown.len());
    assert!(shown.ends_with("line 400000"));
    let cut = info(&rt, "te-cut");
    let n = 400_000 - shown.lines().count();
    assert_eq!(cut.text, Some(format!("{n} earlier lines not shown")), "it says how much it left off");
    assert_eq!(cut.text_color, Some(t.faint()));
    assert!(info(&rt, "te-scroll").rect[3] <= CONSOLE_MAX_H, "a tall error is not a tall row");
    assert!(info(&rt, "te").rect[3] <= ERROR_H + CONSOLE_MAX_H + 24.0);
    let board = rune::clipboard::memory();
    rt.use_clipboard(&board);
    click(&mut rt, "te-copy");
    let copied = board.text().unwrap_or_default();
    assert_eq!(copied.len(), all.len(), "Copy has the whole error, not its tail");
    assert!(copied.as_str() == all);
}

#[test]
fn chat_tool_error_a_huge_subject_and_gist_are_capped_before_the_shaper() {
    let rt = mount_with(both()[0], false, |c| c.subject("s/".repeat(500_000)).error(format!("Error: {}", "e".repeat(1_000_000))));
    for key in ["te-subject", "te-gist"] {
        let text = info(&rt, key).text.unwrap_or_default();
        assert!(text.chars().count() <= LINE_MAX, "{key}: {}", text.chars().count());
        assert!(text.ends_with('…'), "{key}: says it goes on");
    }
    let name = info(&rt, "te-trigger").label.unwrap_or_default();
    assert!(name.chars().count() < LINE_MAX + 30, "the name is capped too: {}", name.chars().count());
    assert_eq!(info(&rt, "te-trigger").rect[3], ERROR_H);
}

#[test]
fn chat_tool_error_a_short_subject_is_one_line_with_its_spaces_collapsed() {
    let rt = mount_with(both()[0], false, |c| c.subject("grep  \"a  b\"\n src"));
    assert_eq!(info(&rt, "te-subject").text.as_deref(), Some("grep \"a b\" src"));
}

#[test]
fn chat_tool_error_every_part_is_keyed_under_the_card() {
    let rt = mount_with(both()[0], true, |c| c.repeat(2));
    for part in ["trigger", "words", "mark", "name", "subject", "repeat", "arrow", "body", "scroll", "error", "copy"] {
        assert!(has(&rt, &format!("te-{part}")), "te-{part}");
    }
    assert!(has(&rt, "te"));
    assert_eq!(inside(&rt, "te-body", "te-error").text.as_deref(), Some(CLEAN));
}

#[test]
fn chat_tool_error_under_reduce_motion_copy_shows_and_the_arrow_turns_at_once() {
    let reveal = |reduced: bool| {
        let mut rt = mount(both()[0], true);
        rt.set_system_reduced_motion(reduced);
        settle(&mut rt);
        let n = over(&mut rt, "te-error");
        assert_eq!(info(&rt, "te-copy").opacity, 1.0);
        n
    };
    let (moving, reduced) = (reveal(false), reveal(true));
    assert!(reduced <= 3, "it settles at once: {reduced} frames");
    assert!(reduced < moving, "against {moving} frames when moving");

    let turn = |reduced: bool| {
        let mut rt = mount(both()[0], false);
        rt.set_system_reduced_motion(reduced);
        click(&mut rt, "te-trigger");
        settle(&mut rt)
    };
    let (moving, reduced) = (turn(false), turn(true));
    assert!(reduced < moving, "the arrow turns in {reduced} frames against {moving} when moving");
}

#[test]
fn chat_tool_error_in_a_right_to_left_locale_the_arrow_ends_the_line_at_the_left() {
    for t in both() {
        let mut rt = mount(t, true);
        set(&mut rt, |s| s.rtl = true);
        settle(&mut rt);
        let (trigger, mark, arrow, error) = (info(&rt, "te-trigger"), info(&rt, "te-mark"), info(&rt, "te-arrow"), info(&rt, "te-error"));
        assert!(arrow.rect[0] < mark.rect[0], "the arrow is past the words, at the left");
        assert!(mark.rect[0] > trigger.rect[0] + trigger.rect[2] / 2.0, "the mark starts at the right");
        let gap = trigger.rect[0] + trigger.rect[2] - (error.rect[0] + error.rect[2]);
        assert!(gap >= BODY_INSET - 0.01, "the error hangs in from the right: {gap}");
        let copy = info(&rt, "te-copy");
        assert!(copy.rect[0] < error.rect[0], "Copy sits at the end of the line, the left");
    }
}
