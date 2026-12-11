use std::borrow::Cow;

use super::*;
use crate::READING_W;
use crate::timeline::follow::{self, Follow};
use crate::timeline::frame::PAD_Y;
use crate::timeline::jump::JumpToLatest;
use crate::timeline::scroll::jump_to_end;
use rune::{Cx, Env, Runtime, Tx, col, el, row};
use sleipnir_ui::elements::Button;
use sleipnir_ui::elements::testing::{a11y, both, click, info};

const FRAME: f64 = 1.0 / 60.0;
/// What the list guesses an unbuilt row is; the rows themselves run shorter and taller.
const GUESS: f32 = 30.0;
const ROWS: usize = 40;
/// A transcript long enough that building it whole would be the cost this builder avoids.
const LONG: usize = 5000;
const WINDOW: (f32, f32) = (480.0, 360.0);
/// A wheel turn well past a screen and `FAR_MIN` up.
const FAR_UP: f32 = 1200.0;
/// A wheel turn that is far from the end but stops short of the top.
const MID_UP: f32 = 600.0;
/// Rows the Add control lands at once.
const SOME: usize = 100;
/// Far more rows than a window holds, mounted margin included.
const BUILT_AT_MOST: usize = 200;

/// Row `id`'s height: 40 to 130 points, so no row is the guess.
fn height(id: usize) -> f32 {
    40.0 + (id % 4) as f32 * 30.0
}

struct Demo {
    t: Theme<'static>,
    /// The rows' ids in order; their keys are `m<id>`.
    ids: Vec<usize>,
    /// Bumped when rows change other than by landing at the end.
    version: u64,
    follow: Follow,
    events: Vec<String>,
    labelled: bool,
    /// The last row carries a button (to see where focus goes when it scrolls out).
    button: bool,
}

fn key_of(id: usize) -> String {
    format!("m{id}")
}

fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
    let jump = JumpToLatest::new("jump")
        .shown(s.follow.far())
        .on_press_tx(|s: &mut Demo, tx: &mut Tx| {
            s.follow = Follow::Following;
            jump_to_end(tx, "tl");
        })
        .build(s.t);
    let mut timeline = VirtualTimeline::new(
        "tl",
        s.ids.len(),
        |s: &Demo, i| Cow::Owned(key_of(s.ids[i])),
        |s: &Demo, i, _| {
            let id = s.ids[i];
            let row = col().w_full().h(height(id));
            if s.button && i + 1 == s.ids.len() {
                row.child(el().key("last-button").size(80.0, 24.0).role("button").label("Copy").focusable(true).on_press(|_: &mut Demo| ()))
            } else {
                row
            }
        },
    )
    .estimate(GUESS)
    .append_only()
    .version(s.version)
    .following(s.follow.following())
    .empty(el().key("nothing").size(80.0, 20.0))
    .over(jump)
    .on_event(|s: &mut Demo, ev| {
        s.events.push(format!("{ev:?}"));
        s.follow = follow::step(std::mem::take(&mut s.follow), ev).0;
    });
    if s.labelled {
        timeline = timeline.label("Conversation");
    }
    // Controls outside the timeline, after it in focus order; their presses animate.
    let more = Button::new("Add")
        .on_press(|s: &mut Demo, _: &mut Tx| {
            let next = s.ids.len();
            s.ids.extend(next..next + SOME);
        })
        .build(s.t.k)
        .key("more");
    let reset = Button::new("Reset").on_press(|s: &mut Demo, _: &mut Tx| s.ids.truncate(LONG)).build(s.t.k).key("reset");
    col().w_full().h_full().child(timeline.build(s.t)).child(row().gap(8.0).child(more).child(reset))
}

fn mount_sized(t: Theme<'static>, rows: usize, size: (f32, f32), reduced: bool) -> Runtime<Demo> {
    let state = Demo { t, ids: (0..rows).collect(), version: 0, follow: Follow::Following, events: Vec::new(), labelled: true, button: false };
    let mut rt = Runtime::new(state, view, size, Env::new(t.dark(), 2.0));
    rt.set_system_reduced_motion(reduced);
    settle(&mut rt);
    rt
}

fn mount(rows: usize) -> Runtime<Demo> {
    mount_sized(both()[0], rows, WINDOW, false)
}

/// Frames until nothing moves.
fn settle<S: 'static>(rt: &mut Runtime<S>) {
    rt.frame(0.0);
    for _ in 0..600 {
        if !rt.frame(FRAME) {
            return;
        }
    }
    panic!("it does not come to rest");
}

/// Lands `n` rows at the end.
fn add(rt: &mut Runtime<Demo>, n: usize) {
    rt.update(|s, _| {
        let next = s.ids.len();
        s.ids.extend(next..next + n);
    });
    settle(rt);
}

fn wheel(rt: &mut Runtime<Demo>, dy: f32) {
    let r = info(rt, "tl-scroll").rect;
    rt.wheel(r[0] + r[2] / 2.0, r[1] + r[3] / 4.0, dy);
    settle(rt);
}

fn built(rt: &Runtime<Demo>) -> Vec<String> {
    rt.elements().into_iter().filter_map(|e| e.key.filter(|k| k.starts_with('m') && k[1..].parse::<usize>().is_ok())).collect()
}

fn has(rt: &Runtime<Demo>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

/// The first built row whose top is inside the viewport, and that top.
fn first_in_view(rt: &Runtime<Demo>) -> (String, f32) {
    let view = info(rt, "tl-scroll").rect;
    let mut rows: Vec<(String, f32)> =
        built(rt).into_iter().map(|k| (k.clone(), info(rt, &k).rect[1])).filter(|(_, y)| *y >= view[1] && *y < view[1] + view[3]).collect();
    rows.sort_by(|a, b| a.1.total_cmp(&b.1));
    rows.first().cloned().unwrap_or_default()
}

/// Whether the last row is built and its bottom edge sits at the bottom of the viewport.
fn at_end(rt: &Runtime<Demo>) -> bool {
    let last = key_of(*rt.state.ids.last().unwrap_or(&0));
    if !has(rt, &last) {
        return false;
    }
    let (view, last) = (info(rt, "tl-scroll").rect, info(rt, &last).rect);
    let gap = view[1] + view[3] - (last[1] + last[3]);
    (0.0..=PAD_Y + 1.0).contains(&gap)
}

#[test]
fn chat_vtimeline_builds_only_the_rows_near_the_view() {
    let rt = mount(LONG);
    let rows = built(&rt);
    assert!(rows.len() < BUILT_AT_MOST, "{} of {LONG} rows built", rows.len());
    assert!(rows.contains(&key_of(LONG - 1)), "the newest is");
    assert!(!rows.contains(&key_of(0)), "the oldest is not");
}

#[test]
fn chat_vtimeline_is_one_labelled_region_over_rows_of_the_reading_width() {
    for t in both() {
        let rt = mount_sized(t, ROWS, (1200.0, 360.0), false);
        let scroll = info(&rt, "tl-scroll");
        assert_eq!((scroll.role, scroll.label.as_deref(), scroll.scroll_axes), ("region", Some("Conversation"), [false, true]));
        let node = a11y(&rt, "tl-scroll").map(|n| n.to_string()).unwrap_or_default();
        assert!(node.contains("Conversation"), "{node}");
        let rows = info(&rt, "tl-rows").rect;
        assert_eq!(rows[2], READING_W, "held to the reading width");
        assert!((rows[0] - scroll.rect[0] - (scroll.rect[2] - rows[2]) / 2.0).abs() <= 1.0, "centred: {rows:?} in {:?}", scroll.rect);
    }
}

#[test]
fn chat_vtimeline_without_a_label_is_a_plain_scroll() {
    let mut rt = mount(ROWS);
    rt.update(|s, _| s.labelled = false);
    settle(&mut rt);
    assert_eq!(info(&rt, "tl-scroll").label, None);
    assert_ne!(info(&rt, "tl-scroll").role, "region");
}

#[test]
fn chat_vtimeline_starts_on_its_end_and_holds_it_while_rows_land() {
    let mut rt = mount(LONG);
    assert!(at_end(&rt), "the last row is at the bottom");
    for _ in 0..3 {
        add(&mut rt, 2);
        assert!(at_end(&rt), "{} rows: the newest shows", rt.state.ids.len());
    }
    assert_eq!(rt.state.follow, Follow::Following);
}

#[test]
fn chat_vtimeline_following_holds_its_end_when_rows_go() {
    let mut rt = mount(LONG);
    click(&mut rt, "more");
    settle(&mut rt);
    assert_eq!(rt.state.ids.len(), LONG + SOME);
    assert!(at_end(&rt));
    click(&mut rt, "reset");
    settle(&mut rt);
    assert_eq!(rt.state.ids.len(), LONG);
    assert!(at_end(&rt), "the new last row is at the bottom: {:?}", first_in_view(&rt));
    assert_eq!(rt.state.follow, Follow::Following);
}

#[test]
fn chat_vtimeline_detached_holds_the_row_in_view_when_rows_land_below() {
    let mut rt = mount(LONG);
    wheel(&mut rt, FAR_UP);
    assert_eq!(rt.state.follow, Follow::Detached { far: true }, "{:?}", rt.state.events);
    let (row, place) = first_in_view(&rt);
    add(&mut rt, 6);
    assert_eq!(info(&rt, &row).rect[1], place, "{row} has not moved");
    assert!(!at_end(&rt), "and the end is not dragged back");
}

#[test]
fn chat_vtimeline_detached_holds_the_row_in_view_when_rows_land_above() {
    let mut rt = mount(ROWS);
    wheel(&mut rt, MID_UP);
    let (row, place) = first_in_view(&rt);
    rt.update(|s, _| {
        let older = (LONG..LONG + 3).rev();
        s.ids.splice(0..0, older);
        s.version += 1;
    });
    settle(&mut rt);
    assert!((info(&rt, &row).rect[1] - place).abs() <= 0.5, "older rows push nothing on screen: {row} at {place} then {}", info(&rt, &row).rect[1]);
}

#[test]
fn chat_vtimeline_the_jump_glides_back_over_rows_it_has_only_guessed_and_follows_again() {
    let mut rt = mount(LONG);
    for _ in 0..5 {
        wheel(&mut rt, FAR_UP * 4.0);
    }
    assert!(has(&rt, "jump-button"), "far up");
    assert!(!has(&rt, &key_of(LONG - 1)), "the end is no longer built");
    click(&mut rt, "jump-button");
    assert_eq!(rt.state.follow, Follow::Following, "the app follows again at once");
    settle(&mut rt);
    assert!(at_end(&rt), "it lands on the true end: {:?}", first_in_view(&rt));
    assert!(!has(&rt, "jump-button"));
    add(&mut rt, 2);
    assert!(at_end(&rt), "and a new row shows");
}

#[test]
fn chat_vtimeline_reduce_motion_jumps_to_the_end() {
    let mut rt = mount_sized(both()[1], LONG, WINDOW, true);
    wheel(&mut rt, FAR_UP * 4.0);
    click(&mut rt, "jump-button");
    settle(&mut rt);
    assert!(at_end(&rt));
}

#[test]
fn chat_vtimeline_without_rows_it_shows_its_empty_slot_until_the_first_lands() {
    let mut rt = mount(0);
    assert!(!has(&rt, "tl-scroll") && has(&rt, "nothing"), "nothing to scroll");
    add(&mut rt, ROWS);
    assert!(!has(&rt, "nothing") && has(&rt, "tl-scroll"));
    assert!(at_end(&rt));
}

/// The builder's `focus_return` does it: without it, Rune's fallback hands focus to the next
/// control on, the Add button after the timeline.
#[test]
fn chat_vtimeline_a_focused_control_that_scrolls_out_hands_focus_to_the_viewport() {
    let mut rt = mount(LONG);
    rt.update(|s, _| s.button = true);
    settle(&mut rt);
    click(&mut rt, "last-button");
    assert!(info(&rt, "last-button").focused, "the press focused it");
    for _ in 0..5 {
        wheel(&mut rt, FAR_UP * 4.0);
    }
    assert!(!has(&rt, &key_of(LONG - 1)), "its row is no longer built");
    let focused: Vec<_> = rt.elements().into_iter().filter(|e| e.focused).filter_map(|e| e.key).collect();
    assert_eq!(focused, ["tl-scroll"], "the scroll keys keep working");
}

/// A long timeline whose row `DISC` opens: its header press holds it with `follow::disclose`.
struct Disc {
    t: Theme<'static>,
    open: bool,
    follow: Follow,
}

/// Far enough from the end that `MID_UP` brings its header into view.
const DISC: usize = LONG - 8;
const BODY_H: f32 = 600.0;

fn disc_view(s: &Disc, _: &mut Cx<Disc>) -> El {
    let timeline = VirtualTimeline::new(
        "tl",
        LONG,
        |_: &Disc, i| Cow::Owned(if i == DISC { "disc".to_owned() } else { key_of(i) }),
        |s: &Disc, i, _| {
            if i != DISC {
                return col().w_full().h(height(i));
            }
            let header = el().key("hdr").w_full().h(40.0).on_press(|s: &mut Disc, tx: &mut Tx| {
                s.open = !s.open;
                follow::disclose(tx, &mut s.follow, s.open, "disc", "hdr");
            });
            let row = col().w_full().child(header);
            if s.open { row.child(el().key("body").w_full().h(BODY_H)) } else { row }
        },
    )
    .estimate(GUESS)
    .following(s.follow.following())
    .on_event(|s: &mut Disc, ev| s.follow = follow::step(std::mem::take(&mut s.follow), ev).0);
    col().w_full().h_full().child(timeline.build(s.t))
}

#[test]
fn chat_vtimeline_a_disclosure_opening_off_the_end_holds_the_opened_row() {
    let mut rt = Runtime::new(Disc { t: both()[0], open: false, follow: Follow::Following }, disc_view, WINDOW, Env::new(true, 2.0));
    settle(&mut rt);
    let r = info(&rt, "tl-scroll").rect;
    rt.wheel(r[0] + r[2] / 2.0, r[1] + r[3] / 4.0, MID_UP);
    settle(&mut rt);
    let shown = info(&rt, "hdr").rect[1];
    assert!(shown > r[1] && shown < r[1] + r[3], "the header shows: {shown}");
    click(&mut rt, "hdr");
    for frame in 0..120 {
        rt.frame(FRAME);
        let y = info(&rt, "hdr").rect[1];
        assert!((y - shown).abs() <= 1.0, "frame {frame}: the header moved from {shown} to {y}");
    }
    assert!(rt.state.open && matches!(rt.state.follow, Follow::Anchored { .. }), "{:?}", rt.state.follow);
    assert!(info(&rt, "body").rect[1] > shown, "the body grew in below it");
}
