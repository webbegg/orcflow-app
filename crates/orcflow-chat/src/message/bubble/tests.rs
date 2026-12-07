use orcflow_ui::elements::testing::{Mounted, a11y, both, click, info, mount};
use orcflow_ui::foundations::{RADIUS, SPACE, TextRole};
use rune::{Direction, Key, KeyEvent, Mods, Runtime, Tx, el};

use super::*;
use crate::message::fold::{FOLD_OVER, FOLD_SHOW};

const HELLO: &str = "Hello there";
/// A window's width in the harness (`orcflow_ui::elements::testing::mount`).
const WINDOW: f32 = 480.0;
/// Layout lands on whole device pixels (the harness is 2x): half a point of slack.
const PIXEL: f32 = 0.5;

fn lines(n: usize) -> String {
    (1..=n).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n")
}

fn fold_handler(s: &mut Mounted, open: bool, _: &mut Tx) {
    s.log.push(if open { "open" } else { "close" });
}

fn short(t: Theme<'static>) -> El {
    UserBubble::new("b", HELLO).build_in(t, false)
}
fn short_rtl(t: Theme<'static>) -> El {
    UserBubble::new("b", HELLO).build_in(t, true)
}
fn wide(t: Theme<'static>) -> El {
    UserBubble::new("b", "words that wrap ".repeat(80)).build_in(t, false)
}
fn pending(t: Theme<'static>) -> El {
    UserBubble::new("b", HELLO).pending(true).build_in(t, false)
}
fn run_first(t: Theme<'static>) -> El {
    UserBubble::new("b", HELLO).joins(false, true).build_in(t, false)
}
fn run_second(t: Theme<'static>) -> El {
    UserBubble::new("b", HELLO).joins(true, false).build_in(t, false)
}
fn attached(t: Theme<'static>) -> El {
    UserBubble::new("b", HELLO).attachments(vec![el().key("pic").size(40.0, 40.0)]).build_in(t, false)
}
fn long_shut(t: Theme<'static>) -> El {
    UserBubble::new("b", lines(FOLD_OVER + 1)).on_fold(fold_handler).build_in(t, false)
}
fn long_open(t: Theme<'static>) -> El {
    UserBubble::new("b", lines(FOLD_OVER + 1)).open(true).on_fold(fold_handler).build_in(t, false)
}
fn long_unheld(t: Theme<'static>) -> El {
    UserBubble::new("b", lines(FOLD_OVER + 1)).build_in(t, false)
}
fn exactly_over(t: Theme<'static>) -> El {
    UserBubble::new("b", lines(FOLD_OVER)).on_fold(fold_handler).build_in(t, false)
}

/// The window after the frames the bubble needs to read its column's width.
fn mounted(t: Theme<'static>, view: fn(Theme<'static>) -> El) -> Runtime<Mounted> {
    let mut rt = mount(t, view);
    for _ in 0..2 {
        rt.frame(0.0);
    }
    rt
}

fn has(rt: &Runtime<Mounted>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

fn press(rt: &mut Runtime<Mounted>, key: Key) {
    rt.key(KeyEvent { key, mods: Mods::default() });
    rt.frame(0.0);
}

#[test]
fn chat_message_bubble_flows_with_the_locale_and_lands_at_the_end_of_its_line() {
    assert_eq!(flow(false), Direction::Ltr);
    assert_eq!(flow(true), Direction::Rtl);
    for t in both() {
        let rt = mounted(t, short);
        let (row, bubble) = (info(&rt, "b").rect, info(&rt, "b-bubble").rect);
        assert_eq!(row[2], WINDOW, "its line is the column");
        assert_eq!(bubble[0] + bubble[2], WINDOW, "end-aligned: the bubble's end meets the column's");
        assert!(bubble[0] > 0.0);
        let rt = mounted(t, short_rtl);
        let bubble = info(&rt, "b-bubble").rect;
        assert_eq!(bubble[0], 0.0, "under RTL the end is the left");
        assert!(bubble[0] + bubble[2] < WINDOW);
    }
}

#[test]
fn chat_message_bubble_is_at_most_a_lane_of_its_column_and_never_past_bubble_max() {
    assert_eq!(text_width(WINDOW), WINDOW * LANE - 2.0 * SPACE.md);
    assert_eq!(text_width(10_000.0), BUBBLE_MAX - 2.0 * SPACE.md, "the cap holds in a wide column");
    assert_eq!(text_width(0.0), 0.0, "a column with no room leaves no text width");
    for t in both() {
        let rt = mounted(t, wide);
        let width = info(&rt, "b-bubble").rect[2];
        assert!((width - WINDOW * LANE).abs() < PIXEL, "long text fills the lane: {width}");
        let rt = mounted(t, short);
        assert!(info(&rt, "b-bubble").rect[2] < WINDOW * LANE / 2.0, "short text hugs its words");
    }
}

#[test]
fn chat_message_bubble_wears_the_layer_02_fill_in_the_radius_and_padding_tokens() {
    for t in both() {
        let rt = mounted(t, short);
        let b = info(&rt, "b-bubble");
        assert_eq!(b.fill, t.k.c.layer_02);
        assert_eq!(b.radius, RADIUS.xl);
        let words = info(&rt, "b-text");
        assert_eq!(words.rect[0] - b.rect[0], SPACE.md);
        assert_eq!(words.rect[1] - b.rect[1], SPACE.sm);
        assert_eq!(words.text.as_deref(), Some(HELLO));
        assert_eq!(words.text_color, Some(t.text()));
        assert_eq!(words.text_style.map(|s| s.size), Some(t.font(TextRole::Body).size));
    }
}

#[test]
fn chat_message_bubble_tightens_the_corners_where_a_run_meets_and_brings_its_gap() {
    let [xl, sm] = [RADIUS.xl, RADIUS.sm];
    assert_eq!(corners(false, false), [xl, xl, xl, xl]);
    assert_eq!(corners(true, false), [xl, sm, xl, xl], "a bubble above tightens the top trailing corner");
    assert_eq!(corners(false, true), [xl, xl, sm, xl], "a bubble below, the bottom one");
    assert_eq!(corners(true, true), [xl, sm, sm, xl]);
    let t = both()[0];
    assert_eq!(info(&mounted(t, run_first), "b").rect[1], 0.0, "the first of a run starts the column");
    assert_eq!(info(&mounted(t, run_second), "b").rect[1], RUN_GAP, "the next sits a run's gap under it");
    assert_eq!(info(&mounted(t, short), "b").rect[1], 0.0);
}

#[test]
fn chat_message_bubble_pending_is_muted_ink_on_a_quieter_fill() {
    for t in both() {
        let (sent, queued) = (mounted(t, short), mounted(t, pending));
        let (sent_bubble, queued_bubble) = (info(&sent, "b-bubble"), info(&queued, "b-bubble"));
        assert_eq!((sent_bubble.fill, info(&sent, "b-text").text_color), (t.k.c.layer_02, Some(t.text())));
        assert_eq!((queued_bubble.fill, info(&queued, "b-text").text_color), (t.k.c.layer_01, Some(t.muted())));
        assert_ne!(queued_bubble.fill, sent_bubble.fill);
    }
}

#[test]
fn chat_message_bubble_has_one_accessible_name_and_its_words_are_not_read_twice() {
    let rt = mounted(both()[0], short);
    let node = a11y(&rt, "b-bubble").unwrap_or_default();
    assert_eq!(node["name"].as_str(), Some("You: Hello there"), "{node}");
    assert!(a11y(&rt, "b-text").is_none(), "the words are the bubble's name, not a second node");
    assert!(has(&rt, "b-text"), "yet they are drawn");
}

#[test]
fn chat_message_bubble_puts_its_attachments_in_a_row_above_the_words() {
    let rt = mounted(both()[0], attached);
    let (row, words) = (info(&rt, "b-attachments").rect, info(&rt, "b-text").rect);
    assert!(row[1] + row[3] <= words[1], "the row ends where the words start: {row:?} {words:?}");
    assert_eq!(info(&rt, "pic").rect[2], 40.0);
    assert!(!has(&mounted(both()[0], short), "b-attachments"), "no row without attachments");
}

#[test]
fn chat_message_bubble_fold_shows_eight_lines_of_a_prompt_over_twelve_and_keeps_all_its_words() {
    for t in both() {
        let rt = mounted(t, long_shut);
        let (clip, words) = (info(&rt, "b-fold"), info(&rt, "b-text"));
        assert_eq!(clip.rect[3], FOLD_SHOW as f32 * t.font(TextRole::Body).line_px(), "eight lines show");
        assert!(words.rect[3] > clip.rect[3], "the words are laid out whole under the clip");
        assert!(words.text.as_deref().is_some_and(|w| w.ends_with(&format!("line {}", FOLD_OVER + 1))), "copy gets every line");
        let toggle = a11y(&rt, "b-toggle").unwrap_or_default();
        assert_eq!((toggle["role"].as_str(), toggle["name"].as_str()), (Some("button"), Some("Read more")), "{toggle}");
        assert!(info(&rt, "b-toggle").focusable);
    }
}

#[test]
fn chat_message_bubble_fold_leaves_a_short_prompt_and_exactly_twelve_lines_whole() {
    let t = both()[0];
    for view in [short, exactly_over, long_unheld] {
        let rt = mounted(t, view);
        assert!(!has(&rt, "b-fold") && !has(&rt, "b-toggle"));
    }
    assert_eq!(info(&mounted(t, exactly_over), "b-text").rect[3], FOLD_OVER as f32 * t.font(TextRole::Body).line_px());
}

#[test]
fn chat_message_bubble_fold_open_shows_every_line_under_a_show_less_toggle() {
    let t = both()[0];
    let rt = mounted(t, long_open);
    assert!(!has(&rt, "b-fold"), "no clip once open");
    assert_eq!(info(&rt, "b-text").rect[3], (FOLD_OVER + 1) as f32 * t.font(TextRole::Body).line_px());
    let toggle = info(&rt, "b-toggle");
    assert_eq!((toggle.label.as_deref(), toggle.expanded), (Some("Show less"), Some(true)));
}

#[test]
fn chat_message_bubble_fold_toggle_asks_the_app_for_the_other_state() {
    let t = both()[0];
    let mut rt = mounted(t, long_shut);
    click(&mut rt, "b-toggle");
    assert_eq!(rt.state.log, ["open"], "the app holds `open`: a press only asks");
    assert!(has(&rt, "b-fold"), "the bubble stays folded until the app says open");
    let mut rt = mounted(t, long_open);
    click(&mut rt, "b-toggle");
    assert_eq!(rt.state.log, ["close"]);
}

#[test]
fn chat_message_bubble_fold_toggle_works_from_the_keyboard() {
    let t = both()[0];
    // Space presses the focused control; Return does too in a window that sets `press_on_return`.
    let mut rt = mounted(t, long_shut);
    press(&mut rt, Key::Tab);
    assert!(info(&rt, "b-toggle").focused, "the toggle is the bubble's Tab stop");
    press(&mut rt, Key::Text(" ".into()));
    assert_eq!(rt.state.log, ["open"]);
}
