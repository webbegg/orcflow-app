use super::*;
use crate::READING_W;
use crate::timeline::follow::{self, Follow};
use crate::timeline::frame::{PAD_Y, SIDE};
use crate::timeline::jump::JumpToLatest;
use rune::{Cx, Env, Runtime, col, el};
use sleipnir_ui::elements::testing::{a11y, both, info};

const FRAME: f64 = 1.0 / 60.0;
const ROW_H: f32 = 40.0;
const ROWS: usize = 30;
const WINDOW: (f32, f32) = (480.0, 360.0);
/// A wheel turn that takes the view well past a screen and `FAR_MIN` up.
const FAR_UP: f32 = 1200.0;
/// A wheel turn that is far from the end but stops short of the top (anchoring holds off it).
const MID_UP: f32 = 600.0;
/// A wheel turn that leaves the end but stays within a screen.
const A_LITTLE: f32 = 60.0;

struct Demo {
    t: Theme<'static>,
    rows: usize,
    /// Older rows added above the first (history that loads).
    above: usize,
    follow: Follow,
    events: Vec<String>,
    labelled: bool,
}

fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
    let older = (0..s.above).map(|i| el().key(format!("above{i}")).w_full().h(ROW_H));
    let rows = older.chain((0..s.rows).map(|i| el().key(format!("row{i}")).w_full().h(ROW_H))).collect();
    let jump = JumpToLatest::new("jump")
        .shown(s.follow.far())
        .on_press_tx(|s: &mut Demo, tx: &mut Tx| {
            s.follow = Follow::Following;
            jump_to_end(tx, "tl");
        })
        .build(s.t);
    let mut timeline = Timeline::new("tl", rows).following(s.follow.following()).empty(el().key("nothing").size(80.0, 20.0)).over(jump).on_event(
        |s: &mut Demo, ev| {
            s.events.push(format!("{ev:?}"));
            s.follow = follow::step(std::mem::take(&mut s.follow), ev).0;
        },
    );
    if s.labelled {
        timeline = timeline.label("Conversation");
    }
    col().w_full().h_full().child(timeline.build(s.t))
}

fn mount_sized(t: Theme<'static>, rows: usize, size: (f32, f32), reduced: bool) -> Runtime<Demo> {
    let state = Demo { t, rows, above: 0, follow: Follow::Following, events: Vec::new(), labelled: true };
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

fn add(rt: &mut Runtime<Demo>, n: usize) {
    rt.update(|s, _| s.rows += n);
    settle(rt);
}

fn wheel(rt: &mut Runtime<Demo>, dy: f32) {
    let r = info(rt, "tl-scroll").rect;
    rt.wheel(r[0] + r[2] / 2.0, r[1] + r[3] / 4.0, dy);
    settle(rt);
}

fn top(rt: &Runtime<Demo>, key: &str) -> f32 {
    info(rt, key).rect[1]
}

fn has(rt: &Runtime<Demo>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

/// Whether the last row's bottom edge sits at the bottom of the viewport (inside its padding).
fn at_end(rt: &Runtime<Demo>) -> bool {
    let (view, last) = (info(rt, "tl-scroll").rect, info(rt, &format!("row{}", rt.state.rows - 1)).rect);
    let gap = view[1] + view[3] - (last[1] + last[3]);
    (0.0..=PAD_Y + 1.0).contains(&gap)
}

#[test]
fn chat_timeline_is_one_labelled_region_over_the_rows() {
    for t in both() {
        let rt = mount_sized(t, ROWS, WINDOW, false);
        let scroll = info(&rt, "tl-scroll");
        assert_eq!((scroll.role, scroll.label.as_deref(), scroll.scroll_axes), ("region", Some("Conversation"), [false, true]));
        let node = a11y(&rt, "tl-scroll").map(|n| n.to_string()).unwrap_or_default();
        assert!(node.contains("Conversation"), "{node}");
    }
}

#[test]
fn chat_timeline_without_a_label_is_a_plain_scroll() {
    let mut rt = mount(ROWS);
    rt.update(|s, _| s.labelled = false);
    settle(&mut rt);
    assert_eq!(info(&rt, "tl-scroll").label, None);
    assert_ne!(info(&rt, "tl-scroll").role, "region");
}

#[test]
fn chat_timeline_rows_read_in_a_centred_column_of_the_reading_width() {
    let rt = mount_sized(both()[0], ROWS, (1200.0, 360.0), false);
    let (scroll, rows) = (info(&rt, "tl-scroll").rect, info(&rt, "tl-rows").rect);
    assert_eq!(rows[2], READING_W, "held to the reading width");
    assert!((rows[0] - scroll[0] - (scroll[2] - rows[2]) / 2.0).abs() <= 1.0, "centred: {rows:?} in {scroll:?}");
    assert!(scroll[2] > READING_W + 2.0 * SIDE, "while the scroll itself spans the window");
    let narrow = mount(ROWS);
    assert!(info(&narrow, "tl-rows").rect[2] <= WINDOW.0, "a narrow window gives the rows all it has");
}

#[test]
fn chat_timeline_starts_on_its_end() {
    let rt = mount(ROWS);
    assert!(at_end(&rt), "the last row is at the bottom");
    assert_eq!(rt.state.follow, Follow::Following);
}

#[test]
fn chat_timeline_following_holds_its_end_when_rows_are_added() {
    let mut rt = mount(ROWS);
    for _ in 0..3 {
        add(&mut rt, 2);
        assert!(at_end(&rt), "{} rows: the newest shows", rt.state.rows);
    }
    assert_eq!(rt.state.follow, Follow::Following);
}

#[test]
fn chat_timeline_leaving_the_end_detaches_and_reports_each_change_once() {
    let mut rt = mount(ROWS);
    wheel(&mut rt, A_LITTLE);
    assert_eq!(rt.state.follow, Follow::Detached { far: false }, "{:?}", rt.state.events);
    assert!(!has(&rt, "jump-button"), "a little up is not far");
    wheel(&mut rt, FAR_UP);
    assert_eq!(rt.state.follow, Follow::Detached { far: true }, "{:?}", rt.state.events);
    let reports = rt.state.events.len();
    settle(&mut rt);
    for _ in 0..30 {
        rt.frame(FRAME);
    }
    assert_eq!(rt.state.events.len(), reports, "a still view reports nothing more");
}

#[test]
fn chat_timeline_detached_holds_the_rows_above_in_place_when_rows_are_added() {
    let mut rt = mount(ROWS);
    wheel(&mut rt, FAR_UP);
    let (first, second) = (top(&rt, "row3"), top(&rt, "row4"));
    add(&mut rt, 4);
    assert_eq!(top(&rt, "row3"), first, "the row on screen has not moved");
    assert_eq!(top(&rt, "row4"), second);
    assert!(!at_end(&rt), "and the end is not dragged back");
    assert!(!rt.state.follow.following());
}

#[test]
fn chat_timeline_detached_holds_the_rows_in_place_when_rows_land_above() {
    let mut rt = mount(ROWS);
    wheel(&mut rt, MID_UP);
    let place = top(&rt, "row10");
    rt.update(|s, _| s.above += 3);
    settle(&mut rt);
    assert!((top(&rt, "row10") - place).abs() <= 0.5, "older rows push nothing on screen: {place} then {}", top(&rt, "row10"));
}

#[test]
fn chat_timeline_the_jump_shows_only_when_far() {
    let mut rt = mount(ROWS);
    assert!(!has(&rt, "jump-button"), "at the end");
    wheel(&mut rt, A_LITTLE);
    assert!(!has(&rt, "jump-button"), "within a screen");
    wheel(&mut rt, FAR_UP);
    assert!(has(&rt, "jump-button"), "more than a screen up");
    wheel(&mut rt, -FAR_UP);
    assert!(!has(&rt, "jump-button"), "back at the end");
    assert_eq!(rt.state.follow, Follow::Following, "arriving follows again");
}

#[test]
fn chat_timeline_the_jump_sits_over_the_bottom_edge_without_taking_room() {
    let mut rt = mount(ROWS);
    let before = info(&rt, "tl-scroll").rect;
    wheel(&mut rt, FAR_UP);
    let (scroll, jump) = (info(&rt, "tl-scroll").rect, info(&rt, "jump-button").rect);
    assert_eq!(scroll, before, "the scroll is the same size with the button over it");
    assert!((jump[0] + jump[2] / 2.0 - (scroll[0] + scroll[2] / 2.0)).abs() <= 1.0, "centred: {jump:?} over {scroll:?}");
    assert!(((scroll[1] + scroll[3]) - (jump[1] + jump[3]) - OVER_LIFT).abs() <= 1.0, "lifted off the edge: {jump:?} over {scroll:?}");
}

#[test]
fn chat_timeline_pressing_the_jump_glides_to_the_end_and_follows_again() {
    let mut rt = mount(ROWS);
    wheel(&mut rt, FAR_UP);
    sleipnir_ui::elements::testing::click(&mut rt, "jump-button");
    assert_eq!(rt.state.follow, Follow::Following, "the app follows again at once");
    let mid = top(&rt, "row3");
    settle(&mut rt);
    assert!(at_end(&rt), "it lands on the end");
    assert_ne!(top(&rt, "row3"), mid, "it moved");
    assert!(!has(&rt, "jump-button"), "and the button is gone");
    add(&mut rt, 2);
    assert!(at_end(&rt), "and a new row shows");
}

#[test]
fn chat_timeline_reduce_motion_jumps_to_the_end_at_once() {
    let mut rt = mount_sized(both()[1], ROWS, WINDOW, true);
    wheel(&mut rt, FAR_UP);
    assert!(has(&rt, "jump-button"));
    sleipnir_ui::elements::testing::click(&mut rt, "jump-button");
    rt.frame(FRAME);
    assert!(at_end(&rt), "no glide: one frame lands it");
    rt.frame(FRAME);
    assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some("jump-button") && e.opacity > 0.0 && !e.exiting), "the button is leaving");
}

#[test]
fn chat_timeline_without_rows_it_shows_its_empty_slot_centred() {
    for t in both() {
        let rt = mount_sized(t, 0, WINDOW, false);
        assert!(!has(&rt, "tl-scroll"), "nothing to scroll");
        let (area, nothing) = (info(&rt, "tl-empty").rect, info(&rt, "nothing").rect);
        assert!((nothing[0] + nothing[2] / 2.0 - (area[0] + area[2] / 2.0)).abs() <= 1.0, "centred across");
        assert!((nothing[1] + nothing[3] / 2.0 - (area[1] + area[3] / 2.0)).abs() <= 1.0, "and down");
    }
}

#[test]
fn chat_timeline_the_first_row_replaces_the_empty_slot_and_follows() {
    let mut rt = mount_sized(both()[0], 0, WINDOW, false);
    add(&mut rt, ROWS);
    assert!(!has(&rt, "nothing") && has(&rt, "tl-scroll"));
    assert!(at_end(&rt));
}

#[test]
fn chat_timeline_the_wheel_reaches_the_rows_through_the_lane_the_jump_sits_in() {
    let mut rt = mount(ROWS);
    let r = info(&rt, "tl-scroll").rect;
    let before = top(&rt, "row20");
    rt.wheel(r[0] + r[2] / 2.0, r[1] + r[3] - OVER_LIFT, A_LITTLE);
    settle(&mut rt);
    assert_ne!(top(&rt, "row20"), before, "a wheel at the bottom edge still scrolls");
}

/// Rows with one that opens: `DISC` holds a sticky header and, open, a body below it. Its
/// header press asks for the hold with `follow::disclose` when `keep` is set, and not at all
/// otherwise (the same press without the helper, to show what the hold changes).
struct Disc {
    t: Theme<'static>,
    open: bool,
    keep: bool,
    follow: Follow,
}

const DISC: usize = 12;
const BODY_H: f32 = 600.0;
/// A wheel turn that leaves the view's top inside the open body, the header stuck there.
const INTO_BODY: f32 = 700.0;

fn disc_view(s: &Disc, _: &mut Cx<Disc>) -> El {
    let rows = (0..ROWS)
        .map(|i| {
            if i != DISC {
                return el().key(format!("row{i}")).w_full().h(ROW_H);
            }
            let header = el().key("hdr").w_full().h(ROW_H).sticky_top(0.0).on_press(|s: &mut Disc, tx: &mut Tx| {
                s.open = !s.open;
                if s.keep {
                    follow::disclose(tx, &mut s.follow, s.open, "disc", "hdr");
                }
            });
            let mut row = col().key("disc").w_full().child(header);
            if s.open {
                row = row.child(el().key("body").w_full().h(BODY_H));
            }
            row
        })
        .collect();
    let timeline = Timeline::new("tl", rows).following(s.follow.following()).on_event(|s: &mut Disc, ev| {
        s.follow = follow::step(std::mem::take(&mut s.follow), ev).0;
    });
    col().w_full().h_full().child(timeline.build(s.t))
}

/// A timeline scrolled `up` from its end with row `DISC` open or shut.
fn mount_disc(open: bool, keep: bool, up: f32) -> Runtime<Disc> {
    let mut rt = Runtime::new(Disc { t: both()[0], open, keep, follow: Follow::Following }, disc_view, WINDOW, Env::new(true, 2.0));
    settle(&mut rt);
    let r = info(&rt, "tl-scroll").rect;
    rt.wheel(r[0] + r[2] / 2.0, r[1] + r[3] / 4.0, up);
    settle(&mut rt);
    rt
}

/// Presses the header, then frames until it rests; the header's top edge each frame.
fn press_header(rt: &mut Runtime<Disc>) -> Vec<f32> {
    sleipnir_ui::elements::testing::click(rt, "hdr");
    (0..120)
        .map(|_| {
            rt.frame(FRAME);
            info(rt, "hdr").rect[1]
        })
        .collect()
}

#[test]
fn chat_timeline_a_disclosure_shutting_off_the_end_keeps_its_header_where_it_showed() {
    let mut rt = mount_disc(true, true, INTO_BODY);
    let shown = info(&rt, "hdr").rect[1];
    assert_eq!(shown, 0.0, "the view's top is inside the body: the header is stuck at the top edge");
    let rows = press_header(&mut rt);
    assert!(!rt.state.open);
    for (frame, y) in rows.iter().enumerate() {
        assert!((y - shown).abs() <= 1.0, "frame {frame}: the header moved from {shown} to {y}");
    }
    let row_below = info(&rt, "row13").rect[1] - info(&rt, "hdr").rect[1];
    assert!((row_below - ROW_H).abs() <= 1.0, "and the row below it closes up under it: {row_below}");
    assert_eq!(rt.state.follow, Follow::Anchored { key: "hdr".to_owned(), far: false }, "holding the header");
}

#[test]
fn chat_timeline_without_the_hold_a_shutting_disclosure_takes_its_header_out_of_view() {
    // The reason `follow::disclose` exists: the same press, the same timeline, no hold.
    let mut rt = mount_disc(true, false, INTO_BODY);
    let shown = info(&rt, "hdr").rect[1];
    let rows = press_header(&mut rt);
    let last = rows.last().copied().unwrap_or_default();
    assert!(last < shown - ROW_H, "the body shuts under the view and the header scrolls away: {shown} then {last}");
    assert_eq!(rt.state.follow, Follow::Detached { far: false }, "and nothing was stepped");
}

#[test]
fn chat_timeline_a_disclosure_opening_off_the_end_holds_the_opened_row() {
    let mut rt = mount_disc(false, true, MID_UP);
    let shown = info(&rt, "hdr").rect[1];
    assert!(shown > 0.0 && shown < WINDOW.1, "the header shows: {shown}");
    let rows = press_header(&mut rt);
    assert!(rt.state.open);
    for (frame, y) in rows.iter().enumerate() {
        assert!((y - shown).abs() <= 1.0, "frame {frame}: the header moved from {shown} to {y}");
    }
    assert_eq!(rt.state.follow, Follow::Anchored { key: "disc".to_owned(), far: true }, "holding the opened row");
    assert!(info(&rt, "body").rect[1] > info(&rt, "hdr").rect[1], "the body grew in below it");
}
