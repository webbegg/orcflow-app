//! The scroll bar of the scrollback: a track beside the screen whose thumb shows where the view is
//! in the history, and which the pointer drags.
//!
//! The terminal scrolls its own history (the engine's display offset), not a Rune scroll
//! viewport, so the bar is drawn from the snapshot: `history` rows above `rows` of screen, the
//! view `display_offset` rows up from the bottom. The geometry is pure.

use rune::{Cursor, El, el};
use sleipnir_ui::foundations::Theme;

use crate::snapshot::Snapshot;

/// The track's width.
pub const BAR_W: f32 = 8.0;
/// The thumb's width, centred in the track.
const THUMB_W: f32 = 4.0;
/// The shortest the thumb gets.
const MIN_THUMB: f32 = 20.0;

/// The thumb `(top, height)` in a track `track_h` tall, for a view `offset` rows up in `history`
/// rows above a screen of `rows`; none when there is no history to scroll in. The bottom of the
/// history (offset 0) puts the thumb at the track's end.
pub fn thumb(history: usize, rows: usize, offset: usize, track_h: f32) -> Option<(f32, f32)> {
    if history == 0 || rows == 0 || track_h <= 0.0 {
        return None;
    }
    let total = (history + rows) as f32;
    let height = (rows as f32 / total * track_h).clamp(MIN_THUMB.min(track_h), track_h);
    let travel = track_h - height;
    let up = offset.min(history) as f32 / history as f32;
    Some((travel * (1.0 - up), height))
}

/// How far up in the history a pointer `y` points in the track: where the thumb's middle goes.
pub fn offset_at(history: usize, rows: usize, track_h: f32, y: f32) -> usize {
    let Some((_, height)) = thumb(history, rows, 0, track_h) else { return 0 };
    let travel = (track_h - height).max(1.0);
    let down = ((y - height / 2.0) / travel).clamp(0.0, 1.0);
    ((1.0 - down) * history as f32).round() as usize
}

/// The track keyed `key`, `h` tall, with its thumb (`<key>-thumb`) where the snapshot's view is.
pub fn track(key: &str, t: Theme, snap: &Snapshot, h: f32) -> El {
    let track = el().key(key).w(BAR_W).h(h).cursor(Cursor::Default).instant_changes();
    match thumb(snap.history, usize::from(snap.rows), snap.display_offset, h) {
        Some((top, height)) => track.child(
            el().key(format!("{key}-thumb"))
                .absolute((BAR_W - THUMB_W) / 2.0, top)
                .size(THUMB_W, height)
                .radius(THUMB_W / 2.0)
                .fill(t.p.icon_muted.alpha(0.55))
                .hover(t.p.icon.alpha(0.8))
                .instant_changes(),
        ),
        None => track,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_scrollback_the_thumb_sits_at_the_end_at_the_bottom_and_climbs_as_the_view_goes_up() {
        assert_eq!(thumb(0, 24, 0, 300.0), None, "no history, nothing to scroll");
        let (bottom, h) = thumb(100, 25, 0, 500.0).unwrap();
        assert_eq!(h, 100.0, "a fifth of the text is on screen");
        assert_eq!(bottom, 400.0, "the thumb rests at the track's end");
        let (top, _) = thumb(100, 25, 100, 500.0).unwrap();
        assert_eq!(top, 0.0, "the oldest line is at the track's start");
        let (mid, _) = thumb(100, 25, 50, 500.0).unwrap();
        assert_eq!(mid, 200.0);
        let (clamped, _) = thumb(100, 25, 1_000, 500.0).unwrap();
        assert_eq!(clamped, 0.0, "past the history stays at its start");
        let (_, tiny) = thumb(100_000, 25, 0, 500.0).unwrap();
        assert_eq!(tiny, MIN_THUMB, "a long history keeps a thumb to grab");
    }

    #[test]
    fn terminal_scrollback_a_pointer_in_the_track_names_the_offset_and_the_thumb_follows_it() {
        let (history, rows, track_h) = (100, 25, 500.0);
        assert_eq!(offset_at(history, rows, track_h, 0.0), 100, "the track's start is the oldest line");
        assert_eq!(offset_at(history, rows, track_h, 500.0), 0, "its end is the screen");
        for offset in [0, 1, 37, 80, 100] {
            let (top, h) = thumb(history, rows, offset, track_h).unwrap();
            assert_eq!(offset_at(history, rows, track_h, top + h / 2.0), offset, "the thumb's middle names the offset it shows");
        }
        assert_eq!(offset_at(0, rows, track_h, 10.0), 0, "no history, no offset");
    }
}
