use super::*;

/// Frames at 60 Hz.
const DT: f64 = FRAME;

/// A text that grows by `chunk` bytes every `every` seconds, stepped each frame from `from` for
/// `secs`; what each frame let through.
fn stream(drip: &mut Drip, from: f64, secs: f64, chunk: usize, every: f64, arrived: &mut usize) -> Vec<usize> {
    let mut shown = Vec::new();
    let mut next = from;
    let mut t = from;
    while t < from + secs {
        if t >= next {
            *arrived += chunk;
            next += every;
        }
        let at = drip.step(t, *arrived, true);
        drip.commit(at);
        shown.push(at);
        t += DT;
    }
    shown
}

/// Steps until nothing more is wanted, up to `limit` frames: the time it took.
fn settle(drip: &mut Drip, mut t: f64, arrived: usize, live: bool, limit: usize) -> (f64, usize) {
    let mut at = 0;
    for _ in 0..limit {
        at = drip.step(t, arrived, live);
        drip.commit(at);
        if !drip.busy() {
            break;
        }
        t += DT;
    }
    (t, at)
}

#[test]
fn chat_reveal_drip_starts_empty_for_a_short_live_text() {
    let mut drip = Drip::new(0.0, 40, true);
    assert_eq!(drip.step(0.0, 40, true), 0, "a reply that has just begun grows from nothing");
    assert!(drip.busy(), "and wants the next frame");
}

#[test]
fn chat_reveal_drip_starts_whole_for_a_settled_or_long_text() {
    let mut done = Drip::new(0.0, 40, false);
    assert_eq!(done.step(0.0, 40, false), 40, "a settled part never replays");
    assert!(!done.busy());
    let mut long = Drip::new(0.0, START_MAX + 1, true);
    assert_eq!(long.step(0.0, START_MAX + 1, true), START_MAX + 1, "one that joins a long way in shows what it has");
}

#[test]
fn chat_reveal_drip_never_runs_ahead_of_what_arrived() {
    let mut drip = Drip::new(0.0, 10, true);
    let mut arrived = 10;
    for at in stream(&mut drip, 0.0, 3.0, 25, 0.1, &mut arrived) {
        assert!(at <= arrived, "{at} of {arrived}");
    }
}

#[test]
fn chat_reveal_drip_never_goes_backwards_while_text_grows() {
    let mut drip = Drip::new(0.0, 0, true);
    let mut arrived = 0;
    // Bursts and silences: 5 bytes, then 400, then nothing for a while.
    let mut all = Vec::new();
    for (chunk, secs) in [(5, 0.5), (400, 0.5), (0, 0.7), (60, 1.0)] {
        let from = all.len() as f64 * DT;
        all.extend(stream(&mut drip, from, secs, chunk, 0.05, &mut arrived));
    }
    assert!(all.windows(2).all(|w| w[0] <= w[1]), "never back");
    assert!(all.last().copied().unwrap_or(0) > 0);
}

#[test]
fn chat_reveal_drip_rate_follows_how_fast_text_arrives() {
    let mut slow = Drip::new(0.0, 0, true);
    let mut fast = Drip::new(0.0, 0, true);
    let (mut a, mut b) = (0, 0);
    let slow_shown = stream(&mut slow, 0.0, 2.0, 8, 0.1, &mut a);
    let fast_shown = stream(&mut fast, 0.0, 2.0, 240, 0.1, &mut b);
    assert!(fast.rate() > slow.rate() * 4.0, "{} against {}", fast.rate(), slow.rate());
    // The slow stream keeps up with what little arrives; the fast one is released faster too.
    assert!(fast_shown.last() > slow_shown.last());
    assert!(slow.rate() >= 60.0, "a floor, so a trickle does not crawl: {}", slow.rate());
}

#[test]
fn chat_reveal_drip_smooths_a_batch_over_several_frames() {
    let mut drip = Drip::new(0.0, 0, true);
    let batch = 6000;
    let at = drip.step(0.0, batch, true);
    assert_eq!(at, 0, "nothing at the first frame");
    let shown: Vec<usize> = (1..=10)
        .map(|i| {
            let at = drip.step(i as f64 * DT, batch, true);
            drip.commit(at);
            at
        })
        .collect();
    assert!(shown[0] < batch / 4, "{shown:?}: a batch is not one jump");
    assert!(shown[..4].windows(2).all(|w| w[0] < w[1]), "each frame releases more: {shown:?}");
    assert!(shown.windows(2).all(|w| w[0] <= w[1]));
}

#[test]
fn chat_reveal_drip_catches_up_and_then_asks_for_nothing() {
    let mut drip = Drip::new(0.0, 0, true);
    let (_, at) = settle(&mut drip, 0.0, 500, true, 600);
    assert_eq!(at, 500, "it reaches what arrived");
    assert!(!drip.busy(), "and waits for more without asking for frames");
}

#[test]
fn chat_reveal_drip_drains_what_is_left_in_the_drain_time_when_the_stream_ends() {
    let mut drip = Drip::new(0.0, 0, true);
    let arrived = 6000;
    // A batch comes and the stream ends a frame later, with most of it still held back.
    drip.step(0.0, arrived, true);
    let held = drip.step(DT, arrived, true);
    assert!(held < arrived / 2, "text is still held back when the stream ends: {held} of {arrived}");
    drip.commit(held);
    let end = 2.0 * DT;
    let early = drip.step(end, arrived, false);
    assert!(drip.busy(), "draining wants frames");
    drip.commit(early);
    let mid = drip.step(end + DRAIN / 2.0, arrived, false);
    assert!(mid > early && mid < arrived, "half way through: {early} < {mid} < {arrived}");
    drip.commit(mid);
    let last = drip.step(end + DRAIN, arrived, false);
    assert_eq!(last, arrived, "the whole text by DRAIN");
    assert!(!drip.busy());
}

#[test]
fn chat_reveal_drip_drain_is_about_eighty_milliseconds() {
    assert!((DRAIN - 0.08).abs() < f64::EPSILON);
}

#[test]
fn chat_reveal_drip_drain_starts_from_what_was_shown_not_from_the_cursor() {
    let mut drip = Drip::new(0.0, 0, true);
    drip.step(0.0, 1000, true);
    // The cut let 100 bytes show while the cursor ran ahead.
    drip.commit(100);
    let at = drip.step(DT, 1000, false);
    assert!(at >= 100, "never below what shows");
    let mid = drip.step(DT + DRAIN / 2.0, 1000, false);
    assert!(mid > at && mid < 1000);
}

#[test]
fn chat_reveal_drip_ends_at_once_when_nothing_is_held_back() {
    let mut drip = Drip::new(0.0, 0, true);
    let (t, _) = settle(&mut drip, 0.0, 100, true, 600);
    let at = drip.step(t + 1.0, 100, false);
    assert_eq!(at, 100);
    assert!(!drip.busy(), "nothing left to drain");
}

#[test]
fn chat_reveal_drip_shows_everything_at_once_under_reduced_motion() {
    let mut drip = Drip::new(0.0, 0, true);
    drip.set_reduced(true);
    assert_eq!(drip.step(0.0, 300, true), 300);
    assert!(!drip.busy(), "no frames asked for");
    assert_eq!(drip.step(DT, 900, true), 900, "and as it grows");
    assert_eq!(drip.step(2.0 * DT, 900, false), 900);
    assert!(!drip.busy());
}

#[test]
fn chat_reveal_drip_turning_reduced_motion_on_mid_stream_finishes_at_once() {
    let mut drip = Drip::new(0.0, 0, true);
    drip.step(0.0, 800, true);
    let before = drip.step(DT, 800, true);
    assert!(before < 800);
    drip.set_reduced(true);
    assert_eq!(drip.step(2.0 * DT, 800, true), 800);
    assert!(!drip.busy());
}

#[test]
fn chat_reveal_drip_follows_a_text_that_shrinks() {
    let mut drip = Drip::new(0.0, 0, true);
    settle(&mut drip, 0.0, 300, true, 600);
    let at = drip.step(10.0, 120, true);
    assert_eq!(at, 120, "a replaced text is not held at the old length");
    assert!(!drip.busy());
}

#[test]
fn chat_reveal_drip_a_second_step_at_the_same_time_does_not_go_back() {
    let mut drip = Drip::new(0.0, 0, true);
    let a = drip.step(1.0, 400, true);
    let b = drip.step(1.0, 400, true);
    assert!(b >= a, "{a} then {b}");
}

/// Steps `drip` through `clock` while the text grows by `chunk` bytes a step (live, or ended at
/// the last step when `end`), asserting each answer: never past what arrived, never below the one
/// before, and the rate a number.
fn walk(drip: &mut Drip, clock: &[f64], chunk: usize, end: bool) -> Vec<usize> {
    let mut arrived = 0;
    let mut shown = Vec::new();
    for (i, &now) in clock.iter().enumerate() {
        arrived += chunk;
        let live = !(end && i + 1 == clock.len());
        let at = drip.step(now, arrived, live);
        drip.commit(at);
        let before = shown.last().copied().unwrap_or(0);
        assert!(at <= arrived, "step {i} at {now}: {at} of {arrived}");
        assert!(at >= before, "step {i} at {now}: {at} after {before}");
        assert!(drip.rate().is_finite() && drip.rate() > 0.0, "step {i} at {now}: rate {}", drip.rate());
        shown.push(at);
    }
    shown
}

/// The stream is over and a sane clock reads `at`: all of `arrived` shows within a few frames.
fn finish(drip: &mut Drip, at: f64, arrived: usize) {
    let mut shown = 0;
    for i in 0..8 {
        shown = drip.step(at + i as f64 * DT, arrived, false);
        drip.commit(shown);
    }
    assert_eq!(shown, arrived, "the rest drains once the clock is sane");
    assert!(!drip.busy());
}

#[test]
fn chat_reveal_drip_a_clock_that_goes_backwards_never_takes_text_back() {
    let mut drip = Drip::new(10.0, 0, true);
    let clock = [10.0, 10.1, 10.2, 5.0, 4.0, 4.5, 3.0, 0.0, -2.0, -1.0, 10.3, 10.4, 10.5];
    let shown = walk(&mut drip, &clock, 90, false);
    assert!(shown.last().copied().unwrap_or(0) > 0, "{shown:?}: it still lets text through");
    finish(&mut drip, 11.0, clock.len() * 90);
    // The stream ends, and then the clock is behind: the drain is not waiting for it to catch up.
    let mut drip = Drip::new(10.0, 0, true);
    walk(&mut drip, &[10.0, 10.1, 10.2], 400, true);
    finish(&mut drip, 5.0, 1200);
}

#[test]
fn chat_reveal_drip_a_first_clock_that_is_not_a_number_still_paces_what_follows() {
    for start in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut drip = Drip::new(start, 0, true);
        let shown = drip.step(0.0, 4000, true);
        let shown = shown.max(drip.step(0.016, 4000, true));
        assert!(shown < 4000, "{start}: a burst after a bad first clock is paced, not shown whole ({shown})");
    }
}

#[test]
fn chat_reveal_drip_a_clock_that_is_not_a_number_never_takes_text_back() {
    let mut drip = Drip::new(0.0, 0, true);
    let clock = [0.0, 0.1, f64::NAN, 0.2, f64::NAN, f64::NAN, 0.3, -f64::NAN, 0.4];
    let shown = walk(&mut drip, &clock, 120, false);
    assert!(shown.last().copied().unwrap_or(0) > 0, "{shown:?}");
    finish(&mut drip, 1.0, clock.len() * 120);
    // It can start on one,
    let mut drip = Drip::new(f64::NAN, 0, true);
    walk(&mut drip, &[f64::NAN, f64::NAN, 0.0, 0.1], 50, false);
    finish(&mut drip, 1.0, 200);
    // and the end of the stream can come on one.
    let mut drip = Drip::new(0.0, 0, true);
    walk(&mut drip, &[0.0, 0.1, f64::NAN], 700, true);
    finish(&mut drip, 1.0, 2100);
}

#[test]
fn chat_reveal_drip_an_infinite_clock_never_takes_text_back() {
    let mut drip = Drip::new(0.0, 0, true);
    let clock = [0.0, 0.1, f64::INFINITY, 0.2, f64::NEG_INFINITY, 0.3, f64::INFINITY, f64::INFINITY, 0.4];
    walk(&mut drip, &clock, 120, false);
    finish(&mut drip, 1.0, clock.len() * 120);
    let mut drip = Drip::new(0.0, 0, true);
    walk(&mut drip, &[0.0, 0.1, 0.2, f64::INFINITY], 300, true);
    finish(&mut drip, 1.0, 1200);
    let mut drip = Drip::new(f64::INFINITY, 0, true);
    walk(&mut drip, &[f64::INFINITY, 0.0, 0.1], 50, false);
    finish(&mut drip, 1.0, 150);
}

#[test]
fn chat_reveal_drip_a_huge_finite_clock_never_takes_text_back() {
    for huge in [1.0e9, 1.0e18, 1.0e300, f64::MAX, f64::MIN, -f64::MAX, f64::MIN_POSITIVE] {
        let mut drip = Drip::new(0.0, 0, true);
        let clock = [0.0, 0.1, huge, huge, 0.2, huge, 0.3, 0.4];
        let shown = walk(&mut drip, &clock, 150, false);
        assert!(shown.last().copied().unwrap_or(0) > 0, "{huge}: {shown:?}");
        // The clock comes back to a sane time and the drip carries on from there.
        let arrived = clock.len() * 150;
        let mut last = shown.last().copied().unwrap_or(0);
        for i in 0..600 {
            let at = drip.step(0.5 + i as f64 * DT, arrived, true);
            drip.commit(at);
            assert!(at >= last && at <= arrived, "{huge}: {at} after {last} of {arrived}");
            last = at;
        }
        assert_eq!(last, arrived, "{huge}: it still reaches what arrived");
        // The stream ends on a huge clock: the drain does not wait for a sane one to reach it.
        let mut drip = Drip::new(0.0, 0, true);
        walk(&mut drip, &[0.0, 0.1, huge], 500, true);
        finish(&mut drip, 0.5, 1500);
    }
}

#[test]
fn chat_reveal_drip_a_huge_dt_after_a_long_pause_counts_for_no_more_than_dt_max() {
    let mut results = Vec::new();
    for pause in [DT_MAX, 1.0, 3600.0, 1.0e9, 1.0e300] {
        let mut drip = Drip::new(0.0, 0, true);
        drip.step(0.0, 100_000, true);
        let first = drip.step(DT, 100_000, true);
        drip.commit(first);
        let after = drip.step(DT + pause, 100_000, true);
        assert!(after >= first && after <= 100_000, "{pause}: {first} then {after}");
        assert!(drip.rate().is_finite(), "{pause}: {}", drip.rate());
        results.push((after, drip.rate()));
    }
    assert!(results.windows(2).all(|w| w[0] == w[1]), "every pause past DT_MAX is the same frame: {results:?}");
}

#[test]
fn chat_reveal_drip_a_long_pause_between_frames_stays_within_what_arrived() {
    let mut drip = Drip::new(0.0, 0, true);
    drip.step(0.0, 5000, true);
    let at = drip.step(1.0e9, 5000, true);
    assert!(at <= 5000, "{at}");
    assert!(drip.rate().is_finite());
    let back = drip.step(0.5, 5000, true);
    assert!(back <= 5000, "a clock that went back does not break it: {back}");
}
