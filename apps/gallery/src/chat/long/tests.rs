use super::*;
use rune::Runtime;
use sleipnir_shell::testing::{click, has_text, runtime_for, shown};
use sleipnir_shell::views;

const FRAME: f64 = 1.0 / 60.0;
/// A wheel turn that takes the view many screens up.
const FAR_UP: f32 = 6000.0;
/// Far more rows than the page's timeline holds, mounted margin included.
const BUILT_AT_MOST: usize = 200;
/// Frames a Reset moves for at least when it animates: an instant one comes to rest in fewer.
const ANIMATED_AT_LEAST: usize = 10;

fn settle(rt: &mut Runtime<App>) {
    rt.frame(0.0);
    for _ in 0..600 {
        if !rt.frame(FRAME) {
            return;
        }
    }
    panic!("the page does not come to rest");
}

fn opened(dark: bool) -> Runtime<App> {
    let mut rt = runtime_for(App::new(&crate::DEF), dark);
    rt.update(|s, _| views::open(s, "chat-long"));
    settle(&mut rt);
    rt
}

fn rect(rt: &Runtime<App>, key: &str) -> Option<[f32; 4]> {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).map(|e| e.rect)
}

fn wheel(rt: &mut Runtime<App>, dy: f32) {
    let r = rect(rt, "long-scroll").unwrap_or_default();
    rt.wheel(r[0] + r[2] / 2.0, r[1] + r[3] / 4.0, dy);
    settle(rt);
}

fn built(rt: &Runtime<App>) -> usize {
    rt.elements().into_iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("long-row-") && k[9..].parse::<usize>().is_ok())).count()
}

/// Whether message `i` is built and its bottom sits at the bottom of the viewport (within its padding).
fn row_at_end(rt: &Runtime<App>, i: usize) -> bool {
    let (Some(view), Some(row)) = (rect(rt, "long-scroll"), rect(rt, &row_key(i))) else { return false };
    let gap = view[1] + view[3] - (row[1] + row[3]);
    (0.0..=2.0 * SPACE.lg).contains(&gap)
}

#[test]
fn gallery_chat_long_at_rest_shows_the_end_and_builds_only_near_it() {
    for dark in [false, true] {
        let rt = opened(dark);
        assert!(row_at_end(&rt, START_ROWS - 1), "the last message is at the bottom");
        assert!(rect(&rt, &row_key(0)).is_none(), "the first is not built");
        assert!(built(&rt) < BUILT_AT_MOST, "{} of {START_ROWS} built", built(&rt));
        assert!(has_text(&rt, "Following the end"));
    }
}

#[test]
fn gallery_chat_long_adding_a_hundred_follows_the_end() {
    let mut rt = opened(false);
    click(&mut rt, "long-add");
    settle(&mut rt);
    assert!(row_at_end(&rt, START_ROWS + BATCH - 1), "the newest shows");
    assert!(built(&rt) < BUILT_AT_MOST);
}

#[test]
fn gallery_chat_long_reset_after_adding_lands_on_the_end_and_still_follows() {
    let mut rt = opened(true);
    click(&mut rt, "long-add");
    settle(&mut rt);
    click(&mut rt, "long-reset");
    settle(&mut rt);
    assert!(row_at_end(&rt, START_ROWS - 1), "the two thousandth is at the bottom");
    assert!(has_text(&rt, "Following the end"), "and the page did not detach");
}

#[test]
fn gallery_chat_long_reset_animates_and_follows_the_end_on_every_frame() {
    let mut rt = opened(false);
    click(&mut rt, "long-add");
    settle(&mut rt);
    click(&mut rt, "long-reset");
    rt.frame(0.0);
    let mut moving = 0;
    while moving < 600 && rt.frame(FRAME) {
        moving += 1;
        // A pinned view over virtual rows once left its end while rows went (anomalyco/rune#5043).
        assert!(has_text(&rt, "Following the end"), "frame {moving}: the page detached");
    }
    assert!(moving >= ANIMATED_AT_LEAST, "Reset animates: it moved for {moving} frames");
    assert!(row_at_end(&rt, START_ROWS - 1), "the two thousandth is at the bottom");
}

#[test]
fn gallery_chat_long_far_up_the_jump_leads_back_and_reset_puts_it_back() {
    let mut rt = opened(true);
    wheel(&mut rt, FAR_UP);
    assert!(shown(&rt, "long-jump-button") && has_text(&rt, "Jump to latest shows"));
    assert!(rect(&rt, &row_key(START_ROWS - 1)).is_none(), "the end is no longer built");
    click(&mut rt, "long-add");
    settle(&mut rt);
    click(&mut rt, "long-jump-button");
    settle(&mut rt);
    assert!(row_at_end(&rt, START_ROWS + BATCH - 1), "it glided to the true end");
    assert!(has_text(&rt, "Following the end"));
    click(&mut rt, "long-reset");
    settle(&mut rt);
    assert!(row_at_end(&rt, START_ROWS - 1), "two thousand again");
}
